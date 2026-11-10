//! The records each row receives and forwards, faked for the prototype from
//! the sample articles (see [`Reviews::sample`]): each data source holds
//! some of them, a record each, and an article two sources hold comes down
//! twice, until Deduplicate keeps one of its records. Each source's record
//! says what it says of the article (see [`record_citation`]), so that the
//! ways Deduplicate finds duplicates by find some of them and not others.
//! A Filter row passes on those whose articles give the answers it keeps.
//! The pages that work
//! on what a row receives, an analysis's, Compare's and a human
//! classification box's, take it from the row's setup (see
//! [`received_records`](crate::setup::received_records)), Compare and a
//! human classification box each article once.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use gpui_kit::SharedString;

use crate::{
    analyses::{Analysis, Citation, MatchBy, without_headings},
    data_sources::SAMPLE_IMPORT_ROUTES,
    level::LevelKind,
    reviews::{AnswerFilter, Article, ArticleDetails, Reviews},
};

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
/// duplicates. Any other source holds none.
pub fn source_records(route: &str) -> Vec<usize> {
    let holds: fn(usize) -> bool = match route {
        OPENALEX_ROUTE => |ix| ix % 10 < 7,
        EUROPE_PMC_PUBMED_ROUTE => |ix| ix % 10 >= 4,
        EUROPE_PMC_PREPRINTS_ROUTE => |ix| ix % 5 == 0,
        _ => return Vec::new(),
    };
    (0..Reviews::sample().articles.len())
        .filter(|&ix| holds(ix))
        .collect()
}

/// What the record of the sample article `article` that the data source
/// `route` sends says of it, faked for the prototype from the sample's
/// details of it, which come from Europe PMC's PubMed mirror:
///
/// - Europe PMC PubMed Mirror sends them as they are: the DOI, which 93
///   of the 100 articles have, the title, the authors, the year and the
///   abstract, with the section headings ("BACKGROUND:") 68 have, and a
///   PMID, made up.
/// - OpenAlex sends the DOI and no PMID, and the abstract as it rebuilds it
///   from its index of the abstract's words, without the section headings.
/// - Europe PMC preprints sends the preprint's own DOI, made up, and no
///   PMID, and of every other ten articles, the abstract in the markup of
///   its XML (`<jats:p>`).
///
/// So the DOIs find the copies OpenAlex and PubMed Mirror send of an
/// article that has one, but not a preprint's; the text finds the
/// preprints PubMed Mirror sends too, unless in markup, and OpenAlex's
/// copies of the articles without headings; and the LLM finds them all.
/// None for any other source, which holds none (see [`source_records`]).
pub fn record_citation(route: &str, article: usize) -> Option<Citation> {
    let route = [
        EUROPE_PMC_PREPRINTS_ROUTE,
        EUROPE_PMC_PUBMED_ROUTE,
        OPENALEX_ROUTE,
    ]
    .into_iter()
    .find(|known| *known == route)?;
    let id = &Reviews::sample().articles.get(article)?.id;
    let details = ArticleDetails::sample(id)?;
    let text = |text: &Option<SharedString>| text.as_ref().map(ToString::to_string);
    let year = details
        .article_metadata
        .iter()
        .find(|line| line.label == "year")
        .map(|line| line.value.to_string());
    let mut citation = Citation {
        doi: text(&details.doi),
        pmid: None,
        title: text(&details.article_title),
        year,
        authors: details
            .article_authors
            .iter()
            .map(ToString::to_string)
            .collect(),
        abstract_text: text(&details.article_summary),
    };
    match route {
        EUROPE_PMC_PUBMED_ROUTE => citation.pmid = Some((30_000_000 + article * 7_919).to_string()),
        OPENALEX_ROUTE => {
            citation.abstract_text = citation.abstract_text.map(|text| {
                without_headings(&text)
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
            })
        }
        _ => {
            citation.doi = Some(format!(
                "10.1101/2025.{:02}.{:06}",
                1 + article % 12,
                600_000 + article
            ));
            if (article / 10) % 2 == 1 {
                citation.abstract_text = citation
                    .abstract_text
                    .map(|text| format!("<jats:p>{text}</jats:p>"));
            }
        }
    }
    Some(citation)
}

/// The keys of the records the sample's sources send, by route, then by
/// article, each way (see [`MatchBy::key`]): worked out once, as the 🔬
/// page counts the records each time it draws.
type RecordKeys = HashMap<&'static str, HashMap<usize, [Option<String>; 3]>>;

static RECORD_KEYS: LazyLock<RecordKeys> = LazyLock::new(|| {
    SAMPLE_IMPORT_ROUTES
        .iter()
        .map(|(_, route)| {
            let keys = source_records(route)
                .into_iter()
                .filter_map(|article| {
                    let citation = record_citation(route, article)?;
                    Some((article, MatchBy::ALL.map(|by| by.key(&citation))))
                })
                .collect();
            (*route, keys)
        })
        .collect()
});

