//! The records an analysis judged, listed as the web app's "Project
//! Reviews" page lists those the LLM assessed (`/projects/:id/reviews-llm`):
//! filters over a table of articles, each with its status, title, journal,
//! dates, ID, PDF and the AI Classifiers' judgments beside the human
//! reviewers' answers.
//!
//! The list is mock data for now: [`SAMPLE_REVIEWS`] holds 100 articles in
//! the shape of the server's `/api/articles/reviews` rows, and the prompt
//! filter controls of `/api/articlesreviewsfilters`. [`ReviewQuery`] narrows
//! them as the server's review index does, and [`ReviewsView`] shows them a
//! page at a time, the next one added by "Load More", as the web page's
//! cursor pagination does. Its buttons for selected rows don't act yet.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::LazyLock;

use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::select::{SearchableVec, Select, SelectEvent, SelectState};
use gpui_kit::component::{Icon, IndexPath};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde::{Deserialize, Deserializer};

use crate::{icons, theme};

/// Mock reviews: 100 articles about antibiotic stewardship, the topic of
/// the sample prompts, newest first, with three prompts' filter controls.
pub const SAMPLE_REVIEWS: &str = include_str!("sample_reviews.json");

/// The page sizes "Items per page" offers, the first picked at first.
pub const PAGE_LIMITS: [usize; 4] = [50, 100, 200, 500];
/// The judgments a row shows; a "+N" counts the rest.
pub const SHOWN_JUDGMENTS: usize = 3;

/// The table's heading, and what screen readers call the table.
pub const TABLE_LABEL: &str = "Articles with Judgments";
pub const SEARCH_LABEL: &str = "Search title";
pub const FROM_LABEL: &str = "Start Date";
pub const TO_LABEL: &str = "End Date";
pub const PAGE_LIMIT_LABEL: &str = "Items per page:";
pub const LLM_STATUS_LABEL: &str = "LLM status";
pub const DUPLICATES_LABEL: &str = "Covidence duplicates only";
pub const CONFLICTS_LABEL: &str = "Covidence conflicts only";
pub const ANSWER_FILTERS_LABEL: &str = "Prompt answer filters";
pub const SELECT_ALL_LABEL: &str = "Select all rows";
pub const LOAD_MORE_LABEL: &str = "Load More";
pub const ALL_LOADED_LABEL: &str = "All Loaded";

/// The table's columns after the checkboxes', by their headers. The title
/// takes what room is left, at least [`TITLE_MIN_WIDTH`]; the others have
/// these widths.
const COLUMNS: [(&str, Option<Rems>); 8] = [
    ("Status", Some(rems(6.5))),
    ("Title", None),
    ("Journal", Some(rems(10.))),
    ("Article Uploaded", Some(rems(6.25))),
    ("Article Updated", Some(rems(6.25))),
    ("Article ID", Some(rems(6.))),
    ("PDF", Some(rems(9.))),
    ("Judgments", Some(rems(12.))),
];
const CHECKBOX_COLUMN_WIDTH: Rems = rems(2.25);
const TITLE_MIN_WIDTH: Rems = rems(14.);
/// How many lines of a title a row shows.
const TITLE_LINES: usize = 3;
const CHECKBOX_SIZE: Rems = rems(0.875);
/// A judgment's box: "AI" and "H" over the two answers.
const JUDGMENT_WIDTH: Rems = rems(3.25);
/// Zed's `text_ui_xs`, smaller still: the "AI" and "H" over a judgment.
const JUDGMENT_HEADING_SIZE: Rems = rems(0.5625);
/// The filters' inputs, as tall as gpui-component's medium ones.
const CONTROL_HEIGHT: Rems = rems(2.);

// MARK: Data

/// An article as `/api/articles/reviews` returns it, with the fields the
/// table shows.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Article {
    pub id: SharedString,
    pub article_title: Option<SharedString>,
    /// When it was uploaded, such as "2026-10-01T14:22:07.000Z".
    pub article_created_at: Option<SharedString>,
    pub article_updated_at: Option<SharedString>,
    pub journal_title: Option<SharedString>,
    /// Its ID at its source, such as its PubMed ID.
    pub article_id: Option<SharedString>,
    #[serde(default)]
    pub judgments: Vec<Judgment>,
    #[serde(default)]
    pub judged_prompt_ids: Vec<SharedString>,
    pub is_fully_judged: Option<bool>,
    pub has_llm_judgment: Option<bool>,
    /// The full text's PDF: absent when nothing looked for one, and `null`
    /// when none was found.
    #[serde(default, rename = "fullTextPDF", deserialize_with = "present")]
    pub full_text_pdf: Option<Option<SharedString>>,
    pub full_text_fetched_at: Option<SharedString>,
    pub full_text_conversion_status: Option<SharedString>,
    pub source_metadata: Option<SourceMetadata>,
    /// The human reviewers' answers, by prompt id.
    #[serde(default)]
    pub human_answers_by_prompt: HashMap<SharedString, Vec<SharedString>>,
    pub detail_readiness: Option<DetailReadiness>,
    /// The title in lower case, for the search.
    #[serde(skip)]
    search_title: String,
}

