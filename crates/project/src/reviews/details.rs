//! What an article's page shows of it, after the web app's review detail
//! (`/api/projectsreview`, shown at `/projects/:id/reviews-llm/:articleId`):
//! its authors, abstract and metadata, the LLM's judgments with their
//! explanations and quotes, the human reviewers' answers, and the other
//! records of its study that Covidence holds.
//!
//! The details are a copy for now: [`SAMPLE_ARTICLES`] holds the server's
//! details of each article in [`super::SAMPLE_REVIEWS`], with the prompts
//! the judgments answer listed once instead of in each judgment. They are
//! parsed the first time a page asks for them.

use std::collections::HashMap;
use std::sync::LazyLock;

use gpui_kit::SharedString;
use serde::Deserialize;

/// The details of the sample's articles, from the local server's project
/// that judged them (see [`super::SAMPLE_REVIEWS`]).
pub const SAMPLE_ARTICLES: &str = include_str!("sample_articles.json");

#[derive(Deserialize)]
struct SampleArticles {
    prompts: Vec<Prompt>,
    articles: Vec<ArticleDetails>,
}

/// The sample's details and prompts, by id.
struct Sample {
    articles: HashMap<SharedString, ArticleDetails>,
    prompts: HashMap<SharedString, Prompt>,
}

static SAMPLE: LazyLock<Sample> = LazyLock::new(|| {
    let SampleArticles { prompts, articles } =
        serde_json::from_str(SAMPLE_ARTICLES).expect("the sample articles parse");
    Sample {
        articles: articles
            .into_iter()
            .map(|article| (article.id.clone(), article))
            .collect(),
        prompts: prompts
            .into_iter()
            .map(|prompt| (prompt.id.clone(), prompt))
            .collect(),
    }
});

/// A prompt a judgment answers.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Prompt {
    pub id: SharedString,
    pub prompt_heading: Option<SharedString>,
    pub original_text: SharedString,
}

impl Prompt {
    /// The sample's prompt `id`.
    pub fn sample(id: &str) -> Option<&'static Prompt> {
        SAMPLE.prompts.get(id)
    }
}

/// A line of the metadata the model was sent, such as the journal.
#[derive(Clone, Debug, Deserialize)]
pub struct MetadataLine {
    pub label: SharedString,
    pub value: SharedString,
}

/// An article as its page shows it.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArticleDetails {
    pub id: SharedString,
    pub article_title: Option<SharedString>,
    #[serde(default)]
    pub article_authors: Vec<SharedString>,
    /// Its abstract.
    pub article_summary: Option<SharedString>,
    /// The id its source gave it, such as a Covidence record's.
    pub article_id: Option<SharedString>,
    pub url: Option<SharedString>,
    #[serde(default)]
    pub article_metadata: Vec<MetadataLine>,
    /// "summary" when the human reviewers made one decision on the whole
    /// article, which [`Self::human_summary_answer`] holds, or "prompt"
    /// when they answered each prompt, as [`Self::human_answers_by_prompt`]
    /// holds.
    pub human_judgment_mode: Option<SharedString>,
    pub human_summary_answer: Option<SharedString>,
    /// The include decision the LLM's judgments add up to.
    pub llm_summary_answer: Option<SharedString>,
    #[serde(default)]
    pub human_answers_by_prompt: HashMap<SharedString, Vec<HumanAnswer>>,
    #[serde(default)]
    pub judgments: Vec<Judgment>,
    #[serde(default)]
    pub human_assessments_by_user: Vec<HumanAssessments>,
    /// The records Covidence holds of its study, its own among them.
    #[serde(default)]
    pub covidence_related_records: Vec<RelatedRecord>,
    /// Whether it holds more than those.
    #[serde(default)]
    pub covidence_related_records_overflow: bool,
}

impl ArticleDetails {
    /// The sample's details of the article `id`.
    pub fn sample(id: &str) -> Option<&'static ArticleDetails> {
        SAMPLE.articles.get(id)
    }

    /// Whether the human reviewers made one decision on the whole article.
    pub fn human_summary_mode(&self) -> bool {
        self.human_judgment_mode.as_deref() == Some("summary")
    }

    /// The human reviewers' answers to the prompt of `judgment`, unless
    /// they made one decision on the whole article.
    pub fn human_answers(&self, judgment: &Judgment) -> &[HumanAnswer] {
        match self.human_answers_by_prompt.get(&judgment.prompt_id) {
            Some(answers) if !self.human_summary_mode() => answers,
            _ => &[],
        }
    }
}

/// A human reviewer's answer to a prompt.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HumanAnswer {
    pub user_name: SharedString,
    pub answer: SharedString,
}

