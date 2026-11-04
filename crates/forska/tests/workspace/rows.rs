//! A row's actions menu and settings page, and adding, removing and dragging rows.

use super::*;

#[gpui_kit::test]
fn a_rows_actions_menu_shows_its_row_settings_page_to_rename_it(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let tree = h.tree();
    let levels = h.cx.read(|cx| tree.read(cx).levels(cx).to_vec());
    let name = |h: &mut Harness, id: usize| {
        h.cx.read(|cx| {
            let level = tree
                .read(cx)
                .levels(cx)
                .iter()
                .find(|l| l.id == id)
                .cloned();
            level.map(|level| level.name.to_string())
        })
    };
    let page = |h: &mut Harness| {
        h.cx.read(|cx| {
            pane.read(cx)
                .active_item()
                .and_then(|item| item.to_any_view().downcast::<RowSettingsPage>().ok())
                .expect("a Row Settings page")
        })
    };
    let page_focused = |h: &mut Harness| {
        let page = page(h);
        h.cx.update(|window, cx| page.read(cx).focus_handle(cx).is_focused(window))
    };
    let settings = |h: &mut Harness, ix: usize| {
        h.click(tab, MouseButton::Left);
        let actions = h.bounds(format!("tree-level-{ix}-actions")).center();
        h.click(actions, MouseButton::Left);
        h.keys("down down down enter");
    };

    // "Row Settings", the item of a row's menu after the separator,
    // opens the row's page after the 🔬 tab, active and focused, its title
    // the row's name, its field under "Row Name".
    assert_eq!(ROW_SETTINGS_TITLE, "Row Settings");
    assert_eq!(ROW_NAME_FIELD_LABEL, "Row Name");
    settings(&mut h, 1);
    let classifiers_title = format!("Row Settings: {}", levels[1].name);
    assert_eq!(
        h.labels(&pane),
        strings(&[TREE_TITLE, &classifiers_title, "A"])
    );
    let classifiers_page = page(&mut h);
    assert_eq!(
        h.cx.read(|cx| classifiers_page.read(cx).row()),
        levels[1].id
    );
    assert!(page_focused(&mut h));
    let input = h.cx.read(|cx| classifiers_page.read(cx).name().clone());
    let field = h.cx.read(|cx| input.read(cx).value().to_string());
    assert_eq!(field, levels[1].name.as_ref());

    // Another row's opens its own page; the first row's again shows its
    // page rather than opening another.
    settings(&mut h, 0);
    let sources_title = format!("Row Settings: {}", levels[0].name);
    assert_eq!(
        h.active_label(&pane).as_deref(),
        Some(sources_title.as_str())
    );
    assert_eq!(h.labels(&pane).len(), 4);
    settings(&mut h, 1);
    assert_eq!(
        h.active_label(&pane).as_deref(),
        Some(classifiers_title.as_str())
    );
    assert_eq!(h.labels(&pane).len(), 4);

    // Typing renames the row, and its tab's title follows.
    h.cx.update(|window, cx| {
        input.update(cx, |input, cx| input.set_value("", window, cx));
        window.focus(&input.read(cx).focus_handle(cx), cx);
    });
    h.draw();
    h.cx.simulate_input("Screening");
    h.draw();
    assert_eq!(name(&mut h, levels[1].id).as_deref(), Some("Screening"));
    assert_eq!(
        h.active_label(&pane).as_deref(),
        Some("Row Settings: Screening")
    );

    // An inserted row's page, once the row is removed, says so.
    h.click(tab, MouseButton::Left);
    let actions = h.bounds("tree-level-0-actions".into()).center();
    h.click(actions, MouseButton::Left);
    h.keys("down down enter");
    settings(&mut h, 1);
    let title = h.active_label(&pane).unwrap();
    assert!(title.starts_with("Row Settings: 4 "), "{title}");
    h.click(tab, MouseButton::Left);
    let edit = h.bounds("tree-edit-rows".into()).center();
    h.click(edit, MouseButton::Left);
    let remove = h.bounds("tree-level-1-remove-row".into()).center();
    h.click(remove, MouseButton::Left);
    assert!(
        h.labels(&pane)
            .contains(&"Row Settings: removed".to_string())
    );
}

