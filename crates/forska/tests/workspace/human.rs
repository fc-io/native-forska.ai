//! Human classification: an inserted row made one from its add box, the
//! kinds of box its page offers, its box's buttons, count and pages, its
//! settings page's import, reviewers and judges, as the TOML has them, and
//! its page at random, where your decisions count, and a notice shows once
//! none is left to decide.

use std::{collections::HashSet, path::PathBuf};

use gpui_kit::SharedString;

use project::{
    analyses::compare::Answer,
    data_sources::SAMPLE_IMPORT_ROUTES,
    file::SEEDED_PROJECTS,
    human_classifiers::{
        HumanBox, HumanClassifiers, HumanKind, HumanPage, HumanView, judges_above, sample_pending,
    },
    reviews::Reviews,
};

use super::*;

/// The human classification boxes, by row.
fn humans(h: &mut Harness) -> Entity<HumanClassifiers> {
    let tree = h.tree();
    h.cx.read(|cx| tree.read(cx).setup().human_classifiers.clone())
}

/// The box of the row `row`.
fn human(h: &mut Harness, row: usize) -> Option<HumanBox> {
    let humans = humans(h);
    h.cx.read(|cx| humans.read(cx).human(row).cloned())
}

/// What the box of the row `row` says under its name.
fn line(h: &mut Harness, row: usize) -> Option<String> {
    let humans = humans(h);
    let tree = h.tree();
    h.cx.read(|cx| {
        let setup = tree.read(cx).setup().clone();
        let humans = humans.read(cx);
        let (human, decided) = (humans.human(row)?.clone(), humans.decided(row));
        let above = project::human_classifiers::judges_above(&setup, row, cx);
        let articles = project::setup::received_articles(&setup, row, cx);
        Some(project::human_classifiers::count_line(
            &human, &decided, &above, &articles,
        ))
    })
}

/// The human classification page the pane `pane` shows.
fn human_page(h: &mut Harness, pane: &Entity<Pane>) -> Entity<HumanPage> {
    h.cx.read(|cx| {
        pane.read(cx)
            .active_item()
            .and_then(|item| item.to_any_view().downcast::<HumanPage>().ok())
            .expect("a human classification page")
    })
}

/// How many of the sample articles the sample's screening decided, and how
/// many it left to screen.
fn screened() -> (usize, usize) {
    let articles = &Reviews::sample().articles;
    let left = articles.iter().filter(|a| sample_pending(a)).count();
    (articles.len() - left, left)
}

/// What the page `page` says at random: "N left of M".
fn left(h: &mut Harness, page: &Entity<HumanPage>) -> String {
    h.cx.read(|cx| page.read(cx).left(cx).expect("a box").summary())
}

