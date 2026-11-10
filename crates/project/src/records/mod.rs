//! The records each row receives and forwards, from the sample articles
//! (see [`Reviews::sample`]): each data source holds some of them, and
//! sends its own record of each, real ones (see [`sample`]), so that an
//! article two sources hold comes down twice, until Deduplicate keeps one
//! of its records, the way its row picks (see [`MatchBy`]). A Filter row
//! passes on those whose articles give the answers it keeps. The pages
//! that work on what a row receives, an analysis's, Compare's and a human
//! classification box's, take it from the row's setup (see
//! [`received_records`](crate::setup::received_records)), Compare and a
//! human classification box each article once.

mod sample;

use std::collections::HashSet;

use gpui_kit::SharedString;

use crate::{
    analyses::{Analysis, MatchBy},
    data_sources::SAMPLE_IMPORT_ROUTES,
    level::LevelKind,
    reviews::{AnswerFilter, Article, Reviews},
};

pub use sample::{SAMPLE_RECORDS, SourceRecord};

/// The routes of the sources the sample articles are spread over.
pub const EUROPE_PMC_PREPRINTS_ROUTE: &str = "/api/datasources/import/europe-pmc-ppr";
pub const EUROPE_PMC_PUBMED_ROUTE: &str = "/api/datasources/import/pubmed";
pub const OPENALEX_ROUTE: &str = "/api/datasources/import/openalex";

/// A count of records with a space between each three digits: "100 000".
pub fn format_count(count: u64) -> String {
    let digits = count.to_string();
    let mut out = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(' ');
        }
        out.push(digit);
    }
    out
}

/// The records the data source `route` sends, in their order (see
/// [`sample`]): of each ten sample articles in a row, OpenAlex holds the
/// first seven and the Europe PMC PubMed Mirror the last six, 70 and 60,
/// and OpenAlex sends 5 more, other works of the same studies; Europe PMC
/// preprints sends the 6 preprints it has of the articles. So 141 records
/// hold each of the 100 articles once at least, and 41 are duplicates. Any
/// other source sends none.
pub fn sample_records(route: &str) -> &'static [SourceRecord] {
    sample::SAMPLE
        .sources
        .get(route)
        .map(Vec::as_slice)
        .unwrap_or_default()
}

/// The records the data source `route` sends (see [`sample_records`]), each
/// the index of the sample article it is a record of: an article twice for
/// two works of it OpenAlex has.
pub fn source_records(route: &str) -> Vec<usize> {
    sample_records(route)
        .iter()
        .map(|record| record.article)
        .collect()
}

/// The model that judged which of the sample's records are one study, for
/// Deduplicate's LLM (see [`sample`]).
pub fn llm_model() -> &'static str {
    &sample::SAMPLE.model
}

/// The key `by` gives `record` (see [`MatchBy::key`]), or for the LLM, the
/// group of those it said are one study: none for one it can't key, or
/// that the LLM put with no other.
fn record_key(record: &Record, by: MatchBy) -> Option<&'static str> {
    sample::SAMPLE.keys.get(&record.id)?[by as usize].as_deref()
}

/// Of `records`, the first of those `by` finds to be one study, and each
/// that it can't key, in their order: what Deduplicate keeps.
pub fn deduplicated(records: &[Record], by: MatchBy) -> Vec<Record> {
    let mut seen = HashSet::new();
    records
        .iter()
        .filter(|record| record_key(record, by).is_none_or(|key| seen.insert(key)))
        .cloned()
        .collect()
}

/// The records the sample data sources send of the sample article
/// `article`, each its source's name and its id there, in the Data Source
/// page's order: two or more for an article they send duplicate records of.
pub fn article_records(article: usize) -> Vec<(SharedString, SharedString)> {
    SAMPLE_IMPORT_ROUTES
        .iter()
        .flat_map(|(name, route)| {
            sample_records(route)
                .iter()
                .filter(move |record| record.article == article)
                .map(move |record| (SharedString::from(*name), record.id.clone()))
        })
        .collect()
}

/// The names of the sample data sources that hold the sample article
/// `article`, in the Data Source page's order: two or three for an article
/// they send duplicate records of.
pub fn article_sources(article: usize) -> Vec<SharedString> {
    SAMPLE_IMPORT_ROUTES
        .iter()
        .filter(|(_, route)| source_records(route).contains(&article))
        .map(|(name, _)| SharedString::from(*name))
        .collect()
}