/// The LLM's answer to a prompt, and how it came to it.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Judgment {
    pub id: SharedString,
    pub prompt_id: SharedString,
    pub answered_original: Option<SharedString>,
    pub answered_original_as_array: Vec<SharedString>,
    pub explanation: Option<SharedString>,
    /// What it quoted from the article for its answer.
    pub quotes: Vec<SharedString>,
    pub model_name: Option<SharedString>,
    pub model_provider: Option<SharedString>,
    pub model_version: Option<SharedString>,
    pub model_thinking: Option<SharedString>,
    /// What of the article the model was sent.
    pub use_title: Option<bool>,
    pub use_abstract: Option<bool>,
    pub use_fulltext: Option<bool>,
    pub use_fulltext_no_images: Option<bool>,
    pub use_metadata: Option<bool>,
    pub chunking_strategy: Option<SharedString>,
    pub full_text_mode: Option<SharedString>,
    pub chunk_count: Option<u32>,
    pub chunk_plan_hash: Option<SharedString>,
}

/// What the article's content a judgment's model was sent, as its badges
/// read: each with whether it was sent.
pub type ContentFlags = Vec<(&'static str, bool)>;

impl Judgment {
    /// The prompt it answers.
    pub fn prompt(&self) -> Option<&'static Prompt> {
        Prompt::sample(&self.prompt_id)
    }

    /// Its answer in capitals, or its answers, comma-separated.
    pub fn answer_label(&self) -> String {
        if self.answered_original_as_array.is_empty() {
            return self
                .answered_original
                .as_deref()
                .unwrap_or_default()
                .to_uppercase();
        }
        self.answered_original_as_array
            .iter()
            .map(|answer| answer.to_uppercase())
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// Its model's name, with how hard it thought where its provider says,
    /// as "GPT 5.5 (thinking: xhigh)".
    pub fn model_label(&self) -> Option<String> {
        let name = trimmed(self.model_name.as_deref())?;
        let name = strip_thinking(name);
        let provider = self
            .model_provider
            .as_deref()
            .unwrap_or_default()
            .trim()
            .to_lowercase();
        let thinking = trimmed(self.model_thinking.as_deref()).or_else(|| {
            matches!(provider.as_str(), "anthropic" | "codex")
                .then(|| trimmed(self.model_version.as_deref()))
                .flatten()
        });
        Some(match thinking {
            Some(thinking) => format!("{name} (thinking: {thinking})"),
            None => name.to_string(),
        })
    }

    /// How hard its model thought: what it was told to, else its version,
    /// "auto" for Codex without one.
    pub fn thinking_level(&self) -> String {
        let provider = self
            .model_provider
            .as_deref()
            .unwrap_or_default()
            .trim()
            .to_lowercase();
        let version = trimmed(self.model_version.as_deref());
        match (trimmed(self.model_thinking.as_deref()), version) {
            (Some(thinking), _) => thinking.into(),
            (None, Some(version)) => version.into(),
            (None, None) if provider == "codex" => "auto".into(),
            (None, None) if !provider.is_empty() => "n/a".into(),
            (None, None) => "unknown".into(),
        }
    }

    /// Whether the full text was sent in parts.
    pub fn chunking(&self) -> String {
        match self.full_text_mode.as_deref() {
            Some("chunked") => {
                let parts = self
                    .chunk_count
                    .map_or_else(|| "?".to_string(), |count| count.to_string());
                let plan = self.chunk_plan_hash.as_deref().unwrap_or_default();
                let plan: String = plan.chars().take(8).collect();
                format!("yes (full text in {parts} parts, plan {plan})")
            }
            Some("single") => "no (full text in one request)".into(),
            _ => match trimmed(self.chunking_strategy.as_deref()) {
                Some(strategy) => format!("yes ({strategy})"),
                None => "no".into(),
            },
        }
    }

    /// What of the article its model was sent, if it says.
    pub fn content(&self) -> Option<ContentFlags> {
        let flags = [
            self.use_title,
            self.use_abstract,
            self.use_fulltext,
            self.use_fulltext_no_images,
            self.use_metadata,
        ];
        if flags.iter().all(Option::is_none) {
            return None;
        }
        let full_text = if self.use_fulltext_no_images == Some(true) {
            ("Full text, no images", true)
        } else {
            ("Full text", self.use_fulltext == Some(true))
        };
        let mut content = vec![
            ("Title", self.use_title == Some(true)),
            ("Abstract", self.use_abstract == Some(true)),
            full_text,
        ];
        if let Some(metadata) = self.use_metadata {
            content.push(("Metadata", metadata));
        }
        Some(content)
    }

    /// How its answer stands with `humans`'.
    pub fn agreement(&self, humans: &[HumanAnswer]) -> Agreement {
        if humans.is_empty() {
            return Agreement::NoHumans;
        }
        let llm = normalized(self.answered_original.as_deref());
        let agreeing = humans
            .iter()
            .filter(|human| normalized(Some(&human.answer)) == llm)
            .count();
        match agreeing {
            0 => Agreement::None,
            agreeing if agreeing == humans.len() => Agreement::All,
            _ => Agreement::Some,
        }
    }
}

/// How the LLM's answer to a prompt stands with the human reviewers'.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Agreement {
    NoHumans,
    All,
    Some,
    None,
}