#[gpui_kit::test]
fn a_human_classification_rows_box_shows_its_pages_and_imports_its_decisions(
    cx: &mut TestAppContext,
) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    // "Add Row Below" on the data sources' row inserts a row, whose third
    // add box makes it a human classification row and shows its Row
    // Settings page, with the two kinds of box.
    let actions = h.bounds("tree-level-0-actions".into()).center();
    h.click(actions, MouseButton::Left);
    h.keys("down down enter");
    let add = h
        .bounds("tree-level-1-add-human-classification".into())
        .center();
    h.click(add, MouseButton::Left);
    let tree = h.tree();
    let (row, kind) = h.cx.read(|cx| {
        let level = &tree.read(cx).levels(cx)[1];
        (level.id, level.kind)
    });
    assert_eq!(kind, Some(LevelKind::HumanClassifiers));
    assert!(h.drawn("human-kind-1".into()));
    let screening = h.bounds("human-kind-0".into()).center();
    h.click(screening, MouseButton::Left);
    assert_eq!(
        human(&mut h, row),
        Some(HumanBox::new(HumanKind::Screening))
    );

    // On the 🔬 page its box says how many decisions it holds of the
    // records its row receives, none while no source is on, and its eye
    // shows its page, which says what is missing.
    h.click(tab, MouseButton::Left);
    assert!(h.drawn("tree-level-1-node-0-line".into()));
    assert_eq!(
        line(&mut h, row).as_deref(),
        Some("0 of 0 decided \u{b7} 1 reviewer")
    );
    let show = h.bounds("tree-level-1-node-0-show".into()).center();
    h.click(show, MouseButton::Left);
    assert_eq!(
        h.active_label(&pane).as_deref(),
        Some("Human screening decisions")
    );
    assert!(h.drawn("analysis-page-notice".into()));
    assert!(!h.drawn("human-decisions".into()));
    // With the sample sources on, it holds the reviewer's decision on the
    // 100 articles they send, once each, but those left to screen, in a
    // table of one column.
    let (sources, first) = (
        h.data_sources(),
        h.cx.read(|cx| tree.read(cx).levels(cx)[0].id),
    );
    let routes: HashSet<SharedString> = SAMPLE_IMPORT_ROUTES
        .iter()
        .map(|(_, route)| SharedString::from(*route))
        .collect();
    h.cx.update(|_, cx| sources.update(cx, |sources, cx| sources.set_enabled(first, routes, cx)));
    h.draw();
    let (held, to_screen) = screened();
    assert_eq!(
        line(&mut h, row),
        Some(format!("{held} of 100 decided \u{b7} 1 reviewer"))
    );
    assert!(to_screen > 0);
    assert!(h.drawn("human-decisions".into()));
    assert!(h.drawn("human-decision-0-agree".into()));
    assert!(h.drawn("human-decisions-column-0".into()));
    assert!(!h.drawn("human-decisions-column-1".into()));
    h.click(tab, MouseButton::Left);
    let settings = h.bounds("tree-level-1-node-0-settings".into()).center();
    h.click(settings, MouseButton::Left);
    assert_eq!(
        h.active_label(&pane).as_deref(),
        Some("Human screening settings")
    );
    assert!(h.drawn("human-reviewer-0".into()));

    // "Import Decisions…" asks for a file in the system's open dialog; its
    // decisions are then the file's, by two reviewers, which the radio
    // buttons change, and "Use Sample" goes back.
    let import = h.bounds("human-settings-import".into()).center();
    h.click(import, MouseButton::Left);
    assert!(h.cx.did_prompt_for_paths());
    h.cx.simulate_path_prompt_response(|options| {
        assert!(options.files && !options.multiple);
        Some(vec![PathBuf::from("/tmp/exports/covidence.csv")])
    });
    h.draw();
    let file = |h: &mut Harness| human(h, row).and_then(|human| human.file);
    assert_eq!(file(&mut h).as_deref(), Some("covidence.csv"));
    let three = h.bounds("human-reviewers-3".into()).center();
    h.click(three, MouseButton::Left);
    assert_eq!(human(&mut h, row).unwrap().reviewers, Some(3));
    assert_eq!(
        h.layout().rows()[1].human,
        Some(HumanBox {
            reviewers: Some(3),
            file: Some("covidence.csv".into()),
            ..HumanBox::new(HumanKind::Screening)
        })
    );
    assert!(
        h.layout().to_toml().contains(
            "[rows.human]\nkind = \"screening\"\nreviewers = 3\nfile = \"covidence.csv\"\n"
        )
    );
    let sample = h.bounds("human-settings-sample".into()).center();
    h.click(sample, MouseButton::Left);
    assert_eq!(file(&mut h), None);

    // The "…" menu's last item takes the box out, and its pages say so.
    h.click(tab, MouseButton::Left);
    let actions = h.bounds("tree-level-1-node-0-actions".into()).center();
    h.click(actions, MouseButton::Left);
    let page = h.bounds("tree-levels".into());
    h.move_to(page.origin + point(px(4.), px(4.)), None);
    h.keys("down down down down enter");
    assert_eq!(human(&mut h, row), None);
    assert!(h.drawn("tree-level-1-add".into()));
    let settings_page = h.tab("Human classification settings").center();
    h.click(settings_page, MouseButton::Left);
    assert!(h.drawn("human-settings-removed".into()));
}

#[gpui_kit::test]
fn a_conflict_resolution_settles_the_judges_its_settings_pick(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let layout = project::layout::Layout::parse(SEEDED_PROJECTS[2].1).unwrap();
    let tree_layout = h.tree_layout();
    h.cx.update(|_, cx| {
        tree_layout.update(cx, |tree_layout, cx| tree_layout.set_layout(layout, cx))
    });
    h.draw();
    let settled = line(&mut h, 4).unwrap();
    assert!(settled.ends_with(" conflicts settled"), "{settled}");
    assert!(!settled.starts_with("0 "), "{settled}");
    let settings = h.bounds("tree-level-3-node-0-settings".into()).center();
    h.click(settings, MouseButton::Left);
    assert_eq!(
        h.active_label(&pane).as_deref(),
        Some("Conflict resolution settings")
    );

    // Its judges are the AI Classifiers and the human screening above it,
    // both picked; with the AI unpicked, nothing is in conflict.
    assert!(h.drawn("human-judge-1".into()));
    assert!(!h.drawn("human-judge-2".into()));
    let ai = h.bounds("human-judge-0".into()).center();
    h.click(ai, MouseButton::Left);
    assert_eq!(human(&mut h, 4).unwrap().settles, Some(vec![3]));
    assert_eq!(line(&mut h, 4).as_deref(), Some("0 of 0 conflicts settled"));
    h.click(ai, MouseButton::Left);
    assert_eq!(human(&mut h, 4).unwrap().settles, Some(vec![3, 2]));
    assert_eq!(line(&mut h, 4), Some(settled));
    // Who resolved them is picked too, and the TOML holds it.
    let senior = h.bounds("human-resolver-2".into()).center();
    h.click(senior, MouseButton::Left);
    assert!(
        h.layout()
            .to_toml()
            .contains("resolved_by = \"senior_reviewer\"")
    );
}

