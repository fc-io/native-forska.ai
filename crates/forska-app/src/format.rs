//! Display formatting shared by the table and the detail panels, following
//! the forska.ai web app's rules.

use chrono::{DateTime, Local};
use forska_api::ArticleRow;
use gpui_kit::SharedString;
use serde_json::Value;

use crate::richtext::html_to_plain;

/// `yyyy-MM-dd` in local time, from an ISO-8601 timestamp.
pub fn local_date(iso: Option<&str>) -> Option<String> {
    let parsed = DateTime::parse_from_rfc3339(iso?.trim()).ok()?;
    Some(parsed.with_timezone(&Local).format("%Y-%m-%d").to_string())
}

/// Thousands separated by a space, as the web app shows totals.
pub fn group_thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (ix, ch) in digits.chars().enumerate() {
        if ix > 0 && (digits.len() - ix).is_multiple_of(3) {
            out.push(' ');
        }
        out.push(ch);
    }
    out
}

/// The short AI answer label of a list judgment: `[xN]` for several
/// answers, the first letter of yes/no/maybe/unsure, `—` when empty.
///
/// Unlike the web table, a one-item array (the server sends `["yes"]` for a
/// plain yes) shows its answer rather than `[x1]`.
pub fn answer_label(original: Option<&str>, as_array: Option<&[String]>) -> String {
    let original = original.unwrap_or_default().trim();
    let parsed = match serde_json::from_str::<Value>(original) {
        Ok(Value::Array(values)) => Some(
            values
                .iter()
                .map(|v| {
                    v.as_str()
                        .map(str::to_string)
                        .unwrap_or_else(|| v.to_string())
                })
                .collect::<Vec<_>>(),
        ),
        _ => None,
    };
    let values = as_array
        .filter(|values| !values.is_empty())
        .map(<[String]>::to_vec)
        .or(parsed);
    let single;
    let original = match values.as_deref() {
        Some([one]) => {
            single = one.trim().to_string();
            single.as_str()
        }
        Some(values) if !values.is_empty() => return format!("[x{}]", values.len()),
        _ => original,
    };
    match original.to_lowercase().as_str() {
        "" => "—".into(),
        "yes" => "Y".into(),
        "no" => "N".into(),
        "maybe" => "M".into(),
        "unsure" => "U".into(),
        other => other
            .chars()
            .next()
            .map(|c| c.to_uppercase().collect())
            .unwrap_or_default(),
    }
}

fn metadata_str<'a>(metadata: Option<&'a Value>, key: &str) -> Option<&'a str> {
    metadata?
        .get(key)?
        .as_str()
        .map(str::trim)
        .filter(|value| !value.is_empty())
}

