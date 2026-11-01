//! Running the tree, and what rows show: their actions buttons, names, record counts and revision.

use super::*;

#[gpui_kit::test]
fn the_play_button_runs_and_pauses_and_stays_as_a_stop_sign_once_shown(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let tree = h.tree();
    let run = h.cx.read(|cx| tree.read(cx).run().clone());
    let running = |h: &mut Harness| h.cx.read(|cx| run.read(cx).is_running());
    let classifiers = h.ai_classifiers();
    let existing: Vec<usize> = h.cx.read(|cx| {
        let classifiers = classifiers.read(cx);
        classifiers.groups()[0]
            .1
            .iter()
            .map(|(ix, _)| *ix)
            .collect()
    });

    // Nothing to run without both a data source and an AI Classifier.
    assert!(!h.drawn("tree-run".into()));
    h.switch_on(&[0]);
    assert!(!h.drawn("tree-run".into()));
    h.switch_on(&[0]);
    h.include_prompts(&existing[..1]);
    assert!(!h.drawn("tree-run".into()));

    // With both, the play button shows in the page's top left corner, the
    // size of the button that edits the rows and as far in from its edge.
    h.switch_on(&[0]);
    let row = h.bounds("tree-level-0".into());
    let play = h.bounds("tree-run".into());
    let edit = h.bounds("tree-edit-rows".into());
    assert_eq!(play.size, edit.size);
    assert_eq!(play.top(), edit.top());
    assert_eq!(play.left() - row.left(), row.right() - edit.right());
    assert!(!running(&mut h));

    // Clicked, it runs, and the pause button in its place pauses.
    h.click(play.center(), MouseButton::Left);
    assert!(running(&mut h));
    assert_eq!(h.bounds("tree-run".into()), play);
    h.click(play.center(), MouseButton::Left);
    assert!(!running(&mut h));

    // A run stops when the last classifier is left out, but the button stays,
    // a stop sign in its place that does nothing, until there is something
    // to run again.
    h.click(play.center(), MouseButton::Left);
    assert!(running(&mut h));
    h.include_prompts(&existing[..1]);
    assert!(!running(&mut h));
    assert!(!h.drawn("tree-run".into()));
    assert_eq!(h.bounds("tree-run-stopped".into()), play);
    h.click(play.center(), MouseButton::Left);
    assert!(!running(&mut h));
    h.include_prompts(&existing[..1]);
    assert!(h.drawn("tree-run".into()));
    assert!(!h.drawn("tree-run-stopped".into()));
    assert!(!running(&mut h));

    // The classifiers run only connected to the sources, on the row just under
    // them: a row inserted between leaves nothing to run.
    tree.update_in(&mut h.cx, |tree, _, cx| tree.insert_level_below(0, cx));
    h.draw();
    assert!(h.drawn("tree-run-stopped".into()));
    h.cx.read(|cx| assert!(!run.read(cx).can_run(cx)));
    tree.update_in(&mut h.cx, |tree, _, cx| {
        let id = tree.levels(cx)[1].id;
        tree.remove_level(id, cx)
    });
    h.draw();
    assert!(h.drawn("tree-run".into()));

    // Nor do they with the last source switched off.
    h.switch_on(&[0]);
    assert!(h.drawn("tree-run-stopped".into()));
}

#[test]
fn flowing_dashes_shift_along_the_arrow() {
    let five = unzoomed(EDGE_DASH);
    // Unshifted: a dash, a gap, and so on, past the arrow's end.
    assert_eq!(
        flowing_dashes(px(0.), px(18.), five),
        [five, five, five, five]
    );
    // Shifted by less than a dash: the gap left before the first dash.
    assert_eq!(
        flowing_dashes(px(2.), px(12.), five),
        [px(0.), px(2.), five, five]
    );
    // By more: what is left of the dash, then a gap.
    assert_eq!(
        flowing_dashes(px(8.), px(12.), five),
        [px(3.), five, five, five]
    );
}