#[gpui_kit::test]
fn at_random_you_screen_a_record_at_a_time_and_the_counts_follow(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let layout = project::layout::Layout::parse(SEEDED_PROJECTS[1].1).unwrap();
    let tree_layout = h.tree_layout();
    h.cx.update(|_, cx| {
        tree_layout.update(cx, |tree_layout, cx| tree_layout.set_layout(layout, cx))
    });
    h.draw();
    let (held, to_screen) = screened();
    assert_eq!(
        line(&mut h, 2),
        Some(format!("{held} of 100 decided \u{b7} 1 reviewer"))
    );

    // The box's "…" menu shows its page at random: a record's card, of
    // those of the 100 the row receives its reviewer left to screen.
    let actions = h.bounds("tree-level-1-node-0-actions".into()).center();
    h.click(actions, MouseButton::Left);
    let page = h.bounds("tree-levels".into());
    h.move_to(page.origin + point(px(4.), px(4.)), None);
    h.keys("down down enter");
    assert_eq!(
        h.active_label(&pane).as_deref(),
        Some("Human screening decisions")
    );
    let page = human_page(&mut h, &pane);
    assert_eq!(h.cx.read(|cx| page.read(cx).view()), HumanView::AtRandom);
    assert!(h.drawn("human-at-random-card".into()));
    assert!(h.drawn("human-at-random-title".into()));
    assert!(!h.drawn("human-decisions".into()));
    let summary = |left: usize| format!("{left} left of {to_screen}");
    assert_eq!(left(&mut h, &page), summary(to_screen));

    // Yes decides the record drawn, one left to screen, and you are a
    // reviewer more.
    let drawn =
        h.cx.update(|_, cx| page.update(cx, |page, cx| page.drawn(cx)));
    let yes = h.bounds("human-at-random-yes".into()).center();
    h.click(yes, MouseButton::Left);
    let humans = humans(&mut h);
    let decided = h.cx.read(|cx| humans.read(cx).decided(2));
    let article = project::reviews::Reviews::sample().articles[drawn.unwrap()]
        .id
        .clone();
    assert_eq!(decided.get(&article), Some(&Answer::Yes));
    assert!(sample_pending(&Reviews::sample().articles[drawn.unwrap()]));
    assert_eq!(left(&mut h, &page), summary(to_screen - 1));
    assert_eq!(
        line(&mut h, 2),
        Some(format!("{} of 100 decided \u{b7} 2 reviewers", held + 1))
    );
    // N decides the next one; S skips it for another, deciding nothing.
    h.keys("n");
    assert_eq!(left(&mut h, &page), summary(to_screen - 2));
    let before =
        h.cx.update(|_, cx| page.update(cx, |page, cx| page.drawn(cx)));
    h.keys("s");
    let after =
        h.cx.update(|_, cx| page.update(cx, |page, cx| page.drawn(cx)));
    assert_ne!(before, after);
    assert_eq!(left(&mut h, &page), summary(to_screen - 2));
    // Your decisions don't change the layout.
    assert!(!h.layout().to_toml().contains("decided"));

    // The switch shows the table, with your column and the screening's.
    let table = h.bounds("human-view-table".into()).center();
    h.click(table, MouseButton::Left);
    assert_eq!(h.cx.read(|cx| page.read(cx).view()), HumanView::Table);
    assert!(h.drawn("human-decisions".into()));
    let columns = h.cx.read(|cx| page.read(cx).column_names(cx));
    assert_eq!(columns, ["fredrik", "You", "Decision"]);
}