/// A row as records flow down through it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RecordRow {
    pub kind: Option<LevelKind>,
    /// How many boxes it shows: one with none receives and passes on
    /// nothing.
    pub boxes: usize,
    /// On a data sources row, the routes of the sources that are on.
    pub sources: Vec<SharedString>,
    /// On an Analysis or transformation row, the analysis it runs.
    pub analysis: Option<Analysis>,
    /// On a row running Deduplicate, how it finds duplicates.
    pub match_by: MatchBy,
    /// On a row running the Filter, what it keeps of the answers of the AI
    /// Classifiers above it that have any picked.
    pub kept: Vec<KeptAnswers>,
}

/// What a Filter row keeps of an AI Classifier's answers: the answer filter
/// of its prompt, which gives each article's answer (see
/// [`Article::answer`]), and the answers picked, one at least.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptAnswers {
    pub filter: AnswerFilter,
    pub answers: Vec<SharedString>,
}

impl KeptAnswers {
    /// Whether `article` gives one of the answers picked, as the Filter
    /// analysis page's select with them picked keeps it.
    pub fn keeps(&self, article: &Article) -> bool {
        article
            .answer(&self.filter)
            .is_some_and(|answer| self.answers.contains(answer))
    }
}

/// The records a row received from the row above and forwarded to the row
/// under it: the first row receives none, and the last forwards none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RecordCounts {
    pub received: Option<u64>,
    pub forwarded: Option<u64>,
    /// The records it keeps of those it receives, or on the data sources
    /// row those its sources send: what it forwards, the last row too.
    pub kept: u64,
}

/// A record a data source sent: the sample article it is a record of, the
/// source's route and the record's id in it (see [`SourceRecord::id`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    pub article: usize,
    pub source: SharedString,
    pub id: SharedString,
}

/// The records a row receives, and those it keeps of them, which it
/// forwards unless it is the last row.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RowRecords {
    pub received: Vec<Record>,
    pub kept: Vec<Record>,
}

/// The records each of `rows` receives and keeps, faked for the prototype:
/// a data sources row sends its sources' records (see [`source_records`]),
/// an article as many times as there are sources that hold it, source by
/// source, and an AI Classifier or Analysis or transformation row passes on
/// all it receives, but Deduplicate the first record of each study it
/// finds, the way its row says (see [`deduplicated`]), and
/// the Filter those whose articles give an answer it keeps of each AI
/// Classifier that has any (see [`KeptAnswers`]). A row takes
/// in what the row above forwards when it has boxes for the arrows to run
/// to; one with none receives and forwards nothing.
pub fn record_flow(rows: &[RecordRow]) -> Vec<RowRecords> {
    let mut forwarded: Vec<Record> = Vec::new();
    rows.iter()
        .map(|row| {
            let received = std::mem::take(&mut forwarded);
            let received = if row.boxes > 0 { received } else { Vec::new() };
            let kept: Vec<Record> = match row.kind {
                _ if row.boxes == 0 => Vec::new(),
                Some(LevelKind::DataSources) => row
                    .sources
                    .iter()
                    .flat_map(|route| {
                        sample_records(route).iter().map(|record| Record {
                            article: record.article,
                            source: route.clone(),
                            id: record.id.clone(),
                        })
                    })
                    .collect(),
                Some(LevelKind::AiAnalysis) if row.analysis == Some(Analysis::Deduplicate) => {
                    deduplicated(&received, row.match_by)
                }
                Some(LevelKind::AiAnalysis) if row.analysis == Some(Analysis::AiFilter) => {
                    let articles = &Reviews::sample().articles;
                    received
                        .iter()
                        .filter(|record| {
                            let article = &articles[record.article];
                            row.kept.iter().all(|kept| kept.keeps(article))
                        })
                        .cloned()
                        .collect()
                }
                Some(
                    LevelKind::AiClassifiers | LevelKind::HumanClassifiers | LevelKind::AiAnalysis,
                )
                | None => received.clone(),
            };
            forwarded = kept.clone();
            RowRecords { received, kept }
        })
        .collect()
}

