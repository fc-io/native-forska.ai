//! An analysis's own page, such as "Filter analysis": what it made of the records its row received, or what the row lacks.

use super::*;

/// Shows the page of `analysis` for the row `row`, as its box's eye button
/// does: the open one, in the active pane first, else a new one after the
/// active pane's active tab. Compare's is a page of its own (see
/// [`ComparePage`]).
pub fn open_analysis_page(
    workspace: &mut Workspace,
    setup: ProjectSetup,
    row: usize,
    analysis: Analysis,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    if analysis == Analysis::Compare {
        let weak = workspace.weak_handle();
        workspace.show_or_add_item(
            |page: &ComparePage| page.row() == row,
            |window, cx| ComparePage::new(setup, row, weak, window, cx),
            window,
            cx,
        );
        return;
    }
    workspace.show_or_add_item(
        |page: &AnalysisPage| page.row == row && page.analysis == analysis,
        |window, cx| AnalysisPage::new(setup, row, analysis, window, cx),
        window,
        cx,
    );
}

/// The answer filters of the AI Classifiers that feed the row `row`, those
/// its Filter settings page lists, in its order: one for each whose
/// prompt allows a list of answers (see [`Classifications::answers`]),
/// which its select offers.
pub fn answer_filters(setup: &ProjectSetup, row: usize, cx: &App) -> Vec<AnswerFilter> {
    classifier_filters(setup, row, cx)
        .into_iter()
        .map(|(_, filter)| filter)
        .collect()
}

/// What the Filter of the row `row` keeps of the answers of the AI
/// Classifiers that feed it, as its page's selects pick them as it opens:
/// of each that allows a list of answers and has any picked, those, in the
/// order its prompt allows them.
pub fn kept_answers(setup: &ProjectSetup, row: usize, cx: &App) -> Vec<KeptAnswers> {
    let analyses = setup.analyses.read(cx);
    classifier_filters(setup, row, cx)
        .into_iter()
        .filter_map(|(id, filter)| {
            let kept = &analyses.keep(row, &id)?.answers;
            let answers: Vec<SharedString> = filter
                .answers
                .iter()
                .filter(|answer| kept.contains(*answer))
                .cloned()
                .collect();
            (!answers.is_empty()).then_some(KeptAnswers { filter, answers })
        })
        .collect()
}

/// [`answer_filters`], each beside its AI Classifier.
fn classifier_filters(
    setup: &ProjectSetup,
    row: usize,
    cx: &App,
) -> Vec<(ClassifierId, AnswerFilter)> {
    classifiers_above(setup, row, cx)
        .into_iter()
        .filter_map(|classifier| {
            let id = classifier.id();
            match classifier.options {
                KeepOptions::Answers(answers) => Some((
                    id,
                    AnswerFilter {
                        key: format!("{}/{}", classifier.row, classifier.prompt).into(),
                        prompt: classifier.prompt,
                        label: classifier.title,
                        answers,
                    },
                )),
                _ => None,
            }
        })
        .collect()
}

