//! How Deduplicate finds the records that are the same study, which its
//! settings page picks (see [`MatchBy`]): by their identifiers, as
//! forska.ai's Covidence import does (`/admin/datasources/covidence-import`,
//! `getCovidenceStudyKey` in the web app's `covidenceImportService.ts`), the
//! default; by their titles and abstracts, word for word; or by an LLM
//! agent, which reads them and looks past their formatting. Each way gives a
//! record a key (see [`MatchBy::key`]), and records with the same key are
//! duplicates: Deduplicate keeps the first and filters out the rest. A
//! record without one is a study of its own.
//!
//! Nothing runs yet: the agent is asked nothing, and its key stands in for
//! what it judges, the titles and abstracts without their markup,
//! punctuation, case and spacing, and without the section headings one
//! abstract has and another lacks.

use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};
use ui::icons;

/// The heading over the ways on the settings page, and what screen
/// readers call their list.
pub const MATCH_BY_LABEL: &str = "Find duplicates by";

/// How Deduplicate finds duplicates, and in the TOML layout, the row's
/// `match_by`, left out for the default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MatchBy {
    /// As forska.ai's Covidence import: records with the same DOI, else the
    /// same PMID, else the same title, year and first author.
    #[default]
    #[serde(rename = "identifiers")]
    Identifiers,
    /// Records with the same title and the same abstract, but for case and
    /// spacing.
    #[serde(rename = "content")]
    Content,
    /// Records an LLM agent judges to have the same title and abstract,
    /// whatever their formatting.
    #[serde(rename = "llm")]
    Llm,
}

impl MatchBy {
    /// Every way, in the settings page's order.
    pub const ALL: [Self; 3] = [Self::Identifiers, Self::Content, Self::Llm];

    /// Its name on the settings page, and what screen readers call its
    /// switch.
    pub fn label(self) -> &'static str {
        match self {
            Self::Identifiers => "Identifiers, as the Covidence import",
            Self::Content => "Title and abstract",
            Self::Llm => "LLM",
        }
    }

    /// What it does, under its name.
    pub fn description(self) -> &'static str {
        match self {
            Self::Identifiers => {
                "The default, as forska.ai's Covidence import finds them: records with the same \
                 DOI, else the same PMID, else the same title, year and first author."
            }
            Self::Content => {
                "Records with the same title and the same abstract, whatever their identifiers. \
                 The text must match but for case and spacing."
            }
            Self::Llm => {
                "An agent reads the records' titles and abstracts and judges which are the same \
                 study, looking past their formatting, such as markup, capitals and \
                 punctuation, and past section headings one abstract has and another lacks."
            }
        }
    }

    /// Its icon on the settings page.
    pub fn icon(self) -> &'static [u8] {
        match self {
            Self::Identifiers => icons::ID_CARD,
            Self::Content => icons::TEXT,
            Self::Llm => icons::SPARKLES,
        }
    }

    /// Its name in the selectors of its row on the settings page.
    pub fn name(self) -> &'static str {
        match self {
            Self::Identifiers => "identifiers",
            Self::Content => "content",
            Self::Llm => "llm",
        }
    }

    /// The key `citation` has this way, which duplicates share: none for
    /// a record it can't key, which is a study of its own.
    pub fn key(self, citation: &Citation) -> Option<String> {
        match self {
            Self::Identifiers => study_key(citation),
            Self::Content => content_key(citation),
            Self::Llm => llm_key(citation),
        }
    }
}

/// What a data source's record says of the article it is a record of.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Citation {
    pub doi: Option<String>,
    pub pmid: Option<String>,
    pub title: Option<String>,
    /// The year it was published, or a date that holds it.
    pub year: Option<String>,
    /// Its authors, in order, such as "Ackers, Louise".
    pub authors: Vec<String>,
    pub abstract_text: Option<String>,
}

/// The key the Covidence import finds a study by (`getCovidenceStudyKey`):
/// its DOI, else its PMID, else its title, year and first author together,
/// each normalized; none if it has none of them. Covidence's reference ID,
/// which the data sources don't send, comes before the title.
fn study_key(citation: &Citation) -> Option<String> {
    if let Some(doi) = citation.doi.as_deref().and_then(normalize_doi) {
        return Some(format!("doi:{doi}"));
    }
    if let Some(pmid) = citation.pmid.as_deref().and_then(match_value) {
        return Some(format!("pmid:{pmid}"));
    }
    let title = citation.title.as_deref().and_then(key_part)?;
    let year = citation.year.as_deref().and_then(year_value)?;
    let author = citation
        .authors
        .iter()
        .map(|author| author.trim())
        .find(|author| !author.is_empty())
        .and_then(key_part)?;
    Some(format!("title_year_first_author:{title}|{year}|{author}"))
}

