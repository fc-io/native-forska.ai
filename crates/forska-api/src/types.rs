//! Wire types for the forska.ai review API.
//!
//! Every struct is lenient (`#[serde(default)]`): the server leaves out
//! `undefined` fields, placeholder judgments carry only a few keys, and some
//! DuckDB values arrive as strings. Unknown keys are ignored.

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Deserializer};
use serde_json::Value;

#[derive(Debug, Clone, Default, Deserialize)]
pub(crate) struct DataEnvelope<T> {
    pub data: T,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub human_judgment_mode: Option<String>,
    pub model_name: Option<String>,
    pub archived: bool,
}

/// `POST /api/projectsreviewswarnings`. Only the readiness fields are typed;
/// the rest of the payload is kept as raw JSON.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ReviewsWarnings {
    pub indexing: Indexing,
    #[serde(deserialize_with = "lenient_u64")]
    pub enabled_prompt_count: Option<u64>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Indexing {
    pub status: Option<String>,
    pub progress_state: Option<String>,
    pub serving: Serving,
    pub coverage: Option<Coverage>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Serving {
    pub readable: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Coverage {
    #[serde(deserialize_with = "lenient_u64")]
    pub total_article_count: Option<u64>,
    #[serde(deserialize_with = "lenient_u64")]
    pub row_ready_article_count: Option<u64>,
    #[serde(deserialize_with = "lenient_u64")]
    pub detail_ready_article_count: Option<u64>,
}

impl ReviewsWarnings {
    /// Rows may be requested once the review index is readable.
    pub fn is_readable(&self) -> bool {
        self.indexing.serving.readable
    }

    /// Whether the index is still being built or refreshed, so rows and
    /// counts should be polled.
    pub fn is_refreshing(&self) -> bool {
        matches!(
            self.indexing.progress_state.as_deref(),
            Some("processing" | "queued" | "stalled")
        ) || matches!(
            self.indexing.status.as_deref(),
            Some("refreshing" | "stale")
        )
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LlmStatus {
    #[default]
    Complete,
    Both,
    Partial,
}

impl LlmStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            LlmStatus::Complete => "complete",
            LlmStatus::Both => "both",
            LlmStatus::Partial => "partial",
        }
    }
}

/// The filters of the "Assessed by LLM" list.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ListQuery {
    pub project_id: String,
    pub limit: u32,
    pub search: Option<String>,
    pub llm_status: LlmStatus,
    pub duplicates_only: bool,
    pub conflicts_only: bool,
    /// `YYYY-MM-DD`, inclusive.
    pub from: Option<String>,
    pub to: Option<String>,
    /// Prompt id → selected filter option values.
    pub prompts: BTreeMap<String, Vec<String>>,
}

impl ListQuery {
    pub fn new(project_id: impl Into<String>) -> Self {
        Self {
            project_id: project_id.into(),
            limit: 200,
            ..Default::default()
        }
    }

    pub fn has_filters(&self) -> bool {
        self.search.is_some()
            || self.duplicates_only
            || self.conflicts_only
            || self.from.is_some()
            || self.to.is_some()
            || self.prompts.values().any(|values| !values.is_empty())
    }

    /// The request body shared by `/api/articlesreviews` and
    /// `/api/articlesreviewscount`. Optional fields are left out rather than
    /// sent as `null`, which the server rejects with 422.
    pub(crate) fn body(&self, cursor: Option<&str>) -> Value {
        let mut body = serde_json::json!({
            "projectId": self.project_id,
            "page": "1",
            "limit": self.limit.clamp(1, 500).to_string(),
            "prompts": self.prompts,
            "llmStatus": self.llm_status.as_str(),
        });
        let object = body.as_object_mut().expect("body is an object");
        if let Some(cursor) = cursor.filter(|cursor| !cursor.is_empty()) {
            object.insert("cursor".into(), cursor.into());
        }
        if let Some(search) = self.search.as_deref().filter(|s| !s.trim().is_empty()) {
            object.insert("search".into(), search.trim().into());
        }
        if let Some(from) = &self.from {
            object.insert("from".into(), from.as_str().into());
        }
        if let Some(to) = &self.to {
            object.insert("to".into(), to.as_str().into());
        }
        if self.duplicates_only {
            object.insert("hasDuplicateStudyRecords".into(), true.into());
        }
        if self.conflicts_only {
            object.insert("hasStudyDecisionConflict".into(), true.into());
        }
        body
    }
}