/// A field that is there, even as `null`.
fn present<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    deserializer: D,
) -> Result<Option<Option<T>>, D::Error> {
    Option::<T>::deserialize(deserializer).map(Some)
}

/// An AI Classifier's answer to one of its prompts.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Judgment {
    pub id: SharedString,
    pub prompt_id: SharedString,
    pub answered_original: Option<SharedString>,
    #[serde(default)]
    pub answered_original_as_array: Option<Vec<SharedString>>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceMetadata {
    pub covidence: Option<Covidence>,
    #[serde(default)]
    pub full_text_links: Vec<FullTextLink>,
}

/// What a Covidence import says of an article's study.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Covidence {
    pub covidence_ids: Vec<SharedString>,
    pub has_duplicate_study_records: bool,
    pub duplicate_study_record_count: usize,
    pub has_study_decision_conflict: bool,
}

/// Where the full text can be had.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FullTextLink {
    pub site: Option<SharedString>,
    pub availability: Option<SharedString>,
    pub availability_code: Option<SharedString>,
}

impl FullTextLink {
    fn requires_subscription(&self) -> bool {
        self.availability_code.as_deref() == Some("S")
            || self
                .availability
                .as_ref()
                .is_some_and(|availability| availability.to_lowercase().contains("subscription"))
    }
}

/// Whether an article's judgments can be shown yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DetailReadiness {
    Indexing,
    Ready,
    Unavailable,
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

/// How far the LLM has judged an article.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// Every prompt.
    Complete,
    /// Some prompts.
    Partial,
    NotJudged,
    /// The server didn't say.
    Unknown,
}

/// What the PDF column shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pdf {
    /// A PDF, converted to text or not.
    Available { converted: bool },
    /// None was found: when it was looked for, and the site that wants a
    /// subscription for it.
    Missing {
        fetched: Option<String>,
        subscription: Option<SharedString>,
    },
    /// Nothing looked for one.
    Unknown,
}

impl Article {
    /// Its title, or "Untitled".
    pub fn title(&self) -> SharedString {
        self.article_title
            .clone()
            .filter(|title| !title.trim().is_empty())
            .unwrap_or_else(|| "Untitled".into())
    }

    /// The day it was uploaded, such as "2026-10-01".
    pub fn uploaded(&self) -> Option<&str> {
        day(self.article_created_at.as_deref())
    }

    /// The day it was last updated.
    pub fn updated(&self) -> Option<&str> {
        day(self.article_updated_at.as_deref())
    }

    pub fn status(&self) -> Status {
        match self.is_fully_judged {
            None => Status::Unknown,
            Some(true) => Status::Complete,
            Some(false) if self.has_llm_judgment() => Status::Partial,
            Some(false) => Status::NotJudged,
        }
    }

    fn has_llm_judgment(&self) -> bool {
        self.has_llm_judgment
            .unwrap_or(!self.judged_prompt_ids.is_empty())
    }

