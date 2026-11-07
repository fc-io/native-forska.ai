//! The Compare analysis page, which the eye on a Compare box shows: the
//! row's answers beside the judgments of the projects its settings page
//! picked, as the web app's "Compare Project Judgments" page shows them.
//! First the statistics of each pair (see [`Judgments::comparisons`]), then
//! the articles the row receives, once each, with each judge's answer in a
//! column, those in conflict tinted red and those all agree on green,
//! narrowed by a title search and a difference filter.

use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use ui::{list_page, theme};
use workspace::{Item, Workspace};

use super::{Agreement, Answer, ArticleJudgments, Judge, Judgments, PairStats, ProjectKind};
use crate::analyses::{Analysis, Missing, answer_filters, notice, open_analysis_settings};
use crate::records::format_count;
use crate::reviews::{ReviewQuery, Reviews, SEARCH_LABEL};
use crate::setup::{ProjectSetup, received_records, row_missing};

/// The heading of the table of the pairs' statistics, and what screen
/// readers call it.
pub const STATS_LABEL: &str = "Project Stats";
/// The heading of the table of the articles' judgments, and what screen
/// readers call it.
pub const ARTICLES_LABEL: &str = "Article Judgments";
/// What screen readers call the difference filter's radio buttons.
pub const DIFFERENCE_LABEL: &str = "Difference filter";
/// What the page says while no project is picked to compare with.
pub const NO_PROJECTS_HEADING: &str = "No projects to compare with yet";
/// The button that then shows the settings page.
pub const OPEN_SETTINGS_LABEL: &str = "Open Compare Settings";

/// What the statistics say of how they are counted.
const STATS_DESCRIPTION: &str = "Conflicts compare exact answers. True conflicts, Cohen's \
     kappa, sensitivity and specificity compare Include against Exclude, with yes and maybe \
     as Include and no as Exclude. Sensitivity and specificity measure the first against the \
     second, the reference.";

/// The statistics table's columns after the pair's, each with a line under
/// its name, and their widths: narrow enough that the table fits beside the
/// agent panel.
const STATS_COLUMNS: [(&str, Option<&str>, Rems); 6] = [
    ("Overlap", None, rems(4.5)),
    ("Conflicts", None, rems(5.)),
    ("True conflicts", None, rems(6.)),
    ("Cohen's kappa", Some("Include vs Exclude"), rems(6.5)),
    ("Sensitivity", Some("Reference include"), rems(6.5)),
    ("Specificity", Some("Reference exclude"), rems(6.5)),
];
/// The narrowest the pair's column gets.
const PAIR_MIN_WIDTH: Rems = rems(13.);
/// The narrowest the title's column gets.
const LABEL_MIN_WIDTH: Rems = rems(16.);
/// The width of a judge's column in the articles' table.
const JUDGE_WIDTH: Rems = rems(10.);
/// How many lines of a title a row shows.
const TITLE_LINES: usize = 3;
/// The search's input and button, as tall as the Filter analysis page's.
const CONTROL_HEIGHT: Rems = rems(2.);

/// Which articles the page lists, by whether their judges agree.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Difference {
    /// Every one.
    #[default]
    All,
    /// Those two judges answer differently.
    Conflicts,
    /// Those two or more judges answer, all alike.
    Agreements,
}

impl Difference {
    /// Every one, in the order the page offers them.
    pub const ALL: [Self; 3] = [Self::All, Self::Conflicts, Self::Agreements];

    /// Its radio button's label.
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All articles",
            Self::Conflicts => "Conflicts",
            Self::Agreements => "Agreements",
        }
    }

    /// Its name in the selectors.
    fn name(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Conflicts => "conflicts",
            Self::Agreements => "agreements",
        }
    }

    /// Whether it lists `article`.
    pub fn keeps(self, article: &ArticleJudgments) -> bool {
        match self {
            Self::All => true,
            Self::Conflicts => article.agreement() == Some(Agreement::Conflict),
            Self::Agreements => article.agreement() == Some(Agreement::Agree),
        }
    }
}

