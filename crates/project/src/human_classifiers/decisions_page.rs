//! A human classification box's page, which the eye on its box shows: the
//! sample articles in a table, for a human screening each reviewer's
//! decision and the screening's, a split where they disagree, and for a
//! conflict resolution each judge's it settles, whether they are in
//! conflict, and the resolution. The articles in conflict are tinted red.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use ui::{list_page, theme};
use workspace::{Item, Workspace};

use super::{
    HumanBox, HumanKind, JudgeRow, Judging, Verdict, count_line, in_conflict, judges_above,
};
use crate::{reviews::Reviews, setup::ProjectSetup};

/// What screen readers call the table.
pub const DECISIONS_LABEL: &str = "Decisions";
/// The width of a judge's or a decision's column, and the least the
/// titles' gets.
const COLUMN_WIDTH: Rems = rems(9.);
const TITLE_MIN_WIDTH: Rems = rems(18.);
/// How many lines of a title show.
const TITLE_LINES: usize = 2;

/// Shows the page of the human classification box of the row `row`, as
/// its eye does: the open one, or a new one.
pub fn open_human_page(
    workspace: &mut Workspace,
    setup: ProjectSetup,
    row: usize,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    workspace.show_or_add_item(
        move |page: &HumanPage| page.row == row,
        move |_, cx| HumanPage::new(setup, row, cx),
        window,
        cx,
    );
}

/// The page of a human classification row's box.
pub struct HumanPage {
    setup: ProjectSetup,
    /// The id of the row whose box opened the page.
    row: usize,
    focus_handle: FocusHandle,
    _subscriptions: [Subscription; 3],
}

/// A column of the table: its heading, what it is, under it, and each
/// article's cell.
struct Column {
    name: SharedString,
    detail: Option<SharedString>,
    cells: Vec<Option<&'static str>>,
}

impl HumanPage {
    pub fn new(setup: ProjectSetup, row: usize, cx: &mut Context<Self>) -> Self {
        Self {
            _subscriptions: [
                cx.observe(&setup.levels, |_, _, cx| cx.notify()),
                cx.observe(&setup.ai_classifiers, |_, _, cx| cx.notify()),
                cx.observe(&setup.human_classifiers, |_, _, cx| cx.notify()),
            ],
            setup,
            row,
            focus_handle: cx.focus_handle(),
        }
    }

    /// The id of the row the page is for.
    pub fn row(&self) -> usize {
        self.row
    }

    fn human(&self, cx: &App) -> Option<HumanBox> {
        self.setup
            .human_classifiers
            .read(cx)
            .human(self.row)
            .cloned()
    }

    /// The table's columns after the titles', and which articles are in
    /// conflict.
    fn columns(&self, human: &HumanBox, above: &[JudgeRow]) -> (Vec<Column>, Vec<bool>) {
        let articles = &Reviews::sample().articles;
        let me = JudgeRow {
            row: self.row,
            name: human.kind.name().into(),
            judging: Judging::Human(human.clone()),
        };
        let verdicts: Vec<Option<Verdict>> = articles
            .iter()
            .map(|article| me.verdict(above, article))
            .collect();
        let label = |verdict: Option<Verdict>| verdict.map(Verdict::label);
        match human.kind {
            HumanKind::Screening => {
                let decisions: Vec<_> = articles
                    .iter()
                    .map(|article| human.reviewer_decisions(article))
                    .collect();
                let mut columns: Vec<Column> = human
                    .reviewer_names()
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
                columns.push(Column {
                    name: "Decision".into(),
                    detail: Some(human.kind.name().into()),
                    cells: verdicts.iter().map(|v| label(*v)).collect(),
                });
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
                columns.push(Column {
                    name: "Conflict".into(),
                    detail: None,
                    cells: conflicts
                        .iter()
                        .map(|conflict| Some(if *conflict { "conflict" } else { "agree" }))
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
}

/// The table: the titles, then each column, a row an article.
fn render_table(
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
    let articles = &Reviews::sample().articles;
    let rows = articles.iter().enumerate().map(|(ix, article)| {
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
        let (setup, row) = (self.setup.clone(), self.row);
        Some(cx.new(|cx| Self::new(setup, row, cx)))
    }
}

impl Render for HumanPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme::colors(cx);
        let title = self.tab_content_text(cx);
        let page = match self.human(cx) {
            Some(human) => {
                let above = judges_above(&self.setup, self.row, cx);
                let summary = count_line(&human, &above);
                let (columns, conflicts) = self.columns(&human, &above);
                list_page::render_wide_page(
                    "human-page",
                    title,
                    Some(summary),
                    vec![render_table(columns, conflicts, colors).into_any_element()],
                    colors,
                )
                .into_any_element()
            }
            None => list_page::render_page(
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
            .size_full()
            .child(page)
    }
}