#[gpui_kit::test]
fn a_rows_actions_menu_adds_a_row_above_or_below_it(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let tree = h.tree();
    let levels = |h: &mut Harness| {
        h.cx.read(|cx| {
            let levels = tree.read(cx).levels(cx);
            levels
                .iter()
                .map(|level| (level.kind, level.inserted))
                .collect::<Vec<_>>()
        })
    };
    let (sources, classifiers, analysis, new) = (
        (Some(LevelKind::DataSources), false),
        (Some(LevelKind::AiClassifiers), false),
        (Some(LevelKind::AiAnalysis), false),
        (None, true),
    );
    let pick = |h: &mut Harness, ix: usize, keys: &str| {
        let actions = h.bounds(format!("tree-level-{ix}-actions")).center();
        h.click(actions, MouseButton::Left);
        h.keys(keys);
    };

    // "Add Row Below", the menu's second item, inserts a row under the
    // last row too, which is then the last, without turning row editing
    // on.
    pick(&mut h, 2, "down down enter");
    assert_eq!(levels(&mut h), [sources, classifiers, analysis, new]);
    h.cx.read(|cx| assert!(!tree.read(cx).is_editing_rows()));
    assert!(h.pane_focused(&pane));
    // "Add Row Above", the first, inserts one above the row, as the insert
    // button above it does.
    pick(&mut h, 2, "down enter");
    assert_eq!(levels(&mut h), [sources, classifiers, new, analysis, new]);
    // "Add Row Below" on a row in between inserts one under it.
    pick(&mut h, 1, "down down enter");
    assert_eq!(
        levels(&mut h),
        [sources, classifiers, new, new, analysis, new]
    );
    // While editing rows, the Analysis or transformation row and the new last row have
    // handles to drag them by.
    let edit = h.bounds("tree-edit-rows".into()).center();
    h.click(edit, MouseButton::Left);
    assert!(h.drawn("tree-level-4-drag-handle".into()));
    assert!(h.drawn("tree-level-5-drag-handle".into()));
    h.click(edit, MouseButton::Left);

    // No row goes above the first: there "Add Row Above" is disabled, and
    // does nothing even when picked with the keys, which the first down
    // selects; the next goes to "Add Row Below".
    pick(&mut h, 0, "down enter");
    assert_eq!(
        levels(&mut h),
        [sources, classifiers, new, new, analysis, new]
    );
    pick(&mut h, 0, "down down enter");
    assert_eq!(
        levels(&mut h),
        [sources, new, classifiers, new, new, analysis, new]
    );
}