/// How the LLM's and the human reviewers' decisions on the whole article
/// stand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SummaryAgreement {
    /// One of them has made none.
    Unknown,
    Agree,
    /// They differ, and one of them is "maybe".
    Maybe,
    Disagree,
}

impl SummaryAgreement {
    pub fn of(llm: Option<&str>, human: Option<&str>) -> Self {
        let (llm, human) = (normalized(llm), normalized(human));
        if llm.is_empty() || human.is_empty() {
            Self::Unknown
        } else if llm == human {
            Self::Agree
        } else if llm == "maybe" || human == "maybe" {
            Self::Maybe
        } else {
            Self::Disagree
        }
    }
}

/// A decision as the summary box shows it: "Yes", "No", "Maybe",
/// "Unsure", another capitalised, or "-" for none.
pub fn summary_answer_label(answer: Option<&str>) -> String {
    let answer = normalized(answer);
    let mut chars = answer.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => "-".into(),
    }
}

/// A human reviewer's answers, as their card shows them.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HumanAssessments {
    pub user_name: SharedString,
    pub judgments: Vec<HumanJudgment>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct HumanJudgment {
    pub id: SharedString,
    pub prompt: PromptText,
    pub answer: Option<SharedString>,
    pub comment: Option<SharedString>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PromptText {
    pub original_text: SharedString,
}

/// A record Covidence holds of the article's study.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RelatedRecord {
    pub id: SharedString,
    pub article_title: SharedString,
    pub article_external_id: Option<SharedString>,
    pub article_url: Option<SharedString>,
    pub covidence_ids: Vec<SharedString>,
    pub reference_ids: Vec<SharedString>,
    /// The screening stages it is in, by Covidence's names for them.
    pub stage_membership: HashMap<String, bool>,
    /// Whether it is the article's own.
    pub is_current_record: bool,
    pub is_seeded_human_judgment_answered: bool,
    pub seeded_human_judgment_answer: Option<SharedString>,
    pub has_study_decision_conflict: bool,
}

impl RelatedRecord {
    /// Its id at its source, else its own.
    pub fn external_id(&self) -> SharedString {
        self.article_external_id
            .clone()
            .unwrap_or_else(|| self.id.clone())
    }

    /// The stages it is in, as the web page names them, in its order.
    pub fn stage_labels(&self) -> Vec<&'static str> {
        [
            ("irrelevant", "Irrelevant"),
            ("full_text", "Select"),
            ("excluded", "Excluded"),
            ("included", "Included"),
            ("all", "Screen"),
        ]
        .into_iter()
        .filter(|(stage, _)| self.stage_membership.get(*stage) == Some(&true))
        .map(|(_, label)| label)
        .collect()
    }

    /// The decision Covidence's reviewers made on it, as its badge reads.
    pub fn answer_label(&self) -> &'static str {
        if !self.is_seeded_human_judgment_answered {
            "Unanswered"
        } else if self.seeded_human_judgment_answer.as_deref() == Some("yes") {
            "Seeded yes"
        } else {
            "Seeded no"
        }
    }
}

fn trimmed(text: Option<&str>) -> Option<&str> {
    text.map(str::trim).filter(|text| !text.is_empty())
}

fn normalized(answer: Option<&str>) -> String {
    answer.unwrap_or_default().trim().to_lowercase()
}