/// The Compare analysis page of a row.
pub struct ComparePage {
    setup: ProjectSetup,
    /// The id of the row whose box opened the page.
    row: usize,
    workspace: WeakEntity<Workspace>,
    search: Entity<InputState>,
    /// The title search, as last submitted: every word in it is in the
    /// title.
    query: String,
    difference: Difference,
    focus_handle: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl ComparePage {
    pub fn new(
        setup: ProjectSetup,
        row: usize,
        workspace: WeakEntity<Workspace>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::with_filters(
            setup,
            row,
            workspace,
            String::new(),
            Difference::All,
            window,
            cx,
        )
    }

    /// The page with the title search `query` and `difference` picked, as
    /// a split's clone starts.
    fn with_filters(
        setup: ProjectSetup,
        row: usize,
        workspace: WeakEntity<Workspace>,
        query: String,
        difference: Difference,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let value = SharedString::from(query.clone());
        let search = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Type a title and press Search")
                .default_value(value)
        });
        let subscriptions = vec![
            cx.observe(&setup.levels, |_, _, cx| cx.notify()),
            cx.observe(&setup.analyses, |_, _, cx| cx.notify()),
            cx.observe(&setup.data_sources, |_, _, cx| cx.notify()),
            cx.observe(&setup.ai_classifiers, |_, _, cx| cx.notify()),
            // Enter searches, as the Search button does.
            cx.subscribe(&search, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.submit_search(cx);
                }
            }),
        ];
        Self {
            setup,
            row,
            workspace,
            search,
            query,
            difference,
            focus_handle: cx.focus_handle(),
            _subscriptions: subscriptions,
        }
    }

    /// The id of the row the page is for.
    pub fn row(&self) -> usize {
        self.row
    }

    /// The title search's field.
    pub fn search(&self) -> &Entity<InputState> {
        &self.search
    }

    /// Searches the titles for what the field holds, as the Search button
    /// does.
    pub fn submit_search(&mut self, cx: &mut Context<Self>) {
        let query = self.search.read(cx).value().trim().to_string();
        if query != self.query {
            self.query = query;
            cx.notify();
        }
    }

    /// The articles listed, by whether their judges agree.
    pub fn difference(&self) -> Difference {
        self.difference
    }

    /// Lists the articles `difference` keeps, as its radio button does.
    pub fn set_difference(&mut self, difference: Difference, cx: &mut Context<Self>) {
        if difference != self.difference {
            self.difference = difference;
            cx.notify();
        }
    }

    /// The judgments the page shows: of the articles the row receives,
    /// once each, the row's answers, given by the AI Classifiers above it,
    /// and those of the projects picked.
    pub fn judgments(&self, cx: &App) -> Judgments {
        let articles: Vec<usize> = received_records(&self.setup, self.row, cx)
            .into_iter()
            .map(|record| record.article)
            .collect();
        let filters = answer_filters(&self.setup, self.row, cx);
        let listed = super::listed_for(&self.setup, cx);
        let projects = self
            .setup
            .analyses
            .read(cx)
            .compared_projects(self.row, listed);
        Judgments::new(&articles, &filters, projects)
    }

    /// The articles of `judgments` the title search and the difference
    /// filter keep, in their order.
    pub fn shown<'a>(&self, judgments: &'a Judgments) -> Vec<&'a ArticleJudgments> {
        let search = ReviewQuery {
            search: self.query.clone(),
            ..ReviewQuery::default()
        };
        let sample = &Reviews::sample().articles;
        judgments
            .articles
            .iter()
            .filter(|article| self.difference.keeps(article))
            .filter(|article| search.matches(&sample[article.article], &[]))
            .collect()
    }

    /// The row's name, while it is there and runs Compare.
    fn row_name(&self, cx: &App) -> Option<SharedString> {
        let runs = self.setup.analyses.read(cx).analysis(self.row) == Some(Analysis::Compare);
        let level = self.setup.levels.read(cx).level_by_id(self.row)?;
        runs.then(|| level.name.clone())
    }

    /// Shows the row's Compare settings page, after this update: showing
    /// it deactivates this tab.
    fn open_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (workspace, setup, row) = (self.workspace.clone(), self.setup.clone(), self.row);
        window.defer(cx, move |window, cx| {
            workspace
                .update(cx, |workspace, cx| {
                    open_analysis_settings(workspace, setup, row, Analysis::Compare, window, cx)
                })
                .ok();
        });
    }

    /// The statistics of each pair, under their heading.
    fn render_stats(&self, judgments: &Judgments, colors: theme::ThemeColors) -> AnyElement {
        let header =
            div()
                .id("compare-stats-header")
                .role(Role::Row)
                .flex()
                .items_end()
                .bg(colors.elevated_surface_background)
                .text_color(colors.text_muted)
                .child(
                    label_cell("compare-stats-column-pair".into(), PAIR_MIN_WIDTH)
                        .role(Role::ColumnHeader)
                        .aria_label("Comparison")
                        .py_2()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("Comparison"),
                )
                .children(STATS_COLUMNS.into_iter().enumerate().map(
                    |(ix, (name, line, width))| {
                        number_cell(
                            ElementId::NamedInteger("compare-stats-column".into(), ix as u64),
                            width,
                        )
                        .role(Role::ColumnHeader)
                        .aria_label(name)
                        .py_2()
                        .flex()
                        .flex_col()
                        .items_end()
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(name))
                        .children(
                            line.map(|line| div().text_size(theme::TEXT_UI_XS_SIZE).child(line)),
                        )
                    },
                ));
        let rows = judgments
            .comparisons()
            .into_iter()
            .enumerate()
            .map(|(ix, comparison)| {
                let names = (
                    judgments.name(comparison.judge),
                    judgments.name(comparison.reference),
                );
                let kind = |judge: Judge| match judge {
                    Judge::Row => None,
                    Judge::Project(p) => Some(judgments.projects[p].kind),
                };
                let side = |name: SharedString, kind: Option<ProjectKind>| {
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(name)
                        .children(kind.map(|kind| kind_badge(kind, colors)))
                };
                let label = label_cell(
                    ElementId::NamedInteger("compare-stats-row-pair".into(), ix as u64),
                    PAIR_MIN_WIDTH,
                )
                .debug_selector(move || format!("compare-stats-row-{ix}-pair"))
                .role(Role::Cell)
                .py_2()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_x_1p5()
                .text_color(colors.text)
                .child(side(names.0.clone(), kind(comparison.judge)))
                .child(div().text_color(colors.text_muted).child("vs"))
                .child(side(names.1.clone(), kind(comparison.reference)));
                let values = stats_values(&comparison.stats);
                div()
                    .id(ElementId::NamedInteger(
                        "compare-stats-row".into(),
                        ix as u64,
                    ))
                    .debug_selector(move || format!("compare-stats-row-{ix}"))
                    .role(Role::Row)
                    .aria_label(SharedString::from(format!("{} vs {}", names.0, names.1)))
                    .flex()
                    .items_center()
                    .border_t_1()
                    .border_color(colors.border_variant)
                    .child(label)
                    .children(values.into_iter().zip(STATS_COLUMNS).enumerate().map(
                        move |(column, (value, (_, _, width)))| {
                            number_cell(
                                ElementId::NamedInteger(
                                    format!("compare-stats-row-{ix}-cell").into(),
                                    column as u64,
                                ),
                                width,
                            )
                            .debug_selector(move || format!("compare-stats-row-{ix}-{column}"))
                            .role(Role::Cell)
                            .py_2()
                            .text_color(colors.text)
                            .child(value)
                        },
                    ))
            });
        let min_width = STATS_COLUMNS
            .iter()
            .map(|(_, _, width)| width.0)
            .sum::<f32>()
            + PAIR_MIN_WIDTH.0;
        let table = div()
            .id("compare-stats")
            .debug_selector(|| "compare-stats".into())
            .role(Role::Table)
            .aria_label(STATS_LABEL)
            .w_full()
            .overflow_x_scroll()
            .restrict_scroll_to_axis()
            .rounded(rems(0.375))
            .border_1()
            .border_color(colors.border_variant)
            .text_size(theme::TEXT_UI_SM_SIZE)
            .child(
                div()
                    .min_w(rems(min_width))
                    .flex()
                    .flex_col()
                    .child(header)
                    .children(rows),
            );
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(list_page::section_heading(
                STATS_LABEL,
                Some(STATS_DESCRIPTION),
                colors,
            ))
            .child(table)
            .into_any_element()
    }

    /// The articles' judgments under their heading: the search, the
    /// difference filter, the count and the table.
    fn render_articles(&self, judgments: &Judgments, cx: &mut Context<Self>) -> AnyElement {
        let colors = theme::colors(cx);
        let shown = self.shown(judgments);
        let conflicts = judgments
            .articles
            .iter()
            .filter(|article| Difference::Conflicts.keeps(article))
            .count();
        let count = format!(
            "Showing {} of {} articles \u{b7} {} in conflict",
            format_count(shown.len() as u64),
            format_count(judgments.articles.len() as u64),
            format_count(conflicts as u64),
        );
        let heading = div()
            .flex()
            .flex_col()
            .gap_0p5()
            .px_1()
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(colors.text)
                    .child(ARTICLES_LABEL),
            )
            .child(
                div()
                    .debug_selector(|| "compare-articles-count".into())
                    .text_size(theme::TEXT_UI_SM_SIZE)
                    .text_color(colors.text_muted)
                    .child(count),
            );
        let search = div()
            .flex()
            .flex_1()
            .items_end()
            .gap_2()
            .min_w(rems(18.))
            .max_w(rems(32.))
            .child(
                div()
                    .debug_selector(|| "compare-search".into())
                    .flex_1()
                    .child(Input::new(&self.search).aria_label(SEARCH_LABEL)),
            )
            .child(
                button("compare-search-button", "Search", colors)
                    .debug_selector(|| "compare-search-button".into())
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.submit_search(cx))),
            );
        let radios = Difference::ALL.into_iter().map(|difference| {
            let name = difference.name();
            list_page::radio(
                SharedString::from(format!("compare-difference-{name}")),
                difference.label().into(),
                self.difference == difference,
                colors,
            )
            .debug_selector(move || format!("compare-difference-{name}"))
            .on_click(
                cx.listener(move |this, _: &ClickEvent, _, cx| this.set_difference(difference, cx)),
            )
        });
        let difference = div()
            .id("compare-difference")
            .debug_selector(|| "compare-difference".into())
            .role(Role::RadioGroup)
            .aria_label(DIFFERENCE_LABEL)
            .flex()
            .items_center()
            .gap_4()
            .child(
                div()
                    .text_size(theme::TEXT_UI_SM_SIZE)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(colors.text_muted)
                    .child("Show"),
            )
            .children(radios);
        let table = if shown.is_empty() {
            div()
                .debug_selector(|| "compare-articles-empty".into())
                .p_8()
                .flex()
                .justify_center()
                .rounded(rems(0.375))
                .border_1()
                .border_color(colors.border_variant)
                .text_color(colors.text_muted)
                .child("No articles for these filters")
                .into_any_element()
        } else {
            render_judgments(judgments, &shown, colors).into_any_element()
        };
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(heading)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_x_6()
                    .gap_y_3()
                    .child(search)
                    .child(difference),
            )
            .child(table)
            .into_any_element()
    }
}