#[gpui_kit::test]
fn a_rows_actions_menu_removes_it_but_not_the_data_sources_row(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let tree = h.tree();
    let levels = |h: &mut Harness| {
        h.cx.read(|cx| {
            let levels = tree.read(cx).levels(cx);
            levels
                .iter()
                .map(|level| (level.kind, level.inserted))
                .collect::<Vec<_>>()
        })
    };
    let (sources, classifiers, analysis, new) = (
        (Some(LevelKind::DataSources), false),
        (Some(LevelKind::AiClassifiers), false),
        (Some(LevelKind::AiAnalysis), false),
        (None, true),
    );
    let pick = |h: &mut Harness, ix: usize, keys: &str| {
        let actions = h.bounds(format!("tree-level-{ix}-actions")).center();
        h.click(actions, MouseButton::Left);
        h.keys(keys);
    };

    // The data sources' row has no "Remove Row": up from the top, the keys
    // pick its menu's last item, "Branch From Here", which gives Branch 1 a
    // second tab, a copy of its rows, rather than removing one. Taken out
    // again, Branch 1 is alone.
    pick(&mut h, 0, "up enter");
    assert_eq!(levels(&mut h), [sources, classifiers, analysis]);
    assert_eq!(h.cx.read(|cx| tree.read(cx).shown_branches(cx)), [2]);
    let setup = h.cx.read(|cx| tree.read(cx).setup().clone());
    h.cx.update(|_, cx| {
        setup
            .levels
            .update(cx, |levels, cx| levels.remove_branch(2, cx))
    });
    h.draw();
    assert!(h.cx.read(|cx| tree.read(cx).shown_branches(cx)).is_empty());

    // On every other row it is the last item. It removes a row the tree
    // started with as well as an inserted one, the last row too, without
    // turning row editing on, the page keeping the focus.
    pick(&mut h, 0, "down down enter");
    assert_eq!(levels(&mut h), [sources, new, classifiers, analysis]);
    pick(&mut h, 2, "up enter");
    assert_eq!(levels(&mut h), [sources, new, analysis]);
    h.cx.read(|cx| {
        let tree = tree.read(cx);
        assert!(!tree.is_editing_rows());
        assert_eq!(tree.highlighted_row(), None);
    });
    assert!(h.pane_focused(&pane));
    pick(&mut h, 2, "up enter");
    assert_eq!(levels(&mut h), [sources, new]);

    // The only row under the data sources' stays: its "Remove Row" is
    // disabled, and while the rows are edited it has no remove button.
    let only = h.cx.read(|cx| tree.read(cx).levels(cx)[1].id);
    assert!(!h.cx.read(|cx| setup.levels.read(cx).can_remove(only)));
    assert_eq!(levels(&mut h), [sources, new]);
    let edit = h.bounds("tree-edit-rows".into()).center();
    h.click(edit, MouseButton::Left);
    assert!(!h.drawn("tree-level-1-remove-row".into()));
    let insert = h.bounds("tree-level-0-insert-below".into()).center();
    h.click(insert, MouseButton::Left);
    assert!(h.drawn("tree-level-1-remove-row".into()));
    assert!(h.drawn("tree-level-2-remove-row".into()));
}