/// The key of the record's title and abstract together, in lower case and
/// with their spacing collapsed: none without a title.
fn content_key(citation: &Citation) -> Option<String> {
    let title = citation.title.as_deref().and_then(match_value)?;
    let abstract_text = citation.abstract_text.as_deref().and_then(match_value);
    Some(format!("{title}\n{}", abstract_text.unwrap_or_default()))
}

/// What the LLM agent judges by, as the prototype stands in for it: the
/// title and abstract without their markup, without the section headings
/// in the abstract, and of their text the words alone, in lower case, in
/// any script. None without a title.
fn llm_key(citation: &Citation) -> Option<String> {
    let title = citation
        .title
        .as_deref()
        .map(plain)
        .and_then(|t| words(&t))?;
    let abstract_text = citation
        .abstract_text
        .as_deref()
        .map(|text| without_headings(&plain(text)))
        .and_then(|text| words(&text));
    Some(format!("{title}\n{}", abstract_text.unwrap_or_default()))
}

/// Of `text`, in lower case, the runs of letters and digits of any script,
/// a space between each: none if it has none.
fn words(text: &str) -> Option<String> {
    let lower = text.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    (!words.is_empty()).then(|| words.join(" "))
}

/// The section headings structured abstracts have, such as "BACKGROUND:"
/// or "Materials and methods:", each followed by its colon.
static HEADING: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)\b(?:background(?: and (?:objectives?|aims?|purpose))?|objectives?|introduction|aims?|purpose|context|importance|design|settings?|participants|interventions?|main outcome measures?|materials and methods|methods?|methodology|results?|findings|interpretation|discussion|conclusions?|trial registration)\s*:",
    )
    .expect("the heading regex is one")
});

/// Markup, such as `<i>` or `</jats:p>`: a tag that starts with a letter or
/// a slash, so that "p<0.05" stays.
static MARKUP: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"</?[A-Za-z][^<>]*>").expect("the markup regex is one"));

/// `text` without its section headings (see [`HEADING`]), as one abstract
/// has them and another lacks them.
pub fn without_headings(text: &str) -> String {
    HEADING.replace_all(text, " ").into_owned()
}

/// `text` without its markup, and with the entities markup writes for its
/// own characters as those characters.
fn plain(text: &str) -> String {
    MARKUP
        .replace_all(text, " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
}

/// `value` trimmed, in lower case and with its spacing collapsed, as the
/// Covidence import matches values (`getNormalizedCovidenceMatchValue`):
/// none if it is blank.
fn match_value(value: &str) -> Option<String> {
    let words: Vec<&str> = value.split_whitespace().collect();
    (!words.is_empty()).then(|| words.join(" ").to_lowercase())
}

/// Of `value`, in lower case, the runs of letters a to z and digits, a
/// space between each, as the Covidence import keys a title or an author
/// (`getNormalizedCovidenceKeyPart`): none if it has none.
fn key_part(value: &str) -> Option<String> {
    let lower = value.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit()))
        .filter(|word| !word.is_empty())
        .collect();
    (!words.is_empty()).then(|| words.join(" "))
}

/// The first four digits on their own in `value`, its year, else `value`
/// as [`match_value`] has it (`getCovidenceYearValue`).
fn year_value(value: &str) -> Option<String> {
    let bytes = value.as_bytes();
    let year = (0..bytes.len().saturating_sub(3)).find(|&at| {
        let digit = |ix: usize| bytes.get(ix).is_some_and(u8::is_ascii_digit);
        let word = |ix: Option<usize>| {
            ix.and_then(|ix| bytes.get(ix))
                .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
        };
        (at..at + 4).all(digit) && !word(at.checked_sub(1)) && !word(Some(at + 4))
    });
    match year {
        Some(at) => Some(value[at..at + 4].to_string()),
        None => match_value(value),
    }
}

