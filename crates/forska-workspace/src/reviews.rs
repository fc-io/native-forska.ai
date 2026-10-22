//! The records an analysis judged, listed after the web app's "Project
//! Reviews" page for those the LLM assessed (`/projects/:id/reviews-llm`),
//! cut down: filters over a table of articles, each with its title, journal,
//! upload day and ID.
//!
//! The list is mock data for now: [`SAMPLE_REVIEWS`] holds 100 articles in
//! the shape of the server's `/api/articles/reviews` rows, and the prompt
//! filter controls of `/api/articlesreviewsfilters`. [`ReviewQuery`] narrows
//! them as the server's review index does, and [`ReviewsView`] shows them
//! [`PAGE_LIMIT`] at a time, the next page added by "Load More", as the web
//! page's cursor pagination does. Its buttons for selected rows don't act
//! yet.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::LazyLock;

use chrono::NaiveDate;
use gpui_kit::component::Icon;
use gpui_kit::component::button::Button;
use gpui_kit::component::calendar::{Calendar, CalendarEvent, CalendarState, Date};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::popover::Popover;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde::Deserialize;

use crate::{icons, theme};

/// Mock reviews: 100 articles about antibiotic stewardship, the topic of
/// the sample prompts, newest first, with three prompts' filter controls.
pub const SAMPLE_REVIEWS: &str = include_str!("sample_reviews.json");

/// How many articles a page holds: the web page's first page size.
pub const PAGE_LIMIT: usize = 50;

/// The table's heading, and what screen readers call the table.
pub const TABLE_LABEL: &str = "Articles with Judgments";
pub const SEARCH_LABEL: &str = "Search title";
/// What screen readers and the tooltip call the calendar button, which
/// picks the first and last upload days.
pub const DATES_LABEL: &str = "Upload dates";
pub const CLEAR_DATES_LABEL: &str = "Clear Dates";
pub const DUPLICATES_LABEL: &str = "Covidence duplicates only";
pub const CONFLICTS_LABEL: &str = "Covidence conflicts only";
pub const ANSWER_FILTERS_LABEL: &str = "Prompt answer filters";
pub const SELECT_ALL_LABEL: &str = "Select all rows";
pub const LOAD_MORE_LABEL: &str = "Load More";
pub const ALL_LOADED_LABEL: &str = "All Loaded";

/// The table's columns after the checkboxes', by their headers. The title
/// takes what room is left, at least [`TITLE_MIN_WIDTH`]; the others have
/// these widths.
const COLUMNS: [(&str, Option<Rems>); 4] = [
    ("Title", None),
    ("Journal", Some(rems(14.))),
    ("Article Uploaded", Some(rems(7.5))),
    ("Article ID", Some(rems(6.5))),
];
const CHECKBOX_COLUMN_WIDTH: Rems = rems(2.25);
const TITLE_MIN_WIDTH: Rems = rems(14.);
/// How many lines of a title a row shows.
const TITLE_LINES: usize = 3;
const CHECKBOX_SIZE: Rems = rems(0.875);
/// The filters' inputs and buttons, as tall as gpui-component's medium ones.
const CONTROL_HEIGHT: Rems = rems(2.);

// MARK: Data

/// An article as `/api/articles/reviews` returns it, with the fields the
/// page reads.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Article {
    pub id: SharedString,
    pub article_title: Option<SharedString>,
    /// When it was uploaded, such as "2026-10-01T14:22:07.000Z".
    pub article_created_at: Option<SharedString>,
    pub journal_title: Option<SharedString>,
    /// Its ID at its source, such as its PubMed ID.
    pub article_id: Option<SharedString>,
    #[serde(default)]
    pub judgments: Vec<Judgment>,
    pub source_metadata: Option<SourceMetadata>,
    /// The title in lower case, for the search.
    #[serde(skip)]
    search_title: String,
    /// The day it was uploaded, for the dates.
    #[serde(skip)]
    uploaded: Option<NaiveDate>,
}

/// An AI Classifier's answer to one of its prompts.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Judgment {
    pub prompt_id: SharedString,
    pub answered_original: Option<SharedString>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct SourceMetadata {
    pub covidence: Option<Covidence>,
}

/// What a Covidence import says of an article's study.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Covidence {
    pub has_duplicate_study_records: bool,
    pub duplicate_study_record_count: usize,
    pub has_study_decision_conflict: bool,
}

/// A prompt's filter control: its answers to pick from.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PromptFilter {
    pub prompt_id: SharedString,
    pub label: SharedString,
    pub options: Vec<FilterOption>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct FilterOption {
    pub label: SharedString,
    pub value: SharedString,
}