#[gpui_kit::test]
fn the_arrows_dashes_flow_while_the_tree_runs(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    h.switch_on(&[0, 2]);
    let classifiers = h.ai_classifiers();
    let first: Vec<usize> = h.cx.read(|cx| {
        let classifiers = classifiers.read(cx);
        classifiers.groups()[0]
            .1
            .iter()
            .map(|(ix, _)| *ix)
            .take(1)
            .collect()
    });
    h.include_prompts(&first);
    let tree = h.tree();
    let flow = |h: &mut Harness| h.cx.read(|cx| tree.read(cx).edge_flow());
    let edges = |h: &mut Harness| h.cx.read(|cx| tree.read(cx).edges());
    let still = edges(&mut h);
    assert_eq!(still.len(), 2);
    assert_eq!(flow(&mut h), None);

    // Played, the arrows are dashed, the dashes at the start of their
    // flow, and flow towards the heads at 20px a second, a dash and a gap
    // each half second, the arrows where they were.
    let play = h.bounds("tree-run".into()).center();
    h.click(play, MouseButton::Left);
    assert_eq!(flow(&mut h), Some(px(0.)));
    let wait = |h: &mut Harness, ms: u64| {
        h.cx.executor()
            .advance_clock(std::time::Duration::from_millis(ms));
        h.draw();
    };
    wait(&mut h, 100);
    assert_eq!(flow(&mut h), Some(px(2.)));
    wait(&mut h, 250);
    assert_eq!(flow(&mut h), Some(px(7.)));
    wait(&mut h, 200);
    assert_eq!(flow(&mut h), Some(px(1.)));
    assert_eq!(edges(&mut h), still);

    // Paused, they are whole again; played again, they start over.
    h.click(play, MouseButton::Left);
    assert_eq!(flow(&mut h), None);
    h.click(play, MouseButton::Left);
    assert_eq!(flow(&mut h), Some(px(0.)));

    // While the rows are edited there are no arrows to flow.
    let edit = h.bounds("tree-edit-rows".into()).center();
    h.click(edit, MouseButton::Left);
    assert_eq!(flow(&mut h), None);
}

#[gpui_kit::test]
fn every_row_has_an_actions_button_at_its_right_end(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    // Centred on the row, in the column of remove buttons at the page's
    // edge, under the button that edits the rows.
    let assert_actions = |h: &mut Harness, rows: usize| {
        let edit = h.bounds("tree-edit-rows".into());
        for ix in 0..rows {
            let row = h.bounds(format!("tree-level-{ix}"));
            let (_, edge) = control_columns(row.right());
            let actions = h.bounds(format!("tree-level-{ix}-actions"));
            assert_eq!(
                actions.size,
                size(unzoomed(ROW_CONTROL_SIZE), unzoomed(ROW_CONTROL_SIZE))
            );
            assert_eq!(actions.center(), point(edge, row.center().y));
            assert_eq!(actions.center().x, edit.center().x);
        }
    };
    assert_actions(&mut h, 3);
    // With boxes and plus buttons on the rows too.
    h.switch_on(&[0]);
    let classifiers = h.ai_classifiers();
    let first: Vec<usize> = h.cx.read(|cx| {
        let classifiers = classifiers.read(cx);
        classifiers.groups()[0]
            .1
            .iter()
            .map(|(ix, _)| *ix)
            .take(1)
            .collect()
    });
    h.include_prompts(&first);
    assert_actions(&mut h, 3);

    // Row editing's controls take their place.
    let edit = h.bounds("tree-edit-rows".into()).center();
    h.click(edit, MouseButton::Left);
    for ix in 0..3 {
        assert!(!h.drawn(format!("tree-level-{ix}-actions")));
    }
    let insert = h.bounds("tree-level-0-insert-below".into()).center();
    h.click(insert, MouseButton::Left);
    let remove = h.bounds("tree-level-1-remove-row".into());

    // Back, an inserted row has one too, where its remove button was.
    h.click(edit, MouseButton::Left);
    assert_actions(&mut h, 4);
    assert_eq!(h.bounds("tree-level-1-actions".into()), remove);
}

