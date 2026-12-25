use std::path::Path;

use super::page::stats_values;
use super::{
    Agreement, Answer, ArticleJudgments, CONFLICT_RESOLUTIONS, CompareProject, CompareSettings,
    HUMAN_SCREENING, ImportedProject, Judge, Judgments, OPUS_PROJECT, PairStats, ProjectKind,
    current_id, pair_stats, row_answer, seeded_projects,
};
use crate::answers::Allowed;
use crate::human_classifiers::sample_pending;
use crate::reviews::{AnswerFilter, ArticleDetails, Reviews};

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
        heading: None,
        model: None,
        allowed: Allowed::List(
            answers
                .iter()
                .map(|answer| answer.to_string().into())
                .collect(),
        ),
    }
}

#[test]
fn the_row_answers_as_the_project_its_ai_classifiers_stand_for() {
    assert_eq!(Answer::of("Yes"), Some(Yes));
    assert_eq!(Answer::of("include"), Some(Yes));
    assert_eq!(Answer::of(" NO "), Some(No));
    assert_eq!(Answer::of("unsure"), Some(Maybe));
    assert_eq!(Answer::of("adults"), None);
    // With an AI Classifier above it, the row answers each article as the
    // GPT-6-Astra project did on the server; without one, not at all.
    let filters = [filter("design", &["yes", "no", "maybe"])];
    let mut given = std::collections::HashSet::new();
    for article in &Reviews::sample().articles {
        let details = ArticleDetails::sample(&article.id).expect("its details");
        let decision = details.llm_summary_answer.as_deref().and_then(Answer::of);
        assert!(decision.is_some(), "{}", article.id);
        assert_eq!(row_answer(article, &filters), decision);
        assert_eq!(row_answer(article, &[]), None);
        given.extend(decision);
    }
    assert_eq!(given.len(), 3, "yes, no and maybe each");
}

/// The id the sample keeps the decisions of the seeded project `id` by.
fn sample_id(id: &str) -> &'static str {
    super::LEGACY_IDS
        .iter()
        .find(|(_, stem)| *stem == id)
        .map(|(legacy, _)| *legacy)
        .expect("a seeded project")
}

/// The seeded project `id`.
fn project(id: &str) -> CompareProject {
    seeded_projects()
        .into_iter()
        .find(|project| project.id == id)
        .expect("a seeded project")
}

/// The judgments of the 100 sample articles, the row answering as its
/// project did, against `projects`.
fn sample_judgments(projects: Vec<CompareProject>) -> Judgments {
    let articles: Vec<usize> = (0..100).collect();
    Judgments::new(
        &articles,
        &[filter("design", &["yes", "no", "maybe"])],
        projects,
    )
}

#[test]
fn the_seeded_projects_answer_each_article_as_on_the_server() {
    let projects = vec![
        project(OPUS_PROJECT),
        project(HUMAN_SCREENING),
        project(CONFLICT_RESOLUTIONS),
    ];
    let judgments = sample_judgments(projects.clone());
    assert_eq!(judgments.articles.len(), 100);
    let sample = &Reviews::sample().articles;
    let mut screened = 0;
    for article in &judgments.articles {
        let details = ArticleDetails::sample(&sample[article.article].id).unwrap();
        // The articles the sample's screening leaves to screen, which the
        // human projects have no answer for.
        let pending = sample_pending(&sample[article.article]);
        screened += usize::from(!pending);
        for (ix, project) in projects.iter().enumerate() {
            // Every other article has an answer from each, the server's.
            let answer = article.answer(Judge::Project(ix));
            if pending && project.kind != ProjectKind::Ai {
                assert_eq!(answer, None, "{} {}", project.id, details.id);
                continue;
            }
            assert!(answer.is_some(), "{} {}", project.id, details.id);
            assert_eq!(
                answer,
                Answer::of(&details.compared[sample_id(&project.id)]),
                "{}",
                project.id
            );
        }
        // A conflict resolution is yes or no.
        assert_ne!(article.answer(Judge::Project(2)), Some(Maybe));
    }
    // The row and the AI project answered every article, the human
    // projects those screened, and they disagree on some, agree on others.
    for comparison in judgments.comparisons() {
        let both_ai = [comparison.judge, comparison.reference]
            .into_iter()
            .all(|judge| matches!(judge, Judge::Row | Judge::Project(0)));
        let overlap = if both_ai { 100 } else { screened };
        assert_eq!(comparison.stats.overlap, overlap, "{comparison:?}");
    }
    let agreements = |agreement| {
        judgments
            .articles
            .iter()
            .filter(|article| article.agreement() == Some(agreement))
            .count()
    };
    assert!(agreements(Agreement::Conflict) > 0);
    assert!(agreements(Agreement::Agree) > 0);
}