#[derive(Deserialize)]
struct FilterControls {
    controls: Vec<PromptFilter>,
}

#[derive(Deserialize)]
struct SampleReviews {
    filters: FilterControls,
    data: Vec<Article>,
}

/// The articles an analysis judged and the prompts that judged them.
pub struct Reviews {
    pub prompts: Vec<PromptFilter>,
    pub articles: Vec<Article>,
}

impl Reviews {
    /// Parses `json`, shaped as [`SAMPLE_REVIEWS`].
    pub fn parse(json: &str) -> serde_json::Result<Self> {
        let SampleReviews { filters, data } = serde_json::from_str(json)?;
        let articles = data
            .into_iter()
            .map(|mut article| {
                article.search_title = article
                    .article_title
                    .as_deref()
                    .unwrap_or_default()
                    .to_lowercase();
                article.uploaded = article
                    .article_created_at
                    .as_deref()
                    .and_then(|at| NaiveDate::parse_from_str(at.get(..10)?, "%Y-%m-%d").ok());
                article
            })
            .collect();
        Ok(Self {
            prompts: filters.controls,
            articles,
        })
    }

    /// The mock reviews, parsed once.
    pub fn sample() -> &'static Self {
        static SAMPLE: LazyLock<Reviews> =
            LazyLock::new(|| Reviews::parse(SAMPLE_REVIEWS).expect("the sample reviews parse"));
        &SAMPLE
    }
}

/// How a badge under a title reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Warning,
    Error,
}

impl Tone {
    fn foreground(self, colors: theme::ThemeColors) -> Hsla {
        match self {
            Self::Warning => colors.warning,
            Self::Error => colors.error,
        }
    }

    fn background(self, colors: theme::ThemeColors) -> Hsla {
        match self {
            Self::Warning => colors.warning_background,
            Self::Error => colors.error_background,
        }
    }
}

impl Article {
    /// Its title, or "Untitled".
    pub fn title(&self) -> SharedString {
        self.article_title
            .clone()
            .filter(|title| !title.trim().is_empty())
            .unwrap_or_else(|| "Untitled".into())
    }

    /// The day it was uploaded.
    pub fn uploaded(&self) -> Option<NaiveDate> {
        self.uploaded
    }

    fn covidence(&self) -> Option<&Covidence> {
        self.source_metadata.as_ref()?.covidence.as_ref()
    }

    /// Whether Covidence holds other records of its study.
    pub fn has_duplicates(&self) -> bool {
        self.covidence()
            .is_some_and(|covidence| covidence.has_duplicate_study_records)
    }

    /// Whether the decisions Covidence was seeded with for its study
    /// disagree.
    pub fn has_conflict(&self) -> bool {
        self.covidence()
            .is_some_and(|covidence| covidence.has_study_decision_conflict)
    }

    /// The badges under its title: "Conflict", then "Duplicate", with how
    /// many records its study has.
    pub fn badges(&self) -> Vec<(SharedString, Tone)> {
        let Some(covidence) = self.covidence() else {
            return Vec::new();
        };
        let mut badges = Vec::new();
        if covidence.has_study_decision_conflict {
            badges.push(("Conflict".into(), Tone::Error));
        }
        if covidence.has_duplicate_study_records {
            let label = match covidence.duplicate_study_record_count {
                count if count > 1 => format!("Duplicate x{count}").into(),
                _ => "Duplicate".into(),
            };
            badges.push((label, Tone::Warning));
        }
        badges
    }

    /// The AI Classifier's answer to `prompt`, trimmed and in lower case.
    pub fn answer(&self, prompt: &str) -> Option<String> {
        self.judgments
            .iter()
            .find(|judgment| judgment.prompt_id.as_ref() == prompt)
            .map(|judgment| {
                judgment
                    .answered_original
                    .as_deref()
                    .unwrap_or_default()
                    .trim()
                    .to_lowercase()
            })
    }
}

// MARK: Query

/// The filters, as the page's controls set them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReviewQuery {
    /// The title search, as last submitted: every word in it is in the
    /// title.
    pub search: String,
    /// The first and last days the articles were uploaded on, as picked in
    /// the calendar.
    pub from: Option<NaiveDate>,
    pub to: Option<NaiveDate>,
    pub duplicates_only: bool,
    pub conflicts_only: bool,
    /// The answers picked for each prompt, by its id: an article's answer
    /// is one of them, for every prompt with any picked.
    pub answers: HashMap<SharedString, BTreeSet<SharedString>>,
}