    pub fn pdf(&self) -> Pdf {
        let pdf = self
            .full_text_pdf
            .clone()
            .flatten()
            .filter(|pdf| !pdf.is_empty());
        if pdf.is_some() {
            let converted = self
                .full_text_conversion_status
                .as_ref()
                .is_some_and(|status| status.trim().eq_ignore_ascii_case("success"));
            return Pdf::Available { converted };
        }
        // "2026-10-01 14:22", in UTC.
        let fetched = self
            .full_text_fetched_at
            .as_deref()
            .filter(|at| at.len() >= 16)
            .map(|at| format!("{} {}", &at[..10], &at[11..16]));
        let subscription = self.source_metadata.as_ref().and_then(|metadata| {
            let link = metadata
                .full_text_links
                .iter()
                .find(|link| link.requires_subscription())?;
            Some(match &link.site {
                Some(site) => format!("Requires subscription ({site})").into(),
                None => "Requires subscription".into(),
            })
        });
        if self.full_text_pdf.is_some() || fetched.is_some() || subscription.is_some() {
            Pdf::Missing {
                fetched,
                subscription,
            }
        } else {
            Pdf::Unknown
        }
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

    /// The AI Classifier's answer to `prompt`.
    pub fn answer(&self, prompt: &str) -> Option<String> {
        self.judgments
            .iter()
            .find(|judgment| judgment.prompt_id.as_ref() == prompt)
            .map(|judgment| normalize(judgment.answered_original.as_deref()))
    }

    /// The human reviewers' answers to `prompt`.
    pub fn human_answers(&self, prompt: &str) -> &[SharedString] {
        self.human_answers_by_prompt
            .get(prompt)
            .map(Vec::as_slice)
            .unwrap_or_default()
    }
}

/// The day of an ISO 8601 time.
fn day(at: Option<&str>) -> Option<&str> {
    at.and_then(|at| at.get(..10))
}

fn normalize(answer: Option<&str>) -> String {
    answer.unwrap_or_default().trim().to_lowercase()
}

/// An answer, short: "Y", "N", "M" or "U" for yes, no, maybe and unsure,
/// else its first letter, "—" for none, and "[x3]" for a list of three.
pub fn answer_label(answer: Option<&str>, as_array: Option<&[SharedString]>) -> String {
    if let Some(items) = as_array.filter(|items| !items.is_empty()) {
        return format!("[x{}]", items.len());
    }
    let trimmed = answer.unwrap_or_default().trim();
    if trimmed.starts_with('[')
        && let Ok(serde_json::Value::Array(items)) = serde_json::from_str(trimmed)
    {
        return format!("[x{}]", items.len());
    }
    match trimmed.to_lowercase().as_str() {
        "yes" => "Y".into(),
        "no" => "N".into(),
        "maybe" => "M".into(),
        "unsure" => "U".into(),
        "" => "—".into(),
        other => other
            .chars()
            .next()
            .into_iter()
            .flat_map(char::to_uppercase)
            .collect(),
    }
}

/// The human reviewers' answers, short: one, "Y x2" when several agree,
/// else each, and "—" for none.
pub fn human_label(answers: &[SharedString]) -> String {
    let labels: Vec<String> = answers
        .iter()
        .map(|answer| answer_label(Some(answer), None))
        .collect();
    let first = labels.first().cloned().unwrap_or_else(|| "—".into());
    if labels.len() <= 1 {
        first
    } else if labels.iter().all(|label| *label == first) {
        format!("{first} x{}", labels.len())
    } else {
        labels.join(", ")
    }
}

/// How a judgment, a status or a badge reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// Agreed, complete, there.
    Success,
    /// Partly agreed or done.
    Warning,
    /// Disagreed.
    Error,
    /// Nothing to compare.
    Neutral,
}

impl Tone {
    /// The AI Classifier's answer beside the human reviewers': agreed by
    /// all, by some or by none, or neutral without both.
    pub fn of_judgment(ai: &str, humans: &[SharedString]) -> Self {
        if ai.is_empty() || humans.is_empty() {
            return Self::Neutral;
        }
        let agreed = humans
            .iter()
            .filter(|human| normalize(Some(human)) == ai)
            .count();
        match agreed {
            0 => Self::Error,
            agreed if agreed == humans.len() => Self::Success,
            _ => Self::Warning,
        }
    }

    fn foreground(self, colors: theme::ThemeColors) -> Hsla {
        match self {
            Self::Success => colors.success,
            Self::Warning => colors.warning,
            Self::Error => colors.error,
            Self::Neutral => colors.text_muted,
        }
    }

    fn background(self, colors: theme::ThemeColors) -> Hsla {
        match self {
            Self::Success => colors.success_background,
            Self::Warning => colors.warning_background,
            Self::Error => colors.error_background,
            Self::Neutral => colors.element_background,
        }
    }

    fn border(self, colors: theme::ThemeColors) -> Hsla {
        match self {
            Self::Neutral => colors.border_variant,
            tone => tone.foreground(colors).opacity(0.4),
        }
    }
}

// MARK: Query

/// Which articles to list by how far the LLM judged them: the web page's
/// "LLM status".
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LlmStatus {
    /// Those it judged on every prompt.
    #[default]
    Complete,
    /// Those it judged on any.
    Both,
    /// Those it judged on some but not all.
    Partial,
}

impl LlmStatus {
    pub const ALL: [Self; 3] = [Self::Complete, Self::Both, Self::Partial];

    pub fn label(self) -> &'static str {
        match self {
            Self::Complete => "Complete",
            Self::Both => "Both",
            Self::Partial => "Only Partial",
        }
    }

    fn admits(self, article: &Article) -> bool {
        let complete = article.is_fully_judged == Some(true);
        let judged = article.has_llm_judgment();
        match self {
            Self::Complete => complete,
            Self::Both => judged,
            Self::Partial => judged && !complete,
        }
    }
}

