//! The AI Classifier, prompt and Data Source pages.

use super::*;

#[gpui_kit::test]
fn an_ai_classifier_box_opens_its_prompt_page(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let classifier_row = h.classifiers_row();
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let classifiers = h.ai_classifiers();
    let (existing, covidence) = h.cx.read(|cx| {
        let groups = classifiers.read(cx).groups();
        (groups[0].1[0].0, groups[1].1[0].0)
    });
    h.include_prompts(&[existing, covidence]);
    let prompt =
        h.cx.read(|cx| classifiers.read(cx).prompts()[existing].clone());
    assert_eq!(prompt.heading.as_deref(), Some("Study Design Criteria"));

    // A click on its box opens "AI Classifier: <heading>" after the 🔬 tab,
    // active; another click shows it rather than opening another.
    let node = h.bounds("tree-level-1-node-0".into()).center();
    h.click(node, MouseButton::Left);
    let title = format!(
        "{}Study Design Criteria",
        prompt_page_prefix(LevelKind::AiClassifiers)
    );
    assert_eq!(title, "AI Classifier: Study Design Criteria");
    assert_eq!(h.active_label(&pane).as_deref(), Some(title.as_str()));
    assert_eq!(h.labels(&pane), strings(&[TREE_TITLE, &title, "A"]));
    h.click(tab, MouseButton::Left);
    h.click(node, MouseButton::Left);
    assert_eq!(h.labels(&pane).len(), 3);
    assert_eq!(h.active_label(&pane).as_deref(), Some(title.as_str()));

    // It shows the prompt, to edit, and nothing else.
    let page = h.cx.read(|cx| {
        pane.read(cx)
            .active_item()
            .and_then(|item| item.to_any_view().downcast::<PromptPage>().ok())
            .expect("the prompt page")
    });
    assert!(h.drawn("prompt-page-editor".into()));
    assert!(!h.drawn("prompt-page-summary".into()));
    let values = |h: &mut Harness| {
        h.cx.read(|cx| {
            let page = page.read(cx);
            (
                page.heading().read(cx).value().to_string(),
                page.classifications().read(cx).classifications(cx),
                page.text().read(cx).value().to_string(),
            )
        })
    };
    assert_eq!(prompt.answer_type.as_deref(), Some(USUAL_ANSWER_TYPE));
    let original = (
        "Study Design Criteria".to_string(),
        Some(Classifications::YesNoMaybe),
        prompt.text.to_string(),
    );
    assert_eq!(values(&mut h), original);

    // An edit applies as it is typed, with no cmd-s and nothing to save:
    // the prompt changes, and so do the tab and the box on the 🔬 page.
    h.cx.update(|window, cx| {
        let heading = page.read(cx).heading().clone();
        heading.update(cx, |input, cx| {
            input.replace_all("Design Criteria", window, cx)
        });
    });
    h.draw();
    let saved = |h: &mut Harness| {
        h.cx.read(|cx| classifiers.read(cx).prompt(&prompt.id).cloned().unwrap())
    };
    assert_eq!(saved(&mut h).heading.as_deref(), Some("Design Criteria"));
    assert_eq!(saved(&mut h).text, prompt.text);
    assert_eq!(
        h.active_label(&pane).as_deref(),
        Some("AI Classifier: Design Criteria")
    );
    // There is no cmd-s.
    h.keys("cmd-s");
    assert!(!h.cx.has_pending_prompt());

    // The prompt's text too, keystroke by keystroke.
    h.cx.update(|window, cx| {
        let text = page.read(cx).text().clone();
        text.update(cx, |input, cx| {
            input.replace_all("Is it a trial?", window, cx)
        });
    });
    h.draw();
    assert_eq!(saved(&mut h).text.as_ref(), "Is it a trial?");
    assert_eq!(values(&mut h).2, "Is it a trial?");

    // On the 🔬 page, a box's remove button leaves its prompt out without
    // opening its page.
    h.click(tab, MouseButton::Left);
    let second = h.bounds("tree-level-1-node-1".into());
    h.move_to(second.center(), None);
    let remove = h.bounds("tree-level-1-node-1-remove".into()).center();
    h.click(remove, MouseButton::Left);
    let covidence_id =
        h.cx.read(|cx| classifiers.read(cx).prompts()[covidence].id.clone());
    assert!(!h.cx.read(|cx| {
        classifiers
            .read(cx)
            .is_included(classifier_row, &covidence_id)
    }));
    assert_eq!(h.active_label(&pane).as_deref(), Some(TREE_TITLE));
    assert_eq!(h.labels(&pane).len(), 3);
}

/// The app's prompt library kept in a new `classification_prompts/` in
/// `dir`, filled with the sample prompts, as on the first launch. Its
/// folder watcher's thread may wake the test.
fn prompt_folder(cx: &mut TestAppContext, dir: &tempfile::TempDir) -> std::path::PathBuf {
    cx.executor().allow_parking();
    let folder = dir.path().join("classification_prompts");
    cx.update(|cx| PromptLibrary::open_global(folder.clone(), cx));
    cx.run_until_parked();
    folder
}