impl ReviewQuery {
    pub fn matches(&self, article: &Article) -> bool {
        if (self.duplicates_only && !article.has_duplicates())
            || (self.conflicts_only && !article.has_conflict())
        {
            return false;
        }
        let search = self.search.to_lowercase();
        if !search
            .split_whitespace()
            .all(|word| article.search_title.contains(word))
        {
            return false;
        }
        let uploaded = article.uploaded;
        if self
            .from
            .is_some_and(|from| uploaded.is_none_or(|day| day < from))
            || self
                .to
                .is_some_and(|to| uploaded.is_none_or(|day| day > to))
        {
            return false;
        }
        self.answers.iter().all(|(prompt, picked)| {
            picked.is_empty()
                || article
                    .answer(prompt)
                    .is_some_and(|answer| picked.contains(answer.as_str()))
        })
    }

    /// The indices of the articles it keeps, in their order.
    pub fn apply(&self, articles: &[Article]) -> Vec<usize> {
        (0..articles.len())
            .filter(|&ix| self.matches(&articles[ix]))
            .collect()
    }

    /// The days picked, as the calendar button shows them: "2026-09-01 –
    /// 2026-09-30", or "From 2026-09-01" with no last day yet.
    pub fn dates_label(&self) -> Option<SharedString> {
        let day = |day: NaiveDate| day.format("%Y-%m-%d").to_string();
        match (self.from, self.to) {
            (Some(from), Some(to)) => Some(format!("{} \u{2013} {}", day(from), day(to)).into()),
            (Some(from), None) => Some(format!("From {}", day(from)).into()),
            (None, Some(to)) => Some(format!("Until {}", day(to)).into()),
            (None, None) => None,
        }
    }
}

// MARK: View

/// The filters and the table, a page of the articles the query keeps at a
/// time: what the Filter analysis page shows under its header.
pub struct ReviewsView {
    reviews: &'static Reviews,
    query: ReviewQuery,
    /// The indices of the articles the query keeps, in their order.
    results: Vec<usize>,
    /// The pages that show: one, and another for each "Load More".
    pages: usize,
    /// The ids of the checked articles.
    selected: HashSet<SharedString>,
    /// Whether every article the query keeps is selected, shown or not.
    all_matching: bool,
    search: Entity<InputState>,
    /// The calendar under the calendar button, which picks a range of days.
    calendar: Entity<CalendarState>,
    calendar_open: bool,
    _subscriptions: Vec<Subscription>,
}