/// The filters, as the web page's controls set them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReviewQuery {
    /// The title search, as last submitted: every word in it is in the
    /// title.
    pub search: String,
    /// The first and last days the articles were uploaded on, as typed;
    /// each applies once it is a date such as "2026-10-01".
    pub from: String,
    pub to: String,
    pub llm_status: LlmStatus,
    pub duplicates_only: bool,
    pub conflicts_only: bool,
    /// The answers picked for each prompt, by its id: an article's answer
    /// is one of them, for every prompt with any picked.
    pub answers: HashMap<SharedString, BTreeSet<SharedString>>,
    /// How many articles a page holds.
    pub page_limit: usize,
}

impl Default for ReviewQuery {
    fn default() -> Self {
        Self {
            search: String::new(),
            from: String::new(),
            to: String::new(),
            llm_status: LlmStatus::default(),
            duplicates_only: false,
            conflicts_only: false,
            answers: HashMap::new(),
            page_limit: PAGE_LIMITS[0],
        }
    }
}

impl ReviewQuery {
    pub fn matches(&self, article: &Article) -> bool {
        if !self.llm_status.admits(article)
            || (self.duplicates_only && !article.has_duplicates())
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
        let uploaded = article.uploaded();
        if let Some(from) = valid_day(&self.from)
            && uploaded.is_none_or(|day| day < from)
        {
            return false;
        }
        if let Some(to) = valid_day(&self.to)
            && uploaded.is_none_or(|day| day > to)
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

    /// Whether any answers are picked.
    pub fn has_answer_filters(&self) -> bool {
        self.answers.values().any(|picked| !picked.is_empty())
    }

    /// The indices of the articles it keeps, in their order.
    pub fn apply(&self, articles: &[Article]) -> Vec<usize> {
        (0..articles.len())
            .filter(|&ix| self.matches(&articles[ix]))
            .collect()
    }
}

/// `text` trimmed, if it is a date such as "2026-10-01".
fn valid_day(text: &str) -> Option<&str> {
    let text = text.trim();
    let bytes = text.as_bytes();
    let digits = |range: std::ops::Range<usize>| bytes[range].iter().all(u8::is_ascii_digit);
    (bytes.len() == 10
        && digits(0..4)
        && bytes[4] == b'-'
        && digits(5..7)
        && bytes[7] == b'-'
        && digits(8..10))
    .then_some(text)
}

// MARK: View

type LimitSelect = SelectState<SearchableVec<SharedString>>;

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
    from: Entity<InputState>,
    to: Entity<InputState>,
    page_limit: Entity<LimitSelect>,
    _subscriptions: Vec<Subscription>,
}

