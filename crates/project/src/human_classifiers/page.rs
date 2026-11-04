//! The Human classification page: the kinds of box a row can hold, each
//! with a switch.

use gpui_kit::component::Icon;
use gpui_kit::*;
use ui::{list_page, theme};

use super::{HumanClassifiers, HumanKind};

/// The heading of the page's list, and what screen readers call it.
pub const KINDS_LABEL: &str = "Human classifications";

/// The Human classification page of the row `row`: a header saying which
/// box it holds, then [`render_sections`].
pub fn render_page<V: 'static>(
    humans: &Entity<HumanClassifiers>,
    row: usize,
    cx: &mut Context<V>,
) -> impl IntoElement + use<V> {
    let colors = theme::colors(cx);
    let summary = match humans.read(cx).kind(row) {
        Some(kind) => format!("{} selected", kind.name()),
        None => "None selected".into(),
    };
    list_page::render_page(
        "human-classification",
        "Human classification",
        Some(summary),
        None,
        render_sections(humans, row, cx),
        colors,
    )
}

/// The kinds of box under their heading, which says how many the row
/// holds, each with a switch that gives the row `row` one.
pub fn render_sections(humans: &Entity<HumanClassifiers>, row: usize, cx: &App) -> Vec<AnyElement> {
    let colors = theme::colors(cx);
    let chosen = humans.read(cx).kind(row);
    let last = HumanKind::ALL.len() - 1;
    let rows: Vec<AnyElement> = HumanKind::ALL
        .into_iter()
        .enumerate()
        .map(|(ix, kind)| {
            let on = chosen == Some(kind);
            render_row(humans, row, ix, kind, on, ix == last, colors).into_any_element()
        })
        .collect();
    let section = div()
        .debug_selector(|| "human-kinds".into())
        .flex()
        .flex_col()
        .gap_2()
        .child(list_page::group_heading(
            KINDS_LABEL,
            usize::from(chosen.is_some()),
            HumanKind::ALL.len(),
            colors,
        ))
        .child(
            list_page::group_rows("human-kinds-list".into(), KINDS_LABEL, colors).children(rows),
        );
    vec![section.into_any_element()]
}

/// A kind of box: its icon, then its name over what it holds, and on the
/// right the switch that gives the row one.
fn render_row(
    humans: &Entity<HumanClassifiers>,
    row: usize,
    ix: usize,
    kind: HumanKind,
    on: bool,
    last: bool,
    colors: theme::ThemeColors,
) -> impl IntoElement + use<> {
    let weak = humans.downgrade();
    list_page::switch_row(
        ElementId::NamedInteger("human-kind".into(), ix as u64),
        kind.name().into(),
        on,
        last,
        colors,
    )
    .debug_selector(move || format!("human-kind-{ix}"))
    .aria_description(kind.description())
    .items_center()
    .on_click(move |_, _, cx| {
        weak.update(cx, |humans, cx| humans.toggle(row, kind, cx))
            .ok();
    })
    .child(
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(rems(2.))
            .rounded(rems(0.375))
            .bg(colors.element_background)
            .text_color(colors.icon)
            .child(Icon::default().data(kind.icon()).size(rems(1.))),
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
                    .debug_selector(move || format!("human-kind-{ix}-name"))
                    .text_color(colors.text)
                    .child(kind.name()),
            )
            .child(
                div()
                    .text_size(theme::TEXT_UI_SM_SIZE)
                    .text_color(colors.text_muted)
                    .child(kind.description()),
            ),
    )
    .child(list_page::render_switch(
        format!("human-kind-{ix}").into(),
        on,
        colors,
    ))
}