impl ReviewsView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::with_query(ReviewQuery::default(), window, cx)
    }

    /// The view with `query`'s filters, as a split's clone starts.
    pub fn with_query(query: ReviewQuery, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let reviews = Reviews::sample();
        let value = SharedString::from(query.search.clone());
        let search = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Type a title and press Search")
                .default_value(value)
        });
        let range = Date::Range(query.from, query.to);
        let calendar = cx.new(|cx| {
            let mut calendar = CalendarState::new(window, cx);
            calendar.set_date(range, window, cx);
            calendar
        });
        let subscriptions = vec![
            // Enter searches, as the Search button does.
            cx.subscribe(&search, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.submit_search(cx);
                }
            }),
            // The calendar says once a range's last day is picked: it
            // applies, and the calendar closes.
            cx.subscribe(&calendar, |this, _, event: &CalendarEvent, cx| {
                let CalendarEvent::Selected(Date::Range(from, to)) = *event else {
                    return;
                };
                this.calendar_open = false;
                this.update_query(|query| (query.from, query.to) = (from, to), cx);
                cx.notify();
            }),
        ];
        Self {
            results: query.apply(&reviews.articles),
            reviews,
            query,
            pages: 1,
            selected: HashSet::new(),
            all_matching: false,
            search,
            calendar,
            calendar_open: false,
            _subscriptions: subscriptions,
        }
    }

    pub fn query(&self) -> &ReviewQuery {
        &self.query
    }

    /// The articles the query keeps.
    pub fn results(&self) -> impl ExactSizeIterator<Item = &Article> {
        self.results.iter().map(|&ix| &self.reviews.articles[ix])
    }

    /// How many of them show: the pages loaded's worth.
    pub fn shown(&self) -> usize {
        (self.pages * PAGE_LIMIT).min(self.results.len())
    }

    /// The ids of the checked articles.
    pub fn selected(&self) -> &HashSet<SharedString> {
        &self.selected
    }

    /// Whether every article the query keeps is selected.
    pub fn all_matching(&self) -> bool {
        self.all_matching
    }

    /// The title search's field.
    pub fn search(&self) -> &Entity<InputState> {
        &self.search
    }

    /// The calendar that picks the upload days.
    pub fn calendar(&self) -> &Entity<CalendarState> {
        &self.calendar
    }

    /// Whether the calendar shows, under its button.
    pub fn calendar_open(&self) -> bool {
        self.calendar_open
    }

    /// Changes the query with `change`. A change lists the articles anew,
    /// from the first page, none selected, as the web page does.
    pub fn update_query(&mut self, change: impl FnOnce(&mut ReviewQuery), cx: &mut Context<Self>) {
        let mut query = self.query.clone();
        change(&mut query);
        if query == self.query {
            return;
        }
        self.results = query.apply(&self.reviews.articles);
        self.query = query;
        self.pages = 1;
        self.selected.clear();
        self.all_matching = false;
        cx.notify();
    }

    /// Searches the titles for what the search field holds.
    pub fn submit_search(&mut self, cx: &mut Context<Self>) {
        let search = self.search.read(cx).value().trim().to_string();
        self.update_query(|query| query.search = search, cx);
    }

    /// Forgets the days picked, in the calendar too.
    pub fn clear_dates(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.calendar.update(cx, |calendar, cx| {
            calendar.set_date(Date::Range(None, None), window, cx)
        });
        self.calendar_open = false;
        self.update_query(|query| (query.from, query.to) = (None, None), cx);
        cx.notify();
    }

    /// Shows another page, if any are left.
    pub fn load_more(&mut self, cx: &mut Context<Self>) {
        if self.shown() < self.results.len() {
            self.pages += 1;
            cx.notify();
        }
    }

    /// Picks or unpicks `answer` to `prompt`.
    pub fn toggle_answer(
        &mut self,
        prompt: SharedString,
        answer: SharedString,
        cx: &mut Context<Self>,
    ) {
        self.update_query(
            |query| {
                let picked = query.answers.entry(prompt).or_default();
                if !picked.remove(&answer) {
                    picked.insert(answer);
                }
            },
            cx,
        );
    }

    /// Checks or unchecks the article `id`.
    pub fn toggle_row(&mut self, id: SharedString, cx: &mut Context<Self>) {
        if !self.selected.remove(&id) {
            self.selected.insert(id);
        } else {
            self.all_matching = false;
        }
        cx.notify();
    }

    fn shown_ids(&self) -> impl Iterator<Item = &SharedString> {
        self.results().take(self.shown()).map(|article| &article.id)
    }

    /// Whether every shown article is checked, some are or none.
    fn shown_selection(&self) -> Toggled {
        let checked = self
            .shown_ids()
            .filter(|id| self.selected.contains(*id))
            .count();
        match checked {
            0 => Toggled::False,
            checked if checked == self.shown() => Toggled::True,
            _ => Toggled::Mixed,
        }
    }

    /// Checks every shown article, or once they all are, unchecks them.
    pub fn toggle_all_shown(&mut self, cx: &mut Context<Self>) {
        let ids: Vec<SharedString> = self.shown_ids().cloned().collect();
        if self.shown_selection() == Toggled::True {
            for id in &ids {
                self.selected.remove(id);
            }
            self.all_matching = false;
        } else {
            self.selected.extend(ids);
        }
        cx.notify();
    }

    /// Selects every article the query keeps, shown or not.
    pub fn select_all_matching(&mut self, cx: &mut Context<Self>) {
        self.all_matching = true;
        cx.notify();
    }

    // MARK: Rendering

    /// The filters' box, in two bands that wrap in a narrow pane: the title
    /// search, the calendar button and the Covidence filters; then the
    /// prompts' answers.
    fn render_filters(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        let band = || {
            div()
                .flex()
                .flex_wrap()
                .gap_x_6()
                .gap_y_3()
                .py_3()
                .border_color(colors.border_variant)
        };
        let covidence = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_4()
            .min_h(CONTROL_HEIGHT)
            .child(
                checkbox(
                    "reviews-duplicates",
                    DUPLICATES_LABEL.into(),
                    self.query.duplicates_only.into(),
                    true,
                    colors,
                )
                .debug_selector(|| "reviews-duplicates".into())
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.update_query(|query| query.duplicates_only ^= true, cx)
                })),
            )
            .child(
                checkbox(
                    "reviews-conflicts",
                    CONFLICTS_LABEL.into(),
                    self.query.conflicts_only.into(),
                    true,
                    colors,
                )
                .debug_selector(|| "reviews-conflicts".into())
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.update_query(|query| query.conflicts_only ^= true, cx)
                })),
            );
        let fields = band()
            .items_end()
            .pt_0()
            .border_b_1()
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w(rems(20.))
                    .max_w(rems(38.))
                    .items_end()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .flex_col()
                            .gap_1()
                            .child(label(SEARCH_LABEL, colors))
                            .child(Input::new(&self.search).aria_label(SEARCH_LABEL)),
                    )
                    .child(
                        button("reviews-search-button", "Search", colors)
                            .debug_selector(|| "reviews-search-button".into())
                            .on_click(
                                cx.listener(|this, _: &ClickEvent, _, cx| this.submit_search(cx)),
                            ),
                    )
                    .child(self.render_dates(cx)),
            )
            .child(covidence);
        let prompts = self.reviews.prompts.iter().enumerate().map(|(p, prompt)| {
            let picked = self.query.answers.get(&prompt.prompt_id);
            let options = prompt.options.iter().enumerate().map(|(o, option)| {
                let on = picked.is_some_and(|picked| picked.contains(&option.value));
                let (prompt_id, value) = (prompt.prompt_id.clone(), option.value.clone());
                checkbox(
                    SharedString::from(format!("reviews-answer-{p}-{o}")),
                    option.label.clone(),
                    on.into(),
                    true,
                    colors,
                )
                .debug_selector(move || format!("reviews-answer-{p}-{o}"))
                .aria_label(format!("{}: {}", prompt.label, option.label))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.toggle_answer(prompt_id.clone(), value.clone(), cx)
                }))
            });
            div()
                .flex()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .flex_none()
                        .text_color(colors.text)
                        .child(format!("{}:", prompt.label)),
                )
                .children(options)
        });
        let answers = band()
            .items_center()
            .pb_0()
            .child(label(ANSWER_FILTERS_LABEL, colors))
            .children(prompts);
        div()
            .debug_selector(|| "reviews-filters".into())
            .flex()
            .flex_col()
            .p_4()
            .rounded(rems(0.375))
            .border_1()
            .border_color(colors.border_variant)
            .child(fields)
            .child(answers)
    }

    /// The calendar button: a calendar icon, then the days picked, if any.
    /// It opens a calendar under it, where a day picks the first upload day
    /// and the next the last, and "Clear Dates" forgets them.
    fn render_dates(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        let picked = self.query.dates_label();
        let view = cx.entity().downgrade();
        let calendar = self.calendar.clone();
        let clear = picked.is_some();
        let content_view = view.clone();
        div()
            .debug_selector(|| "reviews-dates".into())
            .flex_none()
            .child(
                Popover::new("reviews-dates")
                    .open(self.calendar_open)
                    .on_open_change(move |open, _, cx| {
                        let open = *open;
                        view.update(cx, |this, cx| {
                            this.calendar_open = open;
                            cx.notify();
                        })
                        .ok();
                    })
                    .trigger(
                        Button::new("reviews-dates-button")
                            .icon(Icon::default().data(icons::CALENDAR))
                            .when_some(picked, |button, picked| button.label(picked))
                            .tooltip(DATES_LABEL),
                    )
                    .content(move |_, _, _| {
                        let view = content_view.clone();
                        div()
                            .debug_selector(|| "reviews-calendar".into())
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(Calendar::new(&calendar))
                            .when(clear, |content| {
                                content.child(
                                    div().flex().justify_end().child(
                                        button("reviews-clear-dates", CLEAR_DATES_LABEL, colors)
                                            .debug_selector(|| "reviews-clear-dates".into())
                                            .on_click(move |_, window, cx| {
                                                view.update(cx, |this, cx| {
                                                    this.clear_dates(window, cx)
                                                })
                                                .ok();
                                            }),
                                    ),
                                )
                            })
                    }),
            )
    }

    /// The table's heading: how many articles show of how many.
    fn render_heading(&self, colors: theme::ThemeColors) -> impl IntoElement + use<> {
        let total = self.results.len();
        let count = match total {
            0 => "0".to_string(),
            total => format!("Showing 1-{} of {}", self.shown(), thousands(total)),
        };
        div()
            .debug_selector(|| "reviews-heading".into())
            .flex()
            .gap_1()
            .text_color(colors.text)
            .child(div().font_weight(FontWeight::SEMIBOLD).child(TABLE_LABEL))
            .child(
                div()
                    .debug_selector(|| "reviews-count".into())
                    .child(format!("({count})")),
            )
    }

    /// The bar over and under the table: "Select all rows" and, once rows
    /// are checked, what to do with them; then "Load More".
    fn render_toolbar(
        &self,
        place: &'static str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        let some_selected = !self.selected.is_empty() || self.all_matching;
        let more = self.shown() < self.results.len();
        let actions = some_selected.then(|| {
            div()
                .flex()
                .gap_2()
                .child(button(
                    SharedString::from(format!("reviews-{place}-add")),
                    "Add to sub-project",
                    colors,
                ))
                .child(button(
                    SharedString::from(format!("reviews-{place}-pdfs")),
                    "Download PDFs for selected",
                    colors,
                ))
        });
        let load_more = if more {
            button(
                SharedString::from(format!("reviews-{place}-load-more")),
                LOAD_MORE_LABEL,
                colors,
            )
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.load_more(cx)))
        } else {
            disabled_button(
                SharedString::from(format!("reviews-{place}-load-more")),
                ALL_LOADED_LABEL,
                colors,
            )
        };
        div()
            .debug_selector(move || format!("reviews-{place}-toolbar"))
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .min_h(CONTROL_HEIGHT)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_4()
                    .child(
                        checkbox(
                            SharedString::from(format!("reviews-{place}-select-all")),
                            SELECT_ALL_LABEL.into(),
                            self.shown_selection(),
                            true,
                            colors,
                        )
                        .debug_selector(move || format!("reviews-{place}-select-all"))
                        .on_click(
                            cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_all_shown(cx)),
                        ),
                    )
                    .children(actions),
            )
            .child(load_more.debug_selector(move || format!("reviews-{place}-load-more")))
    }

    /// Once every shown row is checked: how many, and a link that selects
    /// every article the query keeps, or that they all are.
    fn render_selection_note(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        if self.shown_selection() != Toggled::True {
            return None;
        }
        let colors = theme::colors(cx);
        let total = self.results.len();
        let note = div()
            .debug_selector(|| "reviews-selection".into())
            .flex()
            .items_center()
            .gap_2()
            .text_size(theme::TEXT_UI_SM_SIZE)
            .text_color(colors.text);
        Some(if self.all_matching {
            note.child(format!(
                "All {} articles matching the filters are selected.",
                thousands(total)
            ))
        } else {
            note.child(format!("{} rows selected", self.selected.len()))
                .when(total > self.selected.len(), |note| {
                    let text = format!("Select all {} articles", thousands(total));
                    note.child(
                        div()
                            .id("reviews-select-matching")
                            .debug_selector(|| "reviews-select-matching".into())
                            .role(Role::Link)
                            .aria_label(text.clone())
                            .focusable()
                            .text_color(colors.text_accent)
                            .cursor_pointer()
                            .hover(|style| style.underline())
                            .focus_visible(|style| style.underline())
                            .child(text)
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.select_all_matching(cx)
                            })),
                    )
                })
        })
    }

    /// The table: a header row, then a row for each shown article. Wider
    /// than the pane, it scrolls sideways.
    fn render_table(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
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
                    .w(CHECKBOX_COLUMN_WIDTH)
                    .flex_none(),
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
            .results()
            .take(self.shown())
            .enumerate()
            .map(|(ix, article)| self.render_row(ix, article, cx).into_any_element())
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

    /// The row of the `ix`th shown article.
    fn render_row(
        &self,
        ix: usize,
        article: &Article,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        let id = article.id.clone();
        let title = article.title();
        let checked = self.all_matching || self.selected.contains(&article.id);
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
        let badges = article.badges();
        let title_cell = next()
            .flex()
            .flex_col()
            .gap_1p5()
            .child(
                div()
                    .debug_selector(move || format!("reviews-row-{ix}-title"))
                    .text_color(colors.text)
                    .line_clamp(TITLE_LINES)
                    .text_ellipsis()
                    .child(title.clone()),
            )
            .when(!badges.is_empty(), |cell| {
                cell.child(
                    div().flex().flex_wrap().gap_1p5().children(
                        badges
                            .into_iter()
                            .map(|(label, tone)| badge(label, tone, colors)),
                    ),
                )
            });
        let journal = next().child(text_or_dash(article.journal_title.clone()));
        let uploaded = next().whitespace_nowrap().child(match article.uploaded() {
            Some(day) => div().child(day.format("%Y-%m-%d").to_string()),
            None => div().text_color(colors.text_disabled).child("No date"),
        });
        let article_id = next().child(text_or_dash(article.article_id.clone()));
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
                            move |this, _: &ClickEvent, _, cx| this.toggle_row(id.clone(), cx),
                        )),
                    ),
            )
            .child(title_cell)
            .child(journal)
            .child(uploaded)
            .child(article_id)
    }

    /// What shows when the query keeps nothing.
    fn render_empty(&self, colors: theme::ThemeColors) -> impl IntoElement + use<> {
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
                    .child("Try clearing one or more filters or widening the dates."),
            )
    }
}