/// An analysis's page, such as "Filter analysis", which its box on an AI
/// analysis row shows: what the analysis made of the records the row
/// received, under the row's name. For now that is the web app's list of
/// the articles the LLM judged, on mock data (see [`ReviewsView`]): the
/// records the row receives from the sources that are on, through the rows
/// above it (see [`Self::received_records`]), and the
/// filters, with a select of the answers of each AI Classifier that feeds
/// the row (see [`answer_filters`]), then the table, whose titles open
/// their articles' pages (see [`open_article_page`]). The selects open on the answers
/// the row's Filter keeps, and "Save Configuration" makes those picked
/// the ones it keeps, as its settings page then shows. The pages of
/// Deduplicate and Count records have no selects, as they keep no answers:
/// the table. Until a data source
/// feeds the row, through an AI Classifier for the Filter, it says what
/// is missing (see [`missing`]), and once the row no longer runs the
/// analysis, it says so.
pub struct AnalysisPage {
    setup: ProjectSetup,
    /// The id of the row whose box opened the page.
    row: usize,
    analysis: Analysis,
    reviews: Entity<ReviewsView>,
    /// The workspace the tab is in, where the titles open their articles.
    workspace: Option<WeakEntity<Workspace>>,
    focus_handle: FocusHandle,
    _observe: [Subscription; 5],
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
        let page = Self::with_reviews(setup, row, analysis, reviews, window, cx);
        page.reviews
            .update(cx, |reviews, cx| reviews.pick_saved_answers(window, cx));
        page
    }

    fn with_reviews(
        setup: ProjectSetup,
        row: usize,
        analysis: Analysis,
        reviews: Entity<ReviewsView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let changed = |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
            this.sync_records(cx);
            this.sync_answer_filters(window, cx);
            cx.notify();
        };
        let page = Self {
            _observe: [
                cx.observe_in(&setup.levels, window, move |this, _, window, cx| {
                    changed(this, window, cx)
                }),
                cx.observe_in(&setup.analyses, window, move |this, _, window, cx| {
                    changed(this, window, cx)
                }),
                cx.observe_in(&setup.data_sources, window, move |this, _, window, cx| {
                    changed(this, window, cx)
                }),
                cx.observe_in(&setup.ai_classifiers, window, move |this, _, window, cx| {
                    changed(this, window, cx)
                }),
                cx.subscribe_in(
                    &reviews,
                    window,
                    |this, _, event, window, cx| match *event {
                        ReviewsEvent::SaveAnswers => this.save_answers(cx),
                        ReviewsEvent::OpenArticle(article) => {
                            this.open_article(article, window, cx)
                        }
                    },
                ),
            ],
            setup,
            row,
            analysis,
            reviews,
            workspace: None,
            focus_handle: cx.focus_handle(),
        };
        page.sync_records(cx);
        page.sync_answer_filters(window, cx);
        page
    }

    /// Gives the list the records the row receives.
    fn sync_records(&self, cx: &mut Context<Self>) {
        let records = self.received_records(cx);
        self.reviews
            .update(cx, |reviews, cx| reviews.set_records(records, cx));
    }

    /// The records the row receives (see [`received_records`]).
    pub fn received_records(&self, cx: &App) -> Vec<ListedRecord> {
        received_records(&self.setup, self.row, cx)
    }

    /// Gives the list the answer filters of the AI Classifiers added, and
    /// the answers the row's Filter keeps of each; none on another
    /// analysis's page, as it keeps no answers.
    fn sync_answer_filters(&self, window: &mut Window, cx: &mut Context<Self>) {
        let pairs = if self.analysis.keeps_answers() {
            classifier_filters(&self.setup, self.row, cx)
        } else {
            Vec::new()
        };
        let saved: BTreeMap<SharedString, Vec<SharedString>> = if pairs.is_empty() {
            BTreeMap::new()
        } else {
            kept_answers(&self.setup, self.row, cx)
                .into_iter()
                .map(|kept| (kept.filter.key, kept.answers))
                .collect()
        };
        let filters = pairs.into_iter().map(|(_, filter)| filter).collect();
        self.reviews.update(cx, |reviews, cx| {
            reviews.set_answer_filters(filters, window, cx);
            reviews.set_saved_answers(saved, cx);
        });
    }

    /// Makes the answers picked in the list's selects those the row's AI
    /// filter keeps of each AI Classifier, as "Save Configuration" does.
    fn save_answers(&mut self, cx: &mut Context<Self>) {
        let picked = self.reviews.read(cx).query().answers.clone();
        let answers = classifier_filters(&self.setup, self.row, cx)
            .into_iter()
            .map(|(id, filter)| {
                let kept = picked.get(&filter.key).into_iter().flatten().cloned();
                (id, kept.collect())
            })
            .collect();
        let row = self.row;
        self.setup.analyses.update(cx, |analyses, cx| {
            analyses.set_kept_answers(row, answers, cx)
        });
    }

    /// Opens the page of the article `article`, by its index among the
    /// sample's, after the active tab, or shows it where it is open.
    fn open_article(&self, article: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(workspace) = self.workspace.clone() else {
            return;
        };
        // After this update: activating the page deactivates this tab.
        window.defer(cx, move |window, cx| {
            workspace
                .update(cx, |workspace, cx| {
                    open_article_page(workspace, article, window, cx)
                })
                .ok();
        });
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

    /// What keeps the row from receiving records to analyse (see
    /// [`row_missing`]).
    pub fn missing(&self, cx: &App) -> Vec<Missing> {
        row_missing(&self.setup, self.row, self.analysis, cx)
    }
}

