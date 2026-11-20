//! The TOML view of the rows, and edits to it.

use super::*;

#[gpui_kit::test]
fn the_toml_button_left_of_the_edit_rows_button_shows_the_toml_in_the_rows_place(
    cx: &mut TestAppContext,
) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let tree = h.tree();
    let editing = |h: &mut Harness| h.cx.read(|cx| tree.read(cx).is_editing_rows());

    // The size of the button that edits the rows, level with it, just left
    // of it, as the buttons at a tab bar's end are.
    let toml = h.bounds("tree-show-toml".into());
    let edit = h.bounds("tree-edit-rows".into());
    assert_eq!(
        toml.size,
        size(
            unzoomed(EDIT_ROWS_BUTTON_SIZE),
            unzoomed(EDIT_ROWS_BUTTON_SIZE)
        )
    );
    assert_eq!(toml.top(), edit.top());
    assert_eq!(toml.right() + unzoomed(TOP_BAR_BUTTON_GAP), edit.left());

    // A click opens no tab: the page shows the layout as TOML in the rows'
    // place, under the strip of buttons, which stay where they were. It
    // is focused, and shows the rows the tree starts with, by id, name and
    // kind, the data sources' with no source on and the AI rows with no
    // prompts.
    h.toggle_toml();
    assert_eq!(h.labels(&pane), strings(&[TREE_TITLE, "A"]));
    assert_eq!(h.active_label(&pane).as_deref(), Some(TREE_TITLE));
    assert!(!h.drawn("tree-levels".into()));
    assert_eq!(h.bounds("tree-show-toml".into()), toml);
    assert_eq!(h.bounds("tree-edit-rows".into()), edit);
    let top_bar = h.bounds("tree-top-bar".into());
    assert_eq!(top_bar.size.height, unzoomed(TOP_BAR_HEIGHT));
    assert_eq!(h.bounds("tree-toml".into()).top(), top_bar.bottom());
    let views = h.toml_views();
    assert_eq!(views.len(), 1);
    let view = views[0].clone();
    let focused = |h: &mut Harness| {
        h.cx.update(|window, cx| view.focus_handle(cx).is_focused(window))
    };
    assert!(focused(&mut h));
    let layout = h.layout();
    assert_eq!(h.toml_text(&view), layout.to_toml());
    assert_eq!(Layout::parse(&h.toml_text(&view)), Ok(layout.clone()));
    let levels = h.cx.read(|cx| tree.read(cx).levels(cx).to_vec());
    assert_eq!(
        layout
            .rows()
            .iter()
            .map(|row| (row.id, row.name.clone(), row.kind))
            .collect::<Vec<_>>(),
        levels
            .iter()
            .map(|level| (level.id, level.name.to_string(), level.kind))
            .collect::<Vec<_>>()
    );
    let rows = layout.rows();
    assert_eq!(rows[0].data_sources, Some(Vec::new()));
    assert_eq!(rows[1].prompts, Some(Vec::new()));
    assert_eq!((rows[2].prompts.as_ref(), rows[2].analysis), (None, None));

    // From another tab and back, it still shows, focused.
    let other = h.tab("A").center();
    h.click(other, MouseButton::Left);
    h.click(tab, MouseButton::Left);
    assert_eq!(h.toml_views(), std::slice::from_ref(&view));
    assert!(focused(&mut h));

    // Clicked again, the page shows the rows again, and has the focus.
    h.toggle_toml();
    assert!(h.drawn("tree-levels".into()));
    assert!(!h.drawn("tree-toml".into()));
    assert!(h.toml_views().is_empty());
    assert!(h.cx.update(|window, cx| tree.focus_handle(cx).is_focused(window)));

    // Shown while the rows are being edited, it ends row editing; while it
    // shows, the button that edits the rows shows them again, being
    // edited.
    h.click(edit.center(), MouseButton::Left);
    assert!(editing(&mut h));
    h.toggle_toml();
    assert!(!editing(&mut h));
    assert!(h.drawn("tree-toml".into()));
    h.click(edit.center(), MouseButton::Left);
    assert!(editing(&mut h));
    assert!(h.toml_views().is_empty());
    assert!(h.drawn("tree-levels".into()));
}