#[test]
fn an_imported_project_answers_made_up_at_its_kinds_rates() {
    let imported = ImportedProject::from_file("imported-1".into(), Path::new("gpt.json")).project();
    let judgments = sample_judgments(vec![imported.clone()]);
    // The same each time.
    assert_eq!(judgments, sample_judgments(vec![imported]));
    let stats = judgments.comparisons()[0].stats;
    // An AI project's file covers most articles and agrees on most.
    assert!(stats.overlap >= 85 && stats.overlap < 100, "{stats:?}");
    assert!(stats.conflicts * 4 < stats.overlap, "{stats:?}");
}

#[test]
fn the_row_is_compared_with_each_project_and_projects_with_those_people_judged() {
    let other_ai = ImportedProject::from_file("imported-1".into(), Path::new("gpt.json")).project();
    let judgments = sample_judgments(vec![
        project(OPUS_PROJECT),
        other_ai.clone(),
        project(CONFLICT_RESOLUTIONS),
        project(HUMAN_SCREENING),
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
    assert_eq!(judgments.name(Project(2)), "Conflict resolutions");
    // Two AI projects alone: the row against each.
    assert_eq!(
        sample_judgments(vec![project(OPUS_PROJECT), other_ai])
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
fn the_seeded_projects_are_of_every_kind_their_rows_make_them() {
    let projects = seeded_projects();
    let kinds: Vec<(&str, ProjectKind, Option<&str>, &str)> = projects
        .iter()
        .map(|project| {
            let model = project.model.as_deref();
            (
                project.id.as_ref(),
                project.kind,
                model,
                project.judged_by.as_ref(),
            )
        })
        .collect();
    assert_eq!(
        kinds,
        [
            (
                CONFLICT_RESOLUTIONS,
                ProjectKind::ConflictResolution,
                None,
                "Resolved by a third reviewer"
            ),
            (
                OPUS_PROJECT,
                ProjectKind::Ai,
                Some("Claude Opus 5.5 (effort: high)"),
                "6 prompts"
            ),
            (HUMAN_SCREENING, ProjectKind::Human, None, "1 reviewer"),
        ]
    );
    // The ids of the catalogue builds before had pick them still.
    assert_eq!(current_id("cov8-opus"), OPUS_PROJECT);
    assert_eq!(current_id("human-screening"), HUMAN_SCREENING);
    assert_eq!(current_id("imported-2"), "imported-2");
}

#[test]
fn an_imported_project_is_named_for_its_file_and_its_kind_guessed() {
    let kind = |name: &str| ProjectKind::of_file(Path::new(name));
    assert_eq!(kind("/tmp/review_412.json"), ProjectKind::Ai);
    assert_eq!(kind("decisions.csv"), ProjectKind::Human);
    assert_eq!(kind("decisions.RIS"), ProjectKind::Human);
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
fn the_ids_picked_are_listed_sorted_with_the_catalogues_as_the_seeded_files() {
    let mut settings = CompareSettings {
        selected: ["imported-2", "zzz-gone", CONFLICT_RESOLUTIONS, "cov8-opus"]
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
        [CONFLICT_RESOLUTIONS, OPUS_PROJECT, "imported-2", "zzz-gone"]
    );
    assert_eq!(settings.next_imported_id(), "imported-8");
    settings.imported.clear();
    assert_eq!(settings.next_imported_id(), "imported-1");
    assert_eq!(settings.projects(seeded_projects()).len(), 3);
}