#[gpui_kit::test]
fn every_row_is_named_by_its_number_a_vitamin_and_a_university(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let tree = h.tree();
    let names = |h: &mut Harness| {
        h.cx.read(|cx| {
            tree.read(cx)
                .levels(cx)
                .iter()
                .map(|level| level.name.to_string())
                .collect::<Vec<_>>()
        })
    };
    let assert_name = |name: &str, number: usize| {
        let parts: Vec<_> = name.split(' ').collect();
        assert_eq!(parts.len(), 3, "{name}");
        assert_eq!(parts[0], number.to_string(), "{name}");
        assert!(names::VITAMINS.contains(&parts[1]), "{name}");
        assert!(names::UNIVERSITIES.contains(&parts[2]), "{name}");
    };

    // The rows the tree starts with are the first three made.
    let started = names(&mut h);
    for (ix, name) in started.iter().enumerate() {
        assert_name(name, ix + 1);
    }
    // The first inserted is the fourth, wherever it goes, and the next the
    // fifth.
    let actions = h.bounds("tree-level-1-actions".into()).center();
    h.click(actions, MouseButton::Left);
    h.keys("down down enter");
    let actions = h.bounds("tree-level-0-actions".into()).center();
    h.click(actions, MouseButton::Left);
    h.keys("down down enter");
    let named = names(&mut h);
    assert_eq!(named.len(), 5);
    assert_eq!(
        [&named[0], &named[2], &named[4]],
        [&started[0], &started[1], &started[2]]
    );
    assert_name(&named[1], 5);
    assert_name(&named[3], 4);
}

#[test]
fn records_flow_down_the_rows_faked_for_the_prototype() {
    use LevelKind::*;
    // Each source sends 100 000 records; an AI Classifier row forwards one in a
    // thousand, an AI analysis row all it receives. The first row receives
    // none and the last forwards none.
    let counts = |received, forwarded| RecordCounts {
        received,
        forwarded,
    };
    let filter = Some(Analysis::AiFilter);
    assert_eq!(
        record_counts(&[
            (Some(DataSources), 2, None),
            (Some(AiClassifiers), 2, None),
            (Some(AiAnalysis), 1, filter)
        ]),
        [
            counts(None, Some(200_000)),
            counts(Some(200_000), Some(200)),
            counts(Some(200), None),
        ]
    );
    assert_eq!(
        record_counts(&[
            (Some(DataSources), 1, None),
            (Some(AiAnalysis), 1, filter),
            (Some(AiClassifiers), 3, None),
            (Some(AiClassifiers), 1, None),
        ]),
        [
            counts(None, Some(100_000)),
            counts(Some(100_000), Some(100_000)),
            counts(Some(100_000), Some(100)),
            counts(Some(100), None),
        ]
    );
    // Deduplicate forwards what is left once it removes the duplicates, one
    // in five; Count records all it receives.
    assert_eq!(
        record_counts(&[
            (Some(DataSources), 1, None),
            (Some(AiAnalysis), 1, Some(Analysis::Deduplicate)),
            (Some(AiAnalysis), 1, Some(Analysis::CountRecords)),
            (Some(AiAnalysis), 1, filter),
        ]),
        [
            counts(None, Some(100_000)),
            counts(Some(100_000), Some(80_000)),
            counts(Some(80_000), Some(80_000)),
            counts(Some(80_000), None),
        ]
    );
    // A row with no boxes, which no arrow runs to, receives and forwards
    // nothing, nor do the rows under it.
    assert_eq!(
        record_counts(&[
            (Some(DataSources), 1, None),
            (None, 0, None),
            (Some(AiClassifiers), 1, None),
            (Some(AiAnalysis), 0, None),
        ]),
        [
            counts(None, Some(100_000)),
            counts(Some(0), Some(0)),
            counts(Some(0), Some(0)),
            counts(Some(0), None),
        ]
    );
    assert_eq!(format_count(100_000), "100 000");
    assert_eq!(format_count(1_234_567), "1 234 567");
    assert_eq!(format_count(200), "200");
    assert_eq!(format_count(0), "0");
}