pub fn journal_title(journal: Option<&str>, metadata: Option<&Value>) -> String {
    if let Some(journal) = journal.map(str::trim).filter(|j| !j.is_empty()) {
        return journal.to_string();
    }
    if let Some(journal) = metadata_str(metadata, "journalTitle") {
        return journal.to_string();
    }
    let is_preprint = metadata
        .and_then(|m| m.get("isPreprint"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if is_preprint {
        let label = metadata_str(metadata, "preprintHostLabel")
            .or_else(|| metadata_str(metadata, "preprintSource"))
            .unwrap_or("preprint");
        return format!("({label})");
    }
    "—".to_string()
}

/// Identifiers used to build an article's source link.
pub struct ArticleIds<'a> {
    pub url: Option<&'a str>,
    pub arxiv_id: Option<&'a str>,
    pub biorxiv_id: Option<&'a str>,
    pub medrxiv_id: Option<&'a str>,
    pub doi: Option<&'a str>,
    pub pubmed_id: Option<&'a str>,
    pub source_metadata: Option<&'a Value>,
}

/// The article's source link: an http(s) URL, else an identifier URL, else
/// the first full-text link.
pub fn article_url(ids: &ArticleIds<'_>) -> Option<String> {
    fn clean(value: Option<&str>) -> Option<&str> {
        value.map(str::trim).filter(|v| !v.is_empty())
    }
    if let Some(url) = clean(ids.url).filter(|url| url.starts_with("http")) {
        return Some(url.to_string());
    }
    if let Some(id) = clean(ids.arxiv_id) {
        return Some(format!("https://arxiv.org/abs/{id}"));
    }
    if let Some(id) = clean(ids.biorxiv_id) {
        return Some(format!("https://www.biorxiv.org/content/{id}"));
    }
    if let Some(id) = clean(ids.medrxiv_id) {
        return Some(format!("https://www.medrxiv.org/content/{id}"));
    }
    if let Some(doi) = clean(ids.doi) {
        return Some(format!("https://doi.org/{doi}"));
    }
    if let Some(pmid) = clean(ids.pubmed_id) {
        return Some(format!("https://pubmed.ncbi.nlm.nih.gov/{pmid}/"));
    }
    ids.source_metadata?
        .get("fullTextLinks")?
        .as_array()?
        .iter()
        .find_map(|link| link.get("url")?.as_str().map(str::to_string))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RowStatus {
    Unknown,
    Complete,
    Partial,
    NotJudged,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PdfState {
    None,
    Pdf,
    Converted,
    NoPdf,
}

/// A list row with every cell's text computed once, off the UI thread.
pub struct RowView {
    pub id: String,
    pub title: SharedString,
    pub journal: SharedString,
    pub uploaded: SharedString,
    pub updated: SharedString,
    pub external_id: SharedString,
    pub status: RowStatus,
    pub pdf: PdfState,
    pub judgment_labels: Vec<SharedString>,
    pub more_judgments: usize,
    pub details_ready: bool,
    pub duplicate: Option<u64>,
    pub conflict: bool,
}

impl RowView {
    pub fn new(row: &ArticleRow, response_readiness: Option<&str>) -> Self {
        let title = row
            .article_title
            .as_deref()
            .map(html_to_plain)
            .filter(|title| !title.is_empty())
            .unwrap_or_else(|| "Untitled".to_string());
        let judged_count = row.judged_prompt_ids.len();
        let status = match row.is_fully_judged {
            None => RowStatus::Unknown,
            Some(true) => RowStatus::Complete,
            Some(false) if row.has_llm_judgment.unwrap_or(judged_count > 0) => RowStatus::Partial,
            Some(false) => RowStatus::NotJudged,
        };
        let has_pdf = row
            .full_text_pdf
            .as_deref()
            .is_some_and(|p| !p.trim().is_empty());
        let pdf = if has_pdf {
            if row.full_text_conversion_status.as_deref() == Some("success") {
                PdfState::Converted
            } else {
                PdfState::Pdf
            }
        } else if row.full_text_pdf.is_some() || row.full_text_fetched_at.is_some() {
            PdfState::NoPdf
        } else {
            PdfState::None
        };
        let covidence = row
            .source_metadata
            .as_ref()
            .and_then(|m| m.get("covidence"));
        let flag = |key: &str| {
            covidence
                .and_then(|c| c.get(key))
                .and_then(Value::as_bool)
                .unwrap_or(false)
        };
        let duplicate = flag("hasDuplicateStudyRecords").then(|| {
            covidence
                .and_then(|c| c.get("duplicateStudyRecordCount"))
                .and_then(Value::as_u64)
                .unwrap_or(0)
        });
        let readiness = row.detail_readiness.as_deref().or(response_readiness);
        let shown = row.judgments.iter().take(3);
        Self {
            id: row.id.clone(),
            title: title.into(),
            journal: journal_title(row.journal_title.as_deref(), row.source_metadata.as_ref())
                .into(),
            uploaded: local_date(row.article_created_at.as_deref())
                .unwrap_or_else(|| "No date".into())
                .into(),
            updated: local_date(row.article_updated_at.as_deref())
                .unwrap_or_else(|| "No date".into())
                .into(),
            external_id: row
                .article_id
                .as_deref()
                .or(row.selected_external_article_id.as_deref())
                .map(str::trim)
                .filter(|id| !id.is_empty())
                .unwrap_or("—")
                .to_string()
                .into(),
            status,
            pdf,
            judgment_labels: shown
                .map(|j| {
                    answer_label(
                        j.answered_original.as_deref(),
                        j.answered_original_as_array.as_deref(),
                    )
                    .into()
                })
                .collect(),
            more_judgments: row.judgments.len().saturating_sub(3),
            details_ready: readiness.is_none_or(|r| r == "ready"),
            duplicate,
            conflict: flag("hasStudyDecisionConflict"),
        }
    }
}

/// How an AI answer compares with the human answers to the same prompt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Agreement {
    NoHumanAnswers,
    All,
    Some,
    None,
}

pub fn agreement(ai_answers: &[String], human_answers: &[String]) -> Agreement {
    if human_answers.is_empty() || ai_answers.is_empty() {
        return Agreement::NoHumanAnswers;
    }
    let ai: Vec<String> = ai_answers.iter().map(|a| a.trim().to_lowercase()).collect();
    let agreeing = human_answers
        .iter()
        .filter(|answer| ai.contains(&answer.trim().to_lowercase()))
        .count();
    match agreeing {
        0 => Agreement::None,
        n if n == human_answers.len() => Agreement::All,
        _ => Agreement::Some,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn answer_labels() {
        assert_eq!(answer_label(Some("yes"), Some(&[])), "Y");
        assert_eq!(answer_label(Some("Unsure"), None), "U");
        assert_eq!(answer_label(Some("include"), None), "I");
        assert_eq!(answer_label(Some(""), None), "—");
        assert_eq!(answer_label(Some(r#"["a","b"]"#), None), "[x2]");
        assert_eq!(answer_label(Some("yes"), Some(&["yes".into()])), "Y");
        assert_eq!(answer_label(Some(r#"["no"]"#), None), "N");
        assert_eq!(
            answer_label(None, Some(&["a".into(), "b".into(), "c".into()])),
            "[x3]"
        );
    }

    #[test]
    fn thousands() {
        assert_eq!(group_thousands(7), "7");
        assert_eq!(group_thousands(1234), "1 234");
        assert_eq!(group_thousands(1234567), "1 234 567");
    }

    #[test]
    fn journal_falls_back_to_metadata_and_preprint() {
        assert_eq!(journal_title(Some(" Thorax "), None), "Thorax");
        assert_eq!(
            journal_title(None, Some(&json!({"journalTitle": "Chest"}))),
            "Chest"
        );
        assert_eq!(
            journal_title(
                None,
                Some(&json!({"isPreprint": true, "preprintSource": "medRxiv"}))
            ),
            "(medRxiv)"
        );
        assert_eq!(journal_title(None, None), "—");
    }

    #[test]
    fn source_url_order() {
        let ids = ArticleIds {
            url: Some("not-a-url"),
            arxiv_id: None,
            biorxiv_id: None,
            medrxiv_id: None,
            doi: Some("10.1/x"),
            pubmed_id: Some("123"),
            source_metadata: None,
        };
        assert_eq!(article_url(&ids).as_deref(), Some("https://doi.org/10.1/x"));
    }

    #[test]
    fn agreement_levels() {
        let ai = vec!["yes".to_string()];
        assert_eq!(agreement(&ai, &[]), Agreement::NoHumanAnswers);
        assert_eq!(agreement(&ai, &["Yes".into()]), Agreement::All);
        assert_eq!(
            agreement(&ai, &["yes".into(), "no".into()]),
            Agreement::Some
        );
        assert_eq!(agreement(&ai, &["no".into()]), Agreement::None);
    }

    #[test]
    fn dates_are_local_days() {
        let date = local_date(Some("2024-06-15T12:00:00.000Z")).unwrap();
        assert!(date.starts_with("2024-06-1"), "{date}");
        assert_eq!(local_date(Some("2025-05-01 12:34:56+02")), None);
        assert_eq!(local_date(None), None);
    }
}
