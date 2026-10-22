//! The analyses an AI analysis row can run on the records it receives, as
//! its AI analysis page offers them, one at a time: so far the AI filter.
//! The page lists them as the AI Classifier page lists its prompts, each
//! with a switch, and switching one on switches off the one the row ran.
//!
//! Which analysis each row runs lives in an [`Analyses`] entity that the 🔬
//! tab owns, by the row's id, so it outlives the page. On the 🔬 page the
//! row's box is named after it and holds three square buttons: an eye that
//! shows the analysis on its own page (see [`AnalysisPage`]), a cog wheel
//! that shows its settings page (see [`AnalysisSettingsPage`]), and a "…"
//! button with a menu of the analysis's actions. Nothing runs yet, and
//! nothing here talks to the API: the page lists mock articles.

use std::collections::HashMap;

use gpui_kit::component::Icon;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde::{Deserialize, Serialize};

use crate::{
    icons,
    item::Item,
    list_page,
    reviews::ReviewsView,
    theme,
    tree::{LevelKind, ProjectSetup, box_count},
    workspace::Workspace,
};

/// The heading of the AI analysis page's list, and what screen readers call
/// it.
pub const ANALYSES_LABEL: &str = "Analyses";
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
            Self::AiFilter => "AI filter analysis",
        }
    }

    /// What screen readers call its box's eye button, and the item of its
    /// box's menu that does the same: show its page.
    pub fn show_label(self) -> &'static str {
        match self {
            Self::AiFilter => "Show AI filter analysis",
        }
    }

    /// The title of its settings page, which its box's cog wheel shows.
    pub fn settings_title(self) -> &'static str {
        match self {
            Self::AiFilter => "AI filter settings",
        }
    }

    /// What screen readers call its box's cog wheel, and the item of its
    /// box's menu that does the same: show its settings page.
    pub fn settings_label(self) -> &'static str {
        match self {
            Self::AiFilter => "Show AI filter settings",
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

/// A row on a way through the tabs, down to an analysis row: its kind,
/// how many boxes it shows and its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PathRow {
    pub kind: Option<LevelKind>,
    pub boxes: usize,
    pub name: SharedString,
}

/// What keeps an analysis row from receiving records to work on: a data
/// source's, passed down through an AI Classifier.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Missing {
    /// The data sources row has no source on.
    DataSource,
    /// No AI Classifier row is above it.
    Classifier,
    /// A row above it, called `name`, has nothing chosen, so it passes no
    /// records on: an inserted row with no type yet, an AI Classifier that
    /// includes no prompt or an AI analysis row that runs nothing.
    Empty {
        name: SharedString,
        kind: Option<LevelKind>,
    },
}

impl Missing {
    /// What to do about it, as the analysis page says.
    pub fn text(&self) -> String {
        match self {
            Self::DataSource => "Turn on a data source in the data sources row.".into(),
            Self::Classifier => "Add an AI Classifier row above this row, with a prompt.".into(),
            Self::Empty { name, kind: None } => format!(
                "Make \u{201c}{name}\u{201d} an AI Classifier or AI analysis row: \
                 it passes no records on yet."
            ),
            Self::Empty {
                name,
                kind: Some(LevelKind::AiClassifiers),
            } => format!("Include a prompt in the AI Classifier row \u{201c}{name}\u{201d}."),
            Self::Empty {
                name,
                kind: Some(LevelKind::AiAnalysis),
            } => format!(
                "Pick an analysis for the AI analysis row \u{201c}{name}\u{201d}: it passes \
                 no records on yet."
            ),
            Self::Empty {
                name,
                kind: Some(LevelKind::DataSources),
            } => format!("Turn on a data source in \u{201c}{name}\u{201d}."),
        }
    }
}

