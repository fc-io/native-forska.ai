//! The records an analysis judged, listed after the web app's "Project
//! Reviews" page for those the LLM assessed (`/projects/:id/reviews-llm`),
//! cut down: a title search and a range of upload days over a table of
//! articles, each with its title and journal and the day it was uploaded.
//!
//! The list is mock data for now: [`SAMPLE_REVIEWS`] holds 100 articles in
//! the shape of the server's `/api/articles/reviews` rows. [`ReviewQuery`]
//! narrows them as the server's review index does, and [`ReviewsView`] shows them
//! [`PAGE_LIMIT`] at a time, the next page added by "Load More", as the web
//! page's cursor pagination does. Its buttons for selected rows don't act
//! yet.

mod view;

use std::collections::HashSet;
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

pub use view::{
    ALL_LOADED_LABEL, CLEAR_DATES_LABEL, DATES_LABEL, LOAD_MORE_LABEL, ReviewsView, SEARCH_LABEL,
    SELECT_ALL_LABEL, TABLE_LABEL,
};

/// Mock reviews: 100 articles about antibiotic stewardship, the topic of
/// the sample prompts, newest first.
pub const SAMPLE_REVIEWS: &str = include_str!("sample_reviews.json");

/// How many articles a page holds: the web page's first page size.
pub const PAGE_LIMIT: usize = 50;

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
    pub source_metadata: Option<SourceMetadata>,
    /// The title in lower case, for the search.
    #[serde(skip)]
    search_title: String,
    /// The day it was uploaded, for the dates.
    #[serde(skip)]
    uploaded: Option<NaiveDate>,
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

#[derive(Deserialize)]
struct SampleReviews {
    data: Vec<Article>,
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
}

impl ReviewQuery {
    pub fn matches(&self, article: &Article) -> bool {
        let search = self.search.to_lowercase();
        if !search
            .split_whitespace()
            .all(|word| article.search_title.contains(word))
        {
            return false;
        }
        let uploaded = article.uploaded;
        !(self
            .from
            .is_some_and(|from| uploaded.is_none_or(|day| day < from))
            || self
                .to
                .is_some_and(|to| uploaded.is_none_or(|day| day > to)))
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
    fn covidence_marks_conflicts_and_duplicates() {
        let badges: Vec<_> = sample()
            .articles
            .iter()
            .flat_map(|article| article.badges())
            .collect();
        assert!(badges.contains(&("Conflict".into(), Tone::Error)));
        assert!(
            badges
                .iter()
                .any(|(label, tone)| label.starts_with("Duplicate x") && *tone == Tone::Warning)
        );
    }

    #[test]
    fn counts_part_their_thousands_with_spaces() {
        assert_eq!(thousands(0), "0");
        assert_eq!(thousands(74), "74");
        assert_eq!(thousands(1234), "1 234");
        assert_eq!(thousands(1234567), "1 234 567");
    }
}