/// `POST /api/articlesreviews`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ArticlesPage {
    pub data: Vec<ArticleRow>,
    pub detail_readiness: Option<String>,
    #[serde(deserialize_with = "lenient_u64")]
    pub total_count: Option<u64>,
    /// `None` on the last page.
    pub next_cursor: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ArticleRow {
    /// Internal article id, used for the detail request.
    pub id: String,
    pub article_title: Option<String>,
    pub article_created_at: Option<String>,
    pub article_updated_at: Option<String>,
    /// External id: a PMID, `fhir:…:Patient/…`, etc.
    pub article_id: Option<String>,
    pub selected_external_article_id: Option<String>,
    pub arxiv_id: Option<String>,
    pub biorxiv_id: Option<String>,
    pub medrxiv_id: Option<String>,
    pub doi: Option<String>,
    pub pubmed_id: Option<String>,
    pub url: Option<String>,
    pub detail_readiness: Option<String>,
    pub full_text_conversion_status: Option<String>,
    pub full_text_fetched_at: Option<String>,
    #[serde(rename = "fullTextPDF")]
    pub full_text_pdf: Option<String>,
    pub journal_title: Option<String>,
    pub source_metadata: Option<Value>,
    pub judgments: Vec<ListJudgment>,
    pub judged_prompt_ids: Vec<String>,
    pub is_fully_judged: Option<bool>,
    pub has_llm_judgment: Option<bool>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ListJudgment {
    pub id: String,
    pub prompt_id: String,
    pub answered_original: Option<String>,
    pub answered_original_as_array: Option<Vec<String>>,
}

/// `POST /api/articlesreviewscount`. Always HTTP 200; failures set `error`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CountResponse {
    #[serde(deserialize_with = "lenient_u64")]
    pub total_count: Option<u64>,
    pub error: Option<String>,
}

/// `POST /api/projectsreview`. Three shapes share this struct: an available
/// detail (no `status`), `status: "unavailable"` and `status: "archived"`
/// (HTTP 409).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DetailResponse {
    pub status: Option<String>,
    pub reason: Option<String>,
    pub message: Option<String>,
    pub article: Option<Article>,
    pub covidence_related_records: Vec<CovidenceRecord>,
    pub covidence_related_records_overflow: bool,
    pub human_judgment_mode: Option<String>,
    pub human_summary_answer: Option<String>,
    pub llm_summary_answer: Option<String>,
    pub prompts: Vec<DetailPrompt>,
    pub judgments: Vec<DetailJudgment>,
    pub all_judgments: Vec<DetailJudgment>,
    pub projects_by_id: HashMap<String, ProjectName>,
    pub human_assessments_by_user: Vec<HumanAssessmentGroup>,
    pub human_answers_by_prompt: Option<HashMap<String, Vec<HumanAnswer>>>,
}