impl Render for ReviewsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme::colors(cx);
        let found = !self.results.is_empty();
        div()
            .debug_selector(|| "reviews".into())
            .flex()
            .flex_col()
            .gap_4()
            .child(self.render_filters(cx))
            .child(self.render_heading(colors))
            .child(self.render_toolbar("top", cx))
            .children(self.render_selection_note(cx))
            .map(|view| {
                if found {
                    view.child(self.render_table(cx))
                        .child(self.render_toolbar("bottom", cx))
                } else {
                    view.child(self.render_empty(colors))
                }
            })
    }
}

/// A table cell `width` wide, or for the title, what is left.
fn cell(id: ElementId, width: Option<Rems>) -> Stateful<Div> {
    div().id(id).px_3().min_w_0().map(|cell| match width {
        Some(width) => cell.w(width).flex_none(),
        None => cell.flex_1().min_w(TITLE_MIN_WIDTH),
    })
}

/// A small rounded label in a tinted box.
fn badge(label: SharedString, tone: Tone, colors: theme::ThemeColors) -> Div {
    div()
        .flex_none()
        .px_2()
        .py(rems(0.0625))
        .rounded_full()
        .bg(tone.background(colors))
        .text_size(theme::TEXT_UI_SM_SIZE)
        .text_color(tone.foreground(colors))
        .whitespace_nowrap()
        .child(label)
}

