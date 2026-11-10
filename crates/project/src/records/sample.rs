//! The records the sample's data sources send, real ones, which
//! `script/sample-records` fetched into [`SAMPLE_RECORDS`]: for the
//! articles each holds (see [`super::source_records`]), Europe PMC PubMed
//! Mirror's is the article's PubMed record from Europe PMC, abstract markup
//! and all, and OpenAlex's its work, the abstract rebuilt from OpenAlex's
//! index of its words. OpenAlex also sends the other works it has of five
//! of the studies, a preprint's or a conference abstract's, and Europe PMC
//! preprints the six preprints it has of them, one study's twice. Where a
//! source doesn't have an article it holds, its record is the sample's
//! own, as the forska.ai project has it. Each record keeps its source's
//! id, such as "PMID:21689406" or "W2154503433".
//!
//! The LLM's verdicts are real too: the script asked Claude, about each
//! pair of records that share a DOI or a PMID or whose titles share most of
//! their words, whether they are one study, and the JSON keeps the pairs it
//! said are.

use std::collections::HashMap;
use std::sync::LazyLock;

use gpui_kit::SharedString;
use serde::Deserialize;

use crate::analyses::{Citation, MatchBy};

/// The sample's records, by source, and the LLM's verdicts.
pub const SAMPLE_RECORDS: &str = include_str!("sample_records.json");

/// A record a sample data source sends, as it sends it.
#[derive(Clone, Debug, Deserialize)]
pub struct SourceRecord {
    /// The index of the sample article it is a record of.
    pub article: usize,
    /// Its id in its source, such as "PMID:21689406", "W2154503433" or
    /// "PPR:PPR341695"; for the sample's own record of an article the
    /// source doesn't have, "sample:<source>:<index>".
    pub id: SharedString,
    pub doi: Option<String>,
    pub pmid: Option<String>,
    pub title: Option<String>,
    #[serde(rename = "abstract")]
    pub abstract_text: Option<String>,
    #[serde(default)]
    pub authors: Vec<String>,
    pub year: Option<String>,
}

impl SourceRecord {
    /// What it says of the article, as Deduplicate reads it.
    pub fn citation(&self) -> Citation {
        Citation {
            doi: self.doi.clone(),
            pmid: self.pmid.clone(),
            title: self.title.clone(),
            year: self.year.clone(),
            authors: self.authors.clone(),
            abstract_text: self.abstract_text.clone(),
        }
    }
}

#[derive(Deserialize)]
struct SampleJson {
    sources: HashMap<String, Vec<SourceRecord>>,
    llm: LlmJson,
}

#[derive(Deserialize)]
struct LlmJson {
    model: String,
    same_study: Vec<PairJson>,
}

#[derive(Deserialize)]
struct PairJson {
    a: SharedString,
    b: SharedString,
}

/// The sample's records, and each record's key each way Deduplicate finds
/// duplicates by, worked out once, as the 🔬 page counts the records each
/// time it draws.
pub(super) struct Sample {
    pub(super) sources: HashMap<String, Vec<SourceRecord>>,
    /// The model that gave the LLM's verdicts.
    pub(super) model: String,
    /// By record id, its key each way (see [`MatchBy::key`]), the LLM's
    /// the id of a record of the group of those it said are one study.
    pub(super) keys: HashMap<SharedString, [Option<String>; 3]>,
}

pub(super) static SAMPLE: LazyLock<Sample> = LazyLock::new(|| {
    let SampleJson { sources, llm } =
        serde_json::from_str(SAMPLE_RECORDS).expect("the sample records parse");
    let groups = groups(&llm.same_study);
    let keys = sources
        .values()
        .flatten()
        .map(|record| {
            let citation = record.citation();
            let mut keys = MatchBy::ALL.map(|by| by.key(&citation));
            keys[MatchBy::Llm as usize] = groups.get(&record.id).map(ToString::to_string);
            (record.id.clone(), keys)
        })
        .collect();
    Sample {
        sources,
        model: llm.model,
        keys,
    }
});

/// Of the records in `pairs`, each the LLM said is one study with
/// another, the id of a record of its group: those joined by its pairs,
/// directly or through others.
fn groups(pairs: &[PairJson]) -> HashMap<SharedString, SharedString> {
    let mut parent: HashMap<SharedString, SharedString> = HashMap::new();
    fn root(parent: &HashMap<SharedString, SharedString>, id: &SharedString) -> SharedString {
        let mut id = id.clone();
        while let Some(next) = parent.get(&id).filter(|next| **next != id) {
            id = next.clone();
        }
        id
    }
    for pair in pairs {
        let (a, b) = (root(&parent, &pair.a), root(&parent, &pair.b));
        parent.entry(a.clone()).or_insert_with(|| a.clone());
        parent.entry(b.clone()).or_insert_with(|| b.clone());
        if a != b {
            parent.insert(a, b);
        }
    }
    let ids: Vec<SharedString> = parent.keys().cloned().collect();
    ids.into_iter()
        .map(|id| {
            let group = root(&parent, &id);
            (id, group)
        })
        .collect()
}