#[gpui_kit::test]
fn a_rows_settings_page_picks_its_type_and_its_ai_classifiers_prompts(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    h.switch_on(&[0]);
    let (tree, classifiers) = (h.tree(), h.ai_classifiers());
    let kinds = |h: &mut Harness| {
        h.cx.read(|cx| {
            let levels = tree.read(cx).levels(cx);
            levels.iter().map(|level| level.kind).collect::<Vec<_>>()
        })
    };
    let ids = |h: &mut Harness| {
        h.cx.read(|cx| {
            let levels = tree.read(cx).levels(cx);
            levels.iter().map(|level| level.id).collect::<Vec<_>>()
        })
    };
    let settings = |h: &mut Harness, ix: usize| {
        h.click(tab, MouseButton::Left);
        let actions = h.bounds(format!("tree-level-{ix}-actions")).center();
        h.click(actions, MouseButton::Left);
        h.keys("down down down enter");
    };
    let picked = |h: &mut Harness| {
        let page = h.cx.read(|cx| {
            pane.read(cx)
                .active_item()
                .and_then(|item| item.to_any_view().downcast::<RowSettingsPage>().ok())
                .expect("a Row Settings page")
        });
        h.cx.read(|cx| {
            let select = page.read(cx).row_type().read(cx);
            select.selected_value().map(|value| value.to_string())
        })
    };
    let pick = |h: &mut Harness, keys: &str| {
        let select = h.bounds("row-settings-type-select".into()).center();
        h.click(select, MouseButton::Left);
        h.keys(keys);
    };
    let prompt_id = |h: &mut Harness, ix: usize| {
        h.cx.read(|cx| classifiers.read(cx).prompts()[ix].id.clone())
    };
    let included = |h: &mut Harness, row: usize, ix: usize| {
        let id = prompt_id(h, ix);
        h.cx.read(|cx| classifiers.read(cx).is_included(row, &id))
    };
    let started = ids(&mut h);
    // The first two saved prompts, in the group that is open at first.
    let existing: Vec<usize> = h.cx.read(|cx| {
        let classifiers = classifiers.read(cx);
        classifiers.groups()[0]
            .1
            .iter()
            .map(|(ix, _)| *ix)
            .take(2)
            .collect()
    });
    assert_eq!(
        ROW_TYPES.map(LevelKind::page_title),
        [
            "AI Classifier",
            "Human classification",
            "Analysis or transformation"
        ]
    );

    // The data sources' row has a name but no type to pick.
    settings(&mut h, 0);
    assert!(h.drawn("row-settings-name".into()));
    assert!(!h.drawn("row-settings-type".into()));
    assert!(!h.drawn("prompt-draft".into()));

    // The AI Classifiers row's type is AI Classifier, under which its page
    // shows what its AI Classifier page does: a prompt to write, with "Add
    // Prompt" right of its heading, and the saved prompts by group, the first
    // open.
    settings(&mut h, 1);
    // The title alone heads the page, with no summary after it.
    assert!(!h.drawn("row-settings-summary".into()));
    let name = h.bounds("row-settings-name".into());
    let row_type = h.bounds("row-settings-type".into());
    assert!(name.bottom() < row_type.top());
    assert_eq!(picked(&mut h).as_deref(), Some("AI Classifier"));
    for selector in [
        "prompt-draft",
        "prompt-group-0-heading",
        "add-prompt-button",
    ] {
        assert!(h.drawn(selector.into()), "{selector}");
    }
    let draft = h.bounds("prompt-draft".into());
    let button = h.bounds("add-prompt-button".into());
    assert!(draft.top() > row_type.bottom());
    assert_eq!((button.top(), button.right()), (draft.top(), draft.right()));
    // Its switches include prompts in the row, whose boxes show on the 🔬
    // page, with arrows from the sources.
    let prompt = h.bounds(format!("prompt-{}", existing[0])).center();
    h.click(prompt, MouseButton::Left);
    assert!(included(&mut h, started[1], existing[0]));
    h.click(tab, MouseButton::Left);
    assert!(h.drawn("tree-level-1-node-0".into()));
    assert_eq!(h.cx.read(|cx| tree.read(cx).edges().len()), 1);

    // Picked, Analysis or transformation makes it an Analysis or transformation row: the AI
    // Classifier's part goes, and so does its box on the 🔬 page, though the
    // prompt stays the row's.
    settings(&mut h, 1);
    pick(&mut h, "down down enter");
    assert_eq!(
        picked(&mut h).as_deref(),
        Some("Analysis or transformation")
    );
    assert_eq!(kinds(&mut h)[1], Some(LevelKind::AiAnalysis));
    assert!(!h.drawn("prompt-draft".into()));
    assert!(!h.drawn("add-prompt-button".into()));
    h.click(tab, MouseButton::Left);
    assert!(!h.drawn("tree-level-1-node-0".into()));
    assert!(h.drawn("tree-level-1-add".into()));
    assert_eq!(h.cx.read(|cx| tree.read(cx).edges().len()), 0);
    assert!(included(&mut h, started[1], existing[0]));

    // A new row has no type until one is picked. Made an AI Classifier, it has
    // its own prompts, none of the other row's, and the arrows run to it,
    // just under the sources.
    let actions = h.bounds("tree-level-0-actions".into()).center();
    h.click(actions, MouseButton::Left);
    h.keys("down down enter");
    let new = ids(&mut h)[1];
    settings(&mut h, 1);
    assert_eq!(picked(&mut h), None);
    assert!(!h.drawn("prompt-draft".into()));
    pick(&mut h, "down enter");
    assert_eq!(picked(&mut h).as_deref(), Some("AI Classifier"));
    assert_eq!(
        kinds(&mut h),
        [
            Some(LevelKind::DataSources),
            Some(LevelKind::AiClassifiers),
            Some(LevelKind::AiAnalysis),
            Some(LevelKind::AiAnalysis),
        ]
    );
    assert!(!included(&mut h, new, existing[0]));
    let prompt = h.bounds(format!("prompt-{}", existing[1])).center();
    h.click(prompt, MouseButton::Left);
    assert!(included(&mut h, new, existing[1]));
    assert!(!included(&mut h, started[1], existing[1]));
    h.click(tab, MouseButton::Left);
    assert!(h.drawn("tree-level-1-node-0".into()));
    assert!(!h.drawn("tree-level-1-node-1".into()));
    assert_eq!(h.cx.read(|cx| tree.read(cx).edges().len()), 1);
}

