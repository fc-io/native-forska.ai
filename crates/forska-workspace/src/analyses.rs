//! The analyses an AI analysis row can run on the records it receives, as
//! its AI analysis page offers them, one at a time: so far the AI filter.
//! The page lists them as the AI Classifier page lists its prompts, each
//! with a switch, and switching one on switches off the one the row ran.
//!
//! Which analysis each row runs lives in an [`Analyses`] entity that the 🔬
//! tab owns, by the row's id, so it outlives the page. On the 🔬 page the
//! row's box is named after it and holds three square buttons: an eye that
//! shows the analysis on its own page (see [`AnalysisPage`]), a cog wheel
//! that opens the row's AI analysis page, and a "…" button with a menu of
//! the analysis's actions. Nothing runs yet, and nothing here talks to the
//! API: the page lists mock articles.

use std::collections::HashMap;

use gpui_kit::component::Icon;
use gpui_kit::*;
use serde::{Deserialize, Serialize};

use crate::{
    icons, item::Item, list_page, reviews::ReviewsView, theme, tree::ProjectSetup,
    workspace::Workspace,
};

/// The heading of the AI analysis page's list, and what screen readers call
/// it.
pub const ANALYSES_LABEL: &str = "Analyses";
/// What an AI analysis box's cog wheel and its menu's item are called. They
/// open the row's AI analysis page.
pub const ANALYSIS_SETTINGS_LABEL: &str = "Analysis Settings";
/// The item of an AI analysis box's menu that takes the analysis out of
/// the row.
pub const REMOVE_ANALYSIS_LABEL: &str = "Remove Analysis";

/// An analysis an AI analysis row can run, and in the JSON layout, the
/// row's `"analysis"`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Analysis {
    /// Keeps the records that meet the criteria and filters out the rest.
    #[serde(rename = "ai_filter")]
    AiFilter,
}

impl Analysis {
    /// Every analysis, in the AI analysis page's order.
    pub const ALL: [Self; 1] = [Self::AiFilter];

    /// Its name, on the AI analysis page and on its box.
    pub fn name(self) -> &'static str {
        match self {
            Self::AiFilter => "AI filter",
        }
    }

    /// What it does, under its name on the AI analysis page.
    pub fn description(self) -> &'static str {
        match self {
            Self::AiFilter => "Keep the records that meet your criteria and filter out the rest.",
        }
    }

    /// The title of its page, which its box's eye button shows.
    pub fn page_title(self) -> &'static str {
        match self {
            Self::AiFilter => "Filter analysis",
        }
    }

    /// What screen readers call its box's eye button, and the item of its
    /// box's menu that does the same: show its page.
    pub fn show_label(self) -> &'static str {
        match self {
            Self::AiFilter => "Show Filter analysis",
        }
    }

    /// Its icon on the AI analysis page.
    pub fn icon(self) -> &'static [u8] {
        match self {
            Self::AiFilter => icons::FILTER,
        }
    }
}

/// The analysis each AI analysis row runs, by the row's id: at most one.
#[derive(Default)]
pub struct Analyses {
    chosen: HashMap<usize, Analysis>,
}

impl Analyses {
    /// The analysis the row `row` runs.
    pub fn analysis(&self, row: usize) -> Option<Analysis> {
        self.chosen.get(&row).copied()
    }

    /// Makes the row `row` run `analysis`, in place of the one it ran, or
    /// with none, none.
    pub fn set(&mut self, row: usize, analysis: Option<Analysis>, cx: &mut Context<Self>) {
        let ran = match analysis {
            Some(analysis) => self.chosen.insert(row, analysis),
            None => self.chosen.remove(&row),
        };
        if ran != analysis {
            cx.notify();
        }
    }

    /// Switches `analysis` on for the row `row`, switching off the one it
    /// ran, or, if the row runs it, off, as its switch does.
    pub fn toggle(&mut self, row: usize, analysis: Analysis, cx: &mut Context<Self>) {
        let on = self.analysis(row) != Some(analysis);
        self.set(row, on.then_some(analysis), cx);
    }

    /// Makes the row `to` run what the row `from` runs, as a copy of the
    /// row does.
    pub fn copy_row(&mut self, from: usize, to: usize, cx: &mut Context<Self>) {
        if let Some(analysis) = self.analysis(from) {
            self.set(to, Some(analysis), cx);
        }
    }
}

/// The AI analysis page of the row `row`: a header saying which analysis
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
        "AI analysis",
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

