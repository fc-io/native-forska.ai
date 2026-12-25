//! The records an analysis judged, listed after the web app's "Project
//! Reviews" page for those the LLM assessed (`/projects/:id/reviews-llm`),
//! cut down: a select of each AI Classifier's answers, then under a line a
//! title search and a range of upload days over a table of records, each
//! with its article's title, the source that sent it, the article's journal
//! and the day it was uploaded. A title opens its article's page (see
//! [`ArticlePage`]).
//!
//! The list is a copy for now: [`SAMPLE_REVIEWS`] holds 100 articles in the
//! shape of the server's `/api/articles/reviews` rows, and [`details`] what
//! their pages show, and each article's answer to an AI Classifier's prompt
//! is the sample's where it has one, else made up (see [`crate::answers`]).
//! The list shows the records of them that its
//! analysis's row receives, each with the source that sent it (see
//! [`ListedRecord`], [`crate::records`]), an article as many times as its
//! records come down. [`ReviewQuery`] narrows them as the server's review
//! index does, and [`ReviewsView`] shows them [`PAGE_LIMIT`] at a time, the
//! next page added by "Load More", as the web page's cursor pagination
//! does. "Save Configuration" asks the page to make the answers picked
//! those its analysis keeps (see [`ReviewsEvent`]). Its buttons for
//! selected rows don't act yet.

mod article_page;
pub mod details;
mod view;

use std::collections::{BTreeMap, HashMap, HashSet};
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
use ui::multi_select::{self, MultiSelectEvent, MultiSelectState};
use ui::{icons, theme};

use crate::answers::{self, Allowed, PromptAnswer};

pub use article_page::{
    ARTICLE_PAGE_TITLE, ArticlePage, JUDGMENTS_LABEL, SUMMARY_LABEL, open_article_page,
};
pub use details::ArticleDetails;
pub use view::{
    ALL_LOADED_LABEL, ANSWERS_LABEL, ANSWERS_PLACEHOLDER, ANSWERS_SAVED_LABEL, CLEAR_DATES_LABEL,
    DATES_LABEL, LOAD_MORE_LABEL, ReviewsEvent, ReviewsView, SAVE_ANSWERS_LABEL, SEARCH_LABEL,
    SELECT_ALL_LABEL, TABLE_LABEL,
};

/// The reviews: 100 of the articles on antibiotic stewardship that the
/// local server's project "cov 8 | ai revision 26-10-21 | v5 missing info
/// passes through" (`e4a20ad4`, GPT-6-Astra) judged, as of 2026-11-04,
/// newest first, with only the fields the list reads: those that the
/// human reviewers decided on, whose conflict with the AI was resolved,
/// and that "cov 8 | opus 5.5 load test 26-10-23" judged too (see
/// [`details::ArticleDetails::compared`]). The data sources hold them
/// (see [`crate::records`]).
pub const SAMPLE_REVIEWS: &str = include_str!("sample_reviews.json");

/// How many articles a page holds: the web page's first page size.
pub const PAGE_LIMIT: usize = 50;

/// A record the list shows: its article, by its index among the sample's
/// articles, and the name of the source that sent it, if it is known.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListedRecord {
    pub article: usize,
    pub source: Option<SharedString>,
}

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
    /// The title in lower case, for the search.
    #[serde(skip)]
    search_title: String,
    /// The day it was uploaded, for the dates.
    #[serde(skip)]
    uploaded: Option<NaiveDate>,
}

#[derive(Deserialize)]
struct SampleReviews {
    data: Vec<Article>,
}

/// An AI Classifier's prompt, whose answers the articles give (see
/// [`crate::answers::answer`]): one whose prompt allows a list of answers
/// a select on the page filters them by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnswerFilter {
    /// What tells it from the others: the query keeps the answers picked
    /// by it.
    pub key: SharedString,
    /// Its prompt's id, which an article's answer follows.
    pub prompt: SharedString,
    /// Its prompt's heading, or the start of its text, over its select.
    pub label: SharedString,
    /// Its prompt's heading, by which the sample's answers are found.
    pub heading: Option<SharedString>,
    /// The model of its AI Classifier row, as its TOML names it: none for
    /// the one Project Settings picks, which the sample's stands for.
    pub model: Option<SharedString>,
    /// The answers its prompt allows.
    pub allowed: Allowed,
}

impl AnswerFilter {
    /// The answers its prompt's list allows, its select's options, in their
    /// order: none if they are no list.
    pub fn answers(&self) -> &[SharedString] {
        self.allowed.answers()
    }
}

/// The articles an analysis judged.
pub struct Reviews {
    pub articles: Vec<Article>,
}

impl Reviews {
    /// Parses `json`, shaped as [`SAMPLE_REVIEWS`].
    pub fn parse(json: &str) -> serde_json::Result<Self> {
        let SampleReviews { data } = serde_json::from_str(json)?;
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
        Ok(Self { articles })
    }

    /// The sample reviews, parsed once.
    pub fn sample() -> &'static Self {
        static SAMPLE: LazyLock<Reviews> =
            LazyLock::new(|| Reviews::parse(SAMPLE_REVIEWS).expect("the sample reviews parse"));
        &SAMPLE
    }
}

