//! The Analysis or transformation page: the analyses a row can run, each with a switch.

use super::*;

/// The Analysis or transformation page of the row `row`: a header saying which analysis
/// it runs, then [`render_sections`].
pub fn render_page<V: 'static>(
    analyses: &Entity<Analyses>,
    row: usize,
    cx: &mut Context<V>,
) -> impl IntoElement + use<V> {
    let colors = theme::colors(cx);
    let summary = match analyses.read(cx).analysis(row) {
        Some(analysis) => format!("{} selected", analysis.name()),
        None => "None selected".into(),
    };
    list_page::render_page(
        "ai-analysis",
        "Analysis or transformation",
        Some(summary),
        None,
        render_sections(analyses, row, cx),
        colors,
    )
}

/// The analyses under their heading, which says how many the row runs, each
/// with a switch that makes the row `row` run it.
pub fn render_sections(analyses: &Entity<Analyses>, row: usize, cx: &App) -> Vec<AnyElement> {
    let colors = theme::colors(cx);
    let chosen = analyses.read(cx).analysis(row);
    let last = Analysis::ALL.len() - 1;
    let rows: Vec<AnyElement> = Analysis::ALL
        .into_iter()
        .enumerate()
        .map(|(ix, analysis)| {
            let on = chosen == Some(analysis);
            render_row(analyses, row, ix, analysis, on, ix == last, colors).into_any_element()
        })
        .collect();
    let section = div()
        .debug_selector(|| "analyses".into())
        .flex()
        .flex_col()
        .gap_2()
        .child(list_page::group_heading(
            ANALYSES_LABEL,
            usize::from(chosen.is_some()),
            Analysis::ALL.len(),
            colors,
        ))
        .child(
            list_page::group_rows("analyses-list".into(), ANALYSES_LABEL, colors).children(rows),
        );
    vec![section.into_any_element()]
}

/// An analysis: its icon, then its name over what it does, and on the
/// right the switch that makes the row run it.
fn render_row(
    analyses: &Entity<Analyses>,
    row: usize,
    ix: usize,
    analysis: Analysis,
    on: bool,
    last: bool,
    colors: theme::ThemeColors,
) -> impl IntoElement + use<> {
    let weak = analyses.downgrade();
    list_page::switch_row(
        ElementId::NamedInteger("analysis".into(), ix as u64),
        analysis.name().into(),
        on,
        last,
        colors,
    )
    .debug_selector(move || format!("analysis-{ix}"))
    .aria_description(analysis.description())
    .items_center()
    .on_click(move |_, _, cx| {
        weak.update(cx, |analyses, cx| analyses.toggle(row, analysis, cx))
            .ok();
    })
    .child(
        div()
            .debug_selector(move || format!("analysis-{ix}-icon"))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(rems(2.))
            .rounded(rems(0.375))
            .bg(colors.element_background)
            .text_color(colors.icon)
            .child(Icon::default().data(analysis.icon()).size(rems(1.))),
    )
    .child(
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_0p5()
            .child(
                div()
                    .debug_selector(move || format!("analysis-{ix}-name"))
                    .text_color(colors.text)
                    .child(analysis.name()),
            )
            .child(
                div()
                    .debug_selector(move || format!("analysis-{ix}-description"))
                    .text_size(theme::TEXT_UI_SM_SIZE)
                    .text_color(colors.text_muted)
                    .child(analysis.description()),
            ),
    )
    .child(list_page::render_switch(
        format!("analysis-{ix}").into(),
        on,
        colors,
    ))
}