/// The values of a pair's statistics, in the columns' order: the counts,
/// kappa to three decimals and the rates as percentages, "N/A" for those
/// there are none of.
pub fn stats_values(stats: &PairStats) -> [String; 6] {
    let rate = |rate: Option<f64>| rate.map_or("N/A".into(), |rate| format!("{:.1}%", rate * 100.));
    [
        format_count(stats.overlap as u64),
        format_count(stats.conflicts as u64),
        format_count(stats.true_conflicts as u64),
        stats
            .kappa
            .map_or("N/A".into(), |kappa| format!("{kappa:.3}")),
        rate(stats.sensitivity),
        rate(stats.specificity),
    ]
}

/// The table of the `shown` articles' judgments: a header row with each
/// judge, then a row for each article, its title and each judge's answer,
/// tinted red where they conflict and green where they all agree.
fn render_judgments(
    judgments: &Judgments,
    shown: &[&ArticleJudgments],
    colors: theme::ThemeColors,
) -> impl IntoElement + use<> {
    let judges: Vec<Judge> = std::iter::once(Judge::Row)
        .chain((0..judgments.projects.len()).map(Judge::Project))
        .collect();
    let header = div()
        .id("compare-judgments-header")
        .role(Role::Row)
        .flex()
        .items_start()
        .bg(colors.elevated_surface_background)
        .text_size(theme::TEXT_UI_SM_SIZE)
        .text_color(colors.text_muted)
        .child(
            label_cell("compare-judgments-column-title".into(), LABEL_MIN_WIDTH)
                .role(Role::ColumnHeader)
                .aria_label("Title")
                .py_2()
                .font_weight(FontWeight::SEMIBOLD)
                .child("Title"),
        )
        .children(judges.iter().enumerate().map(|(ix, &judge)| {
            let name = judgments.name(judge);
            let (badge, detail) = match judge {
                Judge::Row => (None, Some(SharedString::from("AI Classifiers above"))),
                Judge::Project(p) => {
                    let project = &judgments.projects[p];
                    (Some(project.kind), project.model.clone())
                }
            };
            div()
                .id(ElementId::NamedInteger(
                    "compare-judgments-column".into(),
                    ix as u64,
                ))
                .debug_selector(move || format!("compare-judgments-column-{ix}"))
                .role(Role::ColumnHeader)
                .aria_label(name.clone())
                .w(JUDGE_WIDTH)
                .flex_none()
                .min_w_0()
                .px_3()
                .py_2()
                .flex()
                .flex_col()
                .items_start()
                .gap_1()
                .child(
                    div()
                        .w_full()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(colors.text)
                        .line_clamp(2)
                        .text_ellipsis()
                        .child(name),
                )
                .children(badge.map(|kind| kind_badge(kind, colors)))
                .children(detail.map(|detail| {
                    div()
                        .w_full()
                        .text_size(theme::TEXT_UI_XS_SIZE)
                        .truncate()
                        .child(detail)
                }))
        }));
    let sample = &Reviews::sample().articles;
    let rows: Vec<AnyElement> = shown
        .iter()
        .enumerate()
        .map(|(ix, article)| {
            let title = sample[article.article].title();
            let tint = match article.agreement() {
                Some(Agreement::Conflict) => Some(colors.error_background),
                Some(Agreement::Agree) => Some(colors.success_background),
                None => None,
            };
            let state = match article.agreement() {
                Some(Agreement::Conflict) => "conflict",
                Some(Agreement::Agree) => "agree",
                None => "single",
            };
            div()
                .id(ElementId::NamedInteger(
                    "compare-judgment".into(),
                    ix as u64,
                ))
                .debug_selector(move || format!("compare-judgment-{ix}-{state}"))
                .role(Role::Row)
                .aria_label(title.clone())
                .aria_row_index(ix + 1)
                .flex()
                .items_start()
                .border_t_1()
                .border_color(colors.border_variant)
                .when_some(tint, |row, tint| row.bg(tint))
                .child(
                    label_cell(
                        ElementId::NamedInteger("compare-judgment-title".into(), ix as u64),
                        LABEL_MIN_WIDTH,
                    )
                    .debug_selector(move || format!("compare-judgment-{ix}"))
                    .role(Role::Cell)
                    .py_2p5()
                    .text_color(colors.text)
                    .child(div().line_clamp(TITLE_LINES).text_ellipsis().child(title)),
                )
                .children(judges.iter().enumerate().map(|(column, &judge)| {
                    let answer = article.answer(judge);
                    div()
                        .id(ElementId::NamedInteger(
                            format!("compare-judgment-{ix}-answer").into(),
                            column as u64,
                        ))
                        .debug_selector(move || format!("compare-judgment-{ix}-answer-{column}"))
                        .role(Role::Cell)
                        .aria_label(answer.map_or("No answer", Answer::label))
                        .w(JUDGE_WIDTH)
                        .flex_none()
                        .px_3()
                        .py_2p5()
                        .map(|cell| match answer {
                            Some(answer) => {
                                cell.text_color(colors.text_accent).child(answer.label())
                            }
                            None => cell.text_color(colors.text_disabled).child("\u{2013}"),
                        })
                }))
                .into_any_element()
        })
        .collect();
    let min_width = LABEL_MIN_WIDTH.0 + JUDGE_WIDTH.0 * judges.len() as f32;
    div()
        .id("compare-judgments")
        .debug_selector(|| "compare-judgments".into())
        .role(Role::Table)
        .aria_label(ARTICLES_LABEL)
        .w_full()
        .overflow_x_scroll()
        .restrict_scroll_to_axis()
        .rounded(rems(0.375))
        .border_1()
        .border_color(colors.border_variant)
        .child(
            div()
                .min_w(rems(min_width))
                .flex()
                .flex_col()
                .child(header)
                .children(rows),
        )
}

