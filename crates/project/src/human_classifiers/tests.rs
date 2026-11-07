//! The human classification boxes' TOML, decisions and counts, over the
//! records their rows receive, your decisions beside theirs and at random,
//! kept in the local database, and the projects Compare makes of project
//! files.

use std::{
    collections::{BTreeMap, HashSet},
    path::Path,
    sync::Arc,
    time::Duration,
};

use gpui_kit::{AppContext as _, Entity, SharedString, TestAppContext};

use super::{
    Decided, HumanBox, HumanDecisionEvent, HumanKind, HumanPage, HumanView, JudgeRow, Judging,
    Left, Resolver, SAMPLE_MODEL, SAMPLE_RESOLUTIONS, SAMPLE_SCREENING, Verdict, YOU, combine,
    count_line, draw_from, in_conflict,
};
use crate::{
    analyses::{
        Missing,
        compare::{Answer, ProjectKind, compare_project, import_project},
    },
    file::{ProjectKey, SEEDED_PROJECTS, move_project, read_project, read_project_file},
    layout::Layout,
    level::LevelKind,
    records::{EUROPE_PMC_PREPRINTS_ROUTE, OPENALEX_ROUTE},
    reviews::{ArticleDetails, Reviews},
    setup::{received_articles, row_missing},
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
            judging: Judging::Human(HumanBox::new(HumanKind::Screening), Decided::default()),
        },
    ]
}

/// Every sample article, by its index.
fn all() -> Vec<usize> {
    (0..Reviews::sample().articles.len()).collect()
}

/// Your decisions: `answer` on each of the sample articles `articles`.
fn decided(articles: &[usize], answer: Answer) -> Decided {
    let sample = &Reviews::sample().articles;
    Arc::new(
        articles
            .iter()
            .map(|&ix| (sample[ix].id.clone(), answer))
            .collect::<BTreeMap<_, _>>(),
    )
}