#[gpui_kit::test]
fn the_toml_follows_the_rows_across_a_split(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let right = h.toml_beside_tree();
    let panes = h.panes();
    assert_eq!(h.labels(&panes[1]), strings(&[TREE_TITLE]));
    assert_eq!(h.active_label(&panes[0]).as_deref(), Some(TREE_TITLE));
    assert!(h.drawn("tree-levels".into()));
    let existing = h.existing_prompts();

    // The cursor on the last row's name, on the right. Split again, the
    // page's clone shows the TOML too, its cursor on the same name.
    let text = h.toml_text(&right);
    let at = text.rfind("name = ").unwrap();
    let state = h.cx.read(|cx| right.read(cx).state().clone());
    h.cx.update(|_, cx| state.update(cx, |state, cx| state.set_selected_range(at..at, cx)));
    h.keys("cmd-k right");
    assert_eq!(h.panes().len(), 3);
    let views = h.toml_views();
    assert_eq!(views.len(), 2);
    let clone = views.into_iter().find(|view| *view != right).unwrap();
    assert_eq!(h.toml_text(&clone), text);
    let clone_state = h.cx.read(|cx| clone.read(cx).state().clone());
    assert_eq!(
        h.cx.read(|cx| clone_state.read(cx).selected_range()),
        at..at
    );

    // A source switched on and a prompt included show in both at once, in
    // the layout's TOML, the cursor still on the same name.
    h.switch_on(&[0]);
    h.include_prompts(&existing[..1]);
    let (sources, classifiers) = (h.data_sources(), h.ai_classifiers());
    let (route, prompt) = h.cx.read(|cx| {
        (
            sources.read(cx).sources()[0].route.to_string(),
            classifiers.read(cx).prompts()[existing[0]].id.to_string(),
        )
    });
    let toml = h.layout().to_toml();
    assert_eq!(h.toml_text(&right), toml);
    assert_eq!(h.toml_text(&clone), toml);
    assert!(toml.contains(&format!("\"{route}\"")), "{toml}");
    assert!(toml.contains(&format!("\"{prompt}\"")), "{toml}");
    let cursor = h.cx.read(|cx| state.read(cx).selected_range());
    assert_eq!(cursor, {
        let at = toml.rfind("name = ").unwrap();
        at..at
    });

    // An edit in one shows in the other as typed.
    h.cx.update(|window, cx| window.focus(&clone.focus_handle(cx), cx));
    h.draw();
    let spaced = toml.replace("\n", "\n ");
    h.replace_toml(&spaced);
    assert_eq!(h.toml_text(&right), spaced);

    // A row added from a "…" menu on the 🔬 page left of them shows in
    // both too.
    let actions = h.bounds("tree-level-2-actions".into()).center();
    h.click(actions, MouseButton::Left);
    h.keys("down down enter");
    let layout = h.layout();
    assert_eq!(layout.rows().len(), 4);
    assert_eq!(layout.rows()[3].kind, None);
    assert_eq!(h.toml_text(&right), layout.to_toml());
    assert_eq!(h.toml_text(&clone), layout.to_toml());
}

