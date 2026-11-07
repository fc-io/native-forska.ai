//! A human classification box's page, which the eye on its box shows,
//! over the records its row receives through the rows above it, each
//! article once (see [`received_articles`]), or until a data source feeds
//! the row, what is missing (see [`row_missing`]). A switch in the header
//! shows them in a table or at random. The table has an article a row: for
//! a human screening each reviewer's decision, yours as "You" once you have
//! decided any, and with two reviewers or more, the screening's, a split
//! where they disagree; for a conflict resolution each judge's it settles,
//! whether they are in conflict, and the resolution, yours where you
//! resolved it. A record not decided yet shows a dash, as does whether the
//! judges agree while fewer than two have decided, and the articles in
//! conflict are tinted red. Under the title the header says how many are
//! decided, as the box does ([`count_line`]), or at random, how many are
//! left to decide. At random shows a record at a time for you to decide,
//! of those no one has decided (see [`at_random`](super::at_random)).

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use ui::{list_page, theme};
use workspace::{Item, Workspace};

use super::{
    Decided, HumanBox, HumanKind, JudgeRow, Verdict, at_random::Left, at_random::answer_for_key,
    count_line, draw_from, in_conflict, judges_above,
};
use crate::{
    analyses::{Missing, compare::Answer, notice},
    reviews::Reviews,
    setup::{ProjectSetup, received_articles, row_missing},
};

/// What screen readers call the table.
pub const DECISIONS_LABEL: &str = "Decisions";
/// What screen readers call the header's switch between the table and
/// at random.
pub const VIEW_LABEL: &str = "View";
/// The width of a judge's or a decision's column, and the least the
/// titles' gets.
const COLUMN_WIDTH: Rems = rems(9.);
const TITLE_MIN_WIDTH: Rems = rems(18.);
/// How many lines of a title show.
const TITLE_LINES: usize = 2;

/// How the page shows the records: in a table, or at random, a record at a
/// time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HumanView {
    #[default]
    Table,
    AtRandom,
}

impl HumanView {
    /// Each, in the order the header's switch offers them.
    pub const ALL: [Self; 2] = [Self::Table, Self::AtRandom];

    /// Its button in the header's switch.
    pub fn label(self) -> &'static str {
        match self {
            Self::Table => "Table",
            Self::AtRandom => "At random",
        }
    }

    /// The name of its button, which prefixes its selector.
    fn name(self) -> &'static str {
        match self {
            Self::Table => "table",
            Self::AtRandom => "at-random",
        }
    }
}

/// Shows the page of the human classification box of the row `row`, as
/// its eye does: the open one, or a new one; with `view`, as it shows it,
/// as the "…" menu's item at random does.
pub fn open_human_page(
    workspace: &mut Workspace,
    setup: ProjectSetup,
    row: usize,
    view: Option<HumanView>,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    workspace.show_or_add_item(
        move |page: &HumanPage| page.row == row,
        move |_, cx| HumanPage::new(setup, row, view.unwrap_or_default(), cx),
        window,
        cx,
    );
    let Some(view) = view else {
        return;
    };
    let pages: Vec<Entity<HumanPage>> = workspace
        .panes()
        .iter()
        .flat_map(|pane| {
            pane.read(cx)
                .items()
                .filter_map(|item| item.to_any_view().downcast::<HumanPage>().ok())
                .collect::<Vec<_>>()
        })
        .collect();
    for page in pages {
        page.update(cx, |page, cx| {
            if page.row == row {
                page.set_view(view, cx)
            }
        });
    }
}

/// The page of a human classification row's box.
pub struct HumanPage {
    setup: ProjectSetup,
    /// The id of the row whose box opened the page.
    row: usize,
    pub(super) focus_handle: FocusHandle,
    view: HumanView,
    /// The article drawn at random, by its index among the sample's.
    pub(super) drawn: Option<usize>,
    _subscriptions: [Subscription; 5],
}

/// A column of the table: its heading, what it is, under it, and each
/// article's cell.
struct Column {
    name: SharedString,
    detail: Option<SharedString>,
    cells: Vec<Option<&'static str>>,
}