/// Gives the 🔬 tab the layout of the seeded project `ix` and shows the
/// page of the box on the row at `level` at random, from its "…" menu.
fn seeded_at_random(h: &mut Harness, ix: usize, level: usize) -> Entity<HumanPage> {
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let layout = project::layout::Layout::parse(SEEDED_PROJECTS[ix].1).unwrap();
    let tree_layout = h.tree_layout();
    h.cx.update(|_, cx| {
        tree_layout.update(cx, |tree_layout, cx| tree_layout.set_layout(layout, cx))
    });
    h.draw();
    let actions = h
        .bounds(format!("tree-level-{level}-node-0-actions"))
        .center();
    h.click(actions, MouseButton::Left);
    let page = h.bounds("tree-levels".into());
    h.move_to(page.origin + point(px(4.), px(4.)), None);
    h.keys("down down enter");
    let page = human_page(h, &pane);
    assert_eq!(h.cx.read(|cx| page.read(cx).view()), HumanView::AtRandom);
    page
}

/// Whether the page at random shows the notice that none is left, and no
/// card, or a card and no notice.
fn caught_up(h: &mut Harness) -> bool {
    let (done, card) = (
        h.drawn("human-at-random-done".into()),
        h.drawn("human-at-random-card".into()),
    );
    assert_ne!(done, card, "the notice or a card");
    done
}

#[gpui_kit::test]
fn at_random_a_notice_shows_once_no_record_is_left_to_screen(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let page = seeded_at_random(&mut h, 1, 1);
    let (_, to_screen) = screened();
    assert!(!caught_up(&mut h));
    // Yes on each record left to screen, until none is: the notice shows
    // in place of a card, and every record is decided.
    for _ in 0..to_screen {
        let yes = h.bounds("human-at-random-yes".into()).center();
        h.click(yes, MouseButton::Left);
    }
    assert!(caught_up(&mut h));
    assert_eq!(left(&mut h, &page), format!("0 left of {to_screen}"));
    assert_eq!(
        line(&mut h, 2).as_deref(),
        Some("100 of 100 decided \u{b7} 2 reviewers")
    );
    let humans = humans(&mut h);
    assert_eq!(h.cx.read(|cx| humans.read(cx).decided(2).len()), to_screen);
    // Y decides nothing more.
    h.keys("y");
    assert_eq!(h.cx.read(|cx| humans.read(cx).decided(2).len()), to_screen);
    assert!(caught_up(&mut h));
}

#[gpui_kit::test]
fn at_random_a_notice_shows_while_no_conflict_is_left_to_resolve(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    // The seeded conflict resolution has none left: the sample's
    // resolutions settle its conflicts, and the records left to screen
    // aren't in conflict.
    let page = seeded_at_random(&mut h, 2, 3);
    assert_eq!(
        h.active_label(&pane).as_deref(),
        Some("Conflict resolutions")
    );
    assert!(caught_up(&mut h));
    assert_eq!(left(&mut h, &page), "0 left of 0");
    let settled = line(&mut h, 4).unwrap();
    let conflicts: usize = settled.split(' ').next().unwrap().parse().unwrap();
    assert_eq!(
        settled,
        format!("{conflicts} of {conflicts} conflicts settled")
    );

    // Screening a record left to screen against the AI leaves it to
    // resolve: a card shows it.
    let (humans, tree) = (humans(&mut h), h.tree());
    let (article, ai) = h.cx.read(|cx| {
        let setup = tree.read(cx).setup().clone();
        let above = judges_above(&setup, 4, cx);
        let articles = &Reviews::sample().articles;
        let article = articles.iter().find(|a| sample_pending(a)).unwrap();
        let ai = above[0].verdict(&[], article).and_then(|v| v.answer());
        (article.id.clone(), ai.unwrap())
    });
    let against = if ai.includes() {
        Answer::No
    } else {
        Answer::Yes
    };
    h.cx.update(|_, cx| {
        humans.update(cx, |humans, cx| {
            humans.decide(3, article.clone(), against, cx)
        })
    });
    h.draw();
    assert!(!caught_up(&mut h));
    assert_eq!(left(&mut h, &page), "1 left of 1");
    assert_eq!(
        line(&mut h, 4),
        Some(format!(
            "{conflicts} of {} conflicts settled",
            conflicts + 1
        ))
    );
    // Yes resolves it, and the notice is back.
    let yes = h.bounds("human-at-random-yes".into()).center();
    h.click(yes, MouseButton::Left);
    let decided = h.cx.read(|cx| humans.read(cx).decided(4));
    assert_eq!(decided.get(&article), Some(&Answer::Yes));
    assert!(caught_up(&mut h));
    assert_eq!(left(&mut h, &page), "0 left of 1");
    assert_eq!(
        line(&mut h, 4),
        Some(format!("{0} of {0} conflicts settled", conflicts + 1))
    );
}