/// What the prompt `id`'s file holds, once the writes due have landed.
fn prompt_file(h: &mut Harness, id: &str) -> PromptFile {
    h.cx.executor().advance_clock(project::file::WRITE_INTERVAL);
    h.draw();
    let path = h.cx.update(|_, cx| {
        let library = PromptLibrary::global(cx);
        library.read(cx).path(id).unwrap().to_path_buf()
    });
    PromptFile::parse(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[gpui_kit::test]
fn a_prompt_pages_edits_write_its_file_and_survive_a_relaunch(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let folder = prompt_folder(cx, &dir);
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let classifiers = h.ai_classifiers();
    let existing = h.cx.read(|cx| classifiers.read(cx).groups()[0].1[0].0);
    h.include_prompts(&[existing]);
    let id =
        h.cx.read(|cx| classifiers.read(cx).prompts()[existing].id.clone());
    let node = h.bounds("tree-level-1-node-0".into()).center();
    h.click(node, MouseButton::Left);
    let page = h.cx.read(|cx| {
        pane.read(cx)
            .active_item()
            .and_then(|item| item.to_any_view().downcast::<PromptPage>().ok())
            .expect("the prompt page")
    });

    // Typed into, with the page left open: no save, no close.
    h.cx.update(|window, cx| {
        let text = page.read(cx).text().clone();
        text.update(cx, |input, cx| {
            input.replace_all("Is it a randomised trial?", window, cx)
        });
    });
    h.draw();

    // Within a write interval the prompt's file holds it.
    assert_eq!(prompt_file(&mut h, &id).text, "Is it a randomised trial?");

    // The next launch's prompts come from the files.
    let relaunched =
        h.cx.update(|_, cx| cx.new(|cx| PromptLibrary::open(folder, cx)));
    let text =
        h.cx.read(|cx| relaunched.read(cx).prompt(&id).unwrap().text.clone());
    assert_eq!(text.as_ref(), "Is it a randomised trial?");
}

#[gpui_kit::test]
fn a_prompt_pages_allowed_answers_select_picks_its_answers(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let classifiers = h.ai_classifiers();
    let existing = h.cx.read(|cx| classifiers.read(cx).groups()[0].1[0].0);
    h.include_prompts(&[existing]);
    let id =
        h.cx.read(|cx| classifiers.read(cx).prompts()[existing].id.clone());
    let node = h.bounds("tree-level-1-node-0".into()).center();
    h.click(node, MouseButton::Left);
    let page = h.cx.read(|cx| {
        pane.read(cx)
            .active_item()
            .and_then(|item| item.to_any_view().downcast::<PromptPage>().ok())
            .expect("the prompt page")
    });
    let editor = h.cx.read(|cx| page.read(cx).classifications().clone());
    let picked = |h: &mut Harness| {
        h.cx.read(|cx| {
            let editor = editor.read(cx);
            let label = editor.kind_select().read(cx).selected_value().cloned();
            (
                label.map(|label| label.to_string()),
                editor.classifications(cx),
            )
        })
    };
    let saved = |h: &mut Harness| {
        h.cx.read(|cx| {
            classifiers
                .read(cx)
                .prompt(&id)
                .and_then(|prompt| prompt.answer_type.clone())
        })
    };
    // The select opens on the kind picked, and arrow keys move from it.
    let pick = |h: &mut Harness, kind: ClassificationKind| {
        let at = |kind| ClassificationKind::ALL.iter().position(|k| *k == kind);
        let current = h.cx.read(|cx| {
            let select = editor.read(cx).kind_select().read(cx);
            select.selected_index(cx).map(|ix| ix.row)
        });
        let steps = at(kind).unwrap() as isize - current.map_or(-1, |row| row as isize);
        let key = if steps > 0 { "down " } else { "up " };
        let select = h.bounds("allowed-answers-select".into()).center();
        h.click(select, MouseButton::Left);
        h.keys(&format!("{}enter", key.repeat(steps.unsigned_abs())));
    };
    assert_eq!(
        ClassificationKind::ALL.map(ClassificationKind::label),
        [
            "Yes or No",
            "Yes, No or Maybe",
            "Yes, No or Unsure",
            "Custom text",
            "Any text",
            "Range"
        ]
    );

    // Under "Allowed Answers", the prompt's answers, 'yes' | 'no' |
    // 'maybe', show picked.
    assert!(h.drawn("prompt-page-classifications".into()));
    assert_eq!(
        picked(&mut h),
        (
            Some("Yes, No or Maybe".into()),
            Some(Classifications::YesNoMaybe)
        )
    );
    assert!(!h.drawn("allowed-answers-custom".into()));
    assert!(!h.drawn("allowed-answers-range".into()));

    // Picking another is an edit, applied at once as its answer type.
    pick(&mut h, ClassificationKind::YesNoUnsure);
    assert_eq!(picked(&mut h).1, Some(Classifications::YesNoUnsure));
    assert_eq!(saved(&mut h).as_deref(), Some("'yes' | 'no' | 'unsure'"));

    // Custom text starts from the answers picked before, one to a row,
    // with "Add Classification" under them.
    pick(&mut h, ClassificationKind::CustomText);
    assert!(h.drawn("allowed-answers-custom".into()));
    let rows = |h: &mut Harness| {
        h.cx.read(|cx| {
            let rows = editor.read(cx).custom_rows();
            rows.iter()
                .map(|row| row.read(cx).value().to_string())
                .collect::<Vec<_>>()
        })
    };
    assert_eq!(rows(&mut h), ["yes", "no", "unsure"]);
    let row = |h: &mut Harness, ix: usize| h.bounds(format!("allowed-answers-custom-{ix}"));
    let add = |h: &mut Harness| h.bounds("add-classification-button".into());
    let (first, second, third) = (row(&mut h, 0), row(&mut h, 1), row(&mut h, 2));
    assert!(first.bottom() <= second.top() && second.bottom() <= third.top());
    assert!(third.bottom() <= add(&mut h).top());
    // Unchanged, they are the prompt's answers.
    assert_eq!(saved(&mut h).as_deref(), Some("'yes' | 'no' | 'unsure'"));

    // A row's remove button takes it out.
    let remove = h.bounds("allowed-answers-custom-1-remove".into());
    assert!(remove.left() >= second.left() && remove.right() <= second.right());
    h.click(remove.center(), MouseButton::Left);
    assert_eq!(rows(&mut h), ["yes", "unsure"]);
    assert_eq!(saved(&mut h).as_deref(), Some("'yes' | 'unsure'"));

    // "Add Classification" adds an empty row last, to type in, and enter in
    // a row adds another under it. Commas are a row's own.
    let button = add(&mut h).center();
    h.click(button, MouseButton::Left);
    assert_eq!(rows(&mut h), ["yes", "unsure", ""]);
    h.cx.simulate_input("it's unclear");
    h.keys("enter");
    h.cx.simulate_input("unclear, maybe");
    h.draw();
    assert_eq!(
        rows(&mut h),
        ["yes", "unsure", "it's unclear", "unclear, maybe"]
    );
    // An empty row, or one that repeats another, adds nothing.
    let button = add(&mut h).center();
    h.click(button, MouseButton::Left);
    h.click(button, MouseButton::Left);
    h.cx.simulate_input("yes ");
    h.draw();
    assert_eq!(
        saved(&mut h).as_deref(),
        Some("'yes' | 'unsure' | 'it\\'s unclear' | 'unclear, maybe'")
    );
    // The rows stay as typed, a repeated one too, while the prompt's
    // answers leave it out.
    assert_eq!(
        rows(&mut h),
        ["yes", "unsure", "it's unclear", "unclear, maybe", "yes "]
    );
    let remove = h.bounds("allowed-answers-custom-4-remove".into()).center();
    h.click(remove, MouseButton::Left);

    // The last row left has no remove button.
    for _ in 0..3 {
        let remove = h.bounds("allowed-answers-custom-0-remove".into()).center();
        h.click(remove, MouseButton::Left);
    }
    assert_eq!(rows(&mut h), ["unclear, maybe"]);
    assert!(!h.drawn("allowed-answers-custom-0-remove".into()));
    assert_eq!(saved(&mut h).as_deref(), Some("'unclear, maybe'"));

    // A range starts from 1 to 10, its bounds in fields side by side, and
    // is saved in order.
    pick(&mut h, ClassificationKind::Range);
    assert!(!h.drawn("allowed-answers-custom".into()));
    let from = h.bounds("allowed-answers-from".into());
    let to = h.bounds("allowed-answers-to".into());
    assert!(from.right() < to.left());
    assert_eq!(
        picked(&mut h).1,
        Some(Classifications::Range {
            from: Some(1),
            to: Some(10)
        })
    );
    h.cx.update(|window, cx| {
        let (from, to) = {
            let editor = editor.read(cx);
            (editor.from().clone(), editor.to().clone())
        };
        from.update(cx, |input, cx| input.replace_all("5", window, cx));
        to.update(cx, |input, cx| input.replace_all("0", window, cx));
    });
    h.draw();
    // Applied in order, while the fields stay as typed.
    assert_eq!(saved(&mut h).as_deref(), Some("0 <= number.integer <= 5"));
    let bounds = h.cx.read(|cx| {
        let editor = editor.read(cx);
        (
            editor.from().read(cx).value().to_string(),
            editor.to().read(cx).value().to_string(),
        )
    });
    assert_eq!(bounds, ("5".to_string(), "0".to_string()));

    // Any text is a string.
    pick(&mut h, ClassificationKind::AnyText);
    assert!(!h.drawn("allowed-answers-range".into()));
    assert_eq!(saved(&mut h).as_deref(), Some("string"));
    pick(&mut h, ClassificationKind::YesNo);
    assert_eq!(saved(&mut h).as_deref(), Some("'yes' | 'no'"));
}

#[gpui_kit::test]
fn the_ai_classifier_page_lists_the_prompts_to_include(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let classifier_row = h.classifiers_row();
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let add = h.bounds("tree-level-1-add".into()).center();
    h.click(add, MouseButton::Left);
    assert_eq!(h.active_label(&pane).as_deref(), Some("AI Classifier"));

    // The saved prompts, grouped as the web app groups them, none included.
    // Only an unusual answer type shows: "'yes' | 'no' | 'unsure'", or
    // "string" for the one the server has no type for, any text, not the
    // usual "'yes' | 'no' | 'maybe'".
    let classifiers = h.ai_classifiers();
    let (groups, first, unusual, usual) = h.cx.read(|cx| {
        let classifiers = classifiers.read(cx);
        let groups = classifiers.groups();
        let first = groups[0].1[0].0;
        let prompts = classifiers.prompts();
        let unusual = prompts
            .iter()
            .filter(|prompt| prompt.shown_answer_type().is_some())
            .count();
        let usual = prompts
            .iter()
            .filter(|prompt| prompt.answer_type.as_deref() == Some(USUAL_ANSWER_TYPE))
            .count();
        let groups: Vec<_> = groups
            .into_iter()
            .map(|(group, rows)| (group, rows.len()))
            .collect();
        (groups, first, unusual, usual)
    });
    assert_eq!(
        groups,
        [(PromptGroup::Existing, 26), (PromptGroup::Covidence, 50)]
    );
    assert_eq!((unusual, usual), (8, 68));
    assert_eq!(PromptGroup::Existing.label(), "Prompts");
    assert_eq!(
        PromptGroup::Covidence.label(),
        "Prompts for Systematic reviews"
    );

    // Under the header, "Add Prompt" sits right of the "New prompt"
    // heading, over the new prompt to write. Then the groups: the prompts
    // open, the prompts for systematic reviews closed.
    let content = h.content(&pane);
    let header = h.bounds("ai-classifiers-header".into());
    let draft = h.bounds("prompt-draft".into());
    let button = h.bounds("add-prompt-button".into());
    assert_eq!(header.top(), content.top());
    assert!(button.top() > header.bottom(), "{button:?}");
    assert_eq!((button.top(), button.right()), (draft.top(), draft.right()));
    assert!(button.bottom() < h.bounds("prompt-draft-heading".into()).top());
    assert!(h.drawn(format!("prompt-{first}")));

    // The new prompt takes typing.
    let heading = h.bounds("prompt-draft-heading".into()).center();
    h.click(heading, MouseButton::Left);
    h.cx.simulate_input("Population Criteria");
    h.draw();
    let typed = |h: &mut Harness| {
        h.cx.read(|cx| {
            let draft = classifiers.read(cx).draft().unwrap();
            draft.heading.read(cx).value().to_string()
        })
    };
    assert_eq!(typed(&mut h), "Population Criteria");

    // Its allowed answers are picked in a select, as on a prompt's page,
    // the usual ones to start with.
    let answers = |h: &mut Harness| {
        h.cx.read(|cx| {
            let draft = classifiers.read(cx).draft().unwrap();
            draft.allowed_answers.read(cx).answer_type(None, cx)
        })
    };
    assert_eq!(answers(&mut h).as_deref(), Some(USUAL_ANSWER_TYPE));
    let select = h.bounds("allowed-answers-select".into());
    assert!(
        h.bounds("prompt-draft-answers".into())
            .contains(&select.center())
    );
    assert!(select.size.width < h.bounds("prompt-draft-heading".into()).size.width);
    h.click(select.center(), MouseButton::Left);
    h.keys("down enter");
    assert_eq!(answers(&mut h).as_deref(), Some("'yes' | 'no' | 'unsure'"));

    // The open group shows its prompts: the heading over the start of the
    // text, at most three lines of it.
    let row = h.bounds(format!("prompt-{first}"));
    let title = h.bounds(format!("prompt-{first}-heading"));
    let text = h.bounds(format!("prompt-{first}-text"));
    assert!(row.contains(&title.center()) && title.bottom() <= text.top());
    let line = title.size.height;
    assert!(text.size.height <= line * PREVIEW_LINES as f32, "{text:?}");
    let covidence = h.cx.read(|cx| classifiers.read(cx).groups()[1].1[0].0);
    assert!(!h.drawn(format!("prompt-{covidence}")));

    // A click on the row includes the prompt, moving its thumb right.
    let off = h.bounds(format!("prompt-{first}-thumb"));
    h.click(title.center(), MouseButton::Left);
    let on = h.bounds(format!("prompt-{first}-thumb"));
    assert!(on.left() > off.left(), "{off:?} → {on:?}");
    let id =
        h.cx.read(|cx| classifiers.read(cx).prompts()[first].id.clone());
    assert!(h.cx.read(|cx| classifiers.read(cx).is_included(classifier_row, &id)));

    // The chevron shows the whole prompt, and doesn't switch it.
    let expand = h.bounds(format!("prompt-{first}-expand")).center();
    h.click(expand, MouseButton::Left);
    let whole = h.bounds(format!("prompt-{first}-text"));
    assert!(whole.size.height > text.size.height * 2., "{whole:?}");
    assert!(h.cx.read(|cx| classifiers.read(cx).is_included(classifier_row, &id)));
    h.click(expand, MouseButton::Left);
    assert_eq!(h.bounds(format!("prompt-{first}-text")), text);

    // What is included outlives the page, as does the new prompt: close it
    // and open it again, with the plus button that now follows the
    // included prompt's box on the 🔬 page.
    h.keys("cmd-w");
    assert_eq!(h.active_label(&pane).as_deref(), Some(TREE_TITLE));
    let plus = h.bounds("tree-level-1-add-button".into()).center();
    h.click(plus, MouseButton::Left);
    assert_eq!(h.active_label(&pane).as_deref(), Some("AI Classifier"));
    assert_eq!(h.bounds(format!("prompt-{first}-thumb")), on);
    assert_eq!(
        h.cx.read(|cx| classifiers.read(cx).included_count(classifier_row)),
        1
    );
    assert_eq!(typed(&mut h), "Population Criteria");

    // Its heading closes the group, which stays closed when the page opens
    // again.
    let group = h.bounds("prompt-group-0-heading".into()).center();
    h.click(group, MouseButton::Left);
    assert!(!h.drawn(format!("prompt-{first}")));
    h.keys("cmd-w");
    h.click(plus, MouseButton::Left);
    assert!(h.drawn("prompt-group-0-heading".into()));
    assert!(!h.drawn(format!("prompt-{first}")));
}

#[gpui_kit::test]
fn add_prompt_adds_the_new_prompt_to_the_list_selected_and_empties_it(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let folder = prompt_folder(cx, &dir);
    let mut h = Harness::with_tree(cx, &["A"]);
    let row = h.classifiers_row();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let add = h.bounds("tree-level-1-add".into()).center();
    h.click(add, MouseButton::Left);
    let classifiers = h.ai_classifiers();
    let count = |h: &mut Harness| h.cx.read(|cx| classifiers.read(cx).prompts().len());
    let before = count(&mut h);
    let button = h.bounds("add-prompt-button".into()).center();

    // With no prompt written, "Add Prompt" adds nothing.
    h.click(button, MouseButton::Left);
    assert_eq!(count(&mut h), before);
    let heading = h.bounds("prompt-draft-heading".into()).center();
    h.click(heading, MouseButton::Left);
    h.cx.simulate_input("Comparator Criteria");
    h.draw();
    h.click(button, MouseButton::Left);
    assert_eq!(count(&mut h), before);

    // Written, with its answers picked, it is added first among the
    // prompts, the newest, saved today, and included in the row whose page
    // added it, its group opened to show it switched on.
    let group = h.bounds("prompt-group-0-heading".into()).center();
    h.click(group, MouseButton::Left);
    assert!(!h.drawn("prompt-0".into()));
    let select = h.bounds("allowed-answers-select".into()).center();
    h.click(select, MouseButton::Left);
    h.keys("down enter");
    let text = h.bounds("prompt-draft-text".into()).center();
    h.click(text, MouseButton::Left);
    h.cx.simulate_input("Does the study compare two interventions?");
    h.draw();
    h.click(button, MouseButton::Left);
    assert_eq!(count(&mut h), before + 1);
    let added = h.cx.read(|cx| classifiers.read(cx).prompts()[0].clone());
    assert_eq!(added.heading.as_deref(), Some("Comparator Criteria"));
    assert_eq!(
        added.answer_type.as_deref(),
        Some("'yes' | 'no' | 'unsure'")
    );
    assert_eq!(
        added.text.as_ref(),
        "Does the study compare two interventions?"
    );
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    assert_eq!(added.created.as_deref(), Some(today.as_str()));
    assert!(!added.covidence);
    let first =
        h.cx.read(|cx| classifiers.read(cx).groups()[0].1[0].1.id.clone());
    assert_eq!(first, added.id);
    assert!(h.cx.read(|cx| classifiers.read(cx).is_included(row, &added.id)));
    assert_eq!(h.cx.read(|cx| classifiers.read(cx).included_count(row)), 1);
    // Its switch is on: the thumb sits right.
    let switch = h.bounds("prompt-0-switch".into());
    let thumb = h.bounds("prompt-0-thumb".into());
    assert!(thumb.center().x > switch.center().x, "{switch:?} {thumb:?}");

    // The new prompt's fields are empty again, its answers the usual ones.
    let (heading, answers, text) = h.cx.read(|cx| {
        let draft = classifiers.read(cx).draft().unwrap();
        (
            draft.heading.read(cx).value().to_string(),
            draft.allowed_answers.read(cx).answer_type(None, cx),
            draft.text.read(cx).value().to_string(),
        )
    });
    assert_eq!(heading, "");
    assert_eq!(answers.as_deref(), Some(USUAL_ANSWER_TYPE));
    assert_eq!(text, "");

    // It has a file of its own, named after its heading, and the next
    // launch has it, first.
    let file = prompt_file(&mut h, &added.id);
    assert_eq!(file.id.as_deref(), Some(added.id.as_ref()));
    assert_eq!(file.answers, Answers::YesNoUnsure);
    assert!(folder.join("comparator-criteria.toml").exists());
    let relaunched =
        h.cx.update(|_, cx| cx.new(|cx| PromptLibrary::open(folder, cx)));
    let first = h.cx.read(|cx| relaunched.read(cx).prompts()[0].clone());
    assert_eq!(first, added);
}

#[gpui_kit::test]
fn the_data_source_page_lists_the_sources_added(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let add = h.bounds("tree-level-0-add".into()).center();
    h.click(add, MouseButton::Left);
    assert_eq!(h.active_label(&pane).as_deref(), Some("Data Source"));

    // The sources, grouped as the web app groups them, none added to the
    // data sources row it was opened for.
    let tree = h.tree();
    let sources = h.cx.read(|cx| tree.read(cx).data_sources().clone());
    let row = h.sources_row();
    let groups = h.cx.read(|cx| {
        sources
            .read(cx)
            .groups()
            .into_iter()
            .map(|(group, rows)| (group, rows.len()))
            .collect::<Vec<_>>()
    });
    assert_eq!(groups, [(ImportGroup::DataSource, 3)]);
    let (first, pubmed, openalex) = h.cx.read(|cx| {
        let sources = sources.read(cx).sources();
        let source = |ix: usize| sources[ix].clone();
        (source(0), source(1), source(2))
    });
    // The Life Sciences Databases show the records they cover under their
    // names.
    let range = Some(Subtitle::DateRange(DATABASE_DATE_RANGE.into()));
    assert_eq!(DATABASE_DATE_RANGE, "2026-01-01 to today");
    assert_eq!(first.display_name(), "Europe PMC preprints");
    assert_eq!(first.subtitle(), range);
    assert_eq!(pubmed.display_name(), "Europe PMC PubMed Mirror");
    assert_eq!(pubmed.subtitle(), range);
    assert_eq!(openalex.display_name(), "OpenAlex");
    assert_eq!(openalex.subtitle(), range);
    let unnamed = project::data_sources::DataSource {
        name: None,
        route: "/api/datasources/import/other".into(),
        date_range: None,
    };
    assert_eq!(unnamed.display_name(), unnamed.route);
    assert_eq!(
        unnamed.subtitle(),
        None,
        "an unnamed source shows its route once"
    );
    assert_eq!(ImportGroup::DataSource.label(), "Life Sciences Databases");

    // The "Add Data Source" button sits top right, in the header.
    let content = h.content(&pane);
    let header = h.bounds("data-sources-header".into());
    let button = h.bounds("add-data-source-button".into());
    assert_eq!(header.top(), content.top());
    assert!(button.top() > header.top() && button.bottom() < header.bottom());
    assert!((content.right() - button.right()) <= px(24.), "{button:?}");

    // With none added, the page says so under the header, with no rows, no
    // group heading and no count.
    assert_eq!(
        NO_SOURCES_TEXT,
        "No data sources yet. Add one with Add Data Source."
    );
    let empty = h.bounds("data-sources-empty".into());
    assert!(empty.top() > header.bottom());
    assert!(!h.drawn("data-sources-summary".into()));
    for ix in 0..3 {
        assert!(!h.drawn(format!("data-source-{ix}")), "{ix}");
    }

    // Added sources are listed in their group, in the list's order, without
    // switches, each with a remove ×, a dated one a button editing its
    // dates; the empty line goes.
    h.switch_on(&[2, 0]);
    assert!(!h.drawn("data-sources-empty".into()));
    assert!(h.drawn("data-source-0".into()) && h.drawn("data-source-2".into()));
    assert!(!h.drawn("data-source-1".into()));
    assert!(h.bounds("data-source-0".into()).top() < h.bounds("data-source-2".into()).top());
    assert!(!h.drawn("data-source-0-thumb".into()));
    assert!(h.drawn("data-source-2-remove".into()));
    assert_eq!(REMOVE_SOURCE_LABEL, "Remove");
    assert_eq!(EDIT_DATES_LABEL, "Edit dates of");

    // The × takes a source off the row and the list.
    h.click_selector("data-source-0-remove");
    assert_eq!(h.sources_on(), ["OpenAlex"]);
    assert!(!h.drawn("data-source-0".into()));
    assert!(
        !h.cx
            .read(|cx| sources.read(cx).is_enabled(row, &first.route))
    );

    // What is added outlives the page: close it and open it again.
    h.keys("cmd-w");
    assert_eq!(h.active_label(&pane).as_deref(), Some(TREE_TITLE));
    let plus = h.bounds("tree-level-0-add-button".into()).center();
    h.click(plus, MouseButton::Left);
    assert_eq!(h.active_label(&pane).as_deref(), Some("Data Source"));
    assert!(h.drawn("data-source-2".into()));
    assert_eq!(h.cx.read(|cx| sources.read(cx).enabled_count(row)), 1);

    // Removing the last brings the empty line back.
    h.click_selector("data-source-2-remove");
    assert!(h.sources_on().is_empty());
    assert!(h.drawn("data-sources-empty".into()));
}

#[gpui_kit::test]
fn the_add_data_source_button_shows_its_menu_on_hover(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let add = h.bounds("tree-level-0-add".into()).center();
    h.click(add, MouseButton::Left);
    assert_eq!(h.active_label(&pane).as_deref(), Some("Data Source"));
    let page = h.cx.read(|cx| {
        pane.read(cx)
            .active_item()
            .and_then(|item| item.to_any_view().downcast::<LevelPage>().ok())
            .expect("the Data Source page")
    });
    let picked = Rc::new(RefCell::new(Vec::new()));
    let _subscription = h.cx.update(|_, cx| {
        let picked = picked.clone();
        cx.subscribe(&page, move |_, event: &DataSourcesPageEvent, _| {
            picked.borrow_mut().push(*event)
        })
    });
    let button = h.bounds("add-data-source-button".into());
    let menu_shown = |h: &mut Harness| h.drawn("add-data-source-menu".into());
    let entry = |h: &mut Harness, ix: usize| h.bounds(format!("add-data-source-menu-{ix}"));
    let wait = |h: &mut Harness, time| {
        h.cx.executor().advance_clock(time);
        h.draw();
    };

    // "New…", the Europe PMC sources and OpenAlex, the locked patient
    // records, the kinds of source to add, and other Forska projects.
    let sources = h.data_sources();
    let labels: Vec<String> = h.cx.read(|cx| {
        sources
            .read(cx)
            .add_menu_entries()
            .iter()
            .map(|entry| entry.label().to_string())
            .collect()
    });
    assert_eq!(
        labels,
        [
            "New…",
            "Europe PMC preprints",
            "Europe PMC PubMed Mirror",
            "OpenAlex",
            "Patient Records – Heart Failure Cohort",
            "Patient Records – ECGs",
            "Custom Databases",
            "APIs",
            "Websites",
            "Local Data",
            "Other Forska Projects",
        ]
    );

    // Hovering the button opens the menu under it, right-aligned, with
    // the entries in that order and separators between the sections: after
    // "New…", before and after the patient records, and before "Other
    // Forska Projects".
    assert!(!menu_shown(&mut h));
    h.move_to(button.center(), None);
    let menu = h.bounds("add-data-source-menu".into());
    assert!(
        menu.top() > button.bottom() && menu.top() - button.bottom() <= px(8.),
        "{button:?} {menu:?}"
    );
    assert!((menu.right() - button.right()).abs() <= px(1.), "{menu:?}");
    let tops: Vec<Pixels> = (0..labels.len())
        .map(|ix| entry(&mut h, ix).top())
        .collect();
    assert!(tops.is_sorted(), "{tops:?}");
    let step = tops[2] - tops[1];
    for ix in 1..labels.len() {
        let parted = matches!(ix, 1 | 4 | 6 | 10);
        assert_eq!(tops[ix] - tops[ix - 1] > step, parted, "{ix}: {tops:?}");
    }

    // The patient records, and only they, have a lock at their right end,
    // the entries running to the same right edge.
    for ix in 0..labels.len() {
        assert_eq!(
            h.drawn(format!("add-data-source-menu-{ix}-lock")),
            matches!(ix, 4 | 5),
            "{ix}"
        );
    }
    for ix in [4, 5] {
        let row = entry(&mut h, ix);
        let lock = h.bounds(format!("add-data-source-menu-{ix}-lock"));
        assert_eq!(lock.right(), row.right());
        assert_eq!(
            lock.size,
            size(unzoomed(ADD_MENU_LOCK_SIZE), unzoomed(ADD_MENU_LOCK_SIZE))
        );
        assert!((lock.center().y - row.center().y).abs() <= px(0.5));
        assert_eq!(entry(&mut h, 0).right(), row.right());
    }

    // It stays open as the pointer crosses the gap to it and moves down it,
    // and closes a moment after the pointer leaves both.
    let gap = point(button.center().x, (button.bottom() + menu.top()) / 2.);
    h.move_to(gap, None);
    wait(&mut h, ADD_MENU_CLOSE_DELAY / 2);
    let websites = entry(&mut h, 8).center();
    h.move_to(websites, None);
    wait(&mut h, ADD_MENU_CLOSE_DELAY * 2);
    assert!(menu_shown(&mut h));
    let away = point(menu.left() - px(100.), menu.bottom() + px(50.));
    h.move_to(away, None);
    assert!(menu_shown(&mut h));
    wait(&mut h, ADD_MENU_CLOSE_DELAY);
    assert!(!menu_shown(&mut h));

    // A source's entry closes the menu and opens the form that sets its
    // date range, whose "Add Data Source" switches it on.
    h.move_to(button.center(), None);
    let preprints = entry(&mut h, 1).center();
    h.click(preprints, MouseButton::Left);
    assert!(!menu_shown(&mut h));
    assert!(h.sources_on().is_empty());
    let confirm = h.bounds("data-source-form-confirm".into()).center();
    h.click(confirm, MouseButton::Left);
    assert_eq!(h.sources_on(), ["Europe PMC preprints"]);

    // A kind of source, or a locked source, is reported, and changes
    // nothing else yet.
    let tabs = h.labels(&pane);
    for ix in [6, 5] {
        h.move_to(button.center(), None);
        let center = entry(&mut h, ix).center();
        h.click(center, MouseButton::Left);
        assert!(!menu_shown(&mut h));
    }
    assert_eq!(
        *picked.borrow(),
        [
            DataSourcesPageEvent::Add(NewDataSource::CustomDatabases),
            DataSourcesPageEvent::Locked(LockedSource::Ecgs),
        ]
    );
    assert_eq!(h.labels(&pane), tabs);
    assert_eq!(h.sources_on(), ["Europe PMC preprints"]);

    // A click on the button keeps the menu open after the pointer leaves,
    // and focuses it, so the keys pick from it too.
    h.click(button.center(), MouseButton::Left);
    h.move_to(away, None);
    wait(&mut h, ADD_MENU_CLOSE_DELAY * 2);
    assert!(menu_shown(&mut h));
    h.keys("down down down enter");
    assert!(!menu_shown(&mut h));
    let confirm = h.bounds("data-source-form-confirm".into()).center();
    h.click(confirm, MouseButton::Left);
    assert_eq!(
        h.sources_on(),
        ["Europe PMC preprints", "Europe PMC PubMed Mirror"]
    );

    // Escape closes it, and so does another click on the button, while the
    // pointer stays on the button.
    h.click(button.center(), MouseButton::Left);
    h.keys("escape");
    assert!(!menu_shown(&mut h));
    h.click(button.center(), MouseButton::Left);
    assert!(menu_shown(&mut h));
    h.click(button.center(), MouseButton::Left);
    assert!(!menu_shown(&mut h));
    assert_eq!(picked.borrow().len(), 2);
}

#[gpui_kit::test]
fn a_prompt_pages_text_shows_whole_and_the_page_scrolls(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let classifiers = h.ai_classifiers();
    let existing = h.cx.read(|cx| classifiers.read(cx).groups()[0].1[0].0);
    h.include_prompts(&[existing]);
    // Only the frames the app asks for are drawn: the textarea counts its
    // rows as it is first drawn, too late for that frame.
    let node = h.bounds("tree-level-1-node-0".into()).center();
    h.platform_click(node);
    let page = h.cx.read(|cx| {
        pane.read(cx)
            .active_item()
            .and_then(|item| item.to_any_view().downcast::<PromptPage>().ok())
            .expect("the prompt page")
    });
    let text = h.cx.read(|cx| page.read(cx).text().clone());
    let offset = |h: &mut Harness| h.cx.read(|cx| text.read(cx).scroll_offset());

    // The prompt is longer than the pane, and its textarea holds all of
    // it as the page opens: it reaches past the pane's bottom.
    let content = h.content(&pane);
    let field = h.bounds("prompt-page-text".into());
    assert!(field.bottom() > content.bottom());

    // With the cursor moved to the end of the text, the textarea hasn't
    // scrolled: there was nothing in it to scroll to.
    let first_line = point(field.left() + px(40.), field.top() + px(60.));
    h.click(first_line, MouseButton::Left);
    h.keys("cmd-down");
    assert_eq!(offset(&mut h), Point::default());

    // A scroll over the textarea scrolls the page, up to the text's end.
    let over = h.bounds("prompt-page-text".into());
    h.scroll(content.center(), point(px(0.), px(-200.)));
    let scrolled = h.bounds("prompt-page-text".into());
    assert_eq!(scrolled.top(), over.top() - px(200.));
    assert_eq!(offset(&mut h), Point::default());
    h.scroll(content.center(), point(px(0.), px(-20000.)));
    let end = h.bounds("prompt-page-text".into());
    assert!(end.bottom() <= content.bottom());
    assert_eq!(offset(&mut h), Point::default());
}