/// `name` without a "(thinking: …)" at its end.
fn strip_thinking(name: &str) -> &str {
    let lower = name.to_lowercase();
    match lower.rfind("(thinking:") {
        Some(at) if name.ends_with(')') => name[..at].trim_end(),
        _ => name,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reviews::Reviews;

    fn judgment(answer: &str) -> Judgment {
        Judgment {
            answered_original: Some(answer.to_string().into()),
            ..Judgment::default()
        }
    }

    fn humans(answers: &[&str]) -> Vec<HumanAnswer> {
        answers
            .iter()
            .map(|answer| HumanAnswer {
                user_name: "a".into(),
                answer: answer.to_string().into(),
            })
            .collect()
    }

    #[test]
    fn every_sample_article_has_its_details_and_their_prompts() {
        for article in &Reviews::sample().articles {
            let details = ArticleDetails::sample(&article.id).expect("its details");
            assert_eq!(details.article_title, article.article_title);
            assert!(!details.judgments.is_empty(), "{}", article.id);
            for judgment in &details.judgments {
                assert!(judgment.prompt().is_some(), "{}", judgment.prompt_id);
            }
        }
        assert!(ArticleDetails::sample("nope").is_none());
    }

    #[test]
    fn an_answer_agrees_with_all_some_or_none_of_the_humans() {
        let yes = judgment("Yes ");
        assert_eq!(yes.agreement(&[]), Agreement::NoHumans);
        assert_eq!(yes.agreement(&humans(&["yes", "YES"])), Agreement::All);
        assert_eq!(yes.agreement(&humans(&["yes", "no"])), Agreement::Some);
        assert_eq!(yes.agreement(&humans(&["no"])), Agreement::None);
        assert_eq!(yes.answer_label(), "YES ");
        let both = Judgment {
            answered_original_as_array: vec!["yes".into(), "maybe".into()],
            ..judgment("yes")
        };
        assert_eq!(both.answer_label(), "YES, MAYBE");
    }

    #[test]
    fn the_summary_box_tells_agreement_from_maybe_and_disagreement() {
        use SummaryAgreement::*;
        assert_eq!(SummaryAgreement::of(Some("yes"), Some("Yes")), Agree);
        assert_eq!(SummaryAgreement::of(Some("maybe"), Some("no")), Maybe);
        assert_eq!(SummaryAgreement::of(Some("yes"), Some("no")), Disagree);
        assert_eq!(SummaryAgreement::of(None, Some("no")), Unknown);
        assert_eq!(summary_answer_label(Some(" no")), "No");
        assert_eq!(summary_answer_label(Some("unsure")), "Unsure");
        assert_eq!(summary_answer_label(None), "-");
    }

    #[test]
    fn a_judgment_names_its_model_thinking_and_chunking() {
        let claude = Judgment {
            model_name: Some("Claude Opus 5.5 (effort: high)".into()),
            model_provider: Some("claude-code".into()),
            model_version: Some("high".into()),
            ..Judgment::default()
        };
        assert_eq!(
            claude.model_label().as_deref(),
            Some("Claude Opus 5.5 (effort: high)")
        );
        assert_eq!(claude.thinking_level(), "high");
        assert_eq!(claude.chunking(), "no");
        let codex = Judgment {
            model_name: Some("GPT 5.5 (thinking: low)".into()),
            model_provider: Some("Codex".into()),
            model_version: Some("xhigh".into()),
            full_text_mode: Some("chunked".into()),
            chunk_count: Some(3),
            chunk_plan_hash: Some("0123456789".into()),
            ..Judgment::default()
        };
        assert_eq!(
            codex.model_label().as_deref(),
            Some("GPT 5.5 (thinking: xhigh)")
        );
        assert_eq!(
            codex.chunking(),
            "yes (full text in 3 parts, plan 01234567)"
        );
        let bare = Judgment {
            model_provider: Some("codex".into()),
            ..Judgment::default()
        };
        assert_eq!(bare.thinking_level(), "auto");
        assert_eq!(bare.model_label(), None);
        assert_eq!(bare.content(), None);
        let sent = Judgment {
            use_title: Some(true),
            use_abstract: Some(true),
            use_fulltext: Some(false),
            ..Judgment::default()
        };
        assert_eq!(
            sent.content(),
            Some(vec![
                ("Title", true),
                ("Abstract", true),
                ("Full text", false)
            ])
        );
    }

    #[test]
    fn a_related_record_names_its_stages_and_decision() {
        let record = RelatedRecord {
            stage_membership: [("full_text", true), ("all", true), ("excluded", false)]
                .into_iter()
                .map(|(stage, on)| (stage.to_string(), on))
                .collect(),
            is_seeded_human_judgment_answered: true,
            seeded_human_judgment_answer: Some("yes".into()),
            ..RelatedRecord::default()
        };
        assert_eq!(record.stage_labels(), ["Select", "Screen"]);
        assert_eq!(record.answer_label(), "Seeded yes");
        assert_eq!(RelatedRecord::default().answer_label(), "Unanswered");
        assert_eq!(RelatedRecord::default().external_id(), "");
    }
}