impl HumanPage {
    pub fn new(setup: ProjectSetup, row: usize, view: HumanView, cx: &mut Context<Self>) -> Self {
        Self {
            _subscriptions: [
                cx.observe(&setup.levels, |_, _, cx| cx.notify()),
                cx.observe(&setup.data_sources, |_, _, cx| cx.notify()),
                cx.observe(&setup.ai_classifiers, |_, _, cx| cx.notify()),
                cx.observe(&setup.human_classifiers, |_, _, cx| cx.notify()),
                cx.observe(&setup.analyses, |_, _, cx| cx.notify()),
            ],
            setup,
            row,
            focus_handle: cx.focus_handle(),
            view,
            drawn: None,
        }
    }

    /// The id of the row the page is for.
    pub fn row(&self) -> usize {
        self.row
    }

    /// How it shows the records.
    pub fn view(&self) -> HumanView {
        self.view
    }

    /// Shows the records in a table or at random, as the header's switch
    /// does.
    pub fn set_view(&mut self, view: HumanView, cx: &mut Context<Self>) {
        if view != self.view {
            self.view = view;
            cx.notify();
        }
    }

    fn human(&self, cx: &App) -> Option<HumanBox> {
        self.setup
            .human_classifiers
            .read(cx)
            .human(self.row)
            .cloned()
    }

    /// Your decisions on the row's records.
    fn decided(&self, cx: &App) -> Decided {
        self.setup.human_classifiers.read(cx).decided(self.row)
    }

    /// The records left at random (see [`Left`]), while the row has a box.
    pub fn left(&self, cx: &App) -> Option<Left> {
        let human = self.human(cx)?;
        let above = judges_above(&self.setup, self.row, cx);
        let articles = received_articles(&self.setup, self.row, cx);
        Some(Left::of(&human, &self.decided(cx), &above, &articles))
    }

    /// The article drawn at random, by its index among the sample's, while
    /// one is left: the one drawn last, while it is still left, else
    /// another.
    pub fn drawn(&mut self, cx: &App) -> Option<usize> {
        let left = self.left(cx)?;
        self.keep_drawn(&left);
        self.drawn
    }

    /// Draws another article, unless the one drawn is still left.
    fn keep_drawn(&mut self, left: &Left) {
        if self.drawn.is_none_or(|ix| !left.articles.contains(&ix)) {
            self.drawn = draw_from(&left.articles, None);
        }
    }

    /// Decides `answer` on the article drawn at random, as its button or
    /// key does; another is drawn.
    pub fn decide(&mut self, answer: Answer, cx: &mut Context<Self>) {
        let Some(drawn) = self.drawn(cx) else {
            return;
        };
        let article = Reviews::sample().articles[drawn].id.clone();
        let row = self.row;
        self.setup
            .human_classifiers
            .update(cx, |humans, cx| humans.decide(row, article, answer, cx));
    }

    /// Draws another article at random, as Skip does: one other than the
    /// one drawn, while another is left.
    pub fn skip(&mut self, cx: &mut Context<Self>) {
        let Some(left) = self.left(cx) else {
            return;
        };
        self.drawn = draw_from(&left.articles, self.drawn);
        cx.notify();
    }

    /// Takes in a key pressed at random: Y, N and M decide, as their
    /// buttons do, and S skips.
    fn key_down(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        let modified = keystroke.modifiers.control
            || keystroke.modifiers.alt
            || keystroke.modifiers.platform
            || keystroke.modifiers.function;
        if self.view != HumanView::AtRandom || modified {
            return;
        }
        let Some(kind) = self.human(cx).map(|human| human.kind) else {
            return;
        };
        if let Some(answer) = answer_for_key(kind, &keystroke.key) {
            self.decide(answer, cx);
        } else if keystroke.key.eq_ignore_ascii_case("s") {
            self.skip(cx);
        } else {
            return;
        }
        cx.stop_propagation();
    }