#[gpui_kit::test]
fn a_rows_counts_of_records_show_under_its_name(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    h.switch_on(&[0]);
    let classifiers = h.ai_classifiers();
    let first: Vec<usize> = h.cx.read(|cx| {
        let classifiers = classifiers.read(cx);
        classifiers.groups()[0]
            .1
            .iter()
            .map(|(ix, _)| *ix)
            .take(1)
            .collect()
    });
    h.include_prompts(&first);
    // Under the name, while the "…" button is hovered: on the first row the
    // records it forwarded, on the last those it received, and on a row in
    // between both, each line under the one before.
    let lines = [(0, [false, true]), (1, [true, true]), (2, [true, false])];
    for (ix, shown) in lines {
        let actions = h.bounds(format!("tree-level-{ix}-actions")).center();
        h.move_to(actions, None);
        let name = h.bounds(format!("tree-level-{ix}-name"));
        let mut above = name;
        for (part, shown) in ["received", "forwarded"].into_iter().zip(shown) {
            let selector = format!("tree-level-{ix}-{part}");
            assert_eq!(h.drawn(selector.clone()), shown, "{selector}");
            if shown {
                let line = h.bounds(selector.clone());
                assert_eq!(line.left(), name.left(), "{selector}");
                assert!(line.top() >= above.bottom(), "{selector}");
                assert!(h.drawn(format!("{selector}-label")), "{selector}");
                assert!(h.drawn(format!("{selector}-value")), "{selector}");
                above = line;
            }
        }
    }
    // They go with the pointer, as the name does.
    let away = h.bounds("tree-level-0".into()).center();
    h.move_to(away, None);
    assert!(!h.drawn("tree-level-1-received".into()));
}

