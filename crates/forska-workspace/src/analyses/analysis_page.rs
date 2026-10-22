//! An analysis's own page, such as "AI filter analysis": what it made of the records its row received, or what the row lacks.

use super::*;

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
