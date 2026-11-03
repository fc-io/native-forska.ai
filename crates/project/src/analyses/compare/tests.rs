use std::path::Path;

use super::page::stats_values;
use super::{
    Agreement, Answer, ArticleJudgments, CompareSettings, ImportedProject, Judge, Judgments,
    PairStats, ProjectKind, catalogue, pair_stats, row_answer,
};
use crate::reviews::{AnswerFilter, Reviews};

use Answer::{Maybe, No, Yes};

/// `count` articles answered `judge` by the judge and `reference` by the
/// reference.
fn answered(
    count: usize,
    judge: Option<Answer>,
    reference: Option<Answer>,
) -> impl Iterator<Item = (Option<Answer>, Option<Answer>)> {
    std::iter::repeat_n((judge, reference), count)
}

fn close(value: Option<f64>, expected: f64) -> bool {
    value.is_some_and(|value| (value - expected).abs() < 1e-9)
}

#[test]
fn kappa_sensitivity_and_specificity_compare_include_with_exclude() {
    // The textbook pair: 20 both yes, 15 both no, and 15 apart; the
    // judges agree on 70%, chance alone on 50%, so kappa is 0.4.
    let stats = pair_stats(
        answered(20, Some(Yes), Some(Yes))
            .chain(answered(5, Some(Yes), Some(No)))
            .chain(answered(10, Some(No), Some(Yes)))
            .chain(answered(15, Some(No), Some(No))),
    );
    assert_eq!(
        (stats.overlap, stats.conflicts, stats.true_conflicts),
        (50, 15, 15)
    );
    assert!(close(stats.kappa, 0.4), "{:?}", stats.kappa);
    // Of the 30 the reference includes, the judge includes 20; of the 20
    // it excludes, 15.
    assert!(close(stats.sensitivity, 20. / 30.));
    assert!(close(stats.specificity, 15. / 20.));

    // Maybe is Include: maybe against yes is a conflict, not a true one,
    // and articles only one of them answered don't count.
    let stats = pair_stats(
        answered(4, Some(Yes), Some(Yes))
            .chain(answered(1, Some(Maybe), Some(Yes)))
            .chain(answered(3, Some(No), Some(No)))
            .chain(answered(1, Some(Yes), Some(No)))
            .chain(answered(1, Some(No), Some(Maybe)))
            .chain(answered(2, None, Some(Yes)))
            .chain(answered(2, Some(No), None)),
    );
    assert_eq!(
        (stats.overlap, stats.conflicts, stats.true_conflicts),
        (10, 3, 2)
    );
    // Agreeing on 8 of 10, each including 6: chance is 0.52.
    assert!(close(stats.kappa, (0.8 - 0.52) / 0.48), "{:?}", stats.kappa);
    assert!(close(stats.sensitivity, 5. / 6.));
    assert!(close(stats.specificity, 3. / 4.));
}

#[test]
fn statistics_with_nothing_to_go_on_are_none() {
    // No article both answered.
    assert_eq!(
        pair_stats(answered(3, Some(Yes), None).chain(answered(2, None, Some(No)))),
        PairStats::default()
    );
    // Both include everything: chance alone has them agree, so no kappa,
    // and with nothing excluded, no specificity.
    let stats = pair_stats(answered(4, Some(Yes), Some(Maybe)));
    assert_eq!(
        (stats.overlap, stats.conflicts, stats.true_conflicts),
        (4, 4, 0)
    );
    assert_eq!((stats.kappa, stats.specificity), (None, None));
    assert!(close(stats.sensitivity, 1.));
    // Agreeing on each, of both kinds, is a kappa of 1.
    let stats =
        pair_stats(answered(3, Some(Yes), Some(Yes)).chain(answered(2, Some(No), Some(No))));
    assert!(close(stats.kappa, 1.));
    // Disagreeing on each is the lowest.
    let stats =
        pair_stats(answered(3, Some(Yes), Some(No)).chain(answered(3, Some(No), Some(Yes))));
    assert!(close(stats.kappa, -1.));
    assert!(close(stats.sensitivity, 0.) && close(stats.specificity, 0.));
}

#[test]
fn the_statistics_read_as_counts_and_rates() {
    let stats = pair_stats(
        answered(20, Some(Yes), Some(Yes))
            .chain(answered(5, Some(Yes), Some(No)))
            .chain(answered(10, Some(No), Some(Yes)))
            .chain(answered(15, Some(No), Some(No))),
    );
    assert_eq!(
        stats_values(&stats),
        ["50", "15", "15", "0.400", "66.7%", "75.0%"]
    );
    assert_eq!(
        stats_values(&PairStats::default()),
        ["0", "0", "0", "N/A", "N/A", "N/A"]
    );
}