#[gpui_kit::test]
fn an_edit_to_the_toml_that_is_a_layout_applies_at_once(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let right = h.toml_beside_tree();
    let tree = h.tree();
    let existing = h.existing_prompts();
    let (sources, classifiers) = (h.data_sources(), h.ai_classifiers());
    let (routes, prompts): (Vec<String>, Vec<String>) = h.cx.read(|cx| {
        (
            sources.read(cx).sources()[..3]
                .iter()
                .map(|source| source.route.to_string())
                .collect(),
            existing[..2]
                .iter()
                .map(|&ix| classifiers.read(cx).prompts()[ix].id.to_string())
                .collect(),
        )
    });

    // Typed without blank lines: sources out of their page's order with one
    // that isn't the project's, the AI Classifiers row renamed with a
    // prompt, and a new Analysis or transformation row under it.
    let mut edited = h.layout();
    edit_rows(&mut edited, |rows| {
        rows[0].data_sources = Some(vec![
            routes[2].clone(),
            "imported-file:not-a-source.ris".into(),
            routes[0].clone(),
        ]);
        rows[1].name = "Screening".into();
        rows[1].prompts = Some(vec![prompts[1].clone(), prompts[0].clone()]);
        rows.insert(
            2,
            LayoutRow {
                id: 9,
                name: "Extraction".into(),
                kind: Some(LevelKind::AiAnalysis),
                data_sources: None,
                date_ranges: None,
                prompts: None,
                analysis: None,
                match_by: None,
                compare_with: None,
                imported_projects: None,
                model: None,
                human: None,
                keep: None,
            },
        );
    });
    let typed = edited.to_toml().replace("\n\n", "\n");
    h.replace_toml(&typed);

    // The rows take it at once, and the 🔬 page beside shows it.
    let levels = h.cx.read(|cx| {
        tree.read(cx)
            .levels(cx)
            .iter()
            .map(|level| (level.id, level.name.to_string(), level.kind))
            .collect::<Vec<_>>()
    });
    assert_eq!(levels.len(), 4);
    assert_eq!(
        levels[1..3],
        [
            (2, "Screening".into(), Some(LevelKind::AiClassifiers)),
            (9, "Extraction".into(), Some(LevelKind::AiAnalysis))
        ]
    );
    let names: Vec<_> = h.cx.read(|cx| {
        sources.read(cx).sources()[..3]
            .iter()
            .map(|source| source.display_name().to_string())
            .collect()
    });
    assert_eq!(h.sources_on(), [names[0].clone(), names[2].clone()]);
    h.cx.read(|cx| {
        let classifiers = classifiers.read(cx);
        assert!(classifiers.is_included(2, &prompts[0]));
        assert!(classifiers.is_included(2, &prompts[1]));
    });
    assert!(h.drawn("tree-level-0-node-1".into()));
    assert!(h.drawn("tree-level-1-node-1".into()));
    assert!(h.drawn("tree-level-2-add".into()));

    // The text stays as typed, and applies: the layout keeps the pages'
    // order, then what isn't the project's, which no box shows.
    assert_eq!(h.toml_text(&right), typed);
    assert!(!h.drawn("tree-toml-error".into()));
    assert!(!h.drawn("tree-level-0-node-2".into()));
    let layout = h.layout();
    assert_eq!(
        layout.rows()[0].data_sources,
        Some(vec![
            routes[0].clone(),
            routes[2].clone(),
            "imported-file:not-a-source.ris".into()
        ])
    );
    assert_eq!(layout.rows()[1].prompts, Some(prompts.clone()));

    // Typed key by key, each edit that leaves a layout applies, and the
    // text is left as typed.
    let at = typed.find("Screening").unwrap() + "Screening".len();
    let state = h.cx.read(|cx| right.read(cx).state().clone());
    h.cx.update(|_, cx| state.update(cx, |state, cx| state.set_selected_range(at..at, cx)));
    h.cx.simulate_input("s");
    h.draw();
    assert_eq!(
        h.cx.read(|cx| tree.read(cx).levels(cx)[1].name.to_string()),
        "Screenings"
    );
    assert_eq!(
        h.toml_text(&right),
        typed.replace("Screening", "Screenings")
    );
    edit_rows(&mut edited, |rows| rows[1].name = "Screenings".into());

    // A row left out is removed, and the next row inserted is numbered on
    // from the highest id.
    edit_rows(&mut edited, |rows| {
        rows.remove(2);
    });
    h.replace_toml(&edited.to_toml());
    assert_eq!(h.cx.read(|cx| tree.read(cx).levels(cx).len()), 3);
    tree.update_in(&mut h.cx, |tree, _, cx| tree.insert_level_below(0, cx));
    h.draw();
    let inserted = h.cx.read(|cx| tree.read(cx).levels(cx)[1].clone());
    assert_eq!(inserted.id, 10);
    assert!(inserted.name.starts_with("10 "), "{}", inserted.name);
    // That change on the 🔬 page writes the text anew, which keeps the
    // source that isn't the project's.
    let toml = h.layout().to_toml();
    assert_eq!(h.toml_text(&right), toml);
    assert!(toml.contains("not-a-source"));
    assert!(toml.contains("id = 10\n"));
}