/// A filter's or a group of filters' name.
fn label(text: &'static str, colors: theme::ThemeColors) -> Div {
    div()
        .text_size(theme::TEXT_UI_SM_SIZE)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(colors.text_muted)
        .child(text)
}

/// A button as tall as the filters' inputs, holding `label`. The caller
/// adds what a click does.
fn button(
    id: impl Into<ElementId>,
    label: &'static str,
    colors: theme::ThemeColors,
) -> Stateful<Div> {
    button_frame(id, label, colors)
        .focusable()
        .text_color(colors.text)
        .cursor_pointer()
        .hover(|style| style.bg(colors.element_hover))
        .active(|style| style.bg(colors.element_active))
        .focus_visible(|style| style.border_color(colors.border_focused))
}

/// [`button`] dimmed and inert.
fn disabled_button(
    id: impl Into<ElementId>,
    label: &'static str,
    colors: theme::ThemeColors,
) -> Stateful<Div> {
    button_frame(id, label, colors).text_color(colors.text_disabled)
}

fn button_frame(
    id: impl Into<ElementId>,
    label: &'static str,
    colors: theme::ThemeColors,
) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .flex()
        .flex_none()
        .items_center()
        .h(CONTROL_HEIGHT)
        .px_3()
        .rounded(rems(0.375))
        .border_1()
        .border_color(colors.border)
        .bg(colors.element_background)
        .whitespace_nowrap()
        .child(label)
}