#[gpui_kit::test]
fn a_new_rows_add_boxes_show_its_settings_with_their_type_picked(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let tree = h.tree();
    let level = |h: &mut Harness, ix: usize| h.cx.read(|cx| tree.read(cx).levels(cx)[ix].clone());
    let page = |h: &mut Harness| {
        let page = h.cx.read(|cx| {
            pane.read(cx)
                .active_item()
                .and_then(|item| item.to_any_view().downcast::<RowSettingsPage>().ok())
                .expect("a Row Settings page")
        });
        h.cx.read(|cx| {
            let page = page.read(cx);
            let select = page.row_type().read(cx);
            let picked = select.selected_value().map(|value| value.to_string());
            (page.row(), picked)
        })
    };
    // "Add Row Below" on the data sources' row inserts a row under it.
    let insert = |h: &mut Harness| {
        h.click(tab, MouseButton::Left);
        let actions = h.bounds("tree-level-0-actions".into()).center();
        h.click(actions, MouseButton::Left);
        h.keys("down down enter");
        let new = level(h, 1);
        assert_eq!(new.kind, None);
        new
    };

    // A click on "Add AI Classifier" makes the new row an AI Classifier row and
    // shows its Row Settings page, AI Classifier picked, with its prompts.
    let new = insert(&mut h);
    let add = h.bounds("tree-level-1-add-ai-classifier".into()).center();
    h.click(add, MouseButton::Left);
    assert_eq!(level(&mut h, 1).kind, Some(LevelKind::AiClassifiers));
    let title = format!("{ROW_SETTINGS_TITLE}: {}", new.name);
    assert_eq!(h.active_label(&pane).as_deref(), Some(title.as_str()));
    assert_eq!(page(&mut h), (new.id, Some("AI Classifier".into())));
    assert!(h.drawn("prompt-draft".into()));
    // On the 🔬 page, the row now has the AI Classifiers' add box.
    h.click(tab, MouseButton::Left);
    assert!(h.drawn("tree-level-1-add".into()));
    assert!(!h.drawn("tree-level-1-add-ai-classifier".into()));

    // With the new row's page already open, "Add analysis or transformation"
    // shows it, Analysis or transformation picked.
    let new = insert(&mut h);
    let actions = h.bounds("tree-level-1-actions".into()).center();
    h.click(actions, MouseButton::Left);
    h.keys("down down down enter");
    assert_eq!(page(&mut h), (new.id, None));
    let open = h.labels(&pane).len();
    h.click(tab, MouseButton::Left);
    let add = h.bounds("tree-level-1-add-ai-analysis".into()).center();
    h.click(add, MouseButton::Left);
    assert_eq!(level(&mut h, 1).kind, Some(LevelKind::AiAnalysis));
    assert_eq!(h.labels(&pane).len(), open);
    assert_eq!(
        page(&mut h),
        (new.id, Some("Analysis or transformation".into()))
    );
    assert!(!h.drawn("prompt-draft".into()));
}