/// The key `by` gives `record` (see [`MatchBy::key`]): none for one it
/// can't key.
fn record_key(record: &Record, by: MatchBy) -> Option<&'static str> {
    RECORD_KEYS
        .get(record.source.as_ref())?
        .get(&record.article)?[by as usize]
        .as_deref()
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
                        source_records(route).into_iter().map(|article| Record {
                            article,
                            source: route.clone(),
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
        // Other sources hold none.
        assert_eq!(count("imported-file:a.ris"), 0);
        // The sources that hold an article, by name.
        assert_eq!(article_sources(0), ["Europe PMC preprints", "OpenAlex"]);
        assert_eq!(article_sources(4), ["Europe PMC PubMed Mirror", "OpenAlex"]);
        assert_eq!(article_sources(9), ["Europe PMC PubMed Mirror"]);
    }

    #[test]
    fn records_flow_down_the_rows_and_deduplicate_keeps_one_of_each() {
        use LevelKind::*;
        // PubMed's 60 and OpenAlex's 70 records come down; the LLM finds
        // 30 of them duplicates, and every row under it gets the other 100.
        // The first row receives none and the last forwards none.
        assert_eq!(
            record_counts(&[
                sources(&[PUBMED, OPENALEX]),
                dedup(MatchBy::Llm),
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
                dedup(MatchBy::Llm),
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
        // OpenAlex's of the articles it alone holds. By their identifiers,
        // the default, it doesn't find the copies of the three articles
        // with no DOI that both hold: PubMed Mirror's has a PMID, and
        // OpenAlex's is keyed by title, year and first author.
        let kept = &flow[1].kept;
        assert_eq!(kept.len(), 103);
        assert!(kept.contains(&record(4, PUBMED)) && !kept.contains(&record(4, OPENALEX)));
        assert!(kept.contains(&record(0, OPENALEX)));
        assert!(kept.contains(&record(94, PUBMED)) && kept.contains(&record(94, OPENALEX)));
    }

    #[test]
    fn each_way_finds_the_duplicates_it_can_tell() {
        let all = [PREPRINTS, PUBMED, OPENALEX];
        let received = &record_flow(&[sources(&all), dedup(MatchBy::Identifiers)])[1].received;
        let duplicates = |by| received.len() - deduplicated(received, by).len();
        // Of the 150 records, 50 are duplicates. The identifiers find the
        // 27 copies OpenAlex and PubMed Mirror send of articles with a DOI,
        // but no preprint's, whose DOI is its own; the text the 15 sent
        // word for word; and the LLM, looking past headings and markup,
        // all 50.
        assert_eq!(duplicates(MatchBy::Identifiers), 27);
        assert_eq!(duplicates(MatchBy::Content), 15);
        assert_eq!(duplicates(MatchBy::Llm), 50);
        let kept = |by, article, source: &str| {
            deduplicated(received, by).contains(&Record {
                article,
                source: source.into(),
            })
        };
        // The fifth article's preprint and PubMed Mirror's copy have the
        // same title and abstract, and different DOIs: the text finds
        // PubMed Mirror's a duplicate of the preprint, the identifiers not.
        assert!(kept(MatchBy::Identifiers, 5, PUBMED));
        assert!(!kept(MatchBy::Content, 5, PUBMED));
        // OpenAlex's has no section headings, so only the DOI and the LLM
        // find it.
        assert!(!kept(MatchBy::Identifiers, 5, OPENALEX));
        assert!(kept(MatchBy::Content, 5, OPENALEX));
        assert!(!kept(MatchBy::Llm, 5, OPENALEX));
        // The sixteenth's preprint has its abstract in markup.
        assert!(kept(MatchBy::Content, 15, PUBMED));
        assert!(!kept(MatchBy::Llm, 15, PUBMED));
        // Two sources: PubMed Mirror's 60 records and OpenAlex's 70.
        let received =
            &record_flow(&[sources(&[PUBMED, OPENALEX]), dedup(MatchBy::Llm)])[1].received;
        let duplicates = |by| received.len() - deduplicated(received, by).len();
        assert_eq!(MatchBy::ALL.map(duplicates), [27, 8, 30]);
    }

    #[test]
    fn each_source_sends_what_it_says_of_an_article() {
        let citation = |route| record_citation(route, 4).expect("a record of it");
        let (pubmed, openalex, preprint) =
            (citation(PUBMED), citation(OPENALEX), citation(PREPRINTS));
        // PubMed Mirror's as the sample has it, with a PMID and the
        // abstract's section headings.
        assert_eq!(pubmed.doi.as_deref(), Some("10.1186/1471-2296-12-52"));
        assert!(pubmed.pmid.is_some());
        assert!(
            pubmed
                .abstract_text
                .as_deref()
                .is_some_and(|text| text.starts_with("BACKGROUND: "))
        );
        assert_eq!(pubmed.year.as_deref(), Some("2011"));
        // OpenAlex's with the DOI, no PMID and no headings.
        assert_eq!(openalex.doi, pubmed.doi);
        assert_eq!(openalex.pmid, None);
        let text = openalex.abstract_text.as_deref().unwrap_or_default();
        assert!(text.starts_with("Excessive use") && !text.contains("METHODS:"));
        assert_eq!(
            (&openalex.title, &openalex.authors),
            (&pubmed.title, &pubmed.authors)
        );
        // A preprint's with a DOI of its own.
        assert!(
            preprint
                .doi
                .as_deref()
                .is_some_and(|doi| doi.starts_with("10.1101/"))
        );
        assert_eq!(preprint.abstract_text, pubmed.abstract_text);
        let marked = record_citation(PREPRINTS, 15).and_then(|citation| citation.abstract_text);
        assert!(marked.is_some_and(|text| text.starts_with("<jats:p>")));
        // A source that holds none sends none.
        assert_eq!(record_citation("imported-file:a.ris", 4), None);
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
        // Keeping nothing picked, it passes on all 130.
        let flow = record_flow(&rows(Vec::new()));
        assert_eq!(flow[3].received.len(), 130);
        // Keeping "yes", those whose articles answer yes, which Count
        // records under it receives; with "maybe" too, those as well.
        let all = &flow[2].received;
        let yes = giving(&["yes"], all);
        assert!(0 < yes && yes < 130);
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