/// What the last row of `path`, from the data sources row down, lacks to
/// receive records to analyse: none once the data sources row has a source
/// on and every row between passes records on, at least one of them an AI
/// Classifier. Records flow as the 🔬 page counts them (see
/// [`record_counts`](crate::tree::record_counts)): a row passes on what it receives only while it has
/// boxes.
pub fn missing(path: &[PathRow]) -> Vec<Missing> {
    let Some((sources, between)) = path.split_first() else {
        return vec![Missing::DataSource];
    };
    let between = &between[..between.len().saturating_sub(1)];
    let mut missing = Vec::new();
    if sources.boxes == 0 {
        missing.push(Missing::DataSource);
    }
    if !between
        .iter()
        .any(|row| row.kind == Some(LevelKind::AiClassifiers))
    {
        missing.push(Missing::Classifier);
    }
    missing.extend(
        between
            .iter()
            .filter(|row| row.boxes == 0)
            .map(|row| Missing::Empty {
                name: row.name.clone(),
                kind: row.kind,
            }),
    );
    missing
}

/// An analysis's page, such as "AI filter analysis", which its box on an AI
/// analysis row shows: what the analysis made of the records the row
/// received, under the row's name. For now that is the web app's list of
/// the articles the LLM judged, on mock data (see [`ReviewsView`]): the
/// filters, then the table. Until a data source feeds the row through an AI
/// Classifier, it says what is missing (see [`missing`]), and once the row
/// no longer runs the analysis, it says so.
pub struct AnalysisPage {
    setup: ProjectSetup,
    /// The id of the row whose box opened the page.
    row: usize,
    analysis: Analysis,
    reviews: Entity<ReviewsView>,
    focus_handle: FocusHandle,
    _observe: [Subscription; 4],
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
                cx.observe(&setup.data_sources, |_, _, cx| cx.notify()),
                cx.observe(&setup.ai_classifiers, |_, _, cx| cx.notify()),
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

    /// What keeps the row from receiving records to analyse: nothing once
    /// any way through the tabs that holds it feeds it, else what the way
    /// that lacks least lacks, the first such.
    pub fn missing(&self, cx: &App) -> Vec<Missing> {
        let paths = self.setup.levels.read(cx).tree().paths();
        let mut lacks = paths.iter().filter_map(|path| {
            let at = path.iter().position(|level| level.id == self.row)?;
            let rows: Vec<PathRow> = path[..=at]
                .iter()
                .map(|level| PathRow {
                    kind: level.kind,
                    boxes: level
                        .kind
                        .map_or(0, |kind| box_count(kind, level.id, &self.setup, cx)),
                    name: level.name.clone(),
                })
                .collect();
            Some(missing(&rows))
        });
        let first = lacks.next().unwrap_or_default();
        lacks.fold(first, |least, lack| {
            if lack.len() < least.len() {
                lack
            } else {
                least
            }
        })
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

/// A notice in a bordered box: `heading` over `text`, then any `items`, a
/// line each.
fn notice(
    heading: &'static str,
    text: String,
    items: Vec<String>,
    colors: theme::ThemeColors,
) -> impl IntoElement {
    let list = !items.is_empty();
    let items = items.into_iter().enumerate().map(move |(ix, item)| {
        div()
            .debug_selector(move || format!("analysis-page-missing-{ix}"))
            .flex()
            .gap_2()
            .text_color(colors.text)
            .child(
                div()
                    .flex_none()
                    .text_color(colors.warning)
                    .child("\u{2022}"),
            )
            .child(item)
    });
    div()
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
                .child(heading),
        )
        .child(
            div()
                .text_size(theme::TEXT_UI_SM_SIZE)
                .text_color(colors.text_muted)
                .child(text),
        )
        .when(list, |notice| {
            notice.child(div().flex().flex_col().gap_1().pt_2().children(items))
        })
}

impl Render for AnalysisPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme::colors(cx);
        let title = self.analysis.page_title();
        let name = self.analysis.name();
        let page = match self.row_name(cx) {
            Some(row) => {
                let summary = Some(format!("Row Name: {row}"));
                let missing = self.missing(cx);
                if missing.is_empty() {
                    list_page::render_wide_page(
                        "analysis-page",
                        title,
                        summary,
                        vec![self.reviews.clone().into_any_element()],
                        colors,
                    )
                    .into_any_element()
                } else {
                    let text = format!(
                        "The {name} works on the records the data sources send down \
                         through an AI Classifier. What is missing:"
                    );
                    let items = missing.iter().map(Missing::text).collect();
                    list_page::render_page(
                        "analysis-page",
                        title,
                        summary,
                        None,
                        vec![notice("Not connected yet", text, items, colors).into_any_element()],
                        colors,
                    )
                    .into_any_element()
                }
            }
            None => list_page::render_page(
                "analysis-page",
                title,
                None,
                None,
                vec![
                    notice(
                        "Removed",
                        format!("The row no longer runs the {name}."),
                        Vec::new(),
                        colors,
                    )
                    .into_any_element(),
                ],
                colors,
            )
            .into_any_element(),
        };
        div()
            .id("analysis-page")
            .track_focus(&self.focus_handle)
            .size_full()
            .child(page)
    }
}