/// A checkbox in Zed's manner, filled with the accent colour while checked
/// and holding a dash while `state` is mixed, with `label` after it when
/// `show_label`. The caller adds what a click does.
fn checkbox(
    id: impl Into<ElementId>,
    label: SharedString,
    state: Toggled,
    show_label: bool,
    colors: theme::ThemeColors,
) -> Stateful<Div> {
    let mark = match state {
        Toggled::True => Some(icons::CHECK),
        Toggled::Mixed => Some(icons::DASH),
        _ => None,
    };
    div()
        .id(id)
        .role(Role::CheckBox)
        .aria_label(label.clone())
        .aria_toggled(state)
        .focusable()
        .flex()
        .flex_none()
        .items_center()
        .gap_2()
        .rounded(rems(0.25))
        .cursor_pointer()
        .text_color(colors.text)
        .focus_visible(|style| style.bg(colors.ghost_element_hover))
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(CHECKBOX_SIZE)
                .rounded(rems(0.1875))
                .border_1()
                .map(|check| match mark {
                    Some(_) => check
                        .border_color(colors.switch_on_background)
                        .bg(colors.switch_on_background),
                    None => check
                        .border_color(colors.border)
                        .bg(colors.element_background),
                })
                .children(mark.map(|mark| {
                    Icon::default()
                        .data(mark)
                        .size(rems(0.75))
                        .text_color(colors.editor_background)
                })),
        )
        .when(show_label, |checkbox| checkbox.child(label))
}