/// A cell that takes the room the others leave, at least `min_width`: the
/// pair's, or the title's.
fn label_cell(id: ElementId, min_width: Rems) -> Stateful<Div> {
    div().id(id).flex_1().min_w(min_width).px_3()
}

/// A cell `width` wide holding a number, on the right.
fn number_cell(id: ElementId, width: Rems) -> Stateful<Div> {
    div()
        .id(id)
        .w(width)
        .flex_none()
        .px_2()
        .flex()
        .justify_end()
        .text_right()
}

/// A project's kind as a small rounded label.
pub(super) fn kind_badge(kind: ProjectKind, colors: theme::ThemeColors) -> Div {
    let (foreground, background) = match kind {
        ProjectKind::Ai => (colors.text_accent, colors.element_background),
        ProjectKind::Human => (colors.success, colors.success_background),
        ProjectKind::ConflictResolution => (colors.warning, colors.warning_background),
    };
    div()
        .flex_none()
        .px_2()
        .py(rems(0.0625))
        .rounded_full()
        .bg(background)
        .text_size(theme::TEXT_UI_XS_SIZE)
        .text_color(foreground)
        .whitespace_nowrap()
        .child(kind.label())
}

/// A button as tall as the search's field, holding `label`. The caller adds
/// what a click does.
fn button(id: &'static str, label: &'static str, colors: theme::ThemeColors) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .focusable()
        .flex()
        .flex_none()
        .items_center()
        .h(CONTROL_HEIGHT)
        .px_3()
        .rounded(rems(0.375))
        .border_1()
        .border_color(colors.border)
        .bg(colors.element_background)
        .text_color(colors.text)
        .whitespace_nowrap()
        .cursor_pointer()
        .hover(|style| style.bg(colors.element_hover))
        .active(|style| style.bg(colors.element_active))
        .focus_visible(|style| style.border_color(colors.border_focused))
        .child(label)
}

