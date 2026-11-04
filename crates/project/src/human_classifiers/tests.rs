//! The human classification boxes' TOML, decisions and counts, and the
//! projects Compare makes of project files.

use std::path::Path;

use gpui_kit::{AppContext as _, TestAppContext};

use super::{
    HumanBox, HumanKind, JudgeRow, Judging, Resolver, SAMPLE_MODEL, SAMPLE_RESOLUTIONS,
    SAMPLE_SCREENING, Verdict, count_line, in_conflict,
};
use crate::{
    analyses::compare::{Answer, ProjectKind, compare_project, import_project},
    file::{ProjectKey, SEEDED_PROJECTS, read_project, read_project_file},
    layout::Layout,
    level::LevelKind,
    reviews::{ArticleDetails, Reviews},
    tree::TreeItem,
};

/// A project file's TOML up to its second row.
const SOURCES: &str = "[[rows]]\nid = 1\nkind = \"data_sources\"\n\n[[rows]]\nid = 2\n";

/// The judges of the seeded "Conflict resolutions": its AI Classifiers,
/// GPT-6-Astra on six prompts, and its human screening.
fn judges() -> Vec<JudgeRow> {
    vec![
        JudgeRow {
            row: 2,
            name: "AI".into(),
            judging: Judging::Ai {
                model: Some(SAMPLE_MODEL.into()),
                prompts: 6,
            },
        },
        JudgeRow {
            row: 3,
            name: "Humans".into(),
            judging: Judging::Human(HumanBox::new(HumanKind::Screening)),
        },
    ]
}

#[test]
fn a_human_classification_rows_box_round_trips_through_the_toml() {
    for text in [
        "kind = \"human_classifier\"\n\n[rows.human]\nkind = \"screening\"\nreviewers = 3\nfile = \"covidence.csv\"\n",
        "kind = \"human_classifier\"\n\n[rows.human]\nkind = \"conflict_resolution\"\nsettles = [2]\nresolved_by = \"senior_reviewer\"\n",
        "kind = \"human_classifier\"\n",
        "kind = \"ai_classifier\"\nprompts = []\nmodel = \"Claude Opus 5.5 (effort: high)\"\n",
    ] {
        let layout = Layout::parse(&format!("{SOURCES}{text}")).unwrap();
        assert_eq!(Layout::parse(&layout.to_toml()).unwrap(), layout, "{text}");
    }
    let layout = Layout::parse(&format!(
        "{SOURCES}kind = \"human_classifier\"\n\n[rows.human]\nkind = \"conflict_resolution\"\n"
    ))
    .unwrap();
    let human = layout.rows()[1].human.clone().unwrap();
    assert_eq!(human, HumanBox::new(HumanKind::ConflictResolution));
    assert_eq!(
        human.resolved_by.unwrap_or_default(),
        Resolver::ThirdReviewer
    );
}

#[test]
fn a_box_on_the_wrong_row_or_of_the_other_kinds_fields_is_refused() {
    for (text, error) in [
        (
            "kind = \"ai_classifier\"\n\n[rows.human]\nkind = \"screening\"\n",
            "only human classification rows have `human`",
        ),
        (
            "kind = \"human_classifier\"\nmodel = \"x\"\n",
            "only AI Classifier rows have `model`",
        ),
        (
            "kind = \"human_classifier\"\n\n[rows.human]\nkind = \"conflict_resolution\"\nreviewers = 2\n",
            "only a human screening has `reviewers`",
        ),
        (
            "kind = \"human_classifier\"\n\n[rows.human]\nkind = \"screening\"\nsettles = [1]\n",
            "only a conflict resolution has `settles`",
        ),
        (
            "kind = \"human_classifier\"\n\n[rows.human]\nkind = \"screening\"\nreviewers = 9\n",
            "1 to 4 `reviewers`",
        ),
        (
            "kind = \"human_classifier\"\n\n[rows.human]\nkind = \"robots\"\n",
            "unknown variant `robots`",
        ),
    ] {
        let err = Layout::parse(&format!("{SOURCES}{text}")).unwrap_err();
        assert!(err.contains(error), "{text}: {err}");
    }
}