/// `count` with its thousands parted by spaces, as the web page does.
fn thousands(count: usize) -> String {
    let digits = count.to_string();
    let mut parted = String::new();
    for (ix, digit) in digits.chars().enumerate() {
        if ix > 0 && (digits.len() - ix).is_multiple_of(3) {
            parted.push(' ');
        }
        parted.push(digit);
    }
    parted
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use chrono::NaiveDate;

    use super::{ReviewQuery, Reviews, Tone, thousands};

    fn sample() -> &'static Reviews {
        Reviews::sample()
    }

    fn count(query: &ReviewQuery) -> usize {
        query.apply(&sample().articles).len()
    }

    fn day(text: &str) -> NaiveDate {
        NaiveDate::parse_from_str(text, "%Y-%m-%d").unwrap()
    }

    #[test]
    fn the_sample_holds_a_hundred_articles_judged_on_three_prompts() {
        let reviews = sample();
        assert_eq!(reviews.articles.len(), 100);
        assert_eq!(
            reviews
                .prompts
                .iter()
                .map(|prompt| prompt.label.as_ref())
                .collect::<Vec<_>>(),
            [
                "Full text review",
                "Antibiotic outcomes",
                "Comparative design"
            ]
        );
        let ids: HashSet<_> = reviews.articles.iter().map(|article| &article.id).collect();
        assert_eq!(ids.len(), 100);
        for article in &reviews.articles {
            assert!(!article.judgments.is_empty());
            assert!(article.uploaded().is_some());
        }
        assert_eq!(count(&ReviewQuery::default()), 100);
    }

    #[test]
    fn the_search_wants_every_word_in_the_title() {
        let mut query = ReviewQuery {
            search: "PROCALCITONIN".into(),
            ..Default::default()
        };
        let found = query.apply(&sample().articles);
        assert!(!found.is_empty() && found.len() < 100);
        for ix in &found {
            assert!(
                sample().articles[*ix]
                    .search_title
                    .contains("procalcitonin")
            );
        }
        query.search = "procalcitonin sepsis".into();
        let narrower = count(&query);
        assert!(narrower < found.len());
        query.search = "procalcitonin zebra".into();
        assert_eq!(count(&query), 0);
    }

    #[test]
    fn the_dates_keep_the_days_between_them() {
        let mut query = ReviewQuery {
            from: Some(day("2026-09-01")),
            ..Default::default()
        };
        let since = query.apply(&sample().articles);
        assert!(!since.is_empty() && since.len() < 100);
        assert!(
            since
                .iter()
                .all(|&ix| sample().articles[ix].uploaded() >= Some(day("2026-09-01")))
        );
        assert_eq!(query.dates_label().as_deref(), Some("From 2026-09-01"));
        query.to = Some(day("2026-09-15"));
        assert!(count(&query) < since.len());
        assert_eq!(
            query.dates_label().as_deref(),
            Some("2026-09-01 \u{2013} 2026-09-15")
        );
        query.to = Some(day("2026-08-31"));
        assert_eq!(count(&query), 0);
        assert_eq!(ReviewQuery::default().dates_label(), None);
    }

    #[test]
    fn answers_picked_for_a_prompt_keep_either_and_prompts_all() {
        let prompts = &sample().prompts;
        let pick = |query: &mut ReviewQuery, p: usize, answer: &str| {
            query
                .answers
                .entry(prompts[p].prompt_id.clone())
                .or_default()
                .insert(answer.to_string().into());
        };
        let mut query = ReviewQuery::default();
        pick(&mut query, 0, "yes");
        let yes = count(&query);
        pick(&mut query, 0, "no");
        let yes_or_no = count(&query);
        assert!(0 < yes && yes < yes_or_no && yes_or_no < 100);
        pick(&mut query, 1, "yes");
        assert!(count(&query) < yes_or_no);
        for ix in query.apply(&sample().articles) {
            let article = &sample().articles[ix];
            assert!(matches!(
                article.answer(&prompts[0].prompt_id).as_deref(),
                Some("yes" | "no")
            ));
            assert_eq!(
                article.answer(&prompts[1].prompt_id).as_deref(),
                Some("yes")
            );
        }
    }

    #[test]
    fn the_covidence_filters_keep_duplicates_and_conflicts() {
        let mut query = ReviewQuery {
            duplicates_only: true,
            ..Default::default()
        };
        assert!(count(&query) > 0);
        query.duplicates_only = false;
        query.conflicts_only = true;
        let conflicts = query.apply(&sample().articles);
        assert!(!conflicts.is_empty());
        assert!(conflicts.iter().all(|&ix| {
            sample().articles[ix]
                .badges()
                .first()
                .is_some_and(|(label, tone)| label == "Conflict" && *tone == Tone::Error)
        }));
    }

    #[test]
    fn counts_part_their_thousands_with_spaces() {
        assert_eq!(thousands(0), "0");
        assert_eq!(thousands(74), "74");
        assert_eq!(thousands(1234), "1 234");
        assert_eq!(thousands(1234567), "1 234 567");
    }
}