impl ReviewsView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::with_query(ReviewQuery::default(), window, cx)
    }

    /// The view with `query`'s filters, as a split's clone starts.
    pub fn with_query(query: ReviewQuery, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let reviews = Reviews::sample();
        let input = |placeholder: &'static str, value: &str, window: &mut Window, cx: &mut App| {
            let value = SharedString::from(value.to_string());
            cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder(placeholder)
                    .default_value(value)
            })
        };
        let search = input("Type a title and press Search", &query.search, window, cx);
        let from = input("YYYY-MM-DD", &query.from, window, cx);
        let to = input("YYYY-MM-DD", &query.to, window, cx);
        let limits = PAGE_LIMITS.map(|limit| SharedString::from(limit.to_string()));
        let picked = PAGE_LIMITS
            .iter()
            .position(|&limit| limit == query.page_limit)
            .map(|ix| IndexPath::default().row(ix));
        let page_limit =
            cx.new(|cx| SelectState::new(SearchableVec::new(limits.to_vec()), picked, window, cx));
        let subscriptions = vec![
            // Enter searches, as the Search button does.
            cx.subscribe(&search, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.submit_search(cx);
                }
            }),
            // The dates apply as typed, once they are dates.
            cx.subscribe(&from, |this, from, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    let value = from.read(cx).value().to_string();
                    this.update_query(|query| query.from = value, cx);
                }
            }),
            cx.subscribe(&to, |this, to, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    let value = to.read(cx).value().to_string();
                    this.update_query(|query| query.to = value, cx);
                }
            }),
            cx.subscribe(
                &page_limit,
                |this, _, event: &SelectEvent<SearchableVec<SharedString>>, cx| {
                    let SelectEvent::Confirm(Some(limit)) = event else {
                        return;
                    };
                    if let Ok(limit) = limit.parse() {
                        this.update_query(|query| query.page_limit = limit, cx);
                    }
                },
            ),
        ];
        Self {
            results: query.apply(&reviews.articles),
            reviews,
            query,
            pages: 1,
            selected: HashSet::new(),
            all_matching: false,
            search,
            from,
            to,
            page_limit,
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
        (self.pages * self.query.page_limit).min(self.results.len())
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

    /// The filters' box, in three bands that wrap in a narrow pane: the
    /// title search, the dates and the page size; the LLM status and the
    /// Covidence filters; then the prompts' answers.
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
                        field(SEARCH_LABEL, colors)
                            .flex_1()
                            .child(Input::new(&self.search).aria_label(SEARCH_LABEL)),
                    )
                    .child(
                        button("reviews-search-button", "Search", true, colors)
                            .debug_selector(|| "reviews-search-button".into())
                            .on_click(
                                cx.listener(|this, _: &ClickEvent, _, cx| this.submit_search(cx)),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        field(FROM_LABEL, colors)
                            .w(rems(9.))
                            .child(Input::new(&self.from).aria_label(FROM_LABEL)),
                    )
                    .child(
                        field(TO_LABEL, colors)
                            .w(rems(9.))
                            .child(Input::new(&self.to).aria_label(TO_LABEL)),
                    ),
            )
            .child(
                div()
                    .ml_auto()
                    .flex()
                    .items_center()
                    .gap_2()
                    .h(CONTROL_HEIGHT)
                    .child(div().text_color(colors.text).child(PAGE_LIMIT_LABEL))
                    .child(
                        div()
                            .debug_selector(|| "reviews-page-limit".into())
                            .w(rems(5.5))
                            .child(
                                Select::new(&self.page_limit).accessibility_label(PAGE_LIMIT_LABEL),
                            ),
                    ),
            );
        let status = self.query.llm_status;
        let radios = LlmStatus::ALL.into_iter().enumerate().map(|(ix, option)| {
            radio(
                ElementId::NamedInteger("reviews-llm-status".into(), ix as u64),
                option.label(),
                option == status,
                colors,
            )
            .debug_selector(move || format!("reviews-llm-status-{ix}"))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.update_query(|query| query.llm_status = option, cx)
            }))
        });
        let toggles = band()
            .items_center()
            .border_b_1()
            .child(
                div()
                    .id("reviews-llm-status")
                    .role(Role::RadioGroup)
                    .aria_label(LLM_STATUS_LABEL)
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_4()
                    .child(label(LLM_STATUS_LABEL, colors))
                    .children(radios),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_4()
                    .child(
                        checkbox(
                            "reviews-duplicates",
                            DUPLICATES_LABEL.into(),
                            self.query.duplicates_only.into(),
                            true,
                            colors,
                        )
                        .debug_selector(|| "reviews-duplicates".into())
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _, cx| {
                                this.update_query(|query| query.duplicates_only ^= true, cx)
                            },
                        )),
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
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _, cx| {
                                this.update_query(|query| query.conflicts_only ^= true, cx)
                            },
                        )),
                    ),
            );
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
            .child(toggles)
            .child(answers)
    }

    /// The table's heading: how many articles show of how many, and what
    /// they are.
    fn render_heading(&self, colors: theme::ThemeColors) -> impl IntoElement + use<> {
        let total = self.results.len();
        let count = match total {
            0 => "0".to_string(),
            total => format!("Showing 1-{} of {}", self.shown(), thousands(total)),
        };
        let filtered = self
            .query
            .has_answer_filters()
            .then_some(" (with filters applied)");
        div()
            .debug_selector(|| "reviews-heading".into())
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .flex()
                    .gap_1()
                    .text_color(colors.text)
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(TABLE_LABEL))
                    .child(
                        div()
                            .debug_selector(|| "reviews-count".into())
                            .child(format!("({count})")),
                    ),
            )
            .child(
                div()
                    .text_size(theme::TEXT_UI_SM_SIZE)
                    .text_color(colors.text_muted)
                    .child(format!(
                        "Showing articles that have been judged by at least one prompt in this project{}",
                        filtered.unwrap_or_default()
                    )),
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
                    true,
                    colors,
                ))
                .child(button(
                    SharedString::from(format!("reviews-{place}-pdfs")),
                    "Download PDFs for selected",
                    true,
                    colors,
                ))
        });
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
            .child(
                button(
                    SharedString::from(format!("reviews-{place}-load-more")),
                    if more {
                        LOAD_MORE_LABEL
                    } else {
                        ALL_LOADED_LABEL
                    },
                    more,
                    colors,
                )
                .debug_selector(move || format!("reviews-{place}-load-more"))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.load_more(cx))),
            )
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
        let muted = |text: &'static str| div().text_color(colors.text_disabled).child(text);
        let text_or_dash = |text: Option<SharedString>| match text {
            Some(text) => div().truncate().child(text).into_any_element(),
            None => muted("—").into_any_element(),
        };
        let day = |day: Option<&str>| match day {
            Some(day) => div().child(SharedString::from(day.to_string())),
            None => muted("No date"),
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
        // Badges keep to their text in flex cells.
        let status = next().flex().child(match article.status() {
            Status::Complete => badge("Complete", Tone::Success, colors).into_any_element(),
            Status::Partial => badge("Partial", Tone::Warning, colors).into_any_element(),
            Status::NotJudged => badge("Not judged", Tone::Neutral, colors).into_any_element(),
            Status::Unknown => muted("—").into_any_element(),
        });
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
                            .map(|(label, tone)| badge(label, tone, colors).rounded_full().px_2()),
                    ),
                )
            });
        let journal = next().child(text_or_dash(article.journal_title.clone()));
        let uploaded = next().whitespace_nowrap().child(day(article.uploaded()));
        let updated = next().whitespace_nowrap().child(day(article.updated()));
        let article_id = next().child(text_or_dash(article.article_id.clone()));
        let pdf = next().flex().child(render_pdf(article.pdf(), colors));
        let judgments = next().flex().child(self.render_judgments(article, colors));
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
            .child(status)
            .child(title_cell)
            .child(journal)
            .child(uploaded)
            .child(updated)
            .child(article_id)
            .child(pdf)
            .child(judgments)
    }

    /// The first [`SHOWN_JUDGMENTS`] judgments, each the AI Classifier's
    /// answer beside the human reviewers', coloured by how far they agree,
    /// and how many more; or that they are still indexing.
    fn render_judgments(&self, article: &Article, colors: theme::ThemeColors) -> AnyElement {
        match article.detail_readiness {
            Some(DetailReadiness::Indexing) => {
                return badge("Details indexing", Tone::Warning, colors).into_any_element();
            }
            Some(DetailReadiness::Unavailable) => {
                return badge("Details unavailable", Tone::Neutral, colors).into_any_element();
            }
            _ => {}
        }
        let more = article.judgments.len().saturating_sub(SHOWN_JUDGMENTS);
        let judgments = article
            .judgments
            .iter()
            .take(SHOWN_JUDGMENTS)
            .map(|judgment| {
                let humans = article.human_answers(&judgment.prompt_id);
                let ai = normalize(judgment.answered_original.as_deref());
                let tone = Tone::of_judgment(&ai, humans);
                let prompt = self
                    .reviews
                    .prompts
                    .iter()
                    .find(|prompt| prompt.prompt_id == judgment.prompt_id)
                    .map(|prompt| prompt.label.clone())
                    .unwrap_or_else(|| "Prompt".into());
                let human_text = match humans {
                    [] => "—".to_string(),
                    humans => humans.join(", "),
                };
                let ai_text = judgment
                    .answered_original
                    .clone()
                    .unwrap_or_else(|| "—".into());
                let half = |text: String| {
                    div()
                        .flex_1()
                        .flex()
                        .justify_center()
                        .whitespace_nowrap()
                        .child(text)
                };
                div()
                    .id(SharedString::from(format!(
                        "{}-{}",
                        article.id, judgment.id
                    )))
                    .aria_label(format!("{prompt}: AI {ai_text}, Human {human_text}"))
                    .tooltip(move |window, cx| {
                        gpui_kit::component::tooltip::Tooltip::new(format!(
                            "{prompt}. AI: {ai_text} • Human: {human_text}"
                        ))
                        .build(window, cx)
                    })
                    .flex()
                    .flex_col()
                    .min_w(JUDGMENT_WIDTH)
                    .child(
                        div()
                            .flex()
                            .py_0p5()
                            .text_size(JUDGMENT_HEADING_SIZE)
                            .text_color(colors.text_muted)
                            .child(half("AI".into()))
                            .child(half("H".into())),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_1()
                            .px_1()
                            .py_0p5()
                            .rounded(rems(0.25))
                            .border_1()
                            .border_color(tone.border(colors))
                            .bg(tone.background(colors))
                            .text_size(theme::TEXT_UI_SM_SIZE)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(match tone {
                                Tone::Neutral => colors.text,
                                tone => tone.foreground(colors),
                            })
                            .child(half(answer_label(
                                judgment.answered_original.as_deref(),
                                judgment.answered_original_as_array.as_deref(),
                            )))
                            .child(half(human_label(humans))),
                    )
            });
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_wrap()
            .items_end()
            .gap_1p5()
            .children(judgments)
            .when(more > 0, |row| {
                row.child(
                    div()
                        .pb_0p5()
                        .text_size(theme::TEXT_UI_SM_SIZE)
                        .text_color(colors.text_muted)
                        .child(format!("+{more}")),
                )
            })
            .into_any_element()
    }

    /// What shows when the query keeps nothing.
    fn render_empty(&self, colors: theme::ThemeColors) -> impl IntoElement + use<> {
        let (title, text) = if self.query.has_answer_filters() {
            (
                "No articles found for these filters",
                "Try clearing one or more prompt filters or widening the date range.",
            )
        } else {
            (
                "No articles found with judgments",
                "No articles in this project have matching LLM judgments yet.",
            )
        };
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
                    .child(title),
            )
            .child(
                div()
                    .text_size(theme::TEXT_UI_SM_SIZE)
                    .text_color(colors.text_muted)
                    .child(text),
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

/// The PDF column: a badge for a PDF, or for none with when it was looked
/// for and the site that wants a subscription, or a dash.
fn render_pdf(pdf: Pdf, colors: theme::ThemeColors) -> AnyElement {
    let small = |text: String, color: Hsla| {
        div()
            .text_size(theme::TEXT_UI_XS_SIZE)
            .text_color(color)
            .child(text)
    };
    match pdf {
        Pdf::Available { converted } => badge(
            if converted { "PDF Converted" } else { "PDF" },
            Tone::Success,
            colors,
        )
        .into_any_element(),
        Pdf::Missing {
            fetched,
            subscription,
        } => {
            let tone = if fetched.is_some() {
                Tone::Warning
            } else {
                Tone::Neutral
            };
            div()
                .flex()
                .flex_col()
                .items_start()
                .gap_1()
                .child(badge("No PDF", tone, colors))
                .children(fetched.map(|at| small(format!("Fetched: {at}"), colors.text_muted)))
                .children(subscription.map(|text| small(text.to_string(), colors.warning)))
                .into_any_element()
        }
        Pdf::Unknown => div()
            .text_color(colors.text_disabled)
            .child("—")
            .into_any_element(),
    }
}

/// A table cell `width` wide, or for the title, what is left.
fn cell(id: ElementId, width: Option<Rems>) -> Stateful<Div> {
    div().id(id).px_3().min_w_0().map(|cell| match width {
        Some(width) => cell.w(width).flex_none(),
        None => cell.flex_1().min_w(TITLE_MIN_WIDTH),
    })
}

/// A small label in a tinted box.
fn badge(label: impl Into<SharedString>, tone: Tone, colors: theme::ThemeColors) -> Div {
    div()
        .flex_none()
        .px_1p5()
        .py(rems(0.0625))
        .rounded(rems(0.25))
        .bg(tone.background(colors))
        .text_size(theme::TEXT_UI_SM_SIZE)
        .text_color(tone.foreground(colors))
        .whitespace_nowrap()
        .child(label.into())
}

/// A filter's name over its control, which the caller adds.
fn field(name: &'static str, colors: theme::ThemeColors) -> Div {
    div().flex().flex_col().gap_1().child(label(name, colors))
}

/// A filter's or a group of filters' name.
fn label(text: &'static str, colors: theme::ThemeColors) -> Div {
    div()
        .text_size(theme::TEXT_UI_SM_SIZE)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(colors.text_muted)
        .child(text)
}

/// A button as tall as the filters' inputs, holding `label`, dimmed and
/// inert unless `enabled`. The caller adds what a click does.
fn button(
    id: impl Into<ElementId>,
    label: &'static str,
    enabled: bool,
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
        .map(|button| {
            if enabled {
                button
                    .focusable()
                    .text_color(colors.text)
                    .cursor_pointer()
                    .hover(|style| style.bg(colors.element_hover))
                    .active(|style| style.bg(colors.element_active))
                    .focus_visible(|style| style.border_color(colors.border_focused))
            } else {
                button.text_color(colors.text_disabled)
            }
        })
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

/// A radio button, its dot in the accent colour while picked, with `label`
/// after it. The caller adds what a click does.
fn radio(
    id: impl Into<ElementId>,
    label: &'static str,
    picked: bool,
    colors: theme::ThemeColors,
) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::RadioButton)
        .aria_label(label)
        .aria_toggled(picked.into())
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
                .rounded_full()
                .border_1()
                .border_color(if picked {
                    colors.switch_on_background
                } else {
                    colors.border
                })
                .bg(colors.element_background)
                .when(picked, |radio| {
                    radio.child(
                        div()
                            .size(rems(0.4375))
                            .rounded_full()
                            .bg(colors.switch_on_background),
                    )
                }),
        )
        .child(label)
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

    use super::{
        Article, LlmStatus, Pdf, ReviewQuery, Reviews, Status, Tone, answer_label, human_label,
        thousands,
    };

    fn sample() -> &'static Reviews {
        Reviews::sample()
    }

    fn count(query: &ReviewQuery) -> usize {
        query.apply(&sample().articles).len()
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
            assert!(article.judgments.len() <= reviews.prompts.len());
            assert_eq!(
                article.status() == Status::Complete,
                article.judgments.len() == reviews.prompts.len()
            );
        }
        // Newest first.
        let updated: Vec<_> = reviews.articles.iter().map(Article::updated).collect();
        assert!(updated.windows(2).all(|pair| pair[0] >= pair[1]));
    }

    #[test]
    fn the_llm_status_keeps_complete_partial_or_both() {
        let mut query = ReviewQuery::default();
        assert_eq!(count(&query), 74);
        query.llm_status = LlmStatus::Partial;
        assert_eq!(count(&query), 26);
        query.llm_status = LlmStatus::Both;
        assert_eq!(count(&query), 100);
    }

    #[test]
    fn the_search_wants_every_word_in_the_title() {
        let mut query = ReviewQuery {
            llm_status: LlmStatus::Both,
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
    fn the_dates_apply_once_they_are_dates() {
        let mut query = ReviewQuery {
            llm_status: LlmStatus::Both,
            from: "2026-09".into(),
            ..Default::default()
        };
        assert_eq!(count(&query), 100);
        query.from = "2026-09-01".into();
        let since = query.apply(&sample().articles);
        assert!(!since.is_empty() && since.len() < 100);
        assert!(since.iter().all(|&ix| {
            sample().articles[ix]
                .uploaded()
                .is_some_and(|day| day >= "2026-09-01")
        }));
        query.to = " 2026-09-15 ".into();
        let between = count(&query);
        assert!(between < since.len());
        query.to = "2026-08-31".into();
        assert_eq!(count(&query), 0);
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
        assert!(0 < yes && yes < yes_or_no && yes_or_no < 74);
        pick(&mut query, 1, "yes");
        assert!(count(&query) < yes_or_no);
        assert!(query.has_answer_filters());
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
            llm_status: LlmStatus::Both,
            duplicates_only: true,
            ..Default::default()
        };
        let duplicates = count(&query);
        assert!(duplicates > 0);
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
    fn answers_shorten_as_the_web_page_shortens_them() {
        assert_eq!(answer_label(Some(" Yes "), None), "Y");
        assert_eq!(answer_label(Some("no"), None), "N");
        assert_eq!(answer_label(Some("maybe"), None), "M");
        assert_eq!(answer_label(Some("unsure"), None), "U");
        assert_eq!(answer_label(Some("randomised"), None), "R");
        assert_eq!(answer_label(None, None), "—");
        assert_eq!(answer_label(Some(r#"["a", "b", "c"]"#), None), "[x3]");
        assert_eq!(
            answer_label(Some("yes"), Some(&["a".into(), "b".into()])),
            "[x2]"
        );
        assert_eq!(human_label(&[]), "—");
        assert_eq!(human_label(&["yes".into()]), "Y");
        assert_eq!(human_label(&["yes".into(), "Yes".into()]), "Y x2");
        assert_eq!(human_label(&["yes".into(), "no".into()]), "Y, N");
    }

    #[test]
    fn a_judgment_reads_as_agreed_by_all_some_or_none() {
        assert_eq!(Tone::of_judgment("yes", &[]), Tone::Neutral);
        assert_eq!(Tone::of_judgment("", &["yes".into()]), Tone::Neutral);
        assert_eq!(Tone::of_judgment("yes", &["Yes".into()]), Tone::Success);
        assert_eq!(
            Tone::of_judgment("yes", &["yes".into(), "no".into()]),
            Tone::Warning
        );
        assert_eq!(Tone::of_judgment("yes", &["no".into()]), Tone::Error);
    }

    #[test]
    fn the_pdf_column_tells_a_pdf_from_none_found_and_none_looked_for() {
        let pdfs: Vec<Pdf> = sample().articles.iter().map(Article::pdf).collect();
        assert!(pdfs.contains(&Pdf::Available { converted: true }));
        assert!(pdfs.contains(&Pdf::Available { converted: false }));
        assert!(pdfs.contains(&Pdf::Unknown));
        assert!(pdfs.iter().any(|pdf| matches!(
            pdf,
            Pdf::Missing { fetched: Some(at), subscription: None } if at.len() == 16
        )));
        assert!(pdfs.iter().any(|pdf| matches!(
            pdf,
            Pdf::Missing { fetched: None, subscription: Some(site) }
                if site.starts_with("Requires subscription (")
        )));
    }

    #[test]
    fn counts_part_their_thousands_with_spaces() {
        assert_eq!(thousands(0), "0");
        assert_eq!(thousands(74), "74");
        assert_eq!(thousands(1234), "1 234");
        assert_eq!(thousands(1234567), "1 234 567");
    }
}