    /// The table's columns after the titles', for the sample `articles` the
    /// row receives, and which of them are in conflict.
    fn columns(
        &self,
        human: &HumanBox,
        decided: &Decided,
        above: &[JudgeRow],
        received: &[usize],
    ) -> (Vec<Column>, Vec<bool>) {
        let sample = &Reviews::sample().articles;
        let articles: Vec<_> = received.iter().map(|&ix| &sample[ix]).collect();
        let me = JudgeRow::human(self.row, human, decided);
        let verdicts: Vec<Option<Verdict>> = articles
            .iter()
            .map(|article| me.verdict(above, article))
            .collect();
        let label = |verdict: Option<Verdict>| verdict.map(Verdict::label);
        match human.kind {
            HumanKind::Screening => {
                let decisions: Vec<_> = articles
                    .iter()
                    .map(|article| human.decisions(decided, article))
                    .collect();
                let names = human.reviewers(decided, received);
                let several = names.len() > 1;
                let mut columns: Vec<Column> = names
                    .into_iter()
                    .map(|name| Column {
                        cells: decisions
                            .iter()
                            .map(|decided| {
                                let found = decided.iter().find(|(who, _)| *who == name);
                                found.map(|(_, answer)| answer.label())
                            })
                            .collect(),
                        detail: Some("Reviewer".into()),
                        name,
                    })
                    .collect();
                // With one reviewer, the screening's decision is theirs.
                if several {
                    columns.push(Column {
                        name: "Decision".into(),
                        detail: Some(human.kind.name().into()),
                        cells: verdicts.iter().map(|v| label(*v)).collect(),
                    });
                }
                let split = verdicts
                    .iter()
                    .map(|v| *v == Some(Verdict::Split))
                    .collect();
                (columns, split)
            }
            HumanKind::ConflictResolution => {
                let settled = human.settled(above);
                let judged: Vec<Vec<Option<Verdict>>> = articles
                    .iter()
                    .map(|article| {
                        settled
                            .iter()
                            .map(|judge| judge.verdict(&[], article))
                            .collect()
                    })
                    .collect();
                let conflicts: Vec<bool> = judged.iter().map(|v| in_conflict(v)).collect();
                let mut columns: Vec<Column> = settled
                    .iter()
                    .enumerate()
                    .map(|(j, judge)| Column {
                        name: judge.name.clone(),
                        detail: Some(super::settings_page::judge_detail(judge).into()),
                        cells: judged.iter().map(|v| label(v[j])).collect(),
                    })
                    .collect();
                // Agreeing takes two judges' decisions; with fewer, a dash.
                columns.push(Column {
                    name: "Conflict".into(),
                    detail: None,
                    cells: conflicts
                        .iter()
                        .zip(&judged)
                        .map(|(conflict, verdicts)| match conflict {
                            true => Some("conflict"),
                            false if verdicts.iter().flatten().count() > 1 => Some("agree"),
                            false => None,
                        })
                        .collect(),
                });
                columns.push(Column {
                    name: "Resolution".into(),
                    detail: human.resolved_by.map(|by| by.label().into()),
                    cells: verdicts.iter().map(|v| label(*v)).collect(),
                });
                (columns, conflicts)
            }
        }
    }

    /// The names of the table's columns after the titles', as screen
    /// readers read them.
    pub fn column_names(&self, cx: &App) -> Vec<SharedString> {
        let Some(human) = self.human(cx) else {
            return Vec::new();
        };
        let above = judges_above(&self.setup, self.row, cx);
        let articles = received_articles(&self.setup, self.row, cx);
        let (columns, _) = self.columns(&human, &self.decided(cx), &above, &articles);
        columns.into_iter().map(|column| column.name).collect()
    }