/// How a badge, such as one under a title, reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Neutral,
    Success,
    Warning,
    Error,
}

impl Tone {
    fn foreground(self, colors: theme::ThemeColors) -> Hsla {
        match self {
            Self::Neutral => colors.text_muted,
            Self::Success => colors.success,
            Self::Warning => colors.warning,
            Self::Error => colors.error,
        }
    }

    fn background(self, colors: theme::ThemeColors) -> Hsla {
        match self {
            Self::Neutral => colors.element_background,
            Self::Success => colors.success_background,
            Self::Warning => colors.warning_background,
            Self::Error => colors.error_background,
        }
    }
}

/// A small rounded label in a tinted box.
pub(crate) fn badge(label: impl Into<SharedString>, tone: Tone, colors: theme::ThemeColors) -> Div {
    div()
        .flex_none()
        .px_2()
        .py(rems(0.0625))
        .rounded_full()
        .bg(tone.background(colors))
        .text_size(theme::TEXT_UI_SM_SIZE)
        .text_color(tone.foreground(colors))
        .whitespace_nowrap()
        .child(label.into())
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

    /// Its answer to `filter`'s prompt, of the prompt's type: the sample's
    /// where it has one, else made up, the same each time (see
    /// [`crate::answers::answer`]).
    pub fn answer(&self, filter: &AnswerFilter) -> Option<PromptAnswer> {
        answers::answer(self, filter)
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
    /// The answers picked in each answer filter's select, by its key, in
    /// the order its prompt allows them: an article is kept when its answer
    /// to each filter with any picked is one of them. A filter with none
    /// picked keeps every answer, and is left out.
    pub answers: BTreeMap<SharedString, Vec<SharedString>>,
}

impl ReviewQuery {
    /// Whether it keeps `article`, its answers given by `filters`.
    pub fn matches(&self, article: &Article, filters: &[AnswerFilter]) -> bool {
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
        filters
            .iter()
            .all(|filter| match self.answers.get(&filter.key) {
                Some(picked) => article
                    .answer(filter)
                    .is_some_and(|answer| answer.listed().is_some_and(|a| picked.contains(a))),
                None => true,
            })
    }

    /// The indices of the articles it keeps, in their order, their answers
    /// given by `filters`.
    pub fn apply(&self, articles: &[Article], filters: &[AnswerFilter]) -> Vec<usize> {
        (0..articles.len())
            .filter(|&ix| self.matches(&articles[ix], filters))
            .collect()
    }

    /// Picks `picked` in the select of `filter`, in the order its prompt
    /// allows them, leaving out those it doesn't; with none, every answer
    /// is kept.
    pub fn pick_answers(&mut self, filter: &AnswerFilter, picked: &[SharedString]) {
        let picked: Vec<SharedString> = filter
            .answers()
            .iter()
            .filter(|answer| picked.contains(answer))
            .cloned()
            .collect();
        if picked.is_empty() {
            self.answers.remove(&filter.key);
        } else {
            self.answers.insert(filter.key.clone(), picked);
        }
    }

    /// Keeps of the answers picked those `filters` still offer, as the web
    /// page does when a prompt's answers change: a filter that is gone, and
    /// an answer its prompt no longer allows, are left out.
    pub fn retain_answers(&mut self, filters: &[AnswerFilter]) {
        let by_key: HashMap<&SharedString, &AnswerFilter> =
            filters.iter().map(|filter| (&filter.key, filter)).collect();
        let answers = std::mem::take(&mut self.answers);
        for (key, picked) in answers {
            if let Some(filter) = by_key.get(&key) {
                self.pick_answers(filter, &picked);
            }
        }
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

    use gpui_kit::SharedString;

    use super::{Allowed, AnswerFilter, Article, ReviewQuery, Reviews, thousands};

    fn sample() -> &'static Reviews {
        Reviews::sample()
    }

    fn filter(key: &str, prompt: &str, answers: &[&str]) -> AnswerFilter {
        AnswerFilter {
            key: key.to_string().into(),
            prompt: prompt.to_string().into(),
            label: prompt.to_string().into(),
            heading: None,
            model: None,
            allowed: Allowed::List(
                answers
                    .iter()
                    .map(|answer| answer.to_string().into())
                    .collect(),
            ),
        }
    }

    /// `article`'s answer to `filter`'s list.
    fn listed(article: &Article, filter: &AnswerFilter) -> Option<SharedString> {
        article.answer(filter)?.listed().cloned()
    }

    #[test]
    fn the_answers_picked_keep_the_articles_that_gave_one() {
        let design = filter("2/design", "design", &["yes", "no", "maybe"]);
        let adults = filter("2/adults", "adults", &["yes", "no"]);
        let filters = [design.clone(), adults.clone()];
        let articles = &sample().articles;
        // Each article answers each prompt with an answer it allows, the
        // same each time, and the answers are spread over them.
        for article in articles {
            let answer = listed(article, &design).expect("an answer");
            assert!(design.answers().contains(&answer));
            assert_eq!(listed(article, &design), Some(answer));
        }
        let given = |answer: &str| {
            articles
                .iter()
                .filter(|article| listed(article, &design).as_deref() == Some(answer))
                .count()
        };
        assert!(
            ["yes", "no", "maybe"]
                .iter()
                .all(|answer| given(answer) > 10)
        );
        assert_eq!(articles[0].answer(&filter("", "", &[])), None);

        // Picking narrows; picking more widens; picking every answer keeps
        // all, as picking none does.
        let mut query = ReviewQuery::default();
        let all = query.apply(articles, &filters).len();
        assert_eq!(all, 100);
        query.pick_answers(&design, &["yes".into()]);
        assert_eq!(query.apply(articles, &filters).len(), given("yes"));
        query.pick_answers(&design, &["maybe".into(), "yes".into(), "nope".into()]);
        assert_eq!(query.answers[&design.key], ["yes", "maybe"]);
        assert_eq!(
            query.apply(articles, &filters).len(),
            given("yes") + given("maybe")
        );
        query.pick_answers(&design, &["yes".into(), "no".into(), "maybe".into()]);
        assert_eq!(query.apply(articles, &filters).len(), 100);
        // Two filters' answers both have to be given.
        query.pick_answers(&design, &["yes".into()]);
        query.pick_answers(&adults, &["no".into()]);
        let both = query.apply(articles, &filters);
        assert!(!both.is_empty() && both.len() < given("yes"));
        assert!(both.iter().all(|&ix| {
            listed(&articles[ix], &design).as_deref() == Some("yes")
                && listed(&articles[ix], &adults).as_deref() == Some("no")
        }));
        query.pick_answers(&adults, &[]);
        assert!(!query.answers.contains_key(&adults.key));

        // A prompt that no longer allows an answer picked drops it, and a
        // filter that is gone drops its answers.
        query.pick_answers(&adults, &["yes".into()]);
        let unsure = filter("2/design", "design", &["yes", "no", "unsure"]);
        query.pick_answers(&design, &["yes".into(), "no".into()]);
        query.retain_answers(std::slice::from_ref(&unsure));
        assert_eq!(query.answers.len(), 1);
        assert_eq!(query.answers[&unsure.key], ["yes", "no"]);
        query.retain_answers(&[filter("2/design", "design", &["maybe"])]);
        assert!(query.answers.is_empty());
    }

    fn count(query: &ReviewQuery) -> usize {
        query.apply(&sample().articles, &[]).len()
    }

    fn day(text: &str) -> NaiveDate {
        NaiveDate::parse_from_str(text, "%Y-%m-%d").unwrap()
    }

    #[test]
    fn the_sample_holds_a_hundred_articles() {
        let articles = &sample().articles;
        assert_eq!(articles.len(), 100);
        let ids: HashSet<_> = articles.iter().map(|article| &article.id).collect();
        assert_eq!(ids.len(), 100);
        assert!(articles.iter().all(|article| article.uploaded().is_some()));
        assert_eq!(count(&ReviewQuery::default()), 100);
    }

    #[test]
    fn the_search_wants_every_word_in_the_title() {
        let mut query = ReviewQuery {
            search: "ANTIMICROBIAL".into(),
            ..Default::default()
        };
        let found = query.apply(&sample().articles, &[]);
        assert!(!found.is_empty() && found.len() < 100);
        for ix in &found {
            assert!(
                sample().articles[*ix]
                    .search_title
                    .contains("antimicrobial")
            );
        }
        query.search = "antimicrobial stewardship".into();
        let narrower = count(&query);
        assert!(0 < narrower && narrower < found.len());
        query.search = "antimicrobial zebra".into();
        assert_eq!(count(&query), 0);
    }

    #[test]
    fn the_dates_keep_the_days_between_them() {
        // The sample's articles were all uploaded on one day, so these are
        // uploaded on others.
        let uploads = ["2026-10-01", "2026-09-20", "2026-09-10", "2026-08-30"];
        let data: Vec<String> = uploads
            .iter()
            .enumerate()
            .map(|(ix, day)| {
                format!(r#"{{"id": "{ix}", "articleCreatedAt": "{day}T12:00:00.000Z"}}"#)
            })
            .collect();
        let reviews = Reviews::parse(&format!(r#"{{"data": [{}]}}"#, data.join(","))).unwrap();
        let count = |query: &ReviewQuery| query.apply(&reviews.articles, &[]).len();
        let mut query = ReviewQuery {
            from: Some(day("2026-09-01")),
            ..Default::default()
        };
        let since = query.apply(&reviews.articles, &[]);
        assert_eq!(since, [0, 1, 2]);
        assert!(
            since
                .iter()
                .all(|&ix| reviews.articles[ix].uploaded() >= Some(day("2026-09-01")))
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
    fn counts_part_their_thousands_with_spaces() {
        assert_eq!(thousands(0), "0");
        assert_eq!(thousands(74), "74");
        assert_eq!(thousands(1234), "1 234");
        assert_eq!(thousands(1234567), "1 234 567");
    }
}