#[gpui_kit::test]
fn toml_that_isnt_a_layout_applies_nothing_and_leaves_nothing_to_run(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let existing = h.existing_prompts();
    h.switch_on(&[0]);
    h.include_prompts(&existing[..1]);
    h.play();
    assert!(h.running());
    let right = h.toml_beside_tree();
    let layout = h.tree_layout();
    let error = |h: &mut Harness| {
        h.cx.read(|cx| layout.read(cx).error().map(|error| error.to_string()))
    };
    let before = h.layout();
    let text = h.toml_text(&right);

    // A quote short, the TOML doesn't parse: nothing changes but the text,
    // as typed, and the TOML says why under it, at its line and column.
    let broken = text.trim_end().strip_suffix('"').unwrap().to_string();
    h.replace_toml(&broken);
    assert_eq!(h.layout(), before);
    assert_eq!(h.toml_text(&right), broken);
    assert!(
        error(&mut h).is_some_and(
            |error| error.starts_with("invalid basic string") && error.contains(" at line ")
        ),
        "{:?}",
        error(&mut h)
    );
    assert!(h.drawn("tree-toml-error".into()));
    // Until it applies, there is nothing to run: the run stops, and the
    // play button is a stop sign.
    assert!(!h.running());
    assert!(h.drawn("tree-run-stopped".into()));
    assert!(!h.drawn("tree-run".into()));

    // So with TOML that parses but isn't a layout: the first row an AI
    // Classifier's.
    let wrong = text.replacen(r#"kind = "data_sources""#, r#"kind = "ai_classifier""#, 1);
    h.replace_toml(&wrong);
    assert_eq!(h.layout(), before);
    assert!(
        error(&mut h).is_some_and(|error| error.contains("the first row is the data sources'")),
        "{:?}",
        error(&mut h)
    );
    assert!(h.drawn("tree-run-stopped".into()));

    // The layout again: the play button is back, but the run doesn't
    // resume.
    h.replace_toml(&text);
    assert_eq!(error(&mut h), None);
    assert!(!h.drawn("tree-toml-error".into()));
    assert!(h.drawn("tree-run".into()));
    assert!(!h.running());

    // While it doesn't apply, a change on the 🔬 page writes the text
    // anew.
    h.replace_toml(&broken);
    h.switch_on(&[1]);
    assert_eq!(error(&mut h), None);
    assert_eq!(h.toml_text(&right), h.layout().to_toml());
    assert!(h.drawn("tree-run".into()));

    // Once no 🔬 page in a pane shows the TOML, the text is written anew
    // from the layout, and there is something to run again: the page on
    // the right, unpinned, closed...
    let written = |h: &mut Harness| {
        h.cx.read(|cx| layout.read(cx).text().read(cx).text().to_string())
    };
    h.replace_toml(&broken);
    assert!(h.drawn("tree-run-stopped".into()));
    h.keys("cmd-k shift-enter");
    assert!(error(&mut h).is_some(), "the page is still in its pane");
    assert_eq!(written(&mut h), broken);
    h.keys("cmd-w");
    assert_eq!(h.panes().len(), 1);
    assert!(h.toml_views().is_empty());
    assert_eq!(error(&mut h), None);
    assert_eq!(written(&mut h), h.layout().to_toml());
    assert!(h.drawn("tree-run".into()));

    // ...or showing the rows again.
    h.toggle_toml();
    h.replace_toml(&broken);
    assert!(h.drawn("tree-run-stopped".into()));
    h.toggle_toml();
    assert!(h.toml_views().is_empty());
    assert_eq!(error(&mut h), None);
    assert_eq!(written(&mut h), h.layout().to_toml());
    assert!(h.drawn("tree-run".into()));
}

#[gpui_kit::test]
fn the_toml_mirrors_the_tree_and_edits_to_it_apply(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tree = h.tree();
    let right = h.toml_beside_tree();
    let error = |h: &mut Harness| {
        let layout = h.tree_layout();
        h.cx.read(|cx| layout.read(cx).error().map(|error| error.to_string()))
    };
    // With the default branch alone, as before there were branches.
    assert!(!h.toml_text(&right).contains("branches"));
    // A set made on the 🔬 page shows as an item of the rows, the last.
    let classifiers = row_ids(&mut h)[1];
    tree.update_in(&mut h.cx, |tree, _, cx| {
        tree.branch_from_here(classifiers, cx)
    });
    h.draw();
    let text = h.toml_text(&right);
    assert_eq!(text, h.layout().to_toml());
    assert!(
        text.contains("\n\n[[rows]]\n\n[[rows.branches]]\nid = 2\nname = \"Branch 2\"\n"),
        "{text}"
    );
    let layout = h.layout();
    let [Item::Row(_), Item::Set(set)] = &layout.tree.top.branches[0].items[..] else {
        panic!("a row, then a set of branches: {text}");
    };
    assert_eq!(set.branches[0].id, 2);
    assert!(matches!(&set.branches[1].items[0], Item::Row(row) if row.id == 4));

    // An edit applies at once: Branch 3 renamed and a third tab typed in.
    let mut edited = h.layout();
    if let Item::Set(set) = &mut edited.tree.top.branches[0].items[1] {
        set.branches[1].name = "Extraction".into();
        let mut third = set.branches[1].clone();
        third.id = 9;
        third.name = "Branch 9".into();
        for (item, id) in third.items.iter_mut().zip(20..) {
            if let Item::Row(row) = item {
                row.id = id;
            }
        }
        set.branches.push(third);
    }
    let typed = edited.to_toml();
    h.replace_toml(&typed);
    assert_eq!(error(&mut h), None);
    assert_eq!(h.toml_text(&right), typed);
    let tabs: Vec<_> = h.cx.read(|cx| {
        let tree = tree.read(cx).tree(cx);
        tree.branches()
            .iter()
            .map(|branch| (branch.id, branch.name.to_string()))
            .collect()
    });
    assert_eq!(
        tabs,
        [
            (1, "Branch 1".into()),
            (2, "Branch 2".into()),
            (3, "Extraction".into()),
            (9, "Branch 9".into())
        ]
    );

    // A row typed after the set isn't refused: it goes into every tab of
    // it, the first the row itself and the others copies, numbered on from
    // the highest id. The text stays as typed.
    let mut merged = edited.clone();
    let after = LayoutRow {
        id: 30,
        name: "After".into(),
        kind: Some(LevelKind::AiAnalysis),
        data_sources: None,
        date_ranges: None,
        prompts: None,
        analysis: None,
        match_by: None,
        compare_with: None,
        imported_projects: None,
        model: None,
        human: None,
        keep: None,
    };
    merged.tree.top.branches[0].items.push(Item::Row(after));
    let typed = merged.to_toml();
    h.replace_toml(&typed);
    assert_eq!(error(&mut h), None);
    assert_eq!(h.toml_text(&right), typed);
    assert_eq!(
        super::branches::outline(&mut h),
        "B1: 1 {B2: 2 3 30 | B3: 4 5 31 | B9: 20 21 32}"
    );
    let names: Vec<String> = h.cx.read(|cx| {
        let tree = tree.read(cx).tree(cx);
        [30, 31, 32]
            .map(|id| tree.row(id).expect("a row").name.to_string())
            .into()
    });
    assert_eq!(names, ["After", "After", "After"]);
    // The layout written from it has them in the tabs, and reads back so.
    let layout = h.layout();
    assert!(layout.tree.never_merges());
    assert_eq!(Layout::parse(&layout.to_toml()), Ok(layout));

    // A set of one branch applies nothing, and says why under the text.
    let mut lone = edited.clone();
    if let Item::Set(set) = &mut lone.tree.top.branches[0].items[1] {
        set.branches.truncate(1);
    }
    h.replace_toml(&lone.to_toml());
    assert!(
        error(&mut h).is_some_and(|why| why.contains("two or more")),
        "{:?}",
        error(&mut h)
    );
    assert!(h.drawn("tree-toml-error".into()));
    // Without sets, as before there were branches, the tree is as it was.
    let mut old = h.layout();
    old.tree = project::branches::Tree::new(old.first_tabs());
    let text = old.to_toml();
    assert!(!text.contains("branches"), "{text}");
    h.replace_toml(&text);
    assert_eq!(error(&mut h), None);
    assert!(h.cx.read(|cx| tree.read(cx).shown_branches(cx)).is_empty());
}
