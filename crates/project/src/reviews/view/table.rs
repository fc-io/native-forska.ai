//! The Filter analysis page's table of records: a header row, then a row
//! for each shown record, its article's and the source that sent it. A
//! title is a link to its article's page.

use super::*;

/// The table's columns after the checkboxes', by their headers. The title
/// takes what room is left, at least [`TITLE_MIN_WIDTH`]; the others have
/// these widths.
const COLUMNS: [(&str, Option<Rems>); 4] = [
    ("Title", None),
    ("Source", Some(rems(11.))),
    ("Journal", Some(rems(14.))),
    ("Article Uploaded", Some(rems(7.5))),
];
const CHECKBOX_COLUMN_WIDTH: Rems = rems(2.25);
const TITLE_MIN_WIDTH: Rems = rems(14.);
/// How many lines of a title a row shows.
const TITLE_LINES: usize = 3;

impl ReviewsView {
    /// The table: a header row, then a row for each shown record. Wider
    /// than the pane, it scrolls sideways.
    pub(super) fn render_table(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        let header = div()
            .id("reviews-header")
            .debug_selector(|| "reviews-header".into())
            .role(Role::Row)
            .flex()
            .items_center()
            .bg(colors.elevated_surface_background)
            .text_size(theme::TEXT_UI_SM_SIZE)
            .text_color(colors.text_muted)
            .child(
                div()
                    .id("reviews-column-select")
                    .role(Role::ColumnHeader)
                    .aria_label("Select")
                    .flex()
                    .flex_none()
                    .justify_center()
                    .w(CHECKBOX_COLUMN_WIDTH)
                    .child(
                        checkbox(
                            "reviews-select-all",
                            SELECT_ALL_LABEL.into(),
                            self.shown_selection(),
                            false,
                            colors,
                        )
                        .debug_selector(|| "reviews-select-all".into())
                        .on_click(
                            cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_all_shown(cx)),
                        ),
                    ),
            )
            .children(COLUMNS.into_iter().enumerate().map(|(ix, (name, width))| {
                cell(
                    ElementId::NamedInteger("reviews-column".into(), ix as u64),
                    width,
                )
                .role(Role::ColumnHeader)
                .aria_label(name)
                .py_2()
                .font_weight(FontWeight::SEMIBOLD)
                .child(name)
            }));
        let rows = self
            .shown_records()
            .enumerate()
            .map(|(ix, record)| self.render_row(ix, record, cx).into_any_element())
            .collect::<Vec<_>>();
        let min_width = COLUMNS
            .iter()
            .map(|(_, width)| width.unwrap_or(TITLE_MIN_WIDTH).0)
            .sum::<f32>()
            + CHECKBOX_COLUMN_WIDTH.0;
        div()
            .id("reviews-table")
            .debug_selector(|| "reviews-table".into())
            .role(Role::Table)
            .aria_label(TABLE_LABEL)
            .w_full()
            .overflow_x_scroll()
            // A vertical scroll over it scrolls the page, not the table.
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

    /// The row of the `ix`th shown record, `record` among those listed.
    fn render_row(
        &self,
        ix: usize,
        record: usize,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        let ListedRecord { article, source } = &self.records[record];
        let article_ix = *article;
        let article = &self.reviews.articles[article_ix];
        let title = article.title();
        let checked = self.all_matching || self.selected.contains(&record);
        let dash = || div().text_color(colors.text_disabled).child("—");
        let text_or_dash = |text: Option<SharedString>| match text {
            Some(text) => div().truncate().child(text),
            None => dash(),
        };
        let mut cells = COLUMNS.into_iter().enumerate().map(|(column, (_, width))| {
            cell(
                ElementId::NamedInteger(format!("reviews-row-{ix}-cell").into(), column as u64),
                width,
            )
            .role(Role::Cell)
            .py_2p5()
        });
        let mut next = || cells.next().expect("a cell for each column");
        // An article that more than one source sent shows as many times,
        // each copy marked, until a Deduplicate row above keeps one.
        let copies = self
            .records
            .iter()
            .filter(|record| record.article == article_ix)
            .count();
        let title_cell = next()
            .flex()
            .flex_col()
            .gap_1p5()
            .child(
                div()
                    .id(ElementId::NamedInteger(
                        "reviews-row-title".into(),
                        ix as u64,
                    ))
                    .debug_selector(move || format!("reviews-row-{ix}-title"))
                    .role(Role::Link)
                    .aria_label(title.clone())
                    .focusable()
                    .text_color(colors.text_accent)
                    .cursor_pointer()
                    .hover(|style| style.underline())
                    .focus_visible(|style| style.underline())
                    .line_clamp(TITLE_LINES)
                    .text_ellipsis()
                    .child(title.clone())
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.open_article(article_ix, cx)
                    })),
            )
            .when(copies > 1, |cell| {
                cell.child(
                    div().flex().child(
                        badge(format!("Duplicate x{copies}"), Tone::Warning, colors)
                            .debug_selector(move || format!("reviews-row-{ix}-duplicate")),
                    ),
                )
            });
        let source = next()
            .debug_selector(move || format!("reviews-row-{ix}-source"))
            .child(text_or_dash(source.clone()));
        let journal = next().child(text_or_dash(article.journal_title.clone()));
        let uploaded = next().whitespace_nowrap().child(match article.uploaded() {
            Some(day) => div().child(day.format("%Y-%m-%d").to_string()),
            None => div().text_color(colors.text_disabled).child("No date"),
        });
        div()
            .id(ElementId::NamedInteger("reviews-row".into(), ix as u64))
            .debug_selector(move || format!("reviews-row-{ix}"))
            .role(Role::Row)
            .aria_label(title)
            .aria_row_index(ix + 1)
            .flex()
            .items_center()
            .border_t_1()
            .border_color(colors.border_variant)
            .text_color(colors.text)
            .hover(|style| style.bg(colors.ghost_element_hover))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .justify_center()
                    .w(CHECKBOX_COLUMN_WIDTH)
                    .child(
                        checkbox(
                            ElementId::NamedInteger("reviews-row-check".into(), ix as u64),
                            "Select".into(),
                            checked.into(),
                            false,
                            colors,
                        )
                        .debug_selector(move || format!("reviews-row-{ix}-check"))
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, _, cx| this.toggle_row(record, cx),
                        )),
                    ),
            )
            .child(title_cell)
            .child(source)
            .child(journal)
            .child(uploaded)
    }

    /// What shows when the query keeps nothing.
    pub(super) fn render_empty(&self, colors: theme::ThemeColors) -> impl IntoElement + use<> {
        div()
            .debug_selector(|| "reviews-empty".into())
            .flex()
            .flex_col()
            .items_center()
            .gap_1()
            .p_8()
            .rounded(rems(0.375))
            .border_1()
            .border_color(colors.border_variant)
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(colors.text)
                    .child("No articles found for these filters"),
            )
            .child(
                div()
                    .text_size(theme::TEXT_UI_SM_SIZE)
                    .text_color(colors.text_muted)
                    .child("Try another search or wider dates."),
            )
    }
}

/// A table cell `width` wide, or for the title, what is left.
fn cell(id: ElementId, width: Option<Rems>) -> Stateful<Div> {
    div().id(id).px_3().min_w_0().map(|cell| match width {
        Some(width) => cell.w(width).flex_none(),
        None => cell.flex_1().min_w(TITLE_MIN_WIDTH),
    })
}