#[test]
fn the_sample_screening_and_resolutions_decide_as_on_the_server() {
    let judges = judges();
    let resolution = JudgeRow {
        row: 4,
        name: "Resolutions".into(),
        judging: Judging::Human(HumanBox::new(HumanKind::ConflictResolution)),
    };
    let screening = HumanBox::new(HumanKind::Screening);
    assert_eq!(screening.reviewer_names(), ["fredrik"]);
    let mut conflicts = 0;
    for article in &Reviews::sample().articles {
        let details = ArticleDetails::sample(&article.id).unwrap();
        let server = |id: &str| Answer::of(&details.compared[id]).map(Verdict::Decided);
        assert_eq!(judges[1].verdict(&[], article), server(SAMPLE_SCREENING));
        assert_eq!(
            resolution.verdict(&judges, article),
            server(SAMPLE_RESOLUTIONS)
        );
        assert_eq!(screening.reviewer_decisions(article).len(), 1);
        let ai = Answer::of(details.llm_summary_answer.as_deref().unwrap()).unwrap();
        let human = Answer::of(&details.compared[SAMPLE_SCREENING]).unwrap();
        conflicts += usize::from(ai.includes() != human.includes());
    }
    assert_eq!(
        count_line(&screening, &[]),
        "100 decisions \u{b7} 1 reviewer"
    );
    let human = HumanBox::new(HumanKind::ConflictResolution);
    assert_eq!(
        count_line(&human, &judges),
        format!("{conflicts} conflicts settled")
    );
    // Settling the AI alone leaves nothing in conflict.
    let alone = HumanBox {
        settles: Some(vec![2]),
        ..human
    };
    assert_eq!(count_line(&alone, &judges), "0 conflicts settled");
}

#[test]
fn a_files_reviewers_split_and_its_resolutions_settle_every_conflict() {
    let screening = HumanBox {
        file: Some("covidence.csv".into()),
        reviewers: Some(3),
        ..HumanBox::new(HumanKind::Screening)
    };
    assert_eq!(
        screening.reviewer_names(),
        ["Reviewer 1", "Reviewer 2", "Reviewer 3"]
    );
    let judge = JudgeRow {
        row: 3,
        name: "Imported".into(),
        judging: Judging::Human(screening.clone()),
    };
    let articles = &Reviews::sample().articles;
    let verdicts: Vec<Option<Verdict>> = articles.iter().map(|a| judge.verdict(&[], a)).collect();
    let split = verdicts
        .iter()
        .filter(|v| **v == Some(Verdict::Split))
        .count();
    assert!((5..60).contains(&split), "{split} split");
    // The same each time.
    assert_eq!(
        screening.reviewer_decisions(&articles[7]),
        screening.reviewer_decisions(&articles[7])
    );
    let resolutions = JudgeRow {
        row: 4,
        name: "Resolutions".into(),
        judging: Judging::Human(HumanBox {
            file: Some("resolutions.csv".into()),
            ..HumanBox::new(HumanKind::ConflictResolution)
        }),
    };
    let above = [judges()[0].clone(), judge];
    for article in articles {
        let settled: Vec<Option<Verdict>> = above
            .iter()
            .map(|judge| judge.verdict(&[], article))
            .collect();
        let resolved = resolutions.verdict(&above, article);
        assert!(matches!(
            resolved,
            Some(Verdict::Decided(Answer::Yes | Answer::No))
        ));
        if !in_conflict(&settled) {
            let agreed = settled.iter().flatten().find_map(|v| v.answer()).unwrap();
            let resolved = resolved.and_then(Verdict::answer).unwrap();
            assert_eq!(resolved.includes(), agreed.includes());
        }
    }
}