/// `value` as a DOI, as the web app normalizes one (`normalizeDoi`): its
/// surrounding spaces and punctuation, a `doi.org` URL's host or a `doi:`
/// prefix taken off, in lower case; none unless it then starts with "10.",
/// and has a slash after its prefix and no spaces.
pub fn normalize_doi(value: &str) -> Option<String> {
    let trim = |value: &str| {
        value
            .trim()
            .trim_matches(|c: char| "\"'()[]{}<>.,;:".contains(c) || c.is_whitespace())
            .to_string()
    };
    let value = trim(value);
    let lower = value.to_lowercase();
    let rest = ["https://", "http://"]
        .iter()
        .find_map(|scheme| lower.strip_prefix(scheme))
        .and_then(|rest| {
            ["doi.org/", "dx.doi.org/", "www.doi.org/"]
                .iter()
                .find_map(|host| rest.strip_prefix(host))
        })
        .map(|path| {
            path.split(['?', '#'])
                .next()
                .unwrap_or_default()
                .to_string()
        })
        .or_else(|| {
            ["doi:", "doi "]
                .iter()
                .find_map(|prefix| lower.strip_prefix(prefix))
                .map(str::to_string)
        })
        .unwrap_or(lower);
    let doi = trim(&rest).replace("%2f", "/");
    let (prefix, suffix) = doi.split_once('/')?;
    let valid = prefix.starts_with("10.")
        && prefix.len() > 3
        && !suffix.is_empty()
        && !doi.contains(char::is_whitespace);
    valid.then_some(doi)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn citation(title: &str, abstract_text: &str) -> Citation {
        Citation {
            title: Some(title.into()),
            year: Some("2020".into()),
            authors: vec!["Ackers, Louise".into(), "Odur, Joe".into()],
            abstract_text: Some(abstract_text.into()),
            ..Citation::default()
        }
    }

    #[test]
    fn dois_are_normalized_as_the_web_app_does() {
        let doi = Some("10.3390/antibiotics9060315".to_string());
        for value in [
            "10.3390/antibiotics9060315",
            " 10.3390/ANTIBIOTICS9060315. ",
            "https://doi.org/10.3390/antibiotics9060315",
            "http://dx.doi.org/10.3390/antibiotics9060315?x=1",
            "doi:10.3390/antibiotics9060315",
        ] {
            assert_eq!(normalize_doi(value), doi, "{value}");
        }
        for value in ["", "3390/antibiotics", "10./x", "10.3390/", "10.3390/a b"] {
            assert_eq!(normalize_doi(value), None, "{value}");
        }
    }

    #[test]
    fn identifiers_key_by_doi_then_pmid_then_title_year_and_first_author() {
        let mut record = citation("Antimicrobial Stewardship in Uganda.", "Text.");
        record.doi = Some("https://doi.org/10.3390/X1".into());
        record.pmid = Some("32545191".into());
        let key = |record: &Citation| MatchBy::Identifiers.key(record);
        assert_eq!(key(&record).as_deref(), Some("doi:10.3390/x1"));
        record.doi = Some("not a doi".into());
        assert_eq!(key(&record).as_deref(), Some("pmid:32545191"));
        record.pmid = None;
        assert_eq!(
            key(&record).as_deref(),
            Some("title_year_first_author:antimicrobial stewardship in uganda|2020|ackers louise")
        );
        // The year is the first four digits on their own in a date.
        record.year = Some("Published 2020-06-11".into());
        assert!(key(&record).is_some_and(|key| key.contains("|2020|")));
        // Without one of the three, it keys nothing: a study of its own.
        record.authors.clear();
        assert_eq!(key(&record), None);
    }

    #[test]
    fn content_matches_the_text_but_for_case_and_spacing() {
        let key = |title, text| MatchBy::Content.key(&citation(title, text));
        let one = key("Stewardship in Uganda", "Background: We studied it.");
        assert_eq!(
            one,
            key("STEWARDSHIP  in uganda ", " background:  we studied\nit.")
        );
        assert_ne!(one, key("Stewardship in Uganda", "We studied it."));
        assert_ne!(
            one,
            key("Stewardship in Uganda.", "Background: We studied it.")
        );
        assert_eq!(MatchBy::Content.key(&Citation::default()), None);
    }

    #[test]
    fn the_llm_looks_past_formatting_and_section_headings() {
        let key = |title, text| MatchBy::Llm.key(&citation(title, text));
        let structured = key(
            "Stewardship in <i>Uganda</i>.",
            "BACKGROUND: Use is high., METHODS: We audited wards (p<0.05). CONCLUSIONS: It \
             helped &amp; lasted.",
        );
        assert_eq!(
            structured,
            key(
                "Stewardship in Uganda",
                "<jats:p>Use is high. We audited wards (p<0.05). It helped & lasted.</jats:p>"
            )
        );
        // But not past what the text says.
        assert_ne!(
            structured,
            key("Stewardship in Uganda", "Use is high. We audited wards.")
        );
        assert_eq!(
            without_headings("Aim: to see. Results: none. Two periods were evaluated: 2019."),
            "  to see.   none. Two periods were evaluated: 2019."
        );
    }
}