    /// The header's switch between the table and at random.
    fn render_view_switch(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = theme::colors(cx);
        let buttons = HumanView::ALL.into_iter().map(|view| {
            let on = view == self.view;
            let name = view.name();
            div()
                .id(ElementId::Name(format!("human-view-{name}").into()))
                .debug_selector(move || format!("human-view-{name}"))
                .role(Role::RadioButton)
                .aria_label(view.label())
                .aria_toggled(if on { Toggled::True } else { Toggled::False })
                .focusable()
                .flex()
                .items_center()
                .h_full()
                .px_2()
                .rounded(rems(0.25))
                .text_size(theme::TEXT_UI_SM_SIZE)
                .cursor_pointer()
                .map(|button| {
                    if on {
                        button.bg(colors.element_active).text_color(colors.text)
                    } else {
                        button
                            .text_color(colors.text_muted)
                            .hover(|style| style.bg(colors.ghost_element_hover))
                    }
                })
                .focus_visible(|style| style.bg(colors.ghost_element_hover))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    window.focus(&this.focus_handle, cx);
                    this.set_view(view, cx)
                }))
                .child(view.label())
        });
        div()
            .id("human-view")
            .debug_selector(|| "human-view".into())
            .role(Role::RadioGroup)
            .aria_label(VIEW_LABEL)
            .flex()
            .items_center()
            .gap_0p5()
            .h(rems(1.5))
            .p_0p5()
            .rounded(rems(0.375))
            .border_1()
            .border_color(colors.border_variant)
            .children(buttons)
            .into_any_element()
    }
}

