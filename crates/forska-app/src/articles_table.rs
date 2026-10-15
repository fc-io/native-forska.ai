use gpui_kit::component::{
    ActiveTheme as _, Sizable as _, h_flex,
    table::{Column, TableDelegate, TableState},
    tag::Tag,
};
use gpui_kit::{prelude::FluentBuilder as _, *};

use crate::{
    format::{PdfState, RowStatus, RowView},
    review_screen::ReviewScreen,
};

const STATUS: usize = 0;
const TITLE: usize = 1;
const JUDGMENTS: usize = 2;
const JOURNAL: usize = 3;
const UPLOADED: usize = 4;
const ARTICLE_ID: usize = 5;
const PDF: usize = 6;
const UPDATED: usize = 7;

/// Rows of the "Assessed by LLM" list. Pages are fetched by the screen; the
/// table only asks for the next one when it scrolls near the end.
pub struct ArticlesDelegate {
    pub rows: Vec<RowView>,
    columns: Vec<Column>,
    /// Bumped when the query changes, so pages of an older query are dropped.
    pub generation: u64,
    pub next_cursor: Option<String>,
    pub loading: bool,
    screen: WeakEntity<ReviewScreen>,
}

impl ArticlesDelegate {
    pub fn new(screen: WeakEntity<ReviewScreen>) -> Self {
        Self {
            rows: Vec::new(),
            columns: vec![
                // Ordered so the columns used most while reviewing fit the
                // default list width; the rest scroll horizontally.
                Column::new("status", "Status").width(px(88.)),
                Column::new("title", "Title")
                    .width(px(340.))
                    .min_width(px(160.)),
                Column::new("judgments", "Judgments").width(px(150.)),
                Column::new("journal", "Journal").width(px(180.)),
                Column::new("uploaded", "Uploaded").width(px(92.)),
                Column::new("article_id", "Article ID").width(px(110.)),
                Column::new("pdf", "PDF").width(px(92.)),
                Column::new("updated", "Updated").width(px(92.)),
            ],
            generation: 0,
            next_cursor: None,
            loading: false,
            screen,
        }
    }

    /// Clears the rows for a new query.
    pub fn reset(&mut self, generation: u64) {
        self.generation = generation;
        self.rows.clear();
        self.next_cursor = None;
        self.loading = true;
    }

    /// Appends a page if it belongs to the current query.
    pub fn append(&mut self, generation: u64, rows: Vec<RowView>, next_cursor: Option<String>) {
        if generation != self.generation {
            return;
        }
        self.rows.extend(rows);
        self.next_cursor = next_cursor;
        self.loading = false;
    }

    pub fn finish_with_error(&mut self, generation: u64) {
        if generation == self.generation {
            self.loading = false;
            self.next_cursor = None;
        }
    }
}

impl TableDelegate for ArticlesDelegate {
    fn columns_count(&self, _: &App) -> usize {
        self.columns.len()
    }

    fn rows_count(&self, _: &App) -> usize {
        self.rows.len()
    }

    fn column(&self, col_ix: usize, _: &App) -> Column {
        self.columns[col_ix].clone()
    }

    fn render_td(
        &mut self,
        row_ix: usize,
        col_ix: usize,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let Some(row) = self.rows.get(row_ix) else {
            return div().into_any_element();
        };
        let muted = cx.theme().muted_foreground;
        match col_ix {
            STATUS => match row.status {
                RowStatus::Complete => Tag::success().small().child("Complete").into_any_element(),
                RowStatus::Partial => Tag::warning().small().child("Partial").into_any_element(),
                RowStatus::NotJudged => Tag::secondary()
                    .small()
                    .child("Not judged")
                    .into_any_element(),
                RowStatus::Unknown => div().text_color(muted).child("—").into_any_element(),
            },
            TITLE => h_flex()
                .gap_1()
                .min_w_0()
                .when(row.conflict, |this| {
                    this.child(Tag::danger().small().child("Conflict"))
                })
                .when_some(row.duplicate, |this, count| {
                    this.child(Tag::warning().small().child(if count > 1 {
                        format!("Duplicate x{count}")
                    } else {
                        "Duplicate".to_string()
                    }))
                })
                .child(div().min_w_0().truncate().child(row.title.clone()))
                .into_any_element(),
            JOURNAL => div()
                .truncate()
                .text_color(muted)
                .child(row.journal.clone())
                .into_any_element(),
            UPLOADED => div()
                .text_sm()
                .child(row.uploaded.clone())
                .into_any_element(),
            UPDATED => div()
                .text_sm()
                .child(row.updated.clone())
                .into_any_element(),
            ARTICLE_ID => div()
                .truncate()
                .text_sm()
                .child(row.external_id.clone())
                .into_any_element(),
            PDF => match row.pdf {
                PdfState::Converted => Tag::success().small().child("Converted").into_any_element(),
                PdfState::Pdf => Tag::info()
                    .small()
                    .outline()
                    .child("PDF")
                    .into_any_element(),
                PdfState::NoPdf => div()
                    .text_sm()
                    .text_color(muted)
                    .child("No PDF")
                    .into_any_element(),
                PdfState::None => div().text_color(muted).child("—").into_any_element(),
            },
            JUDGMENTS if !row.details_ready => Tag::warning()
                .small()
                .child("Details indexing")
                .into_any_element(),
            JUDGMENTS => h_flex()
                .gap_1()
                .children(row.judgment_labels.iter().map(|label| {
                    div()
                        .px_1p5()
                        .rounded_sm()
                        .border_1()
                        .border_color(cx.theme().border)
                        .bg(cx.theme().muted)
                        .text_xs()
                        .child(label.clone())
                }))
                .when(row.more_judgments > 0, |this| {
                    this.child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(format!("+{}", row.more_judgments)),
                    )
                })
                .into_any_element(),
            _ => div().into_any_element(),
        }
    }

    fn render_empty(
        &mut self,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        h_flex()
            .size_full()
            .justify_center()
            .text_color(cx.theme().muted_foreground)
            .child("No articles match the filters.")
    }

    fn loading(&self, _: &App) -> bool {
        self.loading && self.rows.is_empty()
    }

    fn has_more(&self, _: &App) -> bool {
        self.next_cursor.is_some() && !self.loading
    }

    fn load_more_threshold(&self) -> usize {
        60
    }

    fn load_more(&mut self, _: &mut Window, cx: &mut Context<TableState<Self>>) {
        if self.loading {
            return;
        }
        let Some(cursor) = self.next_cursor.clone() else {
            return;
        };
        self.loading = true;
        let generation = self.generation;
        // The table is mid-update here, so the screen must not touch it
        // synchronously; it only spawns the fetch.
        self.screen
            .update(cx, |screen, cx| {
                screen.fetch_page(generation, Some(cursor), cx)
            })
            .ok();
    }

    fn cell_text(&self, row_ix: usize, col_ix: usize, _: &App) -> String {
        let Some(row) = self.rows.get(row_ix) else {
            return String::new();
        };
        match col_ix {
            TITLE => row.title.to_string(),
            JOURNAL => row.journal.to_string(),
            UPLOADED => row.uploaded.to_string(),
            UPDATED => row.updated.to_string(),
            ARTICLE_ID => row.external_id.to_string(),
            _ => String::new(),
        }
    }
}