/// The judge a human box of `kind` is on the row `row`, with your
/// decisions `decided`.
fn human_judge(row: usize, human: HumanBox, decided: Decided) -> JudgeRow {
    JudgeRow::human(row, &human, &decided)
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
        judging: Judging::Human(
            HumanBox::new(HumanKind::ConflictResolution),
            Decided::default(),
        ),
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
    let none = Decided::default();
    assert_eq!(
        count_line(&screening, &none, &[], &all()),
        "100 decisions \u{b7} 1 reviewer"
    );
    let human = HumanBox::new(HumanKind::ConflictResolution);
    assert_eq!(
        count_line(&human, &none, &judges, &all()),
        format!("{conflicts} conflicts settled")
    );
    // Settling the AI alone leaves nothing in conflict.
    let alone = HumanBox {
        settles: Some(vec![2]),
        ..human
    };
    assert_eq!(
        count_line(&alone, &none, &judges, &all()),
        "0 conflicts settled"
    );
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
        judging: Judging::Human(screening.clone(), Decided::default()),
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
        judging: Judging::Human(
            HumanBox {
                file: Some("resolutions.csv".into()),
                ..HumanBox::new(HumanKind::ConflictResolution)
            },
            Decided::default(),
        ),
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

#[test]
fn the_count_line_counts_the_records_received_once_each() {
    let screening = HumanBox::new(HumanKind::Screening);
    let none = Decided::default();
    // The first ten articles, the second and the fourth twice over, as two
    // sources send a record of each.
    let received = crate::setup::once_each([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 1, 3]);
    assert_eq!(received.len(), 10);
    assert_eq!(
        count_line(&screening, &none, &[], &received),
        "10 decisions \u{b7} 1 reviewer"
    );
    assert_eq!(
        count_line(&screening, &none, &[], &[]),
        "0 decisions \u{b7} 1 reviewer"
    );
    // Once you decide one of them, you are a reviewer more; not for one the
    // row doesn't receive.
    assert_eq!(
        count_line(&screening, &decided(&[3], Answer::No), &[], &received),
        "10 decisions \u{b7} 2 reviewers"
    );
    assert_eq!(
        count_line(&screening, &decided(&[42], Answer::No), &[], &received),
        "10 decisions \u{b7} 1 reviewer"
    );
}

#[test]
fn your_decisions_combine_with_the_reviewers_and_split_where_you_disagree() {
    use Answer::*;
    assert_eq!(combine([]), None);
    assert_eq!(combine([Yes, Maybe]), Some(Verdict::Decided(Yes)));
    assert_eq!(combine([Maybe, Maybe]), Some(Verdict::Decided(Maybe)));
    assert_eq!(combine([No, No]), Some(Verdict::Decided(No)));
    assert_eq!(combine([No, Maybe]), Some(Verdict::Split));

    let sample = &Reviews::sample().articles;
    let screening = HumanBox::new(HumanKind::Screening);
    let theirs = |ix: usize| {
        let details = ArticleDetails::sample(&sample[ix].id).unwrap();
        Answer::of(&details.compared[SAMPLE_SCREENING]).unwrap()
    };
    let opposite = |answer: Answer| if answer.includes() { No } else { Yes };
    let (agree, disagree) = (0, 1);
    let mine = Arc::new(BTreeMap::from([
        (sample[agree].id.clone(), theirs(agree)),
        (sample[disagree].id.clone(), opposite(theirs(disagree))),
    ]));
    let judge = human_judge(3, screening.clone(), mine.clone());
    assert_eq!(
        judge.verdict(&[], &sample[agree]),
        Some(Verdict::Decided(theirs(agree)))
    );
    assert_eq!(judge.verdict(&[], &sample[disagree]), Some(Verdict::Split));
    // A record you haven't decided is theirs alone.
    assert_eq!(
        judge.verdict(&[], &sample[2]),
        Some(Verdict::Decided(theirs(2)))
    );
    // You are a reviewer more, after theirs.
    assert_eq!(screening.reviewers(&mine, &all()), ["fredrik", YOU]);
    let decisions = screening.decisions(&mine, &sample[disagree]);
    assert_eq!(decisions.len(), 2);
    assert_eq!(decisions[1], (YOU.into(), opposite(theirs(disagree))));

    // A conflict resolution settling the screening sees your split.
    let resolution = HumanBox::new(HumanKind::ConflictResolution);
    let above = [human_judge(3, screening.clone(), mine.clone())];
    let left = Left::of(&resolution, &Decided::default(), &above, &all());
    assert_eq!(left.articles, [disagree]);
    let unmine = [human_judge(3, screening, Decided::default())];
    assert_eq!(
        Left::of(&resolution, &Decided::default(), &unmine, &all()).total,
        0
    );
}

#[test]
fn your_resolution_replaces_the_rows_own() {
    let sample = &Reviews::sample().articles;
    let judges = judges();
    let sample_box = HumanBox::new(HumanKind::ConflictResolution);
    let file_box = HumanBox {
        file: Some("resolutions.csv".into()),
        ..sample_box.clone()
    };
    for human in [sample_box, file_box] {
        let theirs = human_judge(4, human.clone(), Decided::default());
        let article = (0..sample.len())
            .find(|&ix| theirs.verdict(&judges, &sample[ix]) == Some(Verdict::Decided(Answer::Yes)))
            .unwrap();
        let mine = human_judge(4, human, decided(&[article], Answer::No));
        assert_eq!(
            mine.verdict(&judges, &sample[article]),
            Some(Verdict::Decided(Answer::No))
        );
        let other = (article + 1) % sample.len();
        assert_eq!(
            mine.verdict(&judges, &sample[other]),
            theirs.verdict(&judges, &sample[other])
        );
    }
}

#[test]
fn at_random_the_records_left_shrink_until_you_are_all_caught_up() {
    let sample = &Reviews::sample().articles;
    let judges = judges();
    let received = all()[..30].to_vec();
    for human in [
        HumanBox::new(HumanKind::Screening),
        HumanBox::new(HumanKind::ConflictResolution),
    ] {
        let mut mine: BTreeMap<SharedString, Answer> = BTreeMap::new();
        let left = Left::of(&human, &Arc::new(mine.clone()), &judges, &received);
        let total = left.total;
        match human.kind {
            HumanKind::Screening => assert_eq!(total, 30),
            HumanKind::ConflictResolution => assert!(0 < total && total < 30, "{total}"),
        }
        assert_eq!(left.summary(), format!("{total} left of {total}"));
        let mut skipped = None;
        for decided in 0..total {
            let left = Left::of(&human, &Arc::new(mine.clone()), &judges, &received);
            assert_eq!(left.articles.len(), total - decided);
            // Skip draws another while there is another.
            let drawn = draw_from(&left.articles, skipped).unwrap();
            if left.articles.len() > 1 {
                assert_ne!(Some(drawn), skipped);
            }
            assert!(received.contains(&drawn) && !mine.contains_key(&sample[drawn].id));
            mine.insert(sample[drawn].id.clone(), human.kind.answers()[decided % 2]);
            skipped = Some(drawn);
        }
        let left = Left::of(&human, &Arc::new(mine.clone()), &judges, &received);
        assert!(left.articles.is_empty());
        assert_eq!(left.summary(), format!("0 left of {total}"));
        assert_eq!(left.yours.len(), total);
        assert_eq!(draw_from(&left.articles, None), None);
    }
}

/// The seeded project `ix` opened from a file in `dir`, kept in `db` if
/// given.
fn open_seeded(
    ix: usize,
    dir: &Path,
    db: Option<db::Db>,
    cx: &mut TestAppContext,
) -> Entity<TreeItem> {
    let (stem, text) = SEEDED_PROJECTS[ix];
    let path = dir.join(format!("{stem}.toml"));
    if !path.exists() {
        std::fs::write(&path, text).unwrap();
    }
    let source = read_project(ProjectKey::file(&path), db).unwrap();
    let item = cx.new(|cx| TreeItem::for_project(source, cx));
    cx.run_until_parked();
    item
}

#[gpui_kit::test]
fn the_page_works_on_the_records_received_and_shows_one_column_for_one_reviewer(
    cx: &mut TestAppContext,
) {
    let dir = tempfile::tempdir().unwrap();
    // The seeded "Human screening": the sample sources, then the screening
    // on row 2.
    let item = open_seeded(1, dir.path(), None, cx);
    let setup = cx.read(|cx| item.read(cx).setup().clone());
    let page = cx.new(|cx| HumanPage::new(setup.clone(), 2, HumanView::Table, cx));
    let columns = |cx: &mut TestAppContext| {
        cx.read(|cx| page.read(cx).column_names(cx))
            .into_iter()
            .map(|name| name.to_string())
            .collect::<Vec<_>>()
    };
    // With one reviewer, their column alone: the screening's decision is
    // theirs.
    assert_eq!(columns(cx), ["fredrik"]);
    let received = |cx: &mut TestAppContext| cx.read(|cx| received_articles(&setup, 2, cx));
    assert_eq!(received(cx).len(), 100);

    // With the preprints alone on, the 20 articles they hold.
    let preprints = HashSet::from([SharedString::from(EUROPE_PMC_PREPRINTS_ROUTE)]);
    cx.update(|cx| {
        setup
            .data_sources
            .update(cx, |sources, cx| sources.set_enabled(1, preprints, cx))
    });
    assert_eq!(received(cx).len(), 20);
    let line = |cx: &mut TestAppContext| {
        cx.read(|cx| {
            let humans = setup.human_classifiers.read(cx);
            let (human, decided) = (humans.human(2).unwrap().clone(), humans.decided(2));
            count_line(&human, &decided, &[], &received_articles(&setup, 2, cx))
        })
    };
    assert_eq!(line(cx), "20 decisions \u{b7} 1 reviewer");

    // At random, your Yes makes you a reviewer, and the screening's
    // decision shows beside yours.
    cx.update(|cx| {
        page.update(cx, |page, cx| {
            page.set_view(HumanView::AtRandom, cx);
            page.decide(Answer::Yes, cx)
        })
    });
    assert_eq!(columns(cx), ["fredrik", YOU, "Decision"]);
    assert_eq!(line(cx), "20 decisions \u{b7} 2 reviewers");
    let left = cx.read(|cx| page.read(cx).left(cx)).unwrap();
    assert_eq!(left.summary(), "19 left of 20");

    // With OpenAlex alone on, the 70 articles it holds; with no source on,
    // nothing reaches the row, which says so.
    let openalex = HashSet::from([SharedString::from(OPENALEX_ROUTE)]);
    cx.update(|cx| {
        setup
            .data_sources
            .update(cx, |sources, cx| sources.set_enabled(1, openalex, cx))
    });
    assert_eq!(received(cx).len(), 70);
    cx.update(|cx| {
        setup
            .data_sources
            .update(cx, |sources, cx| sources.set_enabled(1, HashSet::new(), cx))
    });
    assert!(received(cx).is_empty());
    assert_eq!(
        cx.read(|cx| row_missing(&setup, 2, false, cx)),
        [Missing::DataSource]
    );
}

#[gpui_kit::test]
fn your_decisions_go_with_the_box_and_are_kept_in_the_database(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let db = db::Db::open(&dir.path().join("forska.db")).unwrap();
    cx.update(|cx| db.clone().set_global(cx));
    let item = open_seeded(2, dir.path(), Some(db.clone()), cx);
    let humans = cx.read(|cx| item.read(cx).setup().human_classifiers.clone());
    let events = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let _subscription = cx.update(|cx| {
        let events = events.clone();
        cx.subscribe(&humans, move |_, event: &HumanDecisionEvent, _| {
            events.borrow_mut().push(event.clone())
        })
    });
    let sample = &Reviews::sample().articles;
    let (first, second) = (sample[0].id.clone(), sample[1].id.clone());
    cx.update(|cx| {
        humans.update(cx, |humans, cx| {
            humans.decide(3, first.clone(), Answer::Maybe, cx);
            humans.decide(4, second.clone(), Answer::No, cx);
            // The same again reports nothing, and a row without a box
            // takes none.
            humans.decide(3, first.clone(), Answer::Maybe, cx);
            humans.decide(9, first.clone(), Answer::Yes, cx);
        })
    });
    assert_eq!(
        events.borrow().as_slice(),
        [
            HumanDecisionEvent::Decided {
                row: 3,
                article: first.clone(),
                answer: Answer::Maybe
            },
            HumanDecisionEvent::Decided {
                row: 4,
                article: second.clone(),
                answer: Answer::No
            },
        ]
    );
    assert!(db.flush(Duration::from_secs(5)));
    let path = dir.path().join(format!("{}.toml", SEEDED_PROJECTS[2].0));
    let key = ProjectKey::file(&path);
    let kept = |db: &db::Db, key: &ProjectKey| {
        db.human_decisions(&key.document_id())
            .into_iter()
            .map(|decision| (decision.row, decision.answer))
            .collect::<Vec<_>>()
    };
    assert_eq!(kept(&db, &key), [(3, "maybe".into()), (4, "no".into())]);

    // Opened again, the project has them back, the conflict resolution
    // seeing your screening decision.
    drop(item);
    let item = open_seeded(2, dir.path(), Some(db.clone()), cx);
    cx.read(|cx| {
        let setup = item.read(cx).setup();
        let humans = setup.human_classifiers.read(cx);
        assert_eq!(humans.decided(3).get(&first), Some(&Answer::Maybe));
        assert_eq!(humans.decided(4).get(&second), Some(&Answer::No));
        let judges = super::judges_above(setup, 4, cx);
        assert!(matches!(&judges[1].judging, Judging::Human(_, decided) if decided.len() == 1));
    });

    // Making the screening a conflict resolution forgets your screening
    // decisions, in the database too.
    let humans = cx.read(|cx| item.read(cx).setup().human_classifiers.clone());
    cx.update(|cx| {
        humans.update(cx, |humans, cx| {
            humans.toggle(3, HumanKind::ConflictResolution, cx)
        })
    });
    assert!(cx.read(|cx| humans.read(cx).decided(3).is_empty()));
    assert!(db.flush(Duration::from_secs(5)));
    assert_eq!(kept(&db, &key), [(4, "no".into())]);

    // They move with the project's file.
    let to = dir.path().join("moved.toml");
    move_project(&path, &to, &db);
    assert!(db.flush(Duration::from_secs(5)));
    assert!(kept(&db, &key).is_empty());
    assert_eq!(kept(&db, &ProjectKey::file(&to)), [(4, "no".into())]);
    cx.update(db::Db::remove_global);
}