#[cfg(test)]
mod tests {
    use super::{LevelKind, Missing, PathRow, missing};

    fn row(kind: Option<LevelKind>, boxes: usize, name: &'static str) -> PathRow {
        PathRow {
            kind,
            boxes,
            name: name.into(),
        }
    }

    const SOURCES: Option<LevelKind> = Some(LevelKind::DataSources);
    const CLASSIFIER: Option<LevelKind> = Some(LevelKind::AiClassifiers);
    const ANALYSIS: Option<LevelKind> = Some(LevelKind::AiAnalysis);

    #[test]
    fn an_analysis_row_wants_a_source_fed_through_a_classifier() {
        let filter = row(ANALYSIS, 1, "3 Filter");
        assert_eq!(
            missing(&[
                row(SOURCES, 1, "1"),
                row(CLASSIFIER, 2, "2"),
                filter.clone()
            ]),
            []
        );
        assert_eq!(
            missing(&[
                row(SOURCES, 0, "1"),
                row(CLASSIFIER, 0, "2"),
                filter.clone()
            ]),
            [
                Missing::DataSource,
                Missing::Empty {
                    name: "2".into(),
                    kind: CLASSIFIER
                }
            ]
        );
        // Right under the data sources, it has no AI Classifier to feed it.
        assert_eq!(
            missing(&[row(SOURCES, 1, "1"), filter.clone()]),
            [Missing::Classifier]
        );
        // A row between with nothing chosen passes nothing on.
        assert_eq!(
            missing(&[
                row(SOURCES, 1, "1"),
                row(CLASSIFIER, 1, "2"),
                row(None, 0, "4 New"),
                filter.clone()
            ]),
            [Missing::Empty {
                name: "4 New".into(),
                kind: None
            }]
        );
        // Another analysis between passes on all it receives.
        assert_eq!(
            missing(&[
                row(SOURCES, 1, "1"),
                row(CLASSIFIER, 1, "2"),
                row(ANALYSIS, 1, "4"),
                filter.clone()
            ]),
            []
        );
        // Its own boxes don't count: what it receives does.
        assert_eq!(
            missing(&[
                row(SOURCES, 1, "1"),
                row(CLASSIFIER, 1, "2"),
                row(ANALYSIS, 0, "3")
            ]),
            []
        );
    }

    #[test]
    fn what_is_missing_says_what_to_do() {
        assert_eq!(
            Missing::Empty {
                name: "4 Retinol Oxford".into(),
                kind: CLASSIFIER
            }
            .text(),
            "Include a prompt in the AI Classifier row \u{201c}4 Retinol Oxford\u{201d}."
        );
        assert!(Missing::DataSource.text().contains("data source"));
        assert!(Missing::Classifier.text().contains("AI Classifier"));
    }
}
