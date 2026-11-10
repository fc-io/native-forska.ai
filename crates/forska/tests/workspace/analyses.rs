//! The Analysis or transformation page and the Filter settings page.

use project::analyses::open_analysis_page;

use super::*;

#[gpui_kit::test]
fn the_ai_analysis_page_picks_one_analysis_whose_box_shows_its_pages(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    h.switch_on(&[0]);
    h.include_prompts(&[0]);
    let tree = h.tree();
    let analyses = h.cx.read(|cx| tree.read(cx).analyses().clone());
    let row = h.cx.read(|cx| tree.read(cx).levels(cx)[2].id);
    assert_eq!(
        h.cx.read(|cx| tree.read(cx).levels(cx)[2].kind),
        Some(LevelKind::AiAnalysis)
    );
    let runs = |h: &mut Harness| h.cx.read(|cx| analyses.read(cx).analysis(row));
    assert_eq!(runs(&mut h), None);
    assert_eq!(
        Analysis::ALL,
        [
            Analysis::AiFilter,
            Analysis::Deduplicate,
            Analysis::CountRecords,
            Analysis::Compare
        ]
    );

    // The Analysis or transformation row's add box opens its Analysis or transformation page, which lists
    // the analyses, the Filter first, each with a switch, none on.
    let add = h.bounds("tree-level-2-add".into()).center();
    h.click(add, MouseButton::Left);
    assert_eq!(
        h.labels(&pane),
        strings(&[TREE_TITLE, "Analysis or transformation", "A"])
    );
    assert_eq!(
        h.active_label(&pane).as_deref(),
        Some("Analysis or transformation")
    );
    assert!(h.drawn("ai-analysis-summary".into()));
    assert!(h.drawn("analysis-0-icon".into()));
    assert!(h.drawn("analysis-0-name".into()));
    assert!(h.drawn("analysis-0-description".into()));
    assert!(h.drawn("analysis-1-icon".into()));
    assert!(h.drawn("analysis-1-name".into()));
    assert!(h.drawn("analysis-2-icon".into()));
    assert!(h.drawn("analysis-2-name".into()));
    assert!(h.drawn("analysis-3-icon".into()));
    assert!(h.drawn("analysis-3-name".into()));
    assert!(!h.drawn("analysis-4".into()));

    // Its switch makes the row run it, and switches it off again: one at a
    // time, or none.
    let filter = h.bounds("analysis-0".into()).center();
    h.click(filter, MouseButton::Left);
    assert_eq!(runs(&mut h), Some(Analysis::AiFilter));
    h.click(filter, MouseButton::Left);
    assert_eq!(runs(&mut h), None);
    h.click(filter, MouseButton::Left);
    assert_eq!(runs(&mut h), Some(Analysis::AiFilter));
    // Deduplicate's switches the Filter off, and the Filter's
    // Deduplicate.
    let deduplicate = h.bounds("analysis-1".into()).center();
    h.click(deduplicate, MouseButton::Left);
    assert_eq!(runs(&mut h), Some(Analysis::Deduplicate));
    assert!(h.layout().to_toml().contains(r#"analysis = "deduplicate""#));
    let count = h.bounds("analysis-2".into()).center();
    h.click(count, MouseButton::Left);
    assert_eq!(runs(&mut h), Some(Analysis::CountRecords));
    assert!(
        h.layout()
            .to_toml()
            .contains(r#"analysis = "count_records""#)
    );
    h.click(filter, MouseButton::Left);
    assert_eq!(runs(&mut h), Some(Analysis::AiFilter));
    // The layout has it, and so the TOML.
    let layout = h.layout();
    assert_eq!(layout.rows()[2].analysis, Some(Analysis::AiFilter));
    assert!(layout.to_toml().contains(r#"analysis = "ai_filter""#));

    // On the 🔬 page the row shows a box named after it, in the add box's
    // place, with an arrow into it from the AI Classifier's box, and three
    // square buttons side by side inside it, under its name.
    h.click(tab, MouseButton::Left);
    assert!(!h.drawn("tree-level-2-add".into()));
    let node = h.bounds("tree-level-2-node-0".into());
    let label = h.bounds("tree-level-2-node-0-label".into());
    assert!(!h.drawn("tree-level-2-node-1".into()));
    assert_eq!(h.cx.read(|cx| tree.read(cx).edges().len()), 2);
    let buttons =
        ["show", "settings", "actions"].map(|name| h.bounds(format!("tree-level-2-node-0-{name}")));
    for button in &buttons {
        assert_eq!(button.size.width, unzoomed(NODE_BUTTON_SIZE));
        assert_eq!(button.size.height, unzoomed(NODE_BUTTON_SIZE));
        assert_eq!(button.origin.y, buttons[0].origin.y);
        assert!(button.top() > label.bottom());
        assert!(node.contains(&button.origin) && node.contains(&button.bottom_right()));
    }
    for pair in buttons.windows(2) {
        assert_eq!(pair[1].left() - pair[0].right(), unzoomed(NODE_BUTTON_GAP));
    }

    // The eye shows the "Filter analysis" page after the active tab, and
    // shows it again rather than opening another.
    let show = buttons[0].center();
    h.click(show, MouseButton::Left);
    assert_eq!(
        h.labels(&pane),
        strings(&[
            TREE_TITLE,
            "Filter analysis",
            "Analysis or transformation",
            "A"
        ])
    );
    assert_eq!(h.active_label(&pane).as_deref(), Some("Filter analysis"));
    assert!(h.pane_focused(&pane));
    let page = h.cx.read(|cx| {
        pane.read(cx)
            .active_item()
            .and_then(|item| item.to_any_view().downcast::<AnalysisPage>().ok())
            .expect("the Filter analysis page")
    });
    h.cx.read(|cx| {
        let page = page.read(cx);
        assert_eq!((page.row(), page.analysis()), (row, Analysis::AiFilter));
    });
    assert!(h.drawn("analysis-page-summary".into()));
    assert!(h.drawn("reviews-table".into()));
    assert!(!h.drawn("analysis-page-notice".into()));
    h.click(tab, MouseButton::Left);
    h.click(show, MouseButton::Left);
    assert_eq!(h.labels(&pane).len(), 4);
    assert_eq!(h.active_label(&pane).as_deref(), Some("Filter analysis"));

    // The cog wheel shows the "Filter settings" page after the active
    // tab, which lists the AI Classifier the row above includes, in one
    // list; and shows it again rather than opening another.
    h.click(tab, MouseButton::Left);
    h.click(buttons[1].center(), MouseButton::Left);
    assert_eq!(
        h.labels(&pane),
        strings(&[
            TREE_TITLE,
            "Filter settings",
            "Filter analysis",
            "Analysis or transformation",
            "A"
        ])
    );
    assert_eq!(h.active_label(&pane).as_deref(), Some("Filter settings"));
    assert!(h.pane_focused(&pane));
    let settings = h.cx.read(|cx| {
        pane.read(cx)
            .active_item()
            .and_then(|item| item.to_any_view().downcast::<AnalysisSettingsPage>().ok())
            .expect("the Filter settings page")
    });
    h.cx.read(|cx| {
        let settings = settings.read(cx);
        assert_eq!(
            (settings.row(), settings.analysis()),
            (row, Analysis::AiFilter)
        );
    });
    assert!(h.drawn("analysis-settings-summary".into()));
    assert!(h.drawn("analysis-settings-classifiers".into()));
    assert!(h.drawn("analysis-settings-classifier-0-title".into()));
    assert!(!h.drawn("analysis-settings-classifier-0-row".into()));
    assert!(!h.drawn("analysis-settings-classifier-1".into()));
    h.click(tab, MouseButton::Left);
    h.click(buttons[1].center(), MouseButton::Left);
    assert_eq!(h.labels(&pane).len(), 5);
    assert_eq!(h.active_label(&pane).as_deref(), Some("Filter settings"));

    // The "…" button's menu does the same, and last takes the analysis out
    // of the row, which shows its add box again; the Filter analysis page
    // says it was removed.
    let menu = |h: &mut Harness, downs: usize| {
        let tab = h.tab(TREE_TITLE).center();
        h.click(tab, MouseButton::Left);
        let actions = h.bounds("tree-level-2-node-0-actions".into()).center();
        h.click(actions, MouseButton::Left);
        let page = h.bounds("tree-levels".into());
        h.move_to(page.origin + point(px(4.), px(4.)), None);
        let downs = vec!["down"; downs].join(" ");
        h.keys(&format!("{downs} enter"));
    };
    menu(&mut h, 1);
    assert_eq!(h.active_label(&pane).as_deref(), Some("Filter analysis"));
    menu(&mut h, 2);
    assert_eq!(h.active_label(&pane).as_deref(), Some("Filter settings"));
    menu(&mut h, 3);
    assert_eq!(runs(&mut h), None);
    assert_eq!(h.active_label(&pane).as_deref(), Some(TREE_TITLE));
    assert!(h.pane_focused(&pane));
    assert!(h.drawn("tree-level-2-add".into()));
    assert_eq!(h.cx.read(|cx| tree.read(cx).edges().len()), 1);
    let filter_page = h.tab("Filter analysis").center();
    h.click(filter_page, MouseButton::Left);
    assert!(!h.drawn("analysis-page-summary".into()));
    assert!(h.drawn("analysis-page-notice".into()));
    assert!(!h.drawn("reviews-table".into()));
    // So does the Filter settings page.
    let settings_page = h.tab("Filter settings").center();
    h.click(settings_page, MouseButton::Left);
    assert!(!h.drawn("analysis-settings-summary".into()));
    assert!(h.drawn("analysis-settings-removed".into()));
    assert!(!h.drawn("analysis-settings-classifiers".into()));

    // Run again, the box's remove button takes it out too.
    h.click(tab, MouseButton::Left);
    h.cx.update(|_, cx| {
        analyses.update(cx, |analyses, cx| {
            analyses.set(row, Some(Analysis::AiFilter), cx)
        })
    });
    h.draw();
    let node = h.bounds("tree-level-2-node-0".into()).center();
    h.move_to(node, None);
    let remove = h.bounds("tree-level-2-node-0-remove".into()).center();
    h.click(remove, MouseButton::Left);
    assert_eq!(runs(&mut h), None);
    assert_eq!(h.labels(&pane).len(), 5);

    // The row's Row Settings page offers the analyses too.
    h.cx.update(|_, cx| {
        analyses.update(cx, |analyses, cx| {
            analyses.toggle(row, Analysis::AiFilter, cx)
        })
    });
    h.draw();
    row_menu(&mut h, 2, 3);
    assert_eq!(
        h.active_label(&pane),
        Some(format!(
            "{ROW_SETTINGS_TITLE}: {}",
            row_name_of(&mut h, row)
        ))
    );
    assert!(h.drawn("analysis-0-switch".into()));
    let filter = h.bounds("analysis-0".into()).center();
    h.click(filter, MouseButton::Left);
    assert_eq!(runs(&mut h), None);
    h.click(filter, MouseButton::Left);

    // A copy of the row, as "Branch From Here" on it makes, runs what it
    // runs.
    h.click(tab, MouseButton::Left);
    row_menu(&mut h, 2, 4);
    let copy = h.cx.read(|cx| tree.read(cx).levels(cx)[2].id);
    assert_ne!(copy, row);
    assert_eq!(
        h.cx.read(|cx| analyses.read(cx).analysis(copy)),
        Some(Analysis::AiFilter)
    );
}

#[gpui_kit::test]
fn count_records_box_shows_the_count_and_opens_its_settings(cx: &mut TestAppContext) {
    box_shows_counts_and_opens_its_settings(cx, Analysis::CountRecords);
}

#[gpui_kit::test]
fn deduplicate_box_shows_the_duplicates_and_the_rest_and_opens_its_settings(
    cx: &mut TestAppContext,
) {
    box_shows_counts_and_opens_its_settings(cx, Analysis::Deduplicate);
}

/// The box of `analysis`, one that shows counts, on an Analysis or transformation row
/// that an AI Classifier feeds: the counts in place of the buttons, and
/// its settings page when clicked.
fn box_shows_counts_and_opens_its_settings(cx: &mut TestAppContext, analysis: Analysis) {
    assert!(analysis.shows_counts() && !analysis.keeps_answers());
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    h.switch_on(&[0]);
    h.include_prompts(&[0]);
    let tree = h.tree();
    let analyses = h.cx.read(|cx| tree.read(cx).analyses().clone());
    let row = h.cx.read(|cx| tree.read(cx).levels(cx)[2].id);
    h.cx.update(|_, cx| analyses.update(cx, |analyses, cx| analyses.set(row, Some(analysis), cx)));
    h.draw();

    // Under its name, in place of the buttons, the box shows its counts of
    // the records the row receives, a line each, one under the other.
    let node = h.bounds("tree-level-2-node-0".into());
    let label = h.bounds("tree-level-2-node-0-label".into());
    let count = h.bounds("tree-level-2-node-0-count".into());
    assert!(count.top() >= label.bottom());
    assert!(node.contains(&count.origin) && node.contains(&count.bottom_right()));
    let lines = analysis.box_counts(RecordCounts::default()).len();
    let mut above = label;
    for k in 0..lines {
        let line = h.bounds(format!("tree-level-2-node-0-count-{k}"));
        assert!(line.top() >= above.bottom(), "line {k}");
        above = line;
    }
    assert!(!h.drawn(format!("tree-level-2-node-0-count-{lines}")));
    for name in ["show", "settings", "actions"] {
        assert!(!h.drawn(format!("tree-level-2-node-0-{name}")), "{name}");
    }
    // The Filter's box has the buttons, and no counts.
    h.cx.update(|_, cx| {
        analyses.update(cx, |analyses, cx| {
            analyses.set(row, Some(Analysis::AiFilter), cx)
        })
    });
    h.draw();
    assert!(h.drawn("tree-level-2-node-0-show".into()));
    assert!(!h.drawn("tree-level-2-node-0-count".into()));
    h.cx.update(|_, cx| analyses.update(cx, |analyses, cx| analyses.set(row, Some(analysis), cx)));
    h.draw();

    // Clicking the box shows its settings page, such as "Count records
    // settings", which has nothing to set yet, or Deduplicate's, which
    // picks how it finds duplicates, and shows it again rather than
    // opening another.
    let node = node.center();
    h.click(node, MouseButton::Left);
    let title = Some(analysis.settings_title());
    assert_eq!(h.active_label(&pane).as_deref(), title);
    assert!(h.pane_focused(&pane));
    let dedup = analysis == Analysis::Deduplicate;
    assert_eq!(h.drawn("analysis-settings-nothing".into()), !dedup);
    assert_eq!(h.drawn("analysis-settings-match-by".into()), dedup);
    let tabs = h.labels(&pane).len();
    h.click(tab, MouseButton::Left);
    h.click(node, MouseButton::Left);
    assert_eq!(h.labels(&pane).len(), tabs);
    assert_eq!(h.active_label(&pane).as_deref(), title);

    // Its remove button takes it out, and opens nothing.
    h.click(tab, MouseButton::Left);
    h.move_to(node, None);
    let remove = h.bounds("tree-level-2-node-0-remove".into()).center();
    h.click(remove, MouseButton::Left);
    assert_eq!(h.cx.read(|cx| analyses.read(cx).analysis(row)), None);
    assert_eq!(h.active_label(&pane).as_deref(), Some(TREE_TITLE));
    assert_eq!(h.labels(&pane).len(), tabs);
}

#[gpui_kit::test]
fn deduplicate_shows_its_pages_with_no_answers_to_keep(cx: &mut TestAppContext) {
    let analysis = Analysis::Deduplicate;
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    h.switch_on(&[0]);
    h.include_prompts(&[0]);
    let tree = h.tree();
    let analyses = h.cx.read(|cx| tree.read(cx).analyses().clone());
    let row = h.cx.read(|cx| tree.read(cx).levels(cx)[2].id);
    h.cx.update(|_, cx| analyses.update(cx, |analyses, cx| analyses.set(row, Some(analysis), cx)));
    h.draw();

    // Its "Deduplicate analysis" page, opened as an eye would open it, as
    // its box has none: the records, with none of the Filter's answer
    // filters, though the AI Classifier's prompt allows a list of answers.
    let (workspace, setup) = (
        h.workspace.clone(),
        h.cx.read(|cx| tree.read(cx).setup().clone()),
    );
    h.cx.update(|window, cx| {
        workspace.update(cx, |workspace, cx| {
            open_analysis_page(workspace, setup, row, analysis, window, cx)
        })
    });
    h.draw();
    assert_eq!(
        h.active_label(&pane).as_deref(),
        Some(analysis.page_title())
    );
    let page = h.cx.read(|cx| {
        pane.read(cx)
            .active_item()
            .and_then(|item| item.to_any_view().downcast::<AnalysisPage>().ok())
            .expect("the analysis page")
    });
    let reviews = h.cx.read(|cx| page.read(cx).reviews().clone());
    assert!(h.cx.read(|cx| reviews.read(cx).answer_filters().is_empty()));
    assert!(h.drawn("analysis-page-summary".into()));
    assert!(h.drawn("reviews-table".into()));
    assert!(!h.drawn("reviews-answers".into()));

    // Its box shows its "Deduplicate settings" page, which picks how it
    // finds duplicates (see the `deduplicate` tests), and keeps no answers.
    h.click(tab, MouseButton::Left);
    let node = h.bounds("tree-level-2-node-0".into()).center();
    h.click(node, MouseButton::Left);
    assert_eq!(
        h.active_label(&pane).as_deref(),
        Some(analysis.settings_title())
    );
    assert!(h.drawn("analysis-settings-summary".into()));
    assert!(h.drawn("analysis-settings-match-by".into()));
    assert!(!h.drawn("analysis-settings-nothing".into()));
    assert!(!h.drawn("analysis-settings-classifiers".into()));
    assert!(!h.drawn("analysis-settings-empty".into()));

    // Switched to the Filter, the row no longer runs it, and its pages
    // say so.
    h.cx.update(|_, cx| {
        analyses.update(cx, |analyses, cx| {
            analyses.set(row, Some(Analysis::AiFilter), cx)
        })
    });
    h.draw();
    assert!(h.drawn("analysis-settings-removed".into()));
    let page = h.tab(analysis.page_title()).center();
    h.click(page, MouseButton::Left);
    assert!(h.drawn("analysis-page-notice".into()));
    assert!(!h.drawn("reviews-table".into()));
}

#[gpui_kit::test]
fn the_ai_filter_settings_page_lists_the_ai_classifiers_above_the_row_in_one_list(
    cx: &mut TestAppContext,
) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    h.switch_on(&[0]);
    h.include_prompts(&[0, 1]);
    let tree = h.tree();
    let setup = h.cx.read(|cx| tree.read(cx).setup().clone());
    let (classifiers, row) = h.cx.read(|cx| {
        let levels = tree.read(cx).levels(cx);
        (levels[1].id, levels[2].id)
    });
    h.cx.update(|_, cx| {
        setup.analyses.update(cx, |analyses, cx| {
            analyses.set(row, Some(Analysis::AiFilter), cx)
        })
    });
    h.draw();
    // By their rows, and the prompts each includes, in the AI Classifier
    // page's order.
    let listed = |h: &mut Harness| -> Vec<(usize, String)> {
        h.cx.read(|cx| {
            classifiers_above(&setup, row, cx)
                .into_iter()
                .map(|classifier| (classifier.row, classifier.prompt.to_string()))
                .collect()
        })
    };
    let included = |h: &mut Harness, row: usize| -> Vec<(usize, String)> {
        h.cx.read(|cx| {
            let prompts = setup.ai_classifiers.read(cx);
            let included = prompts.included_prompts(row);
            included
                .map(|prompt| (row, prompt.id.to_string()))
                .collect()
        })
    };
    let two = included(&mut h, classifiers);
    assert_eq!(two.len(), 2);
    assert_eq!(listed(&mut h), two);

    // Branched from the AI Classifier row, it and the filter are on Branch
    // 2's tab, and copies of them on Branch 3's: the filter's page lists the
    // AI Classifier on its own tab alone.
    h.cx.update(|_, cx| tree.update(cx, |tree, cx| tree.branch_from_here(classifiers, cx)));
    h.draw();
    assert_eq!(listed(&mut h), two);
    // An AI Classifier row above the set, with a prompt of its own, comes
    // first: the list runs from the top down the filter's way through the
    // tabs, whatever branch each row is in.
    let above = h.cx.update(|_, cx| {
        setup.levels.update(cx, |levels, cx| {
            let id = levels.insert_beside(classifiers, false, 1, cx)?;
            levels.set_kind(id, LevelKind::AiClassifiers, cx);
            Some(id)
        })
    });
    let above = above.expect("a row above the set");
    h.cx.update(|_, cx| {
        setup.ai_classifiers.update(cx, |prompts, cx| {
            let id = prompts.prompts()[2].id.clone();
            prompts.toggle(above, &id, cx)
        })
    });
    h.draw();
    assert_eq!(listed(&mut h), [included(&mut h, above), two].concat());

    // The cog wheel's page lists them in one list, with no branch names
    // over it.
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let original = h.bounds("tree-branch-2-tab".into()).center();
    h.click(original, MouseButton::Left);
    let settings = h.bounds("tree-level-3-node-0-settings".into()).center();
    h.click(settings, MouseButton::Left);
    let pane = h.active_pane();
    assert_eq!(h.active_label(&pane).as_deref(), Some("Filter settings"));
    assert!(h.drawn("analysis-settings-classifiers".into()));
    for ix in 0..3 {
        assert!(h.drawn(format!("analysis-settings-classifier-{ix}")));
    }
    assert!(!h.drawn("analysis-settings-classifier-3".into()));
    let titles: Vec<Bounds<Pixels>> = (0..3)
        .map(|ix| h.bounds(format!("analysis-settings-classifier-{ix}-title")))
        .collect();
    assert!(titles[0].bottom() < titles[1].top() && titles[1].bottom() < titles[2].top());
    assert!(!h.drawn("analysis-settings-group-0-name".into()));
    assert!(!h.drawn("analysis-settings-empty".into()));

    // At the top, beside the row's name, the branches around the AI
    // filter's row, from the outermost in.
    let page = h.cx.read(|cx| {
        pane.read(cx)
            .active_item()
            .and_then(|item| item.to_any_view().downcast::<AnalysisSettingsPage>().ok())
            .expect("the Filter settings page")
    });
    let name = row_name_of(&mut h, row);
    let summary = |h: &mut Harness| h.cx.read(|cx| page.read(cx).summary(cx));
    assert_eq!(
        summary(&mut h),
        Some(format!("Row Name: {name} \u{b7} Branch 1 \u{bb} Branch 2"))
    );

    // With no prompt included anywhere, it says none is added.
    let rows = [above, classifiers];
    h.cx.update(|_, cx| {
        setup.ai_classifiers.update(cx, |prompts, cx| {
            for &row in &rows {
                prompts.set_included(row, Default::default(), cx);
            }
        })
    });
    h.draw();
    assert!(h.drawn("analysis-settings-empty".into()));
    assert!(!h.drawn("analysis-settings-classifiers".into()));
    assert!(!h.drawn("analysis-settings-description".into()));
}

#[gpui_kit::test]
fn the_ai_filter_pages_list_only_the_ai_classifiers_that_feed_their_row(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    h.switch_on(&[0]);
    h.include_prompts(&[0]);
    let tree = h.tree();
    let setup = h.cx.read(|cx| tree.read(cx).setup().clone());
    let (sources, classifier, row) = h.cx.read(|cx| {
        let levels = tree.read(cx).levels(cx);
        (levels[0].id, levels[1].id, levels[2].id)
    });
    h.cx.update(|_, cx| {
        setup.analyses.update(cx, |analyses, cx| {
            analyses.set(row, Some(Analysis::AiFilter), cx)
        })
    });
    // "Branch From Here" on the AI Classifier: it and the filter on Branch
    // 2's tab, a copy of each on Branch 3's.
    h.cx.update(|_, cx| tree.update(cx, |tree, cx| tree.branch_from_here(classifier, cx)));
    h.draw();
    let of_kind = |h: &mut Harness, kind: LevelKind| -> Vec<usize> {
        h.cx.read(|cx| {
            let tree = tree.read(cx).tree(cx);
            let rows = tree.rows().into_iter();
            rows.filter(|level| level.kind == Some(kind))
                .map(|level| level.id)
                .collect()
        })
    };
    let classifiers = of_kind(&mut h, LevelKind::AiClassifiers);
    let filters = of_kind(&mut h, LevelKind::AiAnalysis);
    assert_eq!((classifiers[0], filters[0]), (classifier, row));
    let (classifier_copy, copy) = (classifiers[1], filters[1]);

    // Each filter's pages list the AI Classifier on its own tab, the one
    // its records come through, and not the other.
    let listed = |h: &mut Harness, row: usize| -> Vec<usize> {
        h.cx.read(|cx| {
            classifiers_above(&setup, row, cx)
                .into_iter()
                .map(|classifier| classifier.row)
                .collect()
        })
    };
    assert_eq!(listed(&mut h, row), [classifier]);
    assert_eq!(listed(&mut h, copy), [classifier_copy]);
    let keys = |h: &mut Harness, row: usize| -> Vec<String> {
        h.cx.read(|cx| {
            project::analyses::answer_filters(&setup, row, cx)
                .into_iter()
                .map(|filter| filter.key.to_string())
                .collect()
        })
    };
    let prompt =
        h.cx.read(|cx| setup.ai_classifiers.read(cx).prompts()[0].id.clone());
    assert_eq!(keys(&mut h, row), [format!("{classifier}/{prompt}")]);
    assert_eq!(keys(&mut h, copy), [format!("{classifier_copy}/{prompt}")]);
    // No AI Classifier is above the data sources row.
    assert!(listed(&mut h, sources).is_empty());
}

#[gpui_kit::test]
fn the_ai_filter_settings_page_picks_the_answers_to_keep(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    h.switch_on(&[0]);
    h.include_prompts(&[0, 1]);
    let tree = h.tree();
    let setup = h.cx.read(|cx| tree.read(cx).setup().clone());
    let row = h.cx.read(|cx| tree.read(cx).levels(cx)[2].id);
    h.cx.update(|_, cx| {
        setup.analyses.update(cx, |analyses, cx| {
            analyses.set(row, Some(Analysis::AiFilter), cx)
        })
    });
    h.draw();
    let classifiers: Vec<ClassifierId> = h.cx.read(|cx| {
        classifiers_above(&setup, row, cx)
            .iter()
            .map(|classifier| classifier.id())
            .collect()
    });
    let kept = |h: &mut Harness, row: usize, c: usize| -> Vec<String> {
        h.cx.read(|cx| {
            ["yes", "no", "maybe"]
                .into_iter()
                .filter(|answer| {
                    setup
                        .analyses
                        .read(cx)
                        .is_kept(row, &classifiers[c], answer)
                })
                .map(String::from)
                .collect()
        })
    };
    let keep = |c: usize, answers: &[&str]| Kept {
        row: classifiers[c].row,
        prompt: classifiers[c].prompt.to_string(),
        answers: strings(answers),
        includes: None,
        regex: None,
        judge: None,
        from: None,
        to: None,
    };
    let judge = |c: usize, criteria: &str| Kept {
        row: classifiers[c].row,
        prompt: classifiers[c].prompt.to_string(),
        answers: Vec::new(),
        includes: None,
        regex: None,
        judge: Some(criteria.into()),
        from: None,
        to: None,
    };
    let selector = |c: usize, name: &str| format!("analysis-settings-classifier-{c}-{name}");
    let answer = |c: usize, a: usize| selector(c, &format!("answers-{a}"));

    // The cog wheel's page says what the answers are for, and gives each
    // AI Classifier a checkbox for each answer its prompt allows, yes, no
    // and maybe, one to a line under its heading. None is checked, so
    // every answer is kept.
    let settings = h.bounds("tree-level-2-node-0-settings".into()).center();
    h.click(settings, MouseButton::Left);
    let pane = h.active_pane();
    let page = h.cx.read(|cx| {
        pane.read(cx)
            .active_item()
            .and_then(|item| item.to_any_view().downcast::<AnalysisSettingsPage>().ok())
            .expect("the Filter settings page")
    });
    assert!(h.drawn("analysis-settings-description".into()));
    for c in 0..2 {
        for a in 0..3 {
            assert!(h.drawn(answer(c, a)));
        }
        assert!(!h.drawn(answer(c, 3)));
        assert!(!h.drawn(selector(c, "row")));
        assert!(!h.drawn(selector(c, "judge")));
    }
    let title = h.bounds(selector(0, "title"));
    let [yes, no, maybe] = [0, 1, 2].map(|a| h.bounds(answer(0, a)));
    assert!(yes.top() >= title.bottom());
    assert!(yes.bottom() <= no.top() && no.bottom() <= maybe.top());
    assert_eq!(yes.left(), title.left());
    assert_eq!(yes.left(), maybe.left());
    assert_eq!(kept(&mut h, row, 0), Vec::<String>::new());
    assert_eq!(h.layout().rows()[2].keep, None);

    // A click picks an answer to keep, and another unpicks it.
    for (c, a) in [(0, 0), (0, 2), (1, 1), (0, 1), (0, 1)] {
        let checkbox = h.bounds(answer(c, a)).center();
        h.click(checkbox, MouseButton::Left);
    }
    assert_eq!(kept(&mut h, row, 0), ["yes", "maybe"]);
    assert_eq!(kept(&mut h, row, 1), ["no"]);
    // The layout has them, and so the TOML.
    let layout = h.layout();
    assert_eq!(
        layout.rows()[2].keep,
        Some(vec![keep(0, &["yes", "maybe"]), keep(1, &["no"])])
    );
    assert!(layout.to_toml().contains("[[rows.keep]]"));

    // A prompt whose answers are any text offers, one to a line, to keep
    // every answer, as it does at first, those that include a text, those
    // a regex matches, or those an LLM judges to meet criteria; the layout
    // leaves the picks out until its answers are back.
    let prompt = classifiers[0].prompt.clone();
    let answer_type = |h: &mut Harness, answer_type: &str| {
        h.cx.update(|_, cx| {
            setup.ai_classifiers.update(cx, |prompts, cx| {
                let saved = prompts.prompt(&prompt).expect("the prompt").clone();
                let heading = saved.heading.as_deref().unwrap_or_default();
                prompts.edit_prompt(&prompt, heading, answer_type, &saved.text, cx)
            })
        });
        h.draw();
        h.cx.read(|cx| classifiers_above(&setup, row, cx)[0].every_answer_text())
    };
    let text_keep = |h: &mut Harness| {
        h.cx.read(|cx| {
            let keep = setup.analyses.read(cx).keep(row, &classifiers[0]).cloned();
            keep.map(|keep| (keep.text, keep.text(keep.text).to_string()))
                .unwrap_or_default()
        })
    };
    let ways = ["every", "includes", "regex", "judge"];
    answer_type(&mut h, "");
    for name in ways {
        assert!(h.drawn(selector(0, name)));
    }
    for control in ["includes-field", "regex-field", "criteria"] {
        assert!(!h.drawn(selector(0, control)));
    }
    assert!(!h.drawn(answer(0, 0)));
    let bounds = ways.map(|name| h.bounds(selector(0, name)));
    for pair in bounds.windows(2) {
        assert!(pair[0].bottom() <= pair[1].top());
        assert_eq!(pair[0].left(), pair[1].left());
    }
    assert_eq!(text_keep(&mut h), (TextKeep::Every, String::new()));
    assert_eq!(h.layout().rows()[2].keep, Some(vec![keep(1, &["no"])]));
    let click_way = |h: &mut Harness, name: &str| {
        let way = h.bounds(selector(0, name));
        h.click(way.center(), MouseButton::Left);
        way
    };

    // "Includes" shows a field under it, focused, and keeps the answers
    // that include what is typed there.
    let includes = click_way(&mut h, "includes");
    assert_eq!(text_keep(&mut h), (TextKeep::Includes, String::new()));
    let field = h.bounds(selector(0, "includes-field"));
    assert!(field.top() >= includes.bottom() && field.left() > includes.left());
    h.cx.simulate_input("adult");
    h.draw();
    assert_eq!(text_keep(&mut h), (TextKeep::Includes, "adult".into()));
    let includes = Kept {
        includes: Some("adult".into()),
        ..keep(0, &[])
    };
    assert_eq!(
        h.layout().rows()[2].keep,
        Some(vec![includes.clone(), keep(1, &["no"])])
    );

    // "Matches regex" does so for a regex, and says why what is typed
    // isn't one while it isn't.
    click_way(&mut h, "regex");
    assert!(!h.drawn(selector(0, "includes-field")));
    assert!(h.drawn(selector(0, "regex-field")));
    h.cx.simulate_input("(adult");
    h.draw();
    assert!(h.drawn(selector(0, "regex-error")));
    h.cx.simulate_input("s?)");
    h.draw();
    assert!(!h.drawn(selector(0, "regex-error")));
    assert_eq!(text_keep(&mut h), (TextKeep::Regex, "(adults?)".into()));
    assert_eq!(
        h.layout().rows()[2].keep,
        Some(vec![
            Kept {
                regex: Some("(adults?)".into()),
                ..keep(0, &[])
            },
            keep(1, &["no"])
        ])
    );

    // "LLM as a judge" shows the criteria under it, focused, and what is
    // typed there is what the LLM judges the answers against.
    click_way(&mut h, "judge");
    // The regex's field gone, it is higher up.
    let llm = h.bounds(selector(0, "judge"));
    assert_eq!(text_keep(&mut h), (TextKeep::Judge, String::new()));
    let criteria = h.bounds(selector(0, "criteria"));
    assert!(criteria.top() >= llm.bottom());
    assert!(criteria.left() > llm.left());
    h.cx.simulate_input("over 18");
    h.draw();
    assert_eq!(text_keep(&mut h), (TextKeep::Judge, "over 18".into()));
    assert_eq!(
        h.layout().rows()[2].keep,
        Some(vec![judge(0, "over 18"), keep(1, &["no"])])
    );
    // "Keep every answer" hides the fields and leaves them out of the
    // layout, and each way's text is back with it.
    click_way(&mut h, "every");
    assert_eq!(text_keep(&mut h).0, TextKeep::Every);
    for control in ["includes-field", "regex-field", "criteria"] {
        assert!(!h.drawn(selector(0, control)));
    }
    assert_eq!(h.layout().rows()[2].keep, Some(vec![keep(1, &["no"])]));
    click_way(&mut h, "includes");
    assert_eq!(text_keep(&mut h), (TextKeep::Includes, "adult".into()));
    let field = h.cx.read(|cx| {
        let field = page.read(cx).field(&classifiers[0], TextKeep::Includes);
        field.expect("the field").read(cx).value().to_string()
    });
    assert_eq!(field, "adult");
    click_way(&mut h, "judge");
    let textarea = h.cx.read(|cx| {
        page.read(cx)
            .criteria(&classifiers[0])
            .expect("the criteria")
            .read(cx)
            .value()
            .to_string()
    });
    assert_eq!(textarea, "over 18");

    // Whole numbers in a range offer a range slider over them, from the
    // lowest to the highest, its ends there at first, which keeps every
    // answer. A click on its track moves the nearer end there, and the
    // layout keeps the numbers between.
    answer_type(&mut h, "1 <= number.integer <= 101");
    assert!(h.drawn(selector(0, "range-slider")));
    assert!(h.drawn(selector(0, "range-text")));
    assert!(!h.drawn(selector(0, "judge")));
    assert!(!h.drawn(answer(0, 0)));
    let slider_value = |h: &mut Harness| {
        h.cx.read(|cx| {
            let slider = page.read(cx).slider(&classifiers[0]).expect("the slider");
            slider.read(cx).value()
        })
    };
    let range = |h: &mut Harness| {
        h.cx.read(|cx| {
            setup
                .analyses
                .read(cx)
                .keep(row, &classifiers[0])
                .and_then(|keep| keep.range)
        })
    };
    assert_eq!(slider_value(&mut h), SliderValue::Range(1., 101.));
    assert_eq!(h.layout().rows()[2].keep, Some(vec![keep(1, &["no"])]));
    let track = h.bounds(selector(0, "range-slider"));
    let at = |share: f32| point(track.left() + track.size.width * share, track.center().y);
    h.click(at(0.25), MouseButton::Left);
    h.click(at(0.75), MouseButton::Left);
    assert_eq!(range(&mut h), Some((26, 76)));
    assert_eq!(slider_value(&mut h), SliderValue::Range(26., 76.));
    let numbers = |from: i64, to: i64| Kept {
        from: Some(from),
        to: Some(to),
        ..keep(0, &[])
    };
    assert_eq!(
        h.layout().rows()[2].keep,
        Some(vec![numbers(26, 76), keep(1, &["no"])])
    );
    // Set otherwise, as the TOML does, the slider follows.
    h.cx.update(|_, cx| {
        setup.analyses.update(cx, |analyses, cx| {
            analyses.set_range(row, &classifiers[0], (10, 20), cx)
        })
    });
    assert_eq!(slider_value(&mut h), SliderValue::Range(10., 20.));
    // Numbers with no upper bound offer nothing and say every answer is
    // kept.
    assert_eq!(
        answer_type(&mut h, "number.integer >= 1"),
        "Whole numbers from 1: every answer is kept"
    );
    assert!(h.drawn(selector(0, "note")));
    assert!(!h.drawn(selector(0, "range-slider")));
    answer_type(&mut h, USUAL_ANSWER_TYPE);
    assert_eq!(
        h.layout().rows()[2].keep,
        Some(vec![keep(0, &["yes", "maybe"]), keep(1, &["no"])])
    );

    // A copy of the row keeps the same answers.
    h.cx.update(|_, cx| {
        setup
            .analyses
            .update(cx, |analyses, cx| analyses.copy_row(row, 99, cx))
    });
    assert_eq!(kept(&mut h, 99, 1), ["no"]);

    // TOML that keeps other answers applies at once, the answers the prompt
    // doesn't allow left out, and a judge's criteria show on the page.
    answer_type(&mut h, "string");
    let mut edited = h.layout();
    edit_rows(&mut edited, |rows| {
        rows[2].keep = Some(vec![judge(0, "adults"), keep(1, &["maybe", "nope", "yes"])])
    });
    h.toml_beside_tree();
    h.replace_toml(&edited.to_toml());
    assert_eq!(text_keep(&mut h), (TextKeep::Judge, "adults".into()));
    assert_eq!(kept(&mut h, row, 1), ["yes", "maybe"]);
    assert_eq!(
        h.layout().rows()[2].keep,
        Some(vec![judge(0, "adults"), keep(1, &["yes", "maybe"])])
    );
    let textarea = h.cx.read(|cx| {
        page.read(cx)
            .criteria(&classifiers[0])
            .expect("the criteria")
            .read(cx)
            .value()
            .to_string()
    });
    assert_eq!(textarea, "adults");
    // A judge of answers that aren't any text is left out.
    answer_type(&mut h, USUAL_ANSWER_TYPE);
    assert_eq!(
        h.layout().rows()[2].keep,
        Some(vec![keep(1, &["yes", "maybe"])])
    );

    // TOML that keeps numbers of a range moves its slider's ends, the
    // numbers kept within the range.
    answer_type(&mut h, "1 <= number.integer <= 10");
    let mut edited = h.layout();
    edit_rows(&mut edited, |rows| {
        rows[2].keep = Some(vec![numbers(4, 30)]);
    });
    h.replace_toml(&edited.to_toml());
    assert_eq!(range(&mut h), Some((4, 10)));
    assert_eq!(slider_value(&mut h), SliderValue::Range(4., 10.));
    assert_eq!(h.layout().rows()[2].keep, Some(vec![numbers(4, 10)]));
}

/// The name of the row `id`.
pub(super) fn row_name_of(h: &mut Harness, id: usize) -> String {
    let tree = h.tree();
    h.cx.read(|cx| {
        tree.read(cx)
            .tree(cx)
            .row(id)
            .map(|level| level.name.to_string())
            .expect("the row")
    })
}