/// How many records each of `rows` receives and forwards (see
/// [`record_flow`]).
pub fn record_counts(rows: &[RecordRow]) -> Vec<RecordCounts> {
    let last = rows.len().saturating_sub(1);
    record_flow(rows)
        .into_iter()
        .enumerate()
        .map(|(ix, records)| {
            let kept = records.kept.len() as u64;
            RecordCounts {
                received: (ix != 0).then_some(records.received.len() as u64),
                forwarded: (ix != last).then_some(kept),
                kept,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PREPRINTS: &str = EUROPE_PMC_PREPRINTS_ROUTE;
    const PUBMED: &str = EUROPE_PMC_PUBMED_ROUTE;
    const OPENALEX: &str = OPENALEX_ROUTE;

    fn held(routes: &[&str]) -> HashSet<usize> {
        routes
            .iter()
            .flat_map(|route| source_records(route))
            .collect()
    }

    fn sources(routes: &[&str]) -> RecordRow {
        RecordRow {
            kind: Some(LevelKind::DataSources),
            boxes: routes.len(),
            sources: routes.iter().map(|route| (*route).into()).collect(),
            ..RecordRow::default()
        }
    }

    fn row(kind: LevelKind, analysis: Option<Analysis>) -> RecordRow {
        RecordRow {
            kind: Some(kind),
            boxes: 1,
            analysis,
            ..RecordRow::default()
        }
    }

    /// A row running Deduplicate, finding duplicates `by`.
    fn dedup(by: MatchBy) -> RecordRow {
        RecordRow {
            match_by: by,
            ..row(LevelKind::AiAnalysis, Some(Analysis::Deduplicate))
        }
    }

    fn counts(received: Option<u64>, forwarded: Option<u64>, kept: u64) -> RecordCounts {
        RecordCounts {
            received,
            forwarded,
            kept,
        }
    }

    /// The record of `article` that `route` sends, its first.
    fn record_of(route: &str, article: usize) -> &'static SourceRecord {
        sample_records(route)
            .iter()
            .find(|record| record.article == article)
            .expect("a record of it")
    }

    /// The record `id` that `route` sends.
    fn record(route: &str, id: &str) -> Record {
        let record = sample_records(route)
            .iter()
            .find(|record| record.id == id)
            .expect("the record");
        Record {
            article: record.article,
            source: route.into(),
            id: record.id.clone(),
        }
    }

    #[test]
    fn the_sources_hold_the_sample_articles_some_of_them_twice() {
        let count = |route| source_records(route).len();
        assert_eq!(
            (count(PREPRINTS), count(PUBMED), count(OPENALEX)),
            (6, 60, 75)
        );
        // Together they hold each article, some of them in two or three.
        assert_eq!(held(&[PREPRINTS, PUBMED, OPENALEX]).len(), 100);
        assert_eq!(held(&[PUBMED, OPENALEX]).len(), 100);
        assert_eq!(held(&[PREPRINTS, PUBMED]).len(), 63);
        assert_eq!(held(&[PREPRINTS, OPENALEX]).len(), 70);
        // PubMed Mirror holds an article once; OpenAlex 5 twice or three
        // times, as other works of them, and Europe PMC preprints one of
        // its 5 twice.
        assert_eq!(held(&[PUBMED]).len(), 60);
        assert_eq!(held(&[OPENALEX]).len(), 70);
        assert_eq!(held(&[PREPRINTS]).len(), 5);
        // Other sources hold none.
        assert_eq!(count("imported-file:a.ris"), 0);
        // The sources that hold an article, by name.
        assert_eq!(article_sources(0), ["OpenAlex"]);
        assert_eq!(article_sources(4), ["Europe PMC PubMed Mirror", "OpenAlex"]);
        assert_eq!(article_sources(13), ["Europe PMC preprints", "OpenAlex"]);
        assert_eq!(article_sources(9), ["Europe PMC PubMed Mirror"]);
    }

    #[test]
    fn each_source_sends_its_own_record_of_an_article() {
        // PubMed's record of the fifth article, through Europe PMC, its
        // abstract in markup, and OpenAlex's work of it, the abstract
        // rebuilt from its words: the same DOI and PMID.
        let (pubmed, openalex) = (record_of(PUBMED, 4), record_of(OPENALEX, 4));
        assert_eq!(pubmed.id, "PMID:21689406");
        assert_eq!(openalex.id, "W2154503433");
        assert_eq!(pubmed.doi.as_deref(), Some("10.1186/1471-2296-12-52"));
        assert_eq!((&openalex.doi, &openalex.pmid), (&pubmed.doi, &pubmed.pmid));
        let starts = |record: &SourceRecord, start| {
            record
                .abstract_text
                .as_deref()
                .is_some_and(|text| text.starts_with(start))
        };
        assert!(starts(pubmed, "<h4>Background</h4>Excessive use"));
        assert!(starts(openalex, "BACKGROUND: Excessive use"));
        assert_eq!(pubmed.authors[0], "Bjerrum, Lars");
        assert_eq!(openalex.authors[0], "Lars Bjerrum");
        // A preprint of the fourteenth, on Research Square, which OpenAlex
        // has as a work of its own too.
        let preprint = record_of(PREPRINTS, 13);
        assert_eq!(preprint.doi.as_deref(), Some("10.21203/rs.3.rs-44737/v2"));
        assert!(
            sample_records(OPENALEX)
                .iter()
                .any(|record| record.article == 13 && record.doi == preprint.doi)
        );
        // Where PubMed doesn't have an article, its record is the sample's.
        let sample = record_of(PUBMED, 94);
        assert_eq!(
            (sample.id.as_ref(), &sample.pmid),
            ("sample:pubmed:94", &None)
        );
        assert_eq!(llm_model(), "claude-opus-5-5");
    }

    #[test]
    fn records_flow_down_the_rows_and_deduplicate_keeps_one_of_each() {
        use LevelKind::*;
        // PubMed's 60 and OpenAlex's 75 records come down; the LLM finds 34
        // of them duplicates, and every row under it gets the other 101:
        // one of each article, and a conference abstract it judged a report
        // of its own. The first row receives none and the last forwards
        // none.
        assert_eq!(
            record_counts(&[
                sources(&[PUBMED, OPENALEX]),
                dedup(MatchBy::Llm),
                row(AiClassifiers, None),
                row(AiAnalysis, Some(Analysis::CountRecords)),
            ]),
            [
                counts(None, Some(135), 135),
                counts(Some(135), Some(101), 101),
                counts(Some(101), Some(101), 101),
                counts(Some(101), None, 101),
            ]
        );
        // With the preprints too, 141 records.
        assert_eq!(
            record_counts(&[
                sources(&[PREPRINTS, PUBMED, OPENALEX]),
                row(AiClassifiers, None),
                dedup(MatchBy::Llm),
            ]),
            [
                counts(None, Some(141), 141),
                counts(Some(141), Some(141), 141),
                counts(Some(141), None, 101),
            ]
        );
        // A row with no boxes, which no arrow runs to, receives and forwards
        // nothing, nor do the rows under it.
        let empty = RecordRow::default();
        assert_eq!(
            record_counts(&[
                sources(&[OPENALEX]),
                empty,
                row(AiClassifiers, None),
                row(AiAnalysis, Some(Analysis::CountRecords)),
            ]),
            [
                counts(None, Some(75), 75),
                counts(Some(0), Some(0), 0),
                counts(Some(0), Some(0), 0),
                counts(Some(0), None, 0),
            ]
        );
    }

    #[test]
    fn records_keep_their_sources_and_deduplicate_keeps_the_first_copy() {
        let flow = record_flow(&[
            sources(&[PUBMED, OPENALEX]),
            row(LevelKind::AiAnalysis, Some(Analysis::Deduplicate)),
        ]);
        // The sources' records come down source by source: the fifth
        // article's from PubMed Mirror, then from OpenAlex.
        let received = &flow[1].received;
        assert_eq!(received[0], record(PUBMED, "PMID:21689406"));
        assert_eq!(received.iter().filter(|r| r.article == 4).count(), 2);
        // Deduplicate keeps the first of them, PubMed Mirror's, and
        // OpenAlex's of the articles it alone holds. By their identifiers,
        // the default, it finds 27 of the 35 duplicates: not the copies of
        // the three Chinese articles with no DOI, whose titles it can't key,
        // nor the other works OpenAlex has, each with a DOI of its own.
        let kept = &flow[1].kept;
        assert_eq!(kept.len(), 108);
        assert!(kept.contains(&record(PUBMED, "PMID:21689406")));
        assert!(!kept.contains(&record(OPENALEX, "W2154503433")));
        assert!(kept.contains(&record_at(OPENALEX, 0)));
        assert!(kept.contains(&record(PUBMED, "sample:pubmed:94")));
        assert!(kept.contains(&record(OPENALEX, "sample:openalex:94")));
    }

    /// The first record of `article` that `route` sends.
    fn record_at(route: &str, article: usize) -> Record {
        record(route, &record_of(route, article).id)
    }

    #[test]
    fn each_way_finds_the_duplicates_it_can_tell() {
        let all = [PREPRINTS, PUBMED, OPENALEX];
        let received = &record_flow(&[sources(&all), dedup(MatchBy::Identifiers)])[1].received;
        let duplicates = |by| received.len() - deduplicated(received, by).len();
        // Of the 141 records, 41 are of an article another is of. The
        // identifiers find 30, those that share a DOI; the text 5, those
        // sent word for word; and the LLM 40, all but a conference
        // abstract.
        let articles: HashSet<usize> = received.iter().map(|record| record.article).collect();
        assert_eq!((received.len(), received.len() - articles.len()), (141, 41));
        assert_eq!(MatchBy::ALL.map(duplicates), [30, 5, 40]);
        let kept = |by, record| deduplicated(received, by).contains(&record);
        // PubMed's abstract of the fifth article has its headings in
        // markup, "<h4>Background</h4>", and OpenAlex's in capitals,
        // "BACKGROUND:": the DOI and the LLM find OpenAlex's a duplicate,
        // the text not.
        let openalex = record(OPENALEX, "W2154503433");
        assert!(!kept(MatchBy::Identifiers, openalex.clone()));
        assert!(kept(MatchBy::Content, openalex.clone()));
        assert!(!kept(MatchBy::Llm, openalex));
        // The fifty-first was posted twice on Research Square, each with a
        // DOI of its own: the text and the LLM find the second a duplicate,
        // the DOIs not.
        let second = record(PREPRINTS, "PPR:PPR564226");
        assert!(kept(MatchBy::Identifiers, second.clone()));
        assert!(!kept(MatchBy::Content, second.clone()));
        assert!(!kept(MatchBy::Llm, second));
        // A conference abstract of the sixty-sixth's study the LLM judged a
        // report of its own.
        assert!(kept(MatchBy::Llm, record(OPENALEX, "W2749087636")));
        // Two sources: PubMed Mirror's 60 records and OpenAlex's 75, 35
        // duplicates.
        let received =
            &record_flow(&[sources(&[PUBMED, OPENALEX]), dedup(MatchBy::Llm)])[1].received;
        let duplicates = |by| received.len() - deduplicated(received, by).len();
        assert_eq!(MatchBy::ALL.map(duplicates), [27, 4, 34]);
    }

    #[test]
    fn the_filter_passes_on_the_records_whose_articles_give_an_answer_it_keeps() {
        use LevelKind::*;
        let filter = AnswerFilter {
            key: "2/p".into(),
            prompt: "p".into(),
            label: "Study design".into(),
            answers: vec!["yes".into(), "no".into(), "maybe".into()],
        };
        let kept = |answers: &[&str]| KeptAnswers {
            filter: filter.clone(),
            answers: answers.iter().map(|answer| (*answer).into()).collect(),
        };
        let rows = |kept: Vec<KeptAnswers>| {
            vec![
                sources(&[PUBMED, OPENALEX]),
                row(AiClassifiers, None),
                RecordRow {
                    kept,
                    ..row(AiAnalysis, Some(Analysis::AiFilter))
                },
                row(AiAnalysis, Some(Analysis::CountRecords)),
            ]
        };
        let articles = &Reviews::sample().articles;
        let giving = |answers: &[&str], records: &[Record]| {
            records
                .iter()
                .filter(|record| {
                    articles[record.article]
                        .answer(&filter)
                        .is_some_and(|answer| answers.contains(&answer.as_ref()))
                })
                .count()
        };
        // Keeping nothing picked, it passes on all 135.
        let flow = record_flow(&rows(Vec::new()));
        assert_eq!(flow[3].received.len(), 135);
        // Keeping "yes", those whose articles answer yes, which Count
        // records under it receives; with "maybe" too, those as well.
        let all = &flow[2].received;
        let yes = giving(&["yes"], all);
        assert!(0 < yes && yes < 135);
        let flow = record_flow(&rows(vec![kept(&["yes"])]));
        assert_eq!(flow[2].kept.len(), yes);
        assert_eq!(flow[3].received, flow[2].kept);
        assert!(
            flow[3]
                .received
                .iter()
                .all(|record| kept(&["yes"]).keeps(&articles[record.article]))
        );
        let flow = record_flow(&rows(vec![kept(&["yes", "maybe"])]));
        assert_eq!(flow[3].received.len(), giving(&["yes", "maybe"], all));
    }

    #[test]
    fn counts_have_a_space_between_each_three_digits() {
        assert_eq!(format_count(100_000), "100 000");
        assert_eq!(format_count(1_234_567), "1 234 567");
        assert_eq!(format_count(200), "200");
        assert_eq!(format_count(0), "0");
    }
}