#[gpui_kit::test]
fn a_new_rows_band_fades_away_once_editing_ends(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let tree = h.tree();
    let id_at = |h: &mut Harness, ix: usize| h.cx.read(|cx| tree.read(cx).levels(cx)[ix].id);
    let band = |h: &mut Harness, id: usize| h.cx.read(|cx| tree.read(cx).new_row_opacity(id, cx));
    let wait = |h: &mut Harness, time: std::time::Duration| {
        h.cx.executor().advance_clock(time);
        h.draw();
    };
    let assert_band = |h: &mut Harness, id: usize, expected: f32| {
        let band = band(h, id);
        assert!((band - expected).abs() < 1e-3, "{band} vs {expected}");
    };
    let edit = h.bounds("tree-edit-rows".into()).center();

    // A row inserted while editing rows has its band in full for as long
    // as editing lasts. The rows the tree starts with have none.
    h.click(edit, MouseButton::Left);
    let insert = h.bounds("tree-level-0-insert-below".into()).center();
    h.click(insert, MouseButton::Left);
    let new = id_at(&mut h, 1);
    assert_band(&mut h, new, 1.);
    let first = id_at(&mut h, 0);
    assert_band(&mut h, first, 0.);
    wait(&mut h, NEW_ROW_FADE * 2);
    assert_band(&mut h, new, 1.);

    // Turned off, the band fades away, easing in and out: slowly at first,
    // half gone at half the time, and slowly at the end.
    h.click(edit, MouseButton::Left);
    assert_band(&mut h, new, 1.);
    wait(&mut h, NEW_ROW_FADE / 4);
    assert_band(&mut h, new, 0.875);
    wait(&mut h, NEW_ROW_FADE / 4);
    assert_band(&mut h, new, 0.5);
    wait(&mut h, NEW_ROW_FADE / 4);
    assert_band(&mut h, new, 0.125);
    wait(&mut h, NEW_ROW_FADE / 4);
    assert_band(&mut h, new, 0.);
    // It doesn't show again, editing or not.
    h.click(edit, MouseButton::Left);
    assert_band(&mut h, new, 0.);
    h.click(edit, MouseButton::Left);
    assert_band(&mut h, new, 0.);

    // A row inserted from a "…" menu fades away at once.
    let actions = h.bounds("tree-level-0-actions".into()).center();
    h.click(actions, MouseButton::Left);
    h.keys("down down enter");
    let menu_new = id_at(&mut h, 1);
    assert_ne!(menu_new, new);
    assert_band(&mut h, menu_new, 1.);
    wait(&mut h, NEW_ROW_FADE / 2);
    assert_band(&mut h, menu_new, 0.5);
    wait(&mut h, NEW_ROW_FADE / 2);
    assert_band(&mut h, menu_new, 0.);
}

