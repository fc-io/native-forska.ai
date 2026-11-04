//! Human classification: an inserted row made one from its add box, the
//! kinds of box its page offers, its box's buttons, count and pages, and
//! its settings page's import, reviewers and judges, as the TOML has them.

use std::path::PathBuf;

use project::{
    file::SEEDED_PROJECTS,
    human_classifiers::{HumanBox, HumanClassifiers, HumanKind},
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
        let human = humans.read(cx).human(row)?.clone();
        let above = project::human_classifiers::judges_above(&setup, row, cx);
        Some(project::human_classifiers::count_line(&human, &above))
    })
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

    // On the 🔬 page its box says how many decisions it holds, and its eye
    // and cog wheel show its pages.
    h.click(tab, MouseButton::Left);
    assert!(h.drawn("tree-level-1-node-0-line".into()));
    assert_eq!(
        line(&mut h, row).as_deref(),
        Some("100 decisions \u{b7} 1 reviewer")
    );
    let show = h.bounds("tree-level-1-node-0-show".into()).center();
    h.click(show, MouseButton::Left);
    assert_eq!(
        h.active_label(&pane).as_deref(),
        Some("Human screening decisions")
    );
    assert!(h.drawn("human-decisions".into()));
    assert!(h.drawn("human-decision-0-agree".into()));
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
    h.keys("down down down enter");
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
    assert_eq!(line(&mut h, 4).as_deref(), Some("0 conflicts settled"));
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