impl DetailResponse {
    pub fn is_archived(&self) -> bool {
        self.status.as_deref() == Some("archived")
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Article {
    pub id: String,
    pub article_title: String,
    pub article_authors: Option<Vec<String>>,
    pub article_summary: Option<String>,
    pub article_id: Option<String>,
    pub article_created_at: Option<String>,
    pub arxiv_id: Option<String>,
    pub biorxiv_id: Option<String>,
    pub medrxiv_id: Option<String>,
    pub doi: Option<String>,
    pub pubmed_id: Option<String>,
    pub url: Option<String>,
    /// Docling Markdown.
    pub full_text: Option<String>,
    /// Docling HTML.
    pub full_text_html: Option<String>,
    #[serde(rename = "fullTextPDF")]
    pub full_text_pdf: Option<String>,
    pub full_text_conversion_status: Option<String>,
    pub full_text_source: Option<String>,
    pub source_metadata: Option<Value>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DetailPrompt {
    pub id: String,
    pub original_text: String,
    pub prompt_heading: Option<String>,
    pub order: Option<f64>,
    pub criteria_disposition: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DetailJudgment {
    /// `placeholder:<promptId>` for an enabled prompt with no judgment yet.
    pub id: String,
    pub prompt_id: String,
    pub model_id: Option<String>,
    pub answered_original: Option<String>,
    pub answered_original_as_array: Option<Vec<String>>,
    pub confidence_original: Option<f64>,
    pub explanation: Option<String>,
    pub quotes: Option<Vec<Value>>,
    pub prompt: Option<JudgmentPrompt>,
    pub assessments: Vec<Assessment>,
    pub model_name: Option<String>,
    pub model_provider: Option<String>,
    pub model_thinking: Option<String>,
    pub model_version: Option<String>,
    pub snapshot_project_id: Option<String>,
    pub snapshot_project_model_name: Option<String>,
    pub chunking_strategy: Option<String>,
    pub use_title: Option<bool>,
    pub use_abstract: Option<bool>,
    pub use_fulltext: Option<bool>,
    pub use_fulltext_no_images: Option<bool>,
    pub use_metadata: Option<bool>,
}

impl DetailJudgment {
    pub fn is_placeholder(&self) -> bool {
        self.id.starts_with("placeholder:")
    }

    /// Quotes as text; the server types them as `unknown[]`.
    pub fn quote_texts(&self) -> Vec<String> {
        self.quotes
            .iter()
            .flatten()
            .filter_map(|quote| match quote {
                Value::String(text) => Some(text.trim().to_string()),
                Value::Null => None,
                other => Some(other.to_string()),
            })
            .filter(|text| !text.is_empty())
            .collect()
    }

    /// The answer as shown in the UI: an array joined with `, `, else the
    /// original answer.
    pub fn answer_values(&self) -> Vec<String> {
        if let Some(values) = self
            .answered_original_as_array
            .as_ref()
            .filter(|v| !v.is_empty())
        {
            return values.clone();
        }
        self.answered_original.iter().cloned().collect()
    }

    /// The model label: `modelName`, else the snapshot model name, with one
    /// `(thinking: …)` suffix. A suffix already in the name is replaced, as
    /// the web app does.
    pub fn model_label(&self) -> Option<String> {
        let name = self
            .model_name
            .clone()
            .filter(|name| !name.trim().is_empty())
            .or_else(|| self.snapshot_project_model_name.clone())?;
        let name = strip_thinking_suffix(&name);
        let thinking = non_empty(&self.model_thinking).or_else(|| {
            matches!(
                self.model_provider
                    .as_deref()
                    .map(str::to_lowercase)
                    .as_deref(),
                Some("anthropic" | "codex")
            )
            .then(|| non_empty(&self.model_version))
            .flatten()
        });
        Some(match thinking {
            Some(thinking) => format!("{name} (thinking: {thinking})"),
            None => name.to_string(),
        })
    }

    /// The "Thinking level" shown under a judgment.
    pub fn thinking_level(&self) -> String {
        let provider = self
            .model_provider
            .as_deref()
            .unwrap_or_default()
            .trim()
            .to_lowercase();
        let version = non_empty(&self.model_version);
        if let Some(thinking) = non_empty(&self.model_thinking) {
            thinking.to_string()
        } else if let Some(version) = version {
            version.to_string()
        } else if provider == "codex" {
            "auto".to_string()
        } else if !provider.is_empty() {
            "n/a".to_string()
        } else {
            "unknown".to_string()
        }
    }
}

fn non_empty(value: &Option<String>) -> Option<&str> {
    value
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
}

/// Removes a trailing ` (thinking: …)` from a model name.
fn strip_thinking_suffix(name: &str) -> &str {
    let trimmed = name.trim();
    if trimmed.ends_with(')')
        && let Some(open) = trimmed.rfind(" (")
        && trimmed[open + 2..].to_lowercase().starts_with("thinking:")
    {
        return trimmed[..open].trim_end();
    }
    trimmed
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct JudgmentPrompt {
    pub original_text: String,
    pub prompt_heading: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Assessment {
    pub id: String,
    pub assessment_is_correct: Option<bool>,
    pub assessment_comment: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ProjectName {
    pub name: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HumanAssessmentGroup {
    pub user_id: String,
    pub user_name: String,
    pub judgments: Vec<HumanJudgment>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HumanJudgment {
    pub id: String,
    pub prompt: Option<JudgmentPrompt>,
    pub answer: Option<String>,
    pub comment: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HumanAnswer {
    pub user_name: String,
    pub answer: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CovidenceRecord {
    pub id: String,
    pub article_external_id: Option<String>,
    pub article_title: String,
    pub article_url: Option<String>,
    pub covidence_ids: Vec<String>,
    pub reference_ids: Vec<String>,
    pub has_study_decision_conflict: bool,
    pub is_current_record: bool,
    pub is_seeded_human_judgment_answered: bool,
    pub seeded_human_judgment_answer: Option<String>,
}

/// Accepts a JSON number, a numeric string (DuckDB BIGINT) or null.
fn lenient_u64<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<u64>, D::Error> {
    Ok(match Option::<Value>::deserialize(deserializer)? {
        Some(Value::Number(number)) => number
            .as_u64()
            .or_else(|| number.as_f64().filter(|n| *n >= 0.0).map(|n| n as u64)),
        Some(Value::String(text)) => text.trim().parse().ok(),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_body_leaves_out_unset_filters() {
        let query = ListQuery::new("p1");
        let body = query.body(None);
        assert_eq!(body["projectId"], "p1");
        assert_eq!(body["page"], "1");
        assert_eq!(body["limit"], "200");
        assert_eq!(body["llmStatus"], "complete");
        assert!(body["prompts"].as_object().unwrap().is_empty());
        for key in ["cursor", "search", "from", "to", "hasDuplicateStudyRecords"] {
            assert!(body.get(key).is_none(), "{key} should be left out");
        }
    }

    #[test]
    fn list_body_includes_set_filters() {
        let mut query = ListQuery::new("p1");
        query.search = Some("  asthma ".into());
        query.conflicts_only = true;
        query.limit = 9000;
        let body = query.body(Some("abc"));
        assert_eq!(body["cursor"], "abc");
        assert_eq!(body["search"], "asthma");
        assert_eq!(body["limit"], "500");
        assert_eq!(body["hasStudyDecisionConflict"], true);
        assert!(body.get("hasDuplicateStudyRecords").is_none());
    }

    #[test]
    fn parses_list_page_with_string_counts() {
        let page: ArticlesPage = serde_json::from_str(
            r#"{"data":[{"id":"a1","articleTitle":"PM<sub>2.5</sub>","fullTextPDF":"x.pdf",
                "judgments":[{"id":"j","promptId":"p","answeredOriginal":"yes","answeredOriginalAsArray":[]}],
                "isFullyJudged":true}],
                "detailReadiness":"ready","totalCount":"12","nextCursor":null}"#,
        )
        .unwrap();
        assert_eq!(page.total_count, Some(12));
        assert_eq!(page.next_cursor, None);
        assert_eq!(page.data[0].full_text_pdf.as_deref(), Some("x.pdf"));
        assert_eq!(
            page.data[0].judgments[0].answered_original.as_deref(),
            Some("yes")
        );
    }

    #[test]
    fn parses_placeholder_judgments() {
        let detail: DetailResponse = serde_json::from_str(
            r#"{"article":{"id":"a1","articleTitle":"T"},"judgments":[
                {"id":"placeholder:p1","promptId":"p1","answeredOriginal":"not answered","confidenceOriginal":null,
                 "explanation":null,"quotes":[],"prompt":{"originalText":"Is it an RCT?","promptHeading":null},
                 "assessments":[],"createdAt":null}]}"#,
        )
        .unwrap();
        assert!(detail.judgments[0].is_placeholder());
        assert!(detail.judgments[0].quote_texts().is_empty());
    }

    #[test]
    fn model_label_has_one_thinking_suffix() {
        let judgment = DetailJudgment {
            model_name: Some("GPT-6-Astra (thinking: xhigh)".into()),
            model_thinking: Some("xhigh".into()),
            model_provider: Some("codex".into()),
            ..Default::default()
        };
        assert_eq!(
            judgment.model_label().as_deref(),
            Some("GPT-6-Astra (thinking: xhigh)")
        );
        assert_eq!(judgment.thinking_level(), "xhigh");
        let plain = DetailJudgment {
            model_name: Some("gpt-x".into()),
            model_provider: Some("openai".into()),
            ..Default::default()
        };
        assert_eq!(plain.model_label().as_deref(), Some("gpt-x"));
        assert_eq!(plain.thinking_level(), "n/a");
    }

    #[test]
    fn warnings_readiness() {
        let warnings: ReviewsWarnings = serde_json::from_str(
            r#"{"indexing":{"status":"refreshing","progressState":"processing","serving":{"readable":true},
                "coverage":{"totalArticleCount":"10"}},"enabledPromptCount":3}"#,
        )
        .unwrap();
        assert!(warnings.is_readable());
        assert!(warnings.is_refreshing());
        assert_eq!(
            warnings.indexing.coverage.unwrap().total_article_count,
            Some(10)
        );
    }
}