#[test]
fn a_project_files_rows_make_its_kind_and_imports_become_project_files() {
    let kinds: Vec<ProjectKind> = SEEDED_PROJECTS
        .iter()
        .map(|(stem, text)| compare_project(stem, &Layout::parse(text).unwrap()).kind)
        .collect();
    assert_eq!(
        kinds,
        [
            ProjectKind::Ai,
            ProjectKind::Human,
            ProjectKind::ConflictResolution
        ]
    );
    let dir = tempfile::tempdir().unwrap();
    let from = tempfile::tempdir().unwrap();
    let write = |name: &str, text: &str| {
        let path = from.path().join(name);
        std::fs::write(&path, text).unwrap();
        path
    };
    let imported = |path: &Path| {
        let file = import_project(dir.path(), path).unwrap();
        let layout = read_project_file(&file).unwrap();
        (crate::file::file_stem(&file), compare_project("x", &layout))
    };
    let (stem, project) = imported(&write("Review 412 decisions.csv", "id,decision\n"));
    assert_eq!(stem, "review-412-decisions");
    assert_eq!(
        (
            project.name.as_ref(),
            project.kind,
            project.judged_by.as_ref()
        ),
        ("Review 412 decisions", ProjectKind::Human, "2 reviewers")
    );
    let (_, project) = imported(&write("conflict resolutions.ris", "TY  - JOUR\n"));
    assert_eq!(project.kind, ProjectKind::ConflictResolution);
    let (_, project) = imported(&write("export.json", "{}"));
    assert_eq!(project.kind, ProjectKind::Ai);
    assert_eq!(project.model.as_deref(), Some("Imported from export.json"));
    // Its model the sample has no answers of, it answers made up.
    assert!(
        Reviews::sample()
            .articles
            .iter()
            .any(|article| project.answer(article, None).is_some())
    );
    // A forska.ai project comes in as it is, under its name.
    let (stem, project) = imported(&write("anything.toml", SEEDED_PROJECTS[0].1));
    assert_eq!(stem, "cov-8-opus-5-5-load-test-26-10-23");
    assert_eq!(
        project.model.as_deref(),
        Some("Claude Opus 5.5 (effort: high)")
    );
}

#[gpui_kit::test]
fn a_seeded_project_opens_with_its_boxes_and_writes_them_back(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (stem, text) = SEEDED_PROJECTS[2];
    let path = dir.path().join(format!("{stem}.toml"));
    std::fs::write(&path, text).unwrap();
    let source = read_project(ProjectKey::file(&path), None).unwrap();
    let item = cx.new(|cx| TreeItem::for_project(source, cx));
    cx.run_until_parked();
    cx.read(|cx| {
        let item = item.read(cx);
        let setup = item.setup();
        let kinds: Vec<Option<LevelKind>> = setup
            .levels
            .read(cx)
            .rows()
            .iter()
            .map(|level| level.kind)
            .collect();
        assert_eq!(
            kinds,
            [
                Some(LevelKind::DataSources),
                Some(LevelKind::AiClassifiers),
                Some(LevelKind::HumanClassifiers),
                Some(LevelKind::HumanClassifiers),
            ]
        );
        assert_eq!(setup.ai_classifiers.read(cx).included_prompts(2).count(), 6);
        assert_eq!(
            setup
                .ai_classifiers
                .read(cx)
                .model(2)
                .map(|m| m.to_string()),
            Some(SAMPLE_MODEL.to_string())
        );
        let humans = setup.human_classifiers.read(cx);
        assert_eq!(humans.kind(3), Some(HumanKind::Screening));
        assert_eq!(humans.human(4).unwrap().settles, Some(vec![2, 3]));
        // What the rows hold is the file's text, as it was.
        assert_eq!(item.layout().read(cx).layout().to_toml(), text);
        let judges = super::judges_above(setup, 4, cx);
        assert_eq!(judges.iter().map(|j| j.row).collect::<Vec<_>>(), [2, 3]);
    });
}