#[gpui_kit::test]
fn a_rows_actions_button_highlights_the_row(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    h.switch_on(&[0]);
    let tree = h.tree();
    let highlight = |h: &mut Harness| h.cx.read(|cx| tree.read(cx).row_highlight());
    let highlighted = |h: &mut Harness| h.cx.read(|cx| tree.read(cx).highlighted_row());
    let ids: Vec<usize> = h.cx.read(|cx| {
        tree.read(cx)
            .levels(cx)
            .iter()
            .map(|level| level.id)
            .collect()
    });
    let rows: Vec<_> = (0..3)
        .map(|ix| h.bounds(format!("tree-level-{ix}")))
        .collect();
    let away = point(rows[0].center().x, rows[2].bottom() + unzoomed(LEVEL_GAP));
    assert_eq!(highlight(&mut h), None);

    // Over its "…" button, a row has the band of an inserted row: across
    // the page and half way to the rows above and below, with the arrows
    // over it.
    let actions = h.bounds("tree-level-1-actions".into()).center();
    h.move_to(actions, None);
    assert_eq!(highlighted(&mut h), Some(ids[1]));
    let band = highlight(&mut h).expect("a band");
    assert_eq!(band.left(), rows[1].left());
    assert_eq!(band.right(), rows[1].right());
    assert_eq!(rows[1].top() - band.top(), unzoomed(INSERTED_ROW_MARGIN));
    assert_eq!(
        band.bottom() - rows[1].bottom(),
        unzoomed(INSERTED_ROW_MARGIN)
    );
    h.move_to(away, None);
    assert_eq!(highlight(&mut h), None);

    // The first row's reaches as far into the space above it, which keeps
    // it clear of the revision and the buttons in the page's top corners,
    // as far below them as they are below the page's top.
    let first = h.bounds("tree-level-0-actions".into()).center();
    h.move_to(first, None);
    let band = highlight(&mut h).expect("a band");
    assert_eq!(rows[0].top() - band.top(), unzoomed(INSERTED_ROW_MARGIN));
    assert_eq!(
        band.bottom() - rows[0].bottom(),
        unzoomed(INSERTED_ROW_MARGIN)
    );
    let page_top = rows[0].top() - unzoomed(LEVELS_TOP);
    assert_eq!(band.top(), page_top + unzoomed(TOP_BAR_HEIGHT));
    let edit = h.bounds("tree-edit-rows".into());
    assert_eq!(band.top() - edit.bottom(), edit.top() - page_top);

    // While its menu is open, wherever the pointer goes.
    h.click(actions, MouseButton::Left);
    h.move_to(first, None);
    assert_eq!(highlighted(&mut h), Some(ids[1]));
    h.move_to(away, None);
    assert_eq!(highlighted(&mut h), Some(ids[1]));
    h.keys("escape");
    assert_eq!(highlighted(&mut h), None);
    assert_eq!(highlight(&mut h), None);

    // Opening the Row Settings page from the menu leaves no row highlighted
    // when the 🔬 tab is back.
    h.click(actions, MouseButton::Left);
    h.keys("down down down enter");
    let title = h.active_label(&pane).unwrap();
    assert!(title.starts_with(ROW_SETTINGS_TITLE), "{title}");
    h.click(tab, MouseButton::Left);
    assert_eq!(highlighted(&mut h), None);
    assert_eq!(highlight(&mut h), None);

    // Nor does another tab activated from elsewhere while the pointer is
    // over a "…" button, which goes from under it with no hover end.
    h.move_to(actions, None);
    assert_eq!(highlighted(&mut h), Some(ids[1]));
    let activate = |h: &mut Harness, ix: usize| {
        let pane = pane.clone();
        h.cx.update(|window, cx| {
            pane.update(cx, |pane, cx| {
                pane.activate_item(ix, true, true, window, cx)
            })
        });
        h.draw();
    };
    activate(&mut h, 2);
    h.move_to(away, None);
    activate(&mut h, 0);
    assert_eq!(highlighted(&mut h), None);
    assert_eq!(highlight(&mut h), None);

    // An inserted row's band, once it no longer marks the row new, is the
    // same: its boxes have the margin inside the row.
    let edit = h.bounds("tree-edit-rows".into()).center();
    h.click(edit, MouseButton::Left);
    let insert = h.bounds("tree-level-0-insert-below".into()).center();
    h.click(insert, MouseButton::Left);
    h.click(edit, MouseButton::Left);
    h.cx.executor().advance_clock(NEW_ROW_FADE);
    h.draw();
    let inserted = h.bounds("tree-level-1-actions".into()).center();
    h.move_to(inserted, None);
    let row = h.bounds("tree-level-1".into());
    let boxes = h.bounds("tree-level-1-content".into());
    assert_eq!(highlight(&mut h), Some(row));
    assert_eq!(boxes.top() - row.top(), unzoomed(INSERTED_ROW_MARGIN));
    assert_eq!(row.bottom() - boxes.bottom(), unzoomed(INSERTED_ROW_MARGIN));
}

#[gpui_kit::test]
fn the_tree_page_scrolls_when_its_rows_dont_fit(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let button = h.bounds("tree-edit-rows".into());
    h.click(button.center(), MouseButton::Left);
    let page = h.bounds("tree-levels".into());

    // Rows inserted until the last no longer fits on the page.
    let mut count = 3;
    while h.bounds(format!("tree-level-{}", count - 1)).bottom() <= page.bottom() {
        assert!(count < 20, "the rows never overflow the page");
        let insert = h.bounds("tree-level-0-insert-below".into()).center();
        h.click(insert, MouseButton::Left);
        count += 1;
    }
    let last = format!("tree-level-{}", count - 1);
    let first = h.bounds("tree-level-0".into());
    let overflow = h.bounds(last.clone()).bottom() + unzoomed(LEVELS_TOP) - page.bottom();
    assert!(overflow > px(0.));

    // Scrolled to the end, the last row is as far above the page's bottom
    // as the first was below its top; the rows and the button that edits
    // them have moved up as far.
    h.scroll(page.center(), point(px(0.), px(-10000.)));
    assert_eq!(
        h.bounds(last).bottom(),
        page.bottom() - unzoomed(LEVELS_TOP)
    );
    let scrolled = h.bounds("tree-level-0".into());
    assert_eq!(scrolled.top(), first.top() - overflow);
    let moved = h.bounds("tree-edit-rows".into());
    assert_eq!(moved.top(), button.top() - overflow);

    // And back.
    h.scroll(page.center(), point(px(0.), px(10000.)));
    assert_eq!(h.bounds("tree-level-0".into()), first);
}