#[gpui_kit::test]
fn a_rows_name_shows_in_its_top_left_corner_while_its_actions_button_is_hovered(
    cx: &mut TestAppContext,
) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    // A long name for the data sources' row, to be cut short beside its
    // boxes.
    let tree = h.tree();
    tree.update_in(&mut h.cx, |tree, _, cx| {
        let id = tree.levels(cx)[0].id;
        tree.rename_level(id, "1 Pyridoxine Karolinska Institutet".into(), cx)
    });
    h.draw();
    let away = h.bounds("tree-level-0".into()).center();
    let hover = |h: &mut Harness, ix: usize| {
        let actions = h.bounds(format!("tree-level-{ix}-actions")).center();
        h.move_to(actions, None);
    };
    // No row shows its name until the pointer is over its "…" button.
    for ix in 0..3 {
        assert!(!h.drawn(format!("tree-level-{ix}-name")), "row {ix}");
    }
    // Then that row's alone, as far in from the page's edge as the "…"
    // button, level with the top of the row's boxes, and clear of them.
    let assert_names = |h: &mut Harness, rows: usize| {
        for ix in 0..rows {
            hover(h, ix);
            for other in (0..rows).filter(|&other| other != ix) {
                assert!(!h.drawn(format!("tree-level-{other}-name")), "row {other}");
            }
            let row = h.bounds(format!("tree-level-{ix}"));
            let content = h.bounds(format!("tree-level-{ix}-content"));
            let name = h.bounds(format!("tree-level-{ix}-name"));
            let first_box = ["node-0", "add", "add-ai-classifier"]
                .into_iter()
                .map(|part| format!("tree-level-{ix}-{part}"))
                .find(|selector| h.drawn(selector.clone()))
                .unwrap();
            assert_eq!(
                name.left(),
                row.left() + unzoomed(ROW_CONTROLS_INSET),
                "row {ix}"
            );
            assert_eq!(name.top(), h.bounds(first_box).top(), "row {ix}");
            assert!(
                name.right() + unzoomed(ROW_NAME_GAP) <= content.left(),
                "row {ix}"
            );
            // "Row Name:" first, then the name; or the name alone, where
            // the label has been dropped for room.
            let value = h.bounds(format!("tree-level-{ix}-name-value"));
            if h.drawn(format!("tree-level-{ix}-name-label")) {
                let label = h.bounds(format!("tree-level-{ix}-name-label"));
                assert_eq!(label.left(), name.left(), "row {ix}");
                assert!(label.right() < value.left(), "row {ix}");
            } else {
                assert_eq!(value.left(), name.left(), "row {ix}");
            }
            assert!(value.right() <= name.right(), "row {ix}");
        }
    };
    assert_names(&mut h, 3);
    hover(&mut h, 0);
    // With room to spare, the label and the whole name.
    assert!(h.drawn("tree-level-0-name-label".into()));
    let label_width = h.bounds("tree-level-0-name-label".into()).size.width;
    let name_width = h.bounds("tree-level-0-name-value".into()).size.width;
    // It goes with the pointer, and shows again while the button's menu is
    // open.
    h.move_to(away, None);
    assert!(!h.drawn("tree-level-0-name".into()));
    let actions = h.bounds("tree-level-0-actions".into()).center();
    h.click(actions, MouseButton::Left);
    h.move_to(away, None);
    assert!(h.drawn("tree-level-0-name".into()));
    h.keys("escape");
    assert!(!h.drawn("tree-level-0-name".into()));

    // An inserted row's is inside its band. While the rows are edited, no
    // "…" button shows, nor does a name.
    let edit = h.bounds("tree-edit-rows".into()).center();
    h.click(edit, MouseButton::Left);
    let insert = h.bounds("tree-level-0-insert-below".into()).center();
    h.click(insert, MouseButton::Left);
    for ix in 0..4 {
        assert!(!h.drawn(format!("tree-level-{ix}-name")), "row {ix}");
    }
    h.click(edit, MouseButton::Left);
    assert_names(&mut h, 4);
    hover(&mut h, 1);
    let row = h.bounds("tree-level-1".into());
    assert_eq!(
        h.bounds("tree-level-1-name".into()).top(),
        row.top() + unzoomed(INSERTED_ROW_MARGIN)
    );

    // Beside a line of boxes, it is cut short to stay clear of them.
    let (sources, row) = (h.data_sources(), h.sources_row());
    let add_sources = |h: &mut Harness, numbers: std::ops::RangeInclusive<usize>| {
        h.cx.update(|_, cx| {
            sources.update(cx, |sources, cx| {
                for n in numbers.clone() {
                    let route = format!("covidence:{n}");
                    sources.add(
                        DataSource {
                            name: Some(format!("Source {n}").into()),
                            route: route.clone().into(),
                            date_range: None,
                        },
                        cx,
                    );
                    sources.toggle(row, &route.into(), cx);
                }
            })
        });
        h.draw();
    };
    // Beside a line of boxes, with no room for both, the label goes first,
    // and the name is cut short only where it still doesn't fit.
    let page = h.bounds("tree-level-0".into()).size.width;
    let close = |a: Pixels, b: Pixels| (a - b).abs() <= px(0.5);
    for (count, added) in [(4, 1..=4), (6, 5..=6)] {
        add_sources(&mut h, added);
        assert_names(&mut h, 4);
        hover(&mut h, 0);
        let room = row_name_width(RowContent::Chosen(count), page, UI_FONT_SIZE).unwrap();
        assert!(label_width + px(4.) + name_width > room);
        assert!(!h.drawn("tree-level-0-name-label".into()), "{count}");
        let shown = h.bounds("tree-level-0-name-value".into()).size.width;
        assert!(close(shown, name_width.min(room)), "{count}: {shown:?}");
    }

    // With less room than that, it is hidden rather than cut down to a
    // letter or two.
    let page = h.bounds("tree-level-0".into()).size.width;
    assert_eq!(
        row_name_width(RowContent::Add, page, UI_FONT_SIZE),
        Some(
            (page - RowContent::Add.width(page, UI_FONT_SIZE)) / 2.
                - unzoomed(ROW_CONTROLS_INSET)
                - unzoomed(ROW_NAME_GAP)
        )
    );
    let narrow = (1..2000)
        .rev()
        .map(|width| px(width as f32))
        .find(|&width| row_name_width(RowContent::Chosen(6), width, UI_FONT_SIZE).is_none())
        .unwrap();
    let room = |width| {
        (width - RowContent::Chosen(6).width(width, UI_FONT_SIZE)) / 2.
            - unzoomed(ROW_CONTROLS_INSET)
            - unzoomed(ROW_NAME_GAP)
    };
    assert!(room(narrow) < unzoomed(ROW_NAME_MIN_WIDTH));
    assert!(
        row_name_width(RowContent::Chosen(6), narrow + px(1.), UI_FONT_SIZE)
            >= Some(unzoomed(ROW_NAME_MIN_WIDTH))
    );
}