/// The records the row `row` receives as they flow down the rows above it
/// (see [`record_flow`]), each with the name of the source that sent it:
/// on the first way through the tabs that holds it, as every way through
/// it has the same rows above it.
pub(super) fn received_records(setup: &ProjectSetup, row: usize, cx: &App) -> Vec<ListedRecord> {
    let paths = setup.levels.read(cx).tree().paths();
    let Some(above) = paths.iter().find_map(|path| {
        let at = path.iter().position(|level| level.id == row)?;
        Some(&path[..=at])
    }) else {
        return Vec::new();
    };
    let rows = record_rows(above.iter().copied(), setup, cx);
    let sources = setup.data_sources.read(cx).sources();
    let name = |route: &SharedString| {
        sources
            .iter()
            .find(|source| source.route == *route)
            .map_or_else(|| route.clone(), |source| source.display_name())
    };
    record_flow(&rows)
        .pop()
        .map(|records| records.received)
        .unwrap_or_default()
        .into_iter()
        .map(|record| ListedRecord {
            article: record.article,
            source: Some(name(&record.source)),
        })
        .collect()
}

/// What keeps the row `row` from receiving records for `analysis` to work
/// on: nothing once any way through the tabs that holds it feeds it, else
/// what the way that lacks least lacks, the first such.
pub(super) fn row_missing(
    setup: &ProjectSetup,
    row: usize,
    analysis: Analysis,
    cx: &App,
) -> Vec<Missing> {
    let paths = setup.levels.read(cx).tree().paths();
    let mut lacks = paths.iter().filter_map(|path| {
        let at = path.iter().position(|level| level.id == row)?;
        let rows: Vec<PathRow> = path[..=at]
            .iter()
            .map(|level| PathRow {
                kind: level.kind,
                boxes: level
                    .kind
                    .map_or(0, |kind| box_count(kind, level.id, setup, cx)),
                name: level.name.clone(),
            })
            .collect();
        Some(missing(&rows, analysis))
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

    fn added_to_workspace(
        &mut self,
        workspace: &mut Workspace,
        _: &mut Window,
        _: &mut Context<Self>,
    ) {
        self.workspace = Some(workspace.weak_handle());
    }

    /// A split's clone starts with the page's filters.
    fn clone_on_split(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<Entity<Self>> {
        let (setup, row, analysis) = (self.setup.clone(), self.row, self.analysis);
        let query = self.reviews.read(cx).query().clone();
        let reviews = cx.new(|cx| ReviewsView::with_query(query, window, cx));
        Some(cx.new(|cx| Self::with_reviews(setup, row, analysis, reviews, window, cx)))
    }
}

/// A notice in a bordered box: `heading` over `text`, then any `items`, a
/// line each.
pub(super) fn notice(
    heading: &'static str,
    text: String,
    items: Vec<String>,
    colors: theme::ThemeColors,
) -> Div {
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
                    let through = if self.analysis.needs_classifier() {
                        " through an AI Classifier"
                    } else {
                        ""
                    };
                    let text = format!(
                        "{name} works on the records the data sources send down{through}. \
                         What is missing:"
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
                        format!("The row no longer runs {name}."),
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
