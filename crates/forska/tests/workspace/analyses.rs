//! The AI analysis page and the AI filter analysis page.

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
    assert_eq!(Analysis::ALL, [Analysis::AiFilter]);

    // The AI analysis row's add box opens its AI analysis page, which lists
    // the analyses, the AI filter first, each with a switch, none on.
    let add = h.bounds("tree-level-2-add".into()).center();
    h.click(add, MouseButton::Left);
    assert_eq!(h.labels(&pane), strings(&[TREE_TITLE, "AI analysis", "A"]));
    assert_eq!(h.active_label(&pane).as_deref(), Some("AI analysis"));
    assert!(h.drawn("ai-analysis-summary".into()));
    assert!(h.drawn("analysis-0-icon".into()));
    assert!(h.drawn("analysis-0-name".into()));
    assert!(h.drawn("analysis-0-description".into()));
    assert!(!h.drawn("analysis-1".into()));

    // Its switch makes the row run it, and switches it off again: one at a
    // time, or none.
    let filter = h.bounds("analysis-0".into()).center();
    h.click(filter, MouseButton::Left);
    assert_eq!(runs(&mut h), Some(Analysis::AiFilter));
    h.click(filter, MouseButton::Left);
    assert_eq!(runs(&mut h), None);
    h.click(filter, MouseButton::Left);
    assert_eq!(runs(&mut h), Some(Analysis::AiFilter));
    // The layout has it, and so the JSON.
    let layout = h.layout();
    assert_eq!(layout.rows()[2].analysis, Some(Some(Analysis::AiFilter)));
    assert!(layout.to_json().contains(r#""analysis": "ai_filter""#));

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

    // The eye shows the "AI filter analysis" page after the active tab, and
    // shows it again rather than opening another.
    let show = buttons[0].center();
    h.click(show, MouseButton::Left);
    assert_eq!(
        h.labels(&pane),
        strings(&[TREE_TITLE, "AI filter analysis", "AI analysis", "A"])
    );
    assert_eq!(h.active_label(&pane).as_deref(), Some("AI filter analysis"));
    assert!(h.pane_focused(&pane));
    let page = h.cx.read(|cx| {
        pane.read(cx)
            .active_item()
            .and_then(|item| item.to_any_view().downcast::<AnalysisPage>().ok())
            .expect("the AI filter analysis page")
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
    assert_eq!(h.active_label(&pane).as_deref(), Some("AI filter analysis"));

    // The cog wheel shows the "AI filter settings" page after the active
    // tab, which lists the AI Classifier the row above includes, without a
    // group's name while there is only the default group; and shows it
    // again rather than opening another.
    h.click(tab, MouseButton::Left);
    h.click(buttons[1].center(), MouseButton::Left);
    assert_eq!(
        h.labels(&pane),
        strings(&[
            TREE_TITLE,
            "AI filter settings",
            "AI filter analysis",
            "AI analysis",
            "A"
        ])
    );
    assert_eq!(h.active_label(&pane).as_deref(), Some("AI filter settings"));
    assert!(h.pane_focused(&pane));
    let settings = h.cx.read(|cx| {
        pane.read(cx)
            .active_item()
            .and_then(|item| item.to_any_view().downcast::<AnalysisSettingsPage>().ok())
            .expect("the AI filter settings page")
    });
    h.cx.read(|cx| {
        let settings = settings.read(cx);
        assert_eq!(
            (settings.row(), settings.analysis()),
            (row, Analysis::AiFilter)
        );
    });
    assert!(h.drawn("analysis-settings-summary".into()));
    assert!(h.drawn("analysis-settings-group-0-classifier-0-title".into()));
    assert!(!h.drawn("analysis-settings-group-0-classifier-0-row".into()));
    assert!(!h.drawn("analysis-settings-group-0-name".into()));
    assert!(!h.drawn("analysis-settings-group-0-classifier-1".into()));
    assert!(!h.drawn("analysis-settings-group-1".into()));
    h.click(tab, MouseButton::Left);
    h.click(buttons[1].center(), MouseButton::Left);
    assert_eq!(h.labels(&pane).len(), 5);
    assert_eq!(h.active_label(&pane).as_deref(), Some("AI filter settings"));

    // The "…" button's menu does the same, and last takes the analysis out
    // of the row, which shows its add box again; the AI filter analysis page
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
    assert_eq!(h.active_label(&pane).as_deref(), Some("AI filter analysis"));
    menu(&mut h, 2);
    assert_eq!(h.active_label(&pane).as_deref(), Some("AI filter settings"));
    menu(&mut h, 3);
    assert_eq!(runs(&mut h), None);
    assert_eq!(h.active_label(&pane).as_deref(), Some(TREE_TITLE));
    assert!(h.pane_focused(&pane));
    assert!(h.drawn("tree-level-2-add".into()));
    assert_eq!(h.cx.read(|cx| tree.read(cx).edges().len()), 1);
    let filter_page = h.tab("AI filter analysis").center();
    h.click(filter_page, MouseButton::Left);
    assert!(!h.drawn("analysis-page-summary".into()));
    assert!(h.drawn("analysis-page-notice".into()));
    assert!(!h.drawn("reviews-table".into()));
    // So does the AI filter settings page.
    let settings_page = h.tab("AI filter settings").center();
    h.click(settings_page, MouseButton::Left);
    assert!(!h.drawn("analysis-settings-summary".into()));
    assert!(h.drawn("analysis-settings-removed".into()));
    assert!(!h.drawn("analysis-settings-group-0".into()));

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

    // A copy of the row, as "Group Row" makes, runs what it runs.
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
fn the_ai_filter_settings_page_lists_the_ai_classifiers_by_group(cx: &mut TestAppContext) {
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
    let groups = h.cx.read(|cx| classifiers_by_group(&setup, cx));
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].name.as_ref(), "Group 1");
    assert_eq!(groups[0].classifiers.len(), 2);
    assert!(groups[0].classifiers.iter().all(|c| c.row == classifiers));

    // Grouping the AI Classifier row puts it and a copy, with its prompts,
    // on tabs of their own, Group 2 and Group 3; the default group, holding
    // no AI Classifier row, is left out.
    h.cx.update(|_, cx| tree.update(cx, |tree, cx| tree.group_row(classifiers, cx)));
    h.draw();
    let groups = h.cx.read(|cx| classifiers_by_group(&setup, cx));
    let names: Vec<&str> = groups.iter().map(|group| group.name.as_ref()).collect();
    assert_eq!(names, ["Group 2", "Group 3"]);
    assert!(groups.iter().all(|group| group.classifiers.len() == 2));
    assert_eq!(groups[0].classifiers[0].row, classifiers);
    assert_ne!(groups[1].classifiers[0].row, classifiers);
    assert_eq!(
        groups[0].classifiers[0].prompt,
        groups[1].classifiers[0].prompt
    );

    // The cog wheel's page shows each group's name over its list.
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let settings = h.bounds("tree-level-2-node-0-settings".into()).center();
    h.click(settings, MouseButton::Left);
    let pane = h.active_pane();
    assert_eq!(h.active_label(&pane).as_deref(), Some("AI filter settings"));
    for gx in 0..2 {
        assert!(h.drawn(format!("analysis-settings-group-{gx}-name")));
        assert!(h.drawn(format!("analysis-settings-group-{gx}-classifier-1")));
        assert!(!h.drawn(format!("analysis-settings-group-{gx}-classifier-2")));
    }
    assert!(!h.drawn("analysis-settings-group-2".into()));
    assert!(!h.drawn("analysis-settings-empty".into()));

    // With no prompt included anywhere, it says none is added.
    let rows: Vec<usize> = groups
        .iter()
        .map(|group| group.classifiers[0].row)
        .collect();
    h.cx.update(|_, cx| {
        setup.ai_classifiers.update(cx, |prompts, cx| {
            for &row in &rows {
                prompts.set_included(row, Default::default(), cx);
            }
        })
    });
    h.draw();
    assert!(h.drawn("analysis-settings-empty".into()));
    assert!(!h.drawn("analysis-settings-group-0".into()));
    assert!(!h.drawn("analysis-settings-description".into()));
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
        classifiers_by_group(&setup, cx)[0]
            .classifiers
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
    let selector =
        |c: usize, name: &str| format!("analysis-settings-group-0-classifier-{c}-{name}");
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
            .expect("the AI filter settings page")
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
    // The layout has them, and so the JSON.
    let layout = h.layout();
    assert_eq!(
        layout.rows()[2].keep,
        Some(vec![keep(0, &["yes", "maybe"]), keep(1, &["no"])])
    );
    assert!(layout.to_json().contains(r#""keep": ["#));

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
        h.cx.read(|cx| classifiers_by_group(&setup, cx)[0].classifiers[0].every_answer_text())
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
    // Set otherwise, as the JSON does, the slider follows.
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

    // JSON that keeps other answers applies at once, the answers the prompt
    // doesn't allow left out, and a judge's criteria show on the page.
    answer_type(&mut h, "string");
    let mut edited = h.layout();
    edit_rows(&mut edited, |rows| {
        rows[2].keep = Some(vec![judge(0, "adults"), keep(1, &["maybe", "nope", "yes"])])
    });
    h.json_beside_tree();
    h.replace_json(&serde_json::to_string_pretty(&edited).unwrap());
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

    // JSON that keeps numbers of a range moves its slider's ends, the
    // numbers kept within the range.
    answer_type(&mut h, "1 <= number.integer <= 10");
    let mut edited = h.layout();
    edit_rows(&mut edited, |rows| {
        rows[2].keep = Some(vec![numbers(4, 30)]);
    });
    h.replace_json(&serde_json::to_string_pretty(&edited).unwrap());
    assert_eq!(range(&mut h), Some((4, 10)));
    assert_eq!(slider_value(&mut h), SliderValue::Range(4., 10.));
    assert_eq!(h.layout().rows()[2].keep, Some(vec![numbers(4, 10)]));
}

/// The AI filter analysis page of a row running the AI filter, shown from its
/// box's eye button, and the list on it.
fn filter_analysis_page(h: &mut Harness) -> (Entity<AnalysisPage>, Entity<ReviewsView>) {
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    h.switch_on(&[0]);
    h.include_prompts(&[0]);
    let tree = h.tree();
    let analyses = h.cx.read(|cx| tree.read(cx).analyses().clone());
    let row = h.cx.read(|cx| tree.read(cx).levels(cx)[2].id);
    h.cx.update(|_, cx| {
        analyses.update(cx, |analyses, cx| {
            analyses.set(row, Some(Analysis::AiFilter), cx)
        })
    });
    h.draw();
    let show = h.bounds("tree-level-2-node-0-show".into()).center();
    h.click(show, MouseButton::Left);
    let pane = h.active_pane();
    let page = h.cx.read(|cx| {
        pane.read(cx)
            .active_item()
            .and_then(|item| item.to_any_view().downcast::<AnalysisPage>().ok())
            .expect("the AI filter analysis page")
    });
    let reviews = h.cx.read(|cx| page.read(cx).reviews().clone());
    (page, reviews)
}

#[gpui_kit::test]
fn the_filter_analysis_page_says_what_it_lacks_until_it_is_fed(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let tree = h.tree();
    let analyses = h.cx.read(|cx| tree.read(cx).analyses().clone());
    let (classifier, row) = h.cx.read(|cx| {
        let levels = tree.read(cx).levels(cx);
        (levels[1].id, levels[2].id)
    });
    h.cx.update(|_, cx| {
        analyses.update(cx, |analyses, cx| {
            analyses.set(row, Some(Analysis::AiFilter), cx)
        })
    });
    h.draw();
    let show = h.bounds("tree-level-2-node-0-show".into()).center();
    h.click(show, MouseButton::Left);
    let pane = h.active_pane();
    let page = h.cx.read(|cx| {
        pane.read(cx)
            .active_item()
            .and_then(|item| item.to_any_view().downcast::<AnalysisPage>().ok())
            .expect("the AI filter analysis page")
    });
    let missing = |h: &mut Harness| h.cx.read(|cx| page.read(cx).missing(cx));
    let empty = |h: &mut Harness, id: usize, kind: Option<LevelKind>| Missing::Empty {
        name: row_name_of(h, id).into(),
        kind,
    };

    // With no data source on and no prompt in the AI Classifier, the page
    // says so, under the row's name, in place of the articles.
    let no_prompt = empty(&mut h, classifier, Some(LevelKind::AiClassifiers));
    assert_eq!(missing(&mut h), [Missing::DataSource, no_prompt.clone()]);
    assert!(h.drawn("analysis-page-summary".into()));
    assert!(h.drawn("analysis-page-notice".into()));
    assert!(h.drawn("analysis-page-missing-1".into()));
    assert!(!h.drawn("analysis-page-missing-2".into()));
    assert!(!h.drawn("reviews-table".into()));

    // A source on, the prompt is all it lacks; and with it, it lists the
    // articles.
    h.switch_on(&[0]);
    assert_eq!(missing(&mut h), [no_prompt]);
    assert!(h.drawn("analysis-page-missing-0".into()));
    assert!(!h.drawn("analysis-page-missing-1".into()));
    h.include_prompts(&[0]);
    assert_eq!(missing(&mut h), []);
    assert!(!h.drawn("analysis-page-notice".into()));
    assert!(h.drawn("reviews-table".into()));

    // A row inserted between the AI Classifier and the filter passes
    // nothing on until it is an AI Classifier with a prompt.
    h.cx.update(|_, cx| tree.update(cx, |tree, cx| tree.insert_level_below(1, cx)));
    h.draw();
    let inserted = h.cx.read(|cx| tree.read(cx).levels(cx)[2].id);
    assert_eq!(missing(&mut h), [empty(&mut h, inserted, None)]);
    let filter_page = h.tab("AI filter analysis").center();
    h.click(filter_page, MouseButton::Left);
    assert!(h.drawn("analysis-page-notice".into()));
    assert!(!h.drawn("reviews-table".into()));
    let (levels, classifiers) = h.cx.read(|cx| {
        let setup = tree.read(cx).setup();
        (setup.levels.clone(), setup.ai_classifiers.clone())
    });
    h.cx.update(|_, cx| {
        levels.update(cx, |levels, cx| {
            levels.set_kind(inserted, LevelKind::AiClassifiers, cx)
        });
        classifiers.update(cx, |classifiers, cx| {
            let id = classifiers.prompts()[1].id.clone();
            classifiers.toggle(inserted, &id, cx);
        });
    });
    h.draw();
    assert_eq!(missing(&mut h), []);
    assert!(h.drawn("reviews-table".into()));
}

#[gpui_kit::test]
fn the_filter_analysis_page_lists_the_judged_articles(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let (_, reviews) = filter_analysis_page(&mut h);
    let read = |h: &mut Harness| {
        h.cx.read(|cx| {
            let view = reviews.read(cx);
            (view.results().len(), view.shown(), view.selected().len())
        })
    };

    // The 100 articles, 50 of them shown, the filters over them.
    assert_eq!(read(&mut h), (100, 50, 0));
    for selector in [
        "reviews-filters",
        "reviews-dates",
        "reviews-heading",
        "reviews-count",
        "reviews-top-toolbar",
        "reviews-table",
        "reviews-header",
        "reviews-row-0",
        "reviews-row-0-title",
        "reviews-row-49",
        "reviews-bottom-toolbar",
    ] {
        assert!(h.drawn(selector.into()), "{selector} is drawn");
    }
    assert!(!h.drawn("reviews-row-50".into()));
    assert!(!h.drawn("reviews-calendar".into()));
    assert!(!h.drawn("reviews-selection".into()));
    assert!(!h.drawn("reviews-empty".into()));
    // The title column takes what room the others leave.
    let table = h.bounds("reviews-table".into());
    let row = h.bounds("reviews-row-0".into());
    assert_eq!(row.size.width, table.size.width - px(2.));
    // With the dock dragged wide, the pane is narrower than the columns,
    // and the table scrolls sideways.
    h.keys("cmd-b");
    let handle = h.bounds("dock-resize-handle".into()).center();
    h.drag(handle, point(px(760.), handle.y));
    let table = h.bounds("reviews-table".into());
    let row = h.bounds("reviews-row-0".into());
    assert!(row.size.width > table.size.width);
    assert_eq!(row.left(), table.left() + px(1.));
    // A sideways scroll over it scrolls it alone, and an upright one the
    // page alone.
    let header = h.bounds("reviews-header".into());
    let over = header.origin + point(px(100.), px(4.));
    h.scroll(over, point(px(-100.), px(0.)));
    let scrolled = h.bounds("reviews-row-0".into());
    assert_eq!(scrolled.left(), row.left() - px(100.));
    assert_eq!(scrolled.top(), row.top());
    h.scroll(over, point(px(0.), px(-100.)));
    let scrolled = h.bounds("reviews-row-0".into());
    assert_eq!(scrolled.left(), row.left() - px(100.));
    assert_eq!(scrolled.top(), row.top() - px(100.));
    h.scroll(over, point(px(100.), px(0.)));
    h.scroll(over, point(px(0.), px(100.)));
    assert_eq!(h.bounds("reviews-row-0".into()).origin, row.origin);
    h.keys("cmd-b");

    // The header's checkbox, in the checkboxes' column, checks the shown
    // rows; then a note says so and offers every article the filters keep.
    // A row's checkbox unchecks it.
    let select_all = h.bounds("reviews-select-all".into());
    let check = h.bounds("reviews-row-0-check".into());
    assert_eq!(select_all.center().x, check.center().x);
    h.click(select_all.center(), MouseButton::Left);
    assert_eq!(read(&mut h), (100, 50, 50));
    assert!(h.drawn("reviews-selection".into()));
    let matching = h.bounds("reviews-select-matching".into()).center();
    h.click(matching, MouseButton::Left);
    assert!(h.cx.read(|cx| reviews.read(cx).all_matching()));
    let check = h.bounds("reviews-row-0-check".into()).center();
    h.click(check, MouseButton::Left);
    assert_eq!(read(&mut h), (100, 50, 49));
    assert!(!h.cx.read(|cx| reviews.read(cx).all_matching()));
    assert!(!h.drawn("reviews-selection".into()));
    // The note gone, the table moved up.
    let check = h.bounds("reviews-row-0-check".into()).center();
    h.click(check, MouseButton::Left);
    assert_eq!(read(&mut h), (100, 50, 50));
    // The note back, the table moved down again.
    let select_all = h.bounds("reviews-select-all".into()).center();
    h.click(select_all, MouseButton::Left);
    assert_eq!(read(&mut h), (100, 50, 0));

    // "Load More" shows the rest, and then reads "All Loaded".
    let more = h.bounds("reviews-top-load-more".into()).center();
    h.click(more, MouseButton::Left);
    assert_eq!(read(&mut h), (100, 100, 0));
    assert!(h.drawn("reviews-row-99".into()));
    h.click(more, MouseButton::Left);
    assert_eq!(read(&mut h), (100, 100, 0));

    // The calendar button opens a calendar; a day picked starts the range
    // of upload days and the next ends it, which applies it and closes the
    // calendar. "Clear Dates" forgets them.
    let dates = h.bounds("reviews-dates".into()).center();
    h.click(dates, MouseButton::Left);
    assert!(h.cx.read(|cx| reviews.read(cx).calendar_open()));
    assert!(h.drawn("reviews-calendar".into()));
    assert!(!h.drawn("reviews-clear-dates".into()));
    let calendar = h.cx.read(|cx| reviews.read(cx).calendar().clone());
    let day = |text: &str| chrono::NaiveDate::parse_from_str(text, "%Y-%m-%d").unwrap();
    h.cx.update(|_, cx| {
        calendar.update(cx, |calendar, cx| {
            calendar.activate_date(day("2026-09-01"), cx)
        })
    });
    h.draw();
    assert!(h.cx.read(|cx| reviews.read(cx).calendar_open()));
    assert_eq!(read(&mut h).0, 100);
    h.cx.update(|_, cx| {
        calendar.update(cx, |calendar, cx| {
            calendar.activate_date(day("2026-09-30"), cx)
        })
    });
    h.draw();
    assert!(!h.cx.read(|cx| reviews.read(cx).calendar_open()));
    assert!(!h.drawn("reviews-calendar".into()));
    h.cx.read(|cx| {
        let view = reviews.read(cx);
        assert_eq!(
            (view.query().from, view.query().to),
            (Some(day("2026-09-01")), Some(day("2026-09-30")))
        );
        assert!(view.results().all(|article| {
            article.uploaded().is_some_and(|uploaded| {
                day("2026-09-01") <= uploaded && uploaded <= day("2026-09-30")
            })
        }));
    });
    let between = read(&mut h).0;
    assert!(0 < between && between < 100);
    let dates = h.bounds("reviews-dates".into()).center();
    h.click(dates, MouseButton::Left);
    let clear = h.bounds("reviews-clear-dates".into()).center();
    h.click(clear, MouseButton::Left);
    assert_eq!(read(&mut h).0, 100);
    assert!(!h.cx.read(|cx| reviews.read(cx).calendar_open()));
    assert_eq!(h.cx.read(|cx| reviews.read(cx).query().from), None);

    // The title search applies on enter, or the Search button.
    let search = h.cx.read(|cx| reviews.read(cx).search().clone());
    h.cx.update(|window, cx| window.focus(&search.read(cx).focus_handle(cx), cx));
    h.draw();
    h.cx.simulate_input("procalcitonin");
    assert_eq!(h.cx.read(|cx| search.read(cx).value()), "procalcitonin");
    assert_eq!(read(&mut h).0, 100);
    h.keys("enter");
    assert_eq!(
        h.cx.read(|cx| reviews.read(cx).query().search.clone()),
        "procalcitonin"
    );
    let found = read(&mut h).0;
    assert!(0 < found && found < 100);
    h.cx.read(|cx| {
        assert!(
            reviews
                .read(cx)
                .results()
                .all(|article| { article.title().to_lowercase().contains("procalcitonin") })
        );
    });
    h.cx.simulate_input(" zebra");
    let button = h.bounds("reviews-search-button".into()).center();
    h.click(button, MouseButton::Left);
    assert_eq!(read(&mut h).0, 0);
    assert!(h.drawn("reviews-empty".into()));
    assert!(!h.drawn("reviews-table".into()));
}

#[gpui_kit::test]
fn a_filter_analysis_pages_split_keeps_its_filters(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let (page, reviews) = filter_analysis_page(&mut h);
    let calendar = h.cx.read(|cx| reviews.read(cx).calendar().clone());
    let day = |text: &str| chrono::NaiveDate::parse_from_str(text, "%Y-%m-%d").unwrap();
    h.cx.update(|_, cx| {
        calendar.update(cx, |calendar, cx| {
            calendar.activate_date(day("2026-09-01"), cx);
            calendar.activate_date(day("2026-09-30"), cx);
        })
    });
    h.draw();
    let found = h.cx.read(|cx| reviews.read(cx).results().len());
    assert!(0 < found && found < 100);
    h.keys("cmd-k right");
    let panes = h.panes();
    assert_eq!(panes.len(), 2);
    let clone = h.cx.read(|cx| {
        panes[1]
            .read(cx)
            .active_item()
            .and_then(|item| item.to_any_view().downcast::<AnalysisPage>().ok())
            .expect("the clone of the AI filter analysis page")
    });
    assert_ne!(clone, page);
    let copy = h.cx.read(|cx| clone.read(cx).reviews().clone());
    assert_ne!(copy, reviews);
    h.cx.read(|cx| {
        assert_eq!(copy.read(cx).query(), reviews.read(cx).query());
        assert_eq!(copy.read(cx).results().len(), found);
    });
}

/// The name of the row `id`.
fn row_name_of(h: &mut Harness, id: usize) -> String {
    let tree = h.tree();
    h.cx.read(|cx| {
        tree.read(cx)
            .tree(cx)
            .row(id)
            .map(|level| level.name.to_string())
            .expect("the row")
    })
}