#[gpui_kit::test]
fn the_revision_shows_once_played_and_moves_on_only_when_a_new_layout_is_played(
    cx: &mut TestAppContext,
) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let tree = h.tree();
    let revision = h.cx.read(|cx| tree.read(cx).revision().clone());
    let existing = h.existing_prompts();
    let first = &existing[..1];
    // Each revision's number, and its hash: seven hex digits, a new one
    // for each new number.
    let mut seen: Vec<(usize, String)> = Vec::new();
    let mut assert_revision = |h: &mut Harness, number: usize| {
        let (now, hash) = h.cx.read(|cx| {
            let revision = revision.read(cx);
            (revision.number(), revision.hash().to_string())
        });
        assert_eq!(now, number);
        assert_eq!(hash.len(), 7, "{hash}");
        assert!(
            hash.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')),
            "{hash}"
        );
        match seen.last() {
            Some((last, last_hash)) if *last == number => assert_eq!(*last_hash, hash),
            _ => assert!(seen.iter().all(|(_, seen)| *seen != hash), "{hash}"),
        }
        seen.push((now, hash));
    };

    // Hidden until the play button is first clicked, while boxes come and
    // go without a new revision, or a new hash.
    let hidden = |h: &mut Harness| !h.drawn("tree-revision".into());
    assert!(hidden(&mut h));
    h.switch_on(&[0]);
    h.include_prompts(first);
    h.include_prompts(first);
    h.include_prompts(first);
    assert!(hidden(&mut h));
    assert_revision(&mut h, 1);
    h.cx.read(|cx| assert!(!revision.read(cx).is_shown()));

    // Clicked, the first revision shows right of it, level with it.
    let play = h.bounds("tree-run".into());
    h.play();
    h.cx.read(|cx| assert!(revision.read(cx).is_shown()));
    assert_revision(&mut h, 1);
    let shown = h.bounds("tree-revision".into());
    assert_eq!(shown.left(), play.right() + unzoomed(REVISION_GAP));
    assert!((shown.center().y - play.center().y).abs() <= px(0.5));

    // Paused and played again, the layout is the revision's.
    h.play();
    h.play();
    assert!(h.running());
    assert_revision(&mut h, 1);

    // A change pauses the run, but makes no revision until it is played.
    h.include_prompts(&existing[1..2]);
    assert!(!h.running());
    assert_revision(&mut h, 1);
    h.include_prompts(&existing[2..3]);
    let actions = h.bounds("tree-level-1-actions".into()).center();
    h.click(actions, MouseButton::Left);
    h.keys("down down enter");
    assert_eq!(h.cx.read(|cx| tree.read(cx).levels(cx).len()), 4);
    assert_revision(&mut h, 1);
    h.play();
    assert_revision(&mut h, 2);

    // Changes undone before playing leave the layout the revision's.
    h.include_prompts(&existing[1..2]);
    h.include_prompts(&existing[1..2]);
    assert!(!h.running());
    h.play();
    assert_revision(&mut h, 2);

    // Any change to the layout counts: a row renamed, as on its Row
    // Settings page.
    let id = h.cx.read(|cx| tree.read(cx).levels(cx)[1].id);
    let levels = h.cx.read(|cx| tree.read(cx).levels(cx).len());
    tree.update_in(&mut h.cx, |tree, _, cx| {
        tree.rename_level(id, "Screening".into(), cx)
    });
    h.draw();
    assert_eq!(h.cx.read(|cx| tree.read(cx).levels(cx).len()), levels);
    assert!(!h.running());
    assert_revision(&mut h, 2);
    h.play();
    assert_revision(&mut h, 3);

    // The last data source switched off takes the last box under it away.
    // With nothing to run, the play button is a stop sign, and the revision
    // stays where it was.
    h.switch_on(&[0]);
    assert_revision(&mut h, 3);
    assert!(h.drawn("tree-run-stopped".into()));
    assert_eq!(h.bounds("tree-revision".into()).left(), shown.left());
}