impl Focusable for ComparePage {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Item for ComparePage {
    fn tab_content_text(&self, _: &App) -> SharedString {
        Analysis::Compare.page_title().into()
    }

    fn can_split(&self) -> bool {
        true
    }

    /// A split's clone starts with the page's filters.
    fn clone_on_split(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<Entity<Self>> {
        let (setup, row, workspace) = (self.setup.clone(), self.row, self.workspace.clone());
        let (query, difference) = (self.query.clone(), self.difference);
        Some(cx.new(|cx| Self::with_filters(setup, row, workspace, query, difference, window, cx)))
    }
}

impl Render for ComparePage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme::colors(cx);
        let title = Analysis::Compare.page_title();
        let name = Analysis::Compare.name();
        let page = match self.row_name(cx) {
            None => list_page::render_page(
                "compare-page",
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
            Some(row) => {
                let summary = Some(format!("Row Name: {row}"));
                let missing = row_missing(
                    &self.setup,
                    self.row,
                    Analysis::Compare.needs_classifier(),
                    cx,
                );
                let judgments = self.judgments(cx);
                if !missing.is_empty() {
                    let text = format!(
                        "{name} works on the answers the AI Classifiers above it give the \
                         records the data sources send down. What is missing:"
                    );
                    let items = missing.iter().map(Missing::text).collect();
                    list_page::render_page(
                        "compare-page",
                        title,
                        summary,
                        None,
                        vec![notice("Not connected yet", text, items, colors).into_any_element()],
                        colors,
                    )
                    .into_any_element()
                } else if judgments.projects.is_empty() {
                    let text = "Pick the forska.ai projects to compare this row's answers \
                                with on its Compare settings page: AI projects, human \
                                screenings and conflict resolutions, or import one there."
                        .to_string();
                    let open = button("compare-open-settings", OPEN_SETTINGS_LABEL, colors)
                        .debug_selector(|| "compare-open-settings".into())
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.open_settings(window, cx)
                        }));
                    let empty = notice(NO_PROJECTS_HEADING, text, Vec::new(), colors)
                        .debug_selector(|| "compare-empty".into())
                        .child(div().pt_3().flex().child(open));
                    list_page::render_page(
                        "compare-page",
                        title,
                        summary,
                        None,
                        vec![empty.into_any_element()],
                        colors,
                    )
                    .into_any_element()
                } else {
                    let sections = vec![
                        self.render_stats(&judgments, colors),
                        self.render_articles(&judgments, cx),
                    ];
                    list_page::render_wide_page(
                        "compare-page",
                        title,
                        summary,
                        None,
                        sections,
                        colors,
                    )
                    .into_any_element()
                }
            }
        };
        div()
            .id("compare-page")
            .track_focus(&self.focus_handle)
            .size_full()
            .child(page)
    }
}