fn filter(prompt: &str, answers: &[&str]) -> AnswerFilter {
    AnswerFilter {
        key: format!("2/{prompt}").into(),
        prompt: prompt.to_string().into(),
        label: prompt.to_string().into(),
        answers: answers
            .iter()
            .map(|answer| answer.to_string().into())
            .collect(),
    }
}

#[test]
fn the_row_answers_as_its_ai_classifiers_together() {
    assert_eq!(Answer::of("Yes"), Some(Yes));
    assert_eq!(Answer::of("include"), Some(Yes));
    assert_eq!(Answer::of(" NO "), Some(No));
    assert_eq!(Answer::of("unsure"), Some(Maybe));
    assert_eq!(Answer::of("adults"), None);
    // A prompt that allows one answer gives every article that answer.
    let article = &Reviews::sample().articles[0];
    let (yes, no, maybe) = (
        filter("y", &["yes"]),
        filter("n", &["no"]),
        filter("m", &["maybe"]),
    );
    let custom = filter("c", &["adults"]);
    let answer = |filters: &[&AnswerFilter]| {
        let filters: Vec<AnswerFilter> = filters.iter().map(|filter| (*filter).clone()).collect();
        row_answer(article, &filters)
    };
    assert_eq!(answer(&[&yes]), Some(Yes));
    // One no excludes it; else one maybe leaves it maybe.
    assert_eq!(answer(&[&yes, &maybe]), Some(Maybe));
    assert_eq!(answer(&[&maybe, &no, &yes]), Some(No));
    // Answers that aren't decisions don't count.
    assert_eq!(answer(&[&custom, &yes]), Some(Yes));
    assert_eq!(answer(&[&custom]), None);
    assert_eq!(answer(&[]), None);
}

/// The judgments of the 100 sample articles, the row answering as a yes,
/// no or maybe prompt does, against `projects`.
fn sample_judgments(projects: &[&str]) -> Judgments {
    let projects = projects
        .iter()
        .map(|id| {
            catalogue()
                .iter()
                .find(|project| project.id == *id)
                .cloned()
                .expect("a catalogue project")
        })
        .collect();
    let articles: Vec<usize> = (0..100).collect();
    Judgments::new(
        &articles,
        &[filter("design", &["yes", "no", "maybe"])],
        projects,
    )
}

#[test]
fn other_projects_agree_with_the_row_at_their_rates_and_miss_some_articles() {
    let judgments = sample_judgments(&[
        "stewardship-opus",
        "stewardship-pilot",
        "covidence-dual-screening",
        "covidence-resolutions",
    ]);
    assert_eq!(judgments.articles.len(), 100);
    // The same each time.
    assert_eq!(
        judgments,
        sample_judgments(&[
            "stewardship-opus",
            "stewardship-pilot",
            "covidence-dual-screening",
            "covidence-resolutions",
        ])
    );
    let stats: Vec<PairStats> = (0..4)
        .map(|ix| {
            pair_stats(
                judgments
                    .articles
                    .iter()
                    .map(|article| (article.row, article.answer(Judge::Project(ix)))),
            )
        })
        .collect();
    // Opus covers nearly every article and agrees on most; the pilot
    // agrees less.
    assert!(
        stats[0].overlap >= 90 && stats[0].overlap < 100,
        "{:?}",
        stats[0]
    );
    let agreement = |stats: &PairStats| 1. - stats.conflicts as f64 / stats.overlap as f64;
    assert!(agreement(&stats[0]) > 0.8, "{:?}", stats[0]);
    assert!(agreement(&stats[1]) < agreement(&stats[0]), "{stats:?}");
    assert!(
        stats[0].kappa.is_some_and(|kappa| kappa > 0.6),
        "{:?}",
        stats[0]
    );
    assert!(
        stats[2].kappa.is_some_and(|kappa| kappa > 0.4),
        "{:?}",
        stats[2]
    );
    // The conflict resolutions settle a few articles, yes or no.
    assert!(
        stats[3].overlap > 5 && stats[3].overlap < 40,
        "{:?}",
        stats[3]
    );
    assert!(
        judgments
            .articles
            .iter()
            .filter_map(|article| article.answer(Judge::Project(3)))
            .all(|answer| answer != Maybe)
    );
    // Each answer is one of the three, and the projects disagree somewhere.
    assert!(
        judgments
            .articles
            .iter()
            .any(|article| article.agreement() == Some(Agreement::Conflict))
    );
    assert!(
        judgments
            .articles
            .iter()
            .any(|article| article.agreement() == Some(Agreement::Agree))
    );
}