#[gpui_kit::test]
fn a_change_to_the_layout_pauses_the_run(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let tree = h.tree();
    let classifiers = h.ai_classifiers();
    let existing = h.existing_prompts();
    h.switch_on(&[0]);
    h.include_prompts(&existing[..1]);
    h.play();
    assert!(h.running());

    // A box added pauses it: the play button, not the stop sign, is back.
    h.include_prompts(&existing[1..2]);
    assert!(!h.running());
    assert!(h.drawn("tree-run".into()));
    assert!(!h.drawn("tree-run-stopped".into()));

    // So does a row renamed, or a row inserted, though it has no boxes.
    h.play();
    let id = h.cx.read(|cx| tree.read(cx).levels(cx)[1].id);
    tree.update_in(&mut h.cx, |tree, _, cx| {
        tree.rename_level(id, "Screening".into(), cx)
    });
    h.draw();
    assert!(!h.running());
    h.play();
    tree.update_in(&mut h.cx, |tree, _, cx| tree.insert_level_below(1, cx));
    h.draw();
    assert!(!h.running());
    assert!(h.drawn("tree-run".into()));

    // So does a branch made.
    h.play();
    tree.update_in(&mut h.cx, |tree, _, cx| tree.branch_from_here(id, cx));
    h.draw();
    assert!(!h.running());
    assert!(h.drawn("tree-run".into()));

    // What isn't the layout leaves it running: a prompt group opened, a
    // prompt shown whole.
    h.play();
    h.cx.update(|_, cx| {
        classifiers.update(cx, |classifiers, cx| {
            let id = classifiers.prompts()[existing[0]].id.clone();
            classifiers.toggle_group(PromptGroup::Covidence, cx);
            classifiers.toggle_expanded(&id, cx);
        })
    });
    h.draw();
    assert!(h.running());

    // In the TOML beside it, an edit that leaves the layout as it is, such
    // as spacing, leaves it running too; one that changes it pauses it.
    let right = h.toml_beside_tree();
    assert!(h.running());
    let text = h.toml_text(&right);
    h.replace_toml(&text.replace("\n", "\n "));
    assert!(h.running());
    h.replace_toml(&text.replace("Screening", "Screened"));
    assert!(!h.running());
    assert_eq!(
        h.cx.read(|cx| tree.read(cx).tree(cx).row(id).unwrap().name.to_string()),
        "Screened"
    );
    assert!(h.drawn("tree-run".into()));
}
