//! The records each row receives and forwards, faked for the prototype from
//! the sample articles (see [`Reviews::sample`]): each data source holds
//! some of them, a record each, and an article two sources hold comes down
//! twice, until Deduplicate keeps one of its records.

use std::collections::HashSet;

use gpui_kit::SharedString;

use crate::{analyses::Analysis, data_sources::ImportGroup, level::LevelKind, reviews::Reviews};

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

/// The records the data source `route` sends, each the index of the sample
/// article it is a record of, faked for the prototype. Of each ten articles
/// in a row, OpenAlex holds the first seven, the Europe PMC PubMed Mirror
/// the last six and Europe PMC preprints the first and the sixth: 70, 60
/// and 20 records, which hold each of the 100 articles once at least, and
/// 40 of them in two or three, so that 50 of the 150 records are
/// duplicates. A Covidence import holds the 24 articles a Covidence import
/// brought in; any other source none.
pub fn source_records(route: &str) -> Vec<usize> {
    let holds: fn(usize, bool) -> bool = match route {
        OPENALEX_ROUTE => |ix, _| ix % 10 < 7,
        EUROPE_PMC_PUBMED_ROUTE => |ix, _| ix % 10 >= 4,
        EUROPE_PMC_PREPRINTS_ROUTE => |ix, _| ix % 5 == 0,
        _ if ImportGroup::of(route) == ImportGroup::Covidence => |_, covidence| covidence,
        _ => return Vec::new(),
    };
    Reviews::sample()
        .articles
        .iter()
        .enumerate()
        .filter(|(ix, article)| {
            let covidence = article
                .source_metadata
                .as_ref()
                .is_some_and(|metadata| metadata.covidence.is_some());
            holds(*ix, covidence)
        })
        .map(|(ix, _)| ix)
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

/// A record a data source sent: the sample article it is a record of, and
/// the source's route.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    pub article: usize,
    pub source: SharedString,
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
/// source, and an AI Classifier or Analysis or transformation row passes on all it
/// receives, but Deduplicate the first record of each article. A row takes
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
                        source_records(route).into_iter().map(|article| Record {
                            article,
                            source: route.clone(),
                        })
                    })
                    .collect(),
                Some(LevelKind::AiAnalysis) if row.analysis == Some(Analysis::Deduplicate) => {
                    let mut seen = HashSet::new();
                    received
                        .iter()
                        .filter(|record| seen.insert(record.article))
                        .cloned()
                        .collect()
                }
                Some(LevelKind::AiClassifiers | LevelKind::AiAnalysis) | None => received.clone(),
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
            analysis: None,
        }
    }

    fn row(kind: LevelKind, analysis: Option<Analysis>) -> RecordRow {
        RecordRow {
            kind: Some(kind),
            boxes: 1,
            sources: Vec::new(),
            analysis,
        }
    }

    fn counts(received: Option<u64>, forwarded: Option<u64>, kept: u64) -> RecordCounts {
        RecordCounts {
            received,
            forwarded,
            kept,
        }
    }

    #[test]
    fn the_sources_hold_the_sample_articles_some_of_them_twice() {
        let count = |route| source_records(route).len();
        assert_eq!(
            (count(PREPRINTS), count(PUBMED), count(OPENALEX)),
            (20, 60, 70)
        );
        // Together they hold each article, some of them in two or three.
        assert_eq!(held(&[PREPRINTS, PUBMED, OPENALEX]).len(), 100);
        assert_eq!(held(&[PUBMED, OPENALEX]).len(), 100);
        assert_eq!(held(&[PREPRINTS, PUBMED]).len(), 70);
        assert_eq!(held(&[PREPRINTS, OPENALEX]).len(), 70);
        // A source holds an article once.
        for route in [PREPRINTS, PUBMED, OPENALEX] {
            assert_eq!(held(&[route]).len(), count(route), "{route}");
        }
        // A Covidence import holds what Covidence brought in; others none.
        assert_eq!(count("covidence:2f8434fd"), 24);
        assert_eq!(count("imported-file:a.ris"), 0);
    }

    #[test]
    fn records_flow_down_the_rows_and_deduplicate_keeps_one_of_each() {
        use LevelKind::*;
        // PubMed's 60 and OpenAlex's 70 records come down; Deduplicate finds
        // 30 of them duplicates, and every row under it gets the other 100.
        // The first row receives none and the last forwards none.
        assert_eq!(
            record_counts(&[
                sources(&[PUBMED, OPENALEX]),
                row(AiAnalysis, Some(Analysis::Deduplicate)),
                row(AiClassifiers, None),
                row(AiAnalysis, Some(Analysis::CountRecords)),
            ]),
            [
                counts(None, Some(130), 130),
                counts(Some(130), Some(100), 100),
                counts(Some(100), Some(100), 100),
                counts(Some(100), None, 100),
            ]
        );
        // With the preprints too, 50 of the 150 records are duplicates.
        assert_eq!(
            record_counts(&[
                sources(&[PREPRINTS, PUBMED, OPENALEX]),
                row(AiClassifiers, None),
                row(AiAnalysis, Some(Analysis::Deduplicate)),
            ]),
            [
                counts(None, Some(150), 150),
                counts(Some(150), Some(150), 150),
                counts(Some(150), None, 100),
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
                counts(None, Some(70), 70),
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
        let record = |article, source: &str| Record {
            article,
            source: source.into(),
        };
        // The sources' records come down source by source: the fifth
        // article's from PubMed Mirror, then from OpenAlex.
        let received = &flow[1].received;
        assert_eq!(received[0], record(4, PUBMED));
        assert_eq!(received.iter().filter(|r| r.article == 4).count(), 2);
        // Deduplicate keeps the first of them, PubMed Mirror's, and
        // OpenAlex's of the articles it alone holds.
        let kept = &flow[1].kept;
        assert_eq!(kept.len(), 100);
        assert!(kept.contains(&record(4, PUBMED)) && !kept.contains(&record(4, OPENALEX)));
        assert!(kept.contains(&record(0, OPENALEX)));
    }

    #[test]
    fn counts_have_a_space_between_each_three_digits() {
        assert_eq!(format_count(100_000), "100 000");
        assert_eq!(format_count(1_234_567), "1 234 567");
        assert_eq!(format_count(200), "200");
        assert_eq!(format_count(0), "0");
    }
}