/// The table: the titles, then each column, a row an article of
/// `articles`, by its index among the sample's.
fn render_table(
    articles: &[usize],
    columns: Vec<Column>,
    conflicts: Vec<bool>,
    colors: theme::ThemeColors,
) -> impl IntoElement {
    let header = div()
        .id("human-decisions-header")
        .role(Role::Row)
        .flex()
        .items_start()
        .bg(colors.elevated_surface_background)
        .text_size(theme::TEXT_UI_SM_SIZE)
        .text_color(colors.text_muted)
        .child(
            div()
                .id("human-decisions-column-title")
                .role(Role::ColumnHeader)
                .aria_label("Title")
                .flex_1()
                .min_w(TITLE_MIN_WIDTH)
                .px_3()
                .py_2()
                .font_weight(FontWeight::SEMIBOLD)
                .child("Title"),
        )
        .children(columns.iter().enumerate().map(|(ix, column)| {
            div()
                .id(ElementId::NamedInteger(
                    "human-decisions-column".into(),
                    ix as u64,
                ))
                .debug_selector(move || format!("human-decisions-column-{ix}"))
                .role(Role::ColumnHeader)
                .aria_label(column.name.clone())
                .w(COLUMN_WIDTH)
                .flex_none()
                .px_3()
                .py_2()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(
                    div()
                        .w_full()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(colors.text)
                        .truncate()
                        .child(column.name.clone()),
                )
                .children(column.detail.clone().map(|detail| {
                    div()
                        .w_full()
                        .text_size(theme::TEXT_UI_XS_SIZE)
                        .line_clamp(2)
                        .text_ellipsis()
                        .child(detail)
                }))
        }));
    let sample = &Reviews::sample().articles;
    let rows = articles.iter().enumerate().map(|(ix, &article)| {
        let article = &sample[article];
        let conflict = conflicts.get(ix).copied().unwrap_or_default();
        let state = if conflict { "conflict" } else { "agree" };
        let title = article.title();
        div()
            .id(ElementId::NamedInteger("human-decision".into(), ix as u64))
            .debug_selector(move || format!("human-decision-{ix}-{state}"))
            .role(Role::Row)
            .aria_label(title.clone())
            .aria_row_index(ix + 1)
            .flex()
            .items_start()
            .border_t_1()
            .border_color(colors.border_variant)
            .when(conflict, |row| row.bg(colors.error_background))
            .child(
                div()
                    .id(ElementId::NamedInteger(
                        "human-decision-title".into(),
                        ix as u64,
                    ))
                    .role(Role::Cell)
                    .flex_1()
                    .min_w(TITLE_MIN_WIDTH)
                    .px_3()
                    .py_2p5()
                    .text_color(colors.text)
                    .child(div().line_clamp(TITLE_LINES).text_ellipsis().child(title)),
            )
            .children(columns.iter().enumerate().map(move |(c, column)| {
                let cell = column.cells.get(ix).copied().flatten();
                div()
                    .id(ElementId::NamedInteger(
                        format!("human-decision-{ix}-cell").into(),
                        c as u64,
                    ))
                    .debug_selector(move || format!("human-decision-{ix}-cell-{c}"))
                    .role(Role::Cell)
                    .aria_label(cell.unwrap_or("No decision"))
                    .w(COLUMN_WIDTH)
                    .flex_none()
                    .px_3()
                    .py_2p5()
                    .map(|div| match cell {
                        Some(text) => div.text_color(colors.text_accent).child(text),
                        None => div.text_color(colors.text_disabled).child("\u{2013}"),
                    })
            }))
    });
    let min_width = TITLE_MIN_WIDTH.0 + COLUMN_WIDTH.0 * columns.len() as f32;
    let rows: Vec<AnyElement> = rows.map(IntoElement::into_any_element).collect();
    div()
        .id("human-decisions")
        .debug_selector(|| "human-decisions".into())
        .role(Role::Table)
        .aria_label(DECISIONS_LABEL)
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

impl Focusable for HumanPage {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Item for HumanPage {
    fn tab_content_text(&self, cx: &App) -> SharedString {
        self.human(cx)
            .map_or("Human classification", |human| human.kind.page_title())
            .into()
    }

    fn can_split(&self) -> bool {
        true
    }

    fn clone_on_split(&self, _: &mut Window, cx: &mut Context<Self>) -> Option<Entity<Self>> {
        let (setup, row, view) = (self.setup.clone(), self.row, self.view);
        Some(cx.new(|cx| Self::new(setup, row, view, cx)))
    }
}

impl Render for HumanPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme::colors(cx);
        let title = self.tab_content_text(cx);
        let level = self.setup.levels.read(cx).level_by_id(self.row).cloned();
        let page = match (self.human(cx), level) {
            (Some(human), Some(level)) => {
                let missing = row_missing(&self.setup, self.row, false, cx);
                if missing.is_empty() {
                    let above = judges_above(&self.setup, self.row, cx);
                    let decided = self.decided(cx);
                    let articles = received_articles(&self.setup, self.row, cx);
                    let switch = self.render_view_switch(cx);
                    let (summary, body) = match self.view {
                        HumanView::Table => {
                            let summary = count_line(&human, &decided, &above, &articles);
                            let (columns, conflicts) =
                                self.columns(&human, &decided, &above, &articles);
                            let table = render_table(&articles, columns, conflicts, colors);
                            (summary, table.into_any_element())
                        }
                        HumanView::AtRandom => {
                            let left = Left::of(&human, &decided, &above, &articles);
                            self.keep_drawn(&left);
                            let body = self.render_at_random(&human, &above, &left, cx);
                            (left.summary(), body)
                        }
                    };
                    list_page::render_wide_page(
                        "human-page",
                        title,
                        Some(summary),
                        Some(switch),
                        vec![body],
                        colors,
                    )
                    .into_any_element()
                } else {
                    let text = format!(
                        "{} works on the records the data sources send down. What is missing:",
                        human.kind.name()
                    );
                    let items = missing.iter().map(Missing::text).collect();
                    list_page::render_page(
                        "human-page",
                        title,
                        Some(format!("Row Name: {}", level.name)),
                        None,
                        vec![notice("Not connected yet", text, items, colors).into_any_element()],
                        colors,
                    )
                    .into_any_element()
                }
            }
            _ => list_page::render_page(
                "human-page",
                title,
                None,
                None,
                vec![
                    div()
                        .debug_selector(|| "human-page-removed".into())
                        .px_1()
                        .text_color(colors.text_muted)
                        .child("The row no longer holds a human classification.")
                        .into_any_element(),
                ],
                colors,
            )
            .into_any_element(),
        };
        div()
            .id("human-page")
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| this.key_down(event, cx)))
            .size_full()
            .child(page)
    }
}