#[test]
fn the_row_is_compared_with_each_project_and_projects_with_those_people_judged() {
    let judgments = sample_judgments(&[
        "stewardship-opus",
        "stewardship-gpt",
        "covidence-resolutions",
        "covidence-dual-screening",
    ]);
    let pairs: Vec<(Judge, Judge)> = judgments
        .comparisons()
        .iter()
        .map(|comparison| (comparison.judge, comparison.reference))
        .collect();
    use Judge::{Project, Row};
    assert_eq!(
        pairs,
        [
            (Row, Project(0)),
            (Row, Project(1)),
            (Row, Project(2)),
            (Row, Project(3)),
            // The AI projects against the resolutions and the humans; the
            // humans against the resolutions, ranked higher though picked
            // first. Two AI projects aren't compared.
            (Project(0), Project(2)),
            (Project(0), Project(3)),
            (Project(1), Project(2)),
            (Project(1), Project(3)),
            (Project(3), Project(2)),
        ]
    );
    assert_eq!(judgments.name(Row), "This row");
    assert_eq!(
        judgments.name(Project(2)),
        "Covidence: conflict resolutions"
    );
    // Two AI projects alone: the row against each.
    assert_eq!(
        sample_judgments(&["stewardship-opus", "stewardship-gpt"])
            .comparisons()
            .len(),
        2
    );
}

#[test]
fn an_article_received_twice_is_judged_once() {
    let judgments = Judgments::new(&[3, 1, 3, 2, 1], &[], Vec::new());
    let articles: Vec<usize> = judgments
        .articles
        .iter()
        .map(|article| article.article)
        .collect();
    assert_eq!(articles, [3, 1, 2]);
    // With no AI Classifier answering, the row has no answers.
    assert!(
        judgments
            .articles
            .iter()
            .all(|article| article.row.is_none())
    );
}

#[test]
fn an_article_agrees_once_two_judges_answered_alike() {
    let article = |row, projects: &[Option<Answer>]| ArticleJudgments {
        article: 0,
        row,
        projects: projects.to_vec(),
    };
    assert_eq!(article(Some(Yes), &[None, None]).agreement(), None);
    assert_eq!(article(None, &[]).agreement(), None);
    assert_eq!(
        article(Some(Yes), &[None, Some(Yes)]).agreement(),
        Some(Agreement::Agree)
    );
    assert_eq!(
        article(None, &[Some(No), Some(No), Some(Maybe)]).agreement(),
        Some(Agreement::Conflict)
    );
}

#[test]
fn the_catalogue_has_projects_of_every_kind() {
    let kinds: Vec<ProjectKind> = catalogue().iter().map(|project| project.kind).collect();
    for kind in ProjectKind::ALL {
        assert!(kinds.contains(&kind), "{kind:?}");
    }
    assert!(
        catalogue()
            .iter()
            .filter(|project| project.kind == ProjectKind::Ai)
            .all(|project| project.model.is_some())
    );
    let ids: std::collections::HashSet<&str> = catalogue()
        .iter()
        .map(|project| project.id.as_ref())
        .collect();
    assert_eq!(ids.len(), catalogue().len());
}

#[test]
fn an_imported_project_is_named_for_its_file_and_its_kind_guessed() {
    let kind = |name: &str| ProjectKind::of_file(Path::new(name));
    assert_eq!(kind("/tmp/review_412_covidence.json"), ProjectKind::Human);
    assert_eq!(kind("decisions.csv"), ProjectKind::Human);
    assert_eq!(
        kind("Conflict resolutions.csv"),
        ProjectKind::ConflictResolution
    );
    assert_eq!(kind("stewardship-opus.json"), ProjectKind::Ai);
    let project = ImportedProject::from_file("imported-3".into(), Path::new("/a/review 412.csv"));
    assert_eq!(project.name, "review 412");
    assert_eq!(project.file.as_deref(), Some("review 412.csv"));
    assert_eq!(project.kind, ProjectKind::Human);
    let shown = project.project();
    assert_eq!(
        (shown.id.as_ref(), shown.kind),
        ("imported-3", ProjectKind::Human)
    );
    assert_eq!(shown.file.as_deref(), Some("review 412.csv"));
}

#[test]
fn the_ids_picked_are_listed_in_the_pages_order() {
    let mut settings = CompareSettings {
        selected: [
            "imported-2",
            "zzz-gone",
            "covidence-resolutions",
            "stewardship-gpt",
        ]
        .into_iter()
        .map(Into::into)
        .collect(),
        imported: vec![
            ImportedProject::from_file("imported-2".into(), Path::new("b.json")),
            ImportedProject::from_file("imported-7".into(), Path::new("c.json")),
        ],
    };
    assert_eq!(
        settings.selected_ids(),
        [
            "stewardship-gpt",
            "covidence-resolutions",
            "imported-2",
            "zzz-gone"
        ]
    );
    assert_eq!(settings.next_imported_id(), "imported-8");
    settings.imported.clear();
    assert_eq!(settings.next_imported_id(), "imported-1");
    assert_eq!(settings.projects().len(), catalogue().len());
}