#[gpui_kit::test]
fn editing_rows_removes_any_row_but_the_data_sources(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let tree = h.tree();
    let kinds = |h: &mut Harness| {
        h.cx.read(|cx| {
            let levels = tree.read(cx).levels(cx);
            levels.iter().map(|level| level.kind).collect::<Vec<_>>()
        })
    };
    let edit = h.bounds("tree-edit-rows".into()).center();
    h.click(edit, MouseButton::Left);

    // The AI Classifiers row, one the tree starts with, goes, the page keeping
    // the focus. The Analysis or transformation row, then the only one under the data
    // sources', stays: it has no remove button.
    let remove = h.bounds("tree-level-1-remove-row".into()).center();
    h.click(remove, MouseButton::Left);
    assert_eq!(
        kinds(&mut h),
        [Some(LevelKind::DataSources), Some(LevelKind::AiAnalysis)]
    );
    assert!(h.pane_focused(&pane));
    assert!(!h.drawn("tree-level-0-remove-row".into()));
    assert!(!h.drawn("tree-level-1-remove-row".into()));

    // With a row inserted above it, it can go too, the last row.
    let insert = h.bounds("tree-level-0-insert-below".into()).center();
    h.click(insert, MouseButton::Left);
    assert!(h.drawn("tree-level-1-remove-row".into()));
    let remove = h.bounds("tree-level-2-remove-row".into()).center();
    h.click(remove, MouseButton::Left);
    assert_eq!(kinds(&mut h), [Some(LevelKind::DataSources), None]);
    assert!(!h.drawn("tree-level-1-remove-row".into()));
}

#[gpui_kit::test]
fn a_dragged_row_trades_places_with_the_rows_it_passes(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let button = h.bounds("tree-edit-rows".into()).center();
    h.click(button, MouseButton::Left);
    let insert = h.bounds("tree-level-1-insert-below".into()).center();
    h.click(insert, MouseButton::Left);
    let tree = h.tree();
    let ids = |h: &mut Harness| {
        h.cx.read(|cx| {
            let levels = tree.read(cx).levels(cx);
            levels.iter().map(|level| level.id).collect::<Vec<_>>()
        })
    };
    let [sources, classifiers, inserted, analysis] = ids(&mut h)[..] else {
        panic!("four rows");
    };
    let drag = |h: &mut Harness, ix: usize, to: Pixels| {
        let handle = h.bounds(format!("tree-level-{ix}-drag-handle")).center();
        h.drag(handle, point(handle.x, to));
    };

    // Dragged up past the middle of the AI Classifiers row, the inserted row
    // trades places with it.
    let row = h.bounds("tree-level-1".into());
    drag(&mut h, 2, row.center().y - px(10.));
    assert_eq!(ids(&mut h), [sources, inserted, classifiers, analysis]);

    // Not past the first row: dragged to the top, it stays second.
    let top = h.bounds("tree-level-0".into()).top();
    drag(&mut h, 1, top + px(5.));
    assert_eq!(ids(&mut h), [sources, inserted, classifiers, analysis]);

    // Past the last, though: dragged to the bottom, it passes every row under
    // it and is the last.
    let bottom = h.bounds("tree-level-3".into()).bottom();
    drag(&mut h, 1, bottom - px(5.));
    assert_eq!(ids(&mut h), [sources, classifiers, analysis, inserted]);

    // Short of a row's middle, it stays where it is.
    let row = h.bounds("tree-level-2".into());
    drag(&mut h, 3, row.center().y + px(10.));
    assert_eq!(ids(&mut h), [sources, classifiers, analysis, inserted]);

    // The rows the tree started with drag too.
    let row = h.bounds("tree-level-1".into());
    drag(&mut h, 2, row.center().y - px(10.));
    assert_eq!(ids(&mut h), [sources, analysis, classifiers, inserted]);
}