/// Shows the page of `analysis` for the row `row`, as its box's eye button
/// does: the open one, in the active pane first, else a new one after the
/// active pane's active tab.
pub fn open_analysis_page(
    workspace: &mut Workspace,
    setup: ProjectSetup,
    row: usize,
    analysis: Analysis,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    workspace.show_or_add_item(
        |page: &AnalysisPage| page.row == row && page.analysis == analysis,
        |window, cx| AnalysisPage::new(setup, row, analysis, window, cx),
        window,
        cx,
    );
}

/// An analysis's page, such as "Filter analysis", which its box on an AI
/// analysis row shows: what the analysis made of the records the row
/// received, under the row's name. For now that is the web app's list of
/// the articles the LLM judged, on mock data (see [`ReviewsView`]): the
/// filters, then the table. Once the row no longer runs the analysis, it
/// says so.
pub struct AnalysisPage {
    setup: ProjectSetup,
    /// The id of the row whose box opened the page.
    row: usize,
    analysis: Analysis,
    reviews: Entity<ReviewsView>,
    focus_handle: FocusHandle,
    _observe: [Subscription; 2],
}

impl AnalysisPage {
    pub fn new(
        setup: ProjectSetup,
        row: usize,
        analysis: Analysis,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let reviews = cx.new(|cx| ReviewsView::new(window, cx));
        Self::with_reviews(setup, row, analysis, reviews, cx)
    }

    fn with_reviews(
        setup: ProjectSetup,
        row: usize,
        analysis: Analysis,
        reviews: Entity<ReviewsView>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            _observe: [
                cx.observe(&setup.levels, |_, _, cx| cx.notify()),
                cx.observe(&setup.analyses, |_, _, cx| cx.notify()),
            ],
            setup,
            row,
            analysis,
            reviews,
            focus_handle: cx.focus_handle(),
        }
    }

    /// The id of the row the page is for.
    pub fn row(&self) -> usize {
        self.row
    }

    /// The analysis the page shows.
    pub fn analysis(&self) -> Analysis {
        self.analysis
    }

    /// The articles it lists, with their filters.
    pub fn reviews(&self) -> &Entity<ReviewsView> {
        &self.reviews
    }

    /// The row's name, while it is there and runs the analysis.
    fn row_name(&self, cx: &App) -> Option<SharedString> {
        let runs = self.setup.analyses.read(cx).analysis(self.row) == Some(self.analysis);
        let level = self.setup.levels.read(cx).level_by_id(self.row)?;
        runs.then(|| level.name.clone())
    }
}

impl Focusable for AnalysisPage {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Item for AnalysisPage {
    fn tab_content_text(&self, _: &App) -> SharedString {
        self.analysis.page_title().into()
    }

    fn can_split(&self) -> bool {
        true
    }

    /// A split's clone starts with the page's filters.
    fn clone_on_split(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<Entity<Self>> {
        let (setup, row, analysis) = (self.setup.clone(), self.row, self.analysis);
        let query = self.reviews.read(cx).query().clone();
        let reviews = cx.new(|cx| ReviewsView::with_query(query, window, cx));
        Some(cx.new(|cx| Self::with_reviews(setup, row, analysis, reviews, cx)))
    }
}

impl Render for AnalysisPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme::colors(cx);
        let title = self.analysis.page_title();
        let page = match self.row_name(cx) {
            Some(name) => list_page::render_wide_page(
                "analysis-page",
                title,
                Some(format!("Row Name: {name}")),
                vec![self.reviews.clone().into_any_element()],
                colors,
            )
            .into_any_element(),
            None => {
                let notice = div()
                    .debug_selector(|| "analysis-page-notice".into())
                    .flex()
                    .flex_col()
                    .gap_1()
                    .p_4()
                    .rounded(rems(0.375))
                    .border_1()
                    .border_color(colors.border_variant)
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(colors.text)
                            .child("Removed"),
                    )
                    .child(
                        div()
                            .text_size(theme::TEXT_UI_SM_SIZE)
                            .text_color(colors.text_muted)
                            .child(format!(
                                "The row no longer runs the {}.",
                                self.analysis.name()
                            )),
                    );
                list_page::render_page(
                    "analysis-page",
                    title,
                    None,
                    None,
                    vec![notice.into_any_element()],
                    colors,
                )
                .into_any_element()
            }
        };
        div()
            .id("analysis-page")
            .track_focus(&self.focus_handle)
            .size_full()
            .child(page)
    }
}
