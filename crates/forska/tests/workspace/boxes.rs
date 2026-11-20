//! The 🔬 page's boxes and the arrows between them, the edit rows button and the insert button.

use std::collections::BTreeSet;

use super::*;

#[gpui_kit::test]
fn the_sources_that_are_on_fill_the_data_sources_level(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let empty = h.bounds("tree-level-0".into());

    // Two sources on, the later listed first: a box each, in the list's
    // order, in place of the add box and the description.
    h.switch_on(&[2, 0]);
    assert_eq!(h.sources_on(), ["Europe PMC preprints", "OpenAlex"]);
    assert!(!h.drawn("tree-level-0-add".into()));
    assert!(!h.drawn("tree-level-0-description".into()));
    assert!(!h.drawn("tree-level-0-node-2".into()));
    let row = h.bounds("tree-level-0".into());
    let group = h.bounds("tree-level-0-content".into());
    let plus = h.bounds("tree-level-0-add-button".into());
    let first = h.bounds("tree-level-0-node-0".into());
    let second = h.bounds("tree-level-0-node-1".into());
    assert_eq!(row.top(), empty.top());

    // The boxes are the add box's size, a gap apart, left of a small plus
    // button; all three centred on each other vertically, and together
    // across the page.
    assert_eq!(
        plus.size,
        size(unzoomed(ADD_BUTTON_SIZE), unzoomed(ADD_BUTTON_SIZE))
    );
    for node in [first, second] {
        assert_eq!(node.size, size(unzoomed(NODE_WIDTH), unzoomed(NODE_HEIGHT)));
        assert!((node.center().y - plus.center().y).abs() <= px(0.5));
    }
    assert_eq!(second.left(), first.right() + unzoomed(CHOSEN_GAP));
    assert_eq!(plus.left(), second.right() + unzoomed(CHOSEN_GAP));
    assert_eq!((group.left(), group.right()), (first.left(), plus.right()));
    let content = h.content(&pane);
    assert!((group.center().x - content.center().x).abs() <= px(0.5));

    // They span what the next level's add box and description do, so the
    // first box lines up with the add box below, and the plus ends where
    // the description does.
    let add = h.bounds("tree-level-1-add".into());
    let description = h.bounds("tree-level-1-description".into());
    assert_eq!(first.left(), add.left());
    assert_eq!(plus.right(), description.right());

    // A box's name sits inside it, over the line of its date range; its
    // remove button is centred on its top right corner.
    let label = h.bounds("tree-level-0-node-0-label".into());
    let line = h.bounds("tree-level-0-node-0-line".into());
    assert!(first.left() < label.left() && label.right() < first.right());
    assert!(first.top() < label.top() && label.bottom() <= line.top());
    assert!(line.bottom() < first.bottom());
    let remove = h.bounds("tree-level-0-node-0-remove".into());
    assert_eq!(
        remove.size,
        size(unzoomed(REMOVE_BUTTON_SIZE), unzoomed(REMOVE_BUTTON_SIZE))
    );
    assert_eq!(remove.center(), point(first.right(), first.top()));

    // The other levels keep their add boxes, a level gap below.
    let next = h.bounds("tree-level-1".into());
    assert_eq!(next.top(), row.bottom() + unzoomed(LEVEL_GAP));
    assert!(h.drawn("tree-level-1-add".into()));
    assert!(h.drawn("tree-level-1-description".into()));
}

#[gpui_kit::test]
fn boxes_that_dont_fit_stack_under_the_last_that_does(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    h.add_sources(12);
    let sources = h.data_sources();
    let total = h.cx.read(|cx| sources.read(cx).sources().len());
    let all: Vec<usize> = (0..total).collect();

    // All on: the boxes stay on one line with the plus, inside the row's
    // padding, as many as fit before the plus; one more wouldn't.
    h.switch_on(&all);
    let row = h.bounds("tree-level-0".into());
    let line = row.size.width - unzoomed(NODE_GAP) * 2.;
    let shown = boxes_shown(total, line, UI_FONT_SIZE);
    assert!(1 < shown && shown < total, "{shown} of {total} shown");
    let boxes: Vec<_> = (0..shown)
        .map(|n| h.bounds(format!("tree-level-0-node-{n}")))
        .collect();
    assert!(!h.drawn(format!("tree-level-0-node-{shown}")));
    let plus = h.bounds("tree-level-0-add-button".into());
    let last = boxes[shown - 1];
    for node in &boxes {
        assert_eq!(node.top(), boxes[0].top());
    }
    assert!((plus.center().y - last.center().y).abs() <= px(0.5));
    assert_eq!(plus.left(), last.right() + unzoomed(CHOSEN_GAP));
    assert!(row.left() + unzoomed(NODE_GAP) <= boxes[0].left());
    assert!(plus.right() <= row.right() - unzoomed(NODE_GAP));
    assert!(plus.right() - boxes[0].left() + unzoomed(NODE_WIDTH) + unzoomed(CHOSEN_GAP) > line);

    // The rest stack under the last box: one outline, a little narrower,
    // showing below it. Under its name it says how many more there are.
    let stack = h.bounds(format!("tree-level-0-node-{}-stack", shown - 1));
    assert_eq!(
        (stack.left(), stack.right()),
        (
            last.left() + unzoomed(STACK_INSET),
            last.right() - unzoomed(STACK_INSET)
        )
    );
    assert_eq!(
        (stack.top(), stack.bottom()),
        (
            last.top() + unzoomed(STACK_OFFSET),
            last.bottom() + unzoomed(STACK_OFFSET)
        )
    );
    let label = h.bounds(format!("tree-level-0-node-{}-label", shown - 1));
    let more = h.bounds(format!("tree-level-0-node-{}-more", shown - 1));
    assert!(label.bottom() <= more.top() && more.bottom() < last.bottom());
    assert!(last.left() < more.left() && more.right() < last.right());
    for n in 0..shown - 1 {
        assert!(!h.drawn(format!("tree-level-0-node-{n}-stack")));
        assert!(!h.drawn(format!("tree-level-0-node-{n}-more")));
    }
    assert_eq!(
        LevelKind::DataSources.more_label(2),
        "…and 2 additional data sources"
    );
    assert_eq!(
        LevelKind::AiClassifiers.more_label(1),
        "…and 1 additional classifier"
    );
    assert_eq!(
        LevelKind::AiClassifiers.more_label(3),
        "…and 3 additional classifiers"
    );

    // The row keeps a box's height, the stack showing into the gap below.
    assert_eq!(row.size.height, unzoomed(NODE_HEIGHT));
    assert_eq!(
        h.bounds("tree-level-1".into()).top(),
        row.bottom() + unzoomed(LEVEL_GAP)
    );

    // With all but one more off, the last box stands for that one; with
    // that one off too, they all fit and nothing stacks.
    h.switch_on(&all[shown + 1..]);
    assert_eq!(h.sources_on().len(), shown + 1);
    assert!(h.drawn(format!("tree-level-0-node-{}-stack", shown - 1)));
    assert!(!h.drawn(format!("tree-level-0-node-{shown}")));
    h.switch_on(&all[shown..shown + 1]);
    assert!(h.drawn(format!("tree-level-0-node-{}", shown - 1)));
    assert!(!h.drawn(format!("tree-level-0-node-{}-stack", shown - 1)));
    assert!(!h.drawn(format!("tree-level-0-node-{}-more", shown - 1)));

    // A narrower window shows fewer, down to one box and the plus, which
    // never wraps under it.
    h.switch_on(&all[shown..]);
    for width in [px(900.), px(560.)] {
        h.cx.simulate_resize(size(width, px(800.)));
        h.draw();
        let row = h.bounds("tree-level-0".into());
        let fewer = boxes_shown(
            total,
            row.size.width - unzoomed(NODE_GAP) * 2.,
            UI_FONT_SIZE,
        );
        assert!(fewer < shown, "{fewer} of {total} at {width:?}");
        assert!(h.drawn(format!("tree-level-0-node-{}-stack", fewer - 1)));
        assert!(!h.drawn(format!("tree-level-0-node-{fewer}")));
        let last = h.bounds(format!("tree-level-0-node-{}", fewer - 1));
        let plus = h.bounds("tree-level-0-add-button".into());
        assert_eq!(plus.left(), last.right() + unzoomed(CHOSEN_GAP));
        assert!((plus.center().y - last.center().y).abs() <= px(0.5));
    }
    assert_eq!(boxes_shown(total, px(100.), UI_FONT_SIZE), 1);
}

#[gpui_kit::test]
fn a_long_source_name_wraps_onto_at_most_three_lines(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);

    // A short name, "OpenAlex", beside one far too long for its box.
    let sources = h.data_sources();
    let long = DataSource {
        name: Some(
            "Long-term outcomes after paediatric cardiac surgery: a systematic review of \
             cohort studies, randomised trials and registry data from 1990 to today"
                .into(),
        ),
        route: "imported-file:long-term-outcomes.ris".into(),
        date_range: None,
    };
    h.cx.update(|_, cx| sources.update(cx, |sources, cx| sources.add(long, cx)));
    let total = h.cx.read(|cx| sources.read(cx).sources().len());
    h.switch_on(&[2, total - 1]);
    assert_eq!(h.sources_on()[0], "OpenAlex");
    let line = h.bounds("tree-level-0-node-0-label".into()).size.height;

    // The long one stops at three lines, inside its box, and stays centred.
    let node = h.bounds("tree-level-0-node-1".into());
    let label = h.bounds("tree-level-0-node-1-label".into());
    assert_eq!(label.size.height, line * NODE_NAME_LINES as f32);
    assert!(node.top() < label.top() && label.bottom() < node.bottom());
    assert!(node.left() < label.left() && label.right() < node.right());
    assert!((label.center().y - node.center().y).abs() <= px(0.5));
}

#[gpui_kit::test]
fn a_source_box_remove_button_switches_the_source_off(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);

    // Switch the two Europe PMC sources on on the Data Source page, and go
    // back to the 🔬 tab.
    let add = h.bounds("tree-level-0-add".into()).center();
    h.click(add, MouseButton::Left);
    for ix in [0, 1] {
        let row = h.bounds(format!("data-source-{ix}")).center();
        h.click(row, MouseButton::Left);
    }
    h.click(tab, MouseButton::Left);
    assert_eq!(h.active_label(&pane).as_deref(), Some(TREE_TITLE));
    assert!(h.drawn("tree-level-0-node-1".into()));

    // The first box's remove button switches its source off: the box goes,
    // and the second takes its place.
    let first = h.bounds("tree-level-0-node-0".into());
    h.move_to(first.center(), None);
    let remove = h.bounds("tree-level-0-node-0-remove".into()).center();
    h.click(remove, MouseButton::Left);
    assert_eq!(h.sources_on(), ["Europe PMC PubMed Mirror"]);
    assert!(!h.drawn("tree-level-0-node-1".into()));
    assert_eq!(h.bounds("tree-level-0-node-0".into()).size, first.size);

    // The plus button shows the Data Source page, where the source is off.
    let (events, _subscription) = h.tree_events();
    let plus = h.bounds("tree-level-0-add-button".into()).center();
    h.click(plus, MouseButton::Left);
    assert_eq!(*events.borrow(), [TreeEvent::AddDataSource]);
    assert_eq!(h.active_label(&pane).as_deref(), Some("Data Source"));
    assert_eq!(h.labels(&pane), strings(&[TREE_TITLE, "Data Source", "A"]));
    let off = h.bounds("data-source-0-thumb".into());
    let on = h.bounds("data-source-1-thumb".into());
    assert!(off.left() < on.left(), "off, then on: {off:?}, {on:?}");

    // Removing the last box brings back the add box and the description.
    h.click(tab, MouseButton::Left);
    let remove = h.bounds("tree-level-0-node-0-remove".into()).center();
    h.click(remove, MouseButton::Left);
    assert!(h.sources_on().is_empty());
    assert!(h.drawn("tree-level-0-add".into()));
    assert!(h.drawn("tree-level-0-description".into()));
    assert!(!h.drawn("tree-level-0-add-button".into()));
    assert!(!h.drawn("tree-level-0-node-0".into()));
}

#[gpui_kit::test]
fn the_included_prompts_fill_the_ai_classifiers_level(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let classifier_row = h.classifiers_row();
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let empty = h.bounds("tree-level-1".into());

    // Two prompts included, a prompt for systematic reviews first: a box each,
    // in the page's order, existing prompts first, in place of the add box
    // and the description. A box is named by the prompt's heading, or
    // without one by its text's first line.
    let classifiers = h.ai_classifiers();
    let (existing, covidence, untitled) = h.cx.read(|cx| {
        let classifiers = classifiers.read(cx);
        let groups = classifiers.groups();
        let untitled = classifiers
            .prompts()
            .iter()
            .find(|prompt| prompt.heading.is_none())
            .map(|prompt| prompt.title().to_string());
        (groups[0].1[0].0, groups[1].1[0].0, untitled)
    });
    assert_eq!(untitled.as_deref(), Some("Screen for relevance"));
    h.include_prompts(&[covidence, existing]);
    let names = h.cx.read(|cx| {
        let classifiers = classifiers.read(cx);
        let prompts = classifiers.prompts();
        let names: Vec<_> = classifiers
            .included_prompts(classifier_row)
            .map(|prompt| prompt.title().to_string())
            .collect();
        assert_eq!(
            names,
            [prompts[existing].title(), prompts[covidence].title()]
        );
        names
    });
    assert_eq!(names[0], "Study Design Criteria");
    assert!(!h.drawn("tree-level-1-add".into()));
    assert!(!h.drawn("tree-level-1-description".into()));
    assert!(!h.drawn("tree-level-1-node-2".into()));
    assert_eq!(h.bounds("tree-level-1".into()).top(), empty.top());

    // Laid out as the data sources' boxes are: the add box's size, and with
    // two, the first lines up with the add box below and the plus ends
    // where its description does. The data-sources level keeps its add box.
    let first = h.bounds("tree-level-1-node-0".into());
    let second = h.bounds("tree-level-1-node-1".into());
    let plus = h.bounds("tree-level-1-add-button".into());
    assert_eq!(
        first.size,
        size(unzoomed(NODE_WIDTH), unzoomed(NODE_HEIGHT))
    );
    assert_eq!(second.left(), first.right() + unzoomed(CHOSEN_GAP));
    assert_eq!(plus.left(), second.right() + unzoomed(CHOSEN_GAP));
    let add = h.bounds("tree-level-2-add".into());
    let description = h.bounds("tree-level-2-description".into());
    assert_eq!(first.left(), add.left());
    assert_eq!(plus.right(), description.right());
    assert!(h.drawn("tree-level-0-add".into()));

    // The plus button shows the AI Classifier page.
    let plus = plus.center();
    h.click(plus, MouseButton::Left);
    assert_eq!(h.active_label(&pane).as_deref(), Some("AI Classifier"));
    assert_eq!(
        h.labels(&pane),
        strings(&[TREE_TITLE, "AI Classifier", "A"])
    );

    // A box's remove button leaves its prompt out on the page too; the last
    // one's brings back the add box and the description.
    h.click(tab, MouseButton::Left);
    h.move_to(first.center(), None);
    let remove = h.bounds("tree-level-1-node-0-remove".into()).center();
    h.click(remove, MouseButton::Left);
    let id = |ix: usize, h: &mut Harness| {
        h.cx.read(|cx| classifiers.read(cx).prompts()[ix].id.clone())
    };
    let (existing_id, covidence_id) = (id(existing, &mut h), id(covidence, &mut h));
    assert!(!h.cx.read(|cx| {
        classifiers
            .read(cx)
            .is_included(classifier_row, &existing_id)
    }));
    assert!(h.cx.read(|cx| {
        classifiers
            .read(cx)
            .is_included(classifier_row, &covidence_id)
    }));
    assert!(!h.drawn("tree-level-1-node-1".into()));
    let remove = h.bounds("tree-level-1-node-0-remove".into()).center();
    h.click(remove, MouseButton::Left);
    assert_eq!(
        h.cx.read(|cx| classifiers.read(cx).included_count(classifier_row)),
        0
    );
    assert!(h.drawn("tree-level-1-add".into()));
    assert!(h.drawn("tree-level-1-description".into()));
    assert!(!h.drawn("tree-level-1-add-button".into()));
}

#[gpui_kit::test]
fn arrows_run_from_each_source_to_each_filter(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let edges = |h: &mut Harness| {
        let tree = h.tree();
        h.cx.read(|cx| tree.read(cx).edges())
    };
    // Each arrow runs from the middle of its source box's bottom, or of its
    // stack's, to the middle of its classifier box's top, through where the
    // arrows run together between the rows.
    let check = |h: &mut Harness, pairs: &[(usize, usize)]| {
        let edges = edges(h);
        let drawn: Vec<_> = edges
            .iter()
            .map(|edge| (edge.from_box, edge.to_box))
            .collect();
        assert_eq!(drawn, pairs);
        for edge in &edges {
            assert_eq!(edge.route, route(&edges, edge));
            assert_eq!(edge.row, 0);
            let source = h.bounds(format!("tree-level-0-node-{}", edge.from_box));
            let classifier = h.bounds(format!("tree-level-1-node-{}", edge.to_box));
            let bottom = if h.drawn(format!("tree-level-0-node-{}-stack", edge.from_box)) {
                source.bottom() + unzoomed(STACK_OFFSET)
            } else {
                source.bottom()
            };
            assert_eq!(edge.from, point(source.center().x, bottom));
            assert_eq!(edge.to, point(classifier.center().x, classifier.top()));
        }
    };

    // Sources with no classifier have nowhere to go.
    h.switch_on(&[0, 1, 2]);
    check(&mut h, &[]);

    // Three sources and two classifiers: each source to both classifiers, by
    // source, then by classifier, all running together between the rows.
    let classifiers = h.ai_classifiers();
    let existing: Vec<usize> = h.cx.read(|cx| {
        let classifiers = classifiers.read(cx);
        classifiers.groups()[0]
            .1
            .iter()
            .map(|(ix, _)| *ix)
            .collect()
    });
    h.include_prompts(&existing[..2]);
    check(&mut h, &[(0, 0), (0, 1), (1, 0), (1, 1), (2, 0), (2, 1)]);

    // One classifier: each source runs a little way straight down, curves
    // into it, and they run together down a stem into its arrowhead.
    h.include_prompts(&existing[1..2]);
    check(&mut h, &[(0, 0), (1, 0), (2, 0)]);
    let base = |edge: &Edge| edge.to.y - unzoomed(ARROW_LENGTH);
    for edge in edges(&mut h) {
        let Route::Curve { start, end, .. } = edge.route else {
            panic!("a curve: {edge:?}");
        };
        assert_eq!(
            start,
            point(edge.from.x, edge.from.y + unzoomed(CURVE_LEAD))
        );
        assert_eq!(end, point(edge.to.x, base(&edge) - unzoomed(FAN_STEM)));
    }

    // One source and three classifiers: they run together down a stem out
    // of it, and curve out to all three.
    h.include_prompts(&existing[1..3]);
    h.switch_on(&[1, 2]);
    check(&mut h, &[(0, 0), (0, 1), (0, 2)]);
    for edge in edges(&mut h) {
        let Route::Curve { start, end, .. } = edge.route else {
            panic!("a curve: {edge:?}");
        };
        assert_eq!(start, point(edge.from.x, edge.from.y + unzoomed(FAN_STEM)));
        assert_eq!(end, point(edge.to.x, base(&edge)));
    }

    // No classifiers left, no arrows.
    h.include_prompts(&existing[..3]);
    check(&mut h, &[]);

    // All sources on and one classifier: an arrow from each box shown, the last
    // leaving from the bottom of the stack it stands for.
    h.include_prompts(&existing[..1]);
    h.add_sources(12);
    let sources = h.data_sources();
    let total = h.cx.read(|cx| sources.read(cx).sources().len());
    let off: Vec<usize> = (1..total).collect();
    h.switch_on(&off);
    assert_eq!(h.sources_on().len(), total);
    let shown = boxes_shown(
        total,
        h.bounds("tree-level-0".into()).size.width - unzoomed(NODE_GAP) * 2.,
        UI_FONT_SIZE,
    );
    assert!(shown < total);
    assert!(h.drawn(format!("tree-level-0-node-{}-stack", shown - 1)));
    let pairs: Vec<_> = (0..shown).map(|source| (source, 0)).collect();
    check(&mut h, &pairs);

    // Arrows run from one row to the next only: none across a row inserted
    // between the sources and the classifiers, back once it is removed.
    let actions = h.bounds("tree-level-0-actions".into()).center();
    h.click(actions, MouseButton::Left);
    h.keys("down down enter");
    check(&mut h, &[]);
    let edit = h.bounds("tree-edit-rows".into()).center();
    h.click(edit, MouseButton::Left);
    let remove = h.bounds("tree-level-1-remove-row".into()).center();
    h.click(remove, MouseButton::Left);
    h.click(edit, MouseButton::Left);
    check(&mut h, &pairs);
}

#[gpui_kit::test]
fn arrows_run_from_each_row_with_boxes_to_the_next(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let tree = h.tree();
    let classifiers = h.ai_classifiers();
    let existing: Vec<usize> = h.cx.read(|cx| {
        let classifiers = classifiers.read(cx);
        classifiers.groups()[0]
            .1
            .iter()
            .map(|(ix, _)| *ix)
            .collect()
    });
    // Each arrow runs from the middle of a box's bottom to the middle of the
    // top of a box on the row under it, through where the arrows between
    // the two rows run together.
    let check = |h: &mut Harness, arrows: &[(usize, usize, usize)]| {
        let edges = h.cx.read(|cx| tree.read(cx).edges());
        let drawn: Vec<_> = edges
            .iter()
            .map(|edge| (edge.row, edge.from_box, edge.to_box))
            .collect();
        assert_eq!(drawn, arrows);
        for edge in &edges {
            assert_eq!(edge.route, route(&edges, edge));
            let row = edge.row;
            let from = h.bounds(format!("tree-level-{row}-node-{}", edge.from_box));
            let to = h.bounds(format!("tree-level-{}-node-{}", row + 1, edge.to_box));
            assert_eq!(edge.from, point(from.center().x, from.bottom()));
            assert_eq!(edge.to, point(to.center().x, to.top()));
        }
    };
    // A row inserted at `ix`, made an AI Classifier that includes the prompt at
    // `prompt`.
    let classifier_row = |h: &mut Harness, ix: usize, prompt: usize| {
        tree.update_in(&mut h.cx, |tree, _, cx| {
            tree.insert_level_below(ix - 1, cx);
            let id = tree.levels(cx)[ix].id;
            tree.set_level_kind(id, LevelKind::AiClassifiers, cx);
            id
        });
        let id = h.cx.read(|cx| tree.read(cx).levels(cx)[ix].id);
        h.cx.update(|_, cx| {
            classifiers.update(cx, |classifiers, cx| {
                let prompt = classifiers.prompts()[prompt].id.clone();
                classifiers.include(id, &prompt, cx)
            })
        });
        h.draw();
        id
    };

    // Two sources and two classifiers: each source to both classifiers.
    h.switch_on(&[0, 2]);
    h.include_prompts(&existing[..2]);
    check(&mut h, &[(0, 0, 0), (0, 0, 1), (0, 1, 0), (0, 1, 1)]);

    // A second AI Classifier row under the first, with one prompt: each of the
    // first row's classifiers to it too.
    let second = classifier_row(&mut h, 2, existing[2]);
    check(
        &mut h,
        &[
            (0, 0, 0),
            (0, 0, 1),
            (0, 1, 0),
            (0, 1, 1),
            (1, 0, 0),
            (1, 1, 0),
        ],
    );

    // A third, with one prompt, between the sources and the first: the
    // sources run to it, and it to the first.
    classifier_row(&mut h, 1, existing[3]);
    check(
        &mut h,
        &[
            (0, 0, 0),
            (0, 1, 0),
            (1, 0, 0),
            (1, 0, 1),
            (2, 0, 0),
            (2, 1, 0),
        ],
    );

    // A row with no boxes between two leaves no arrow across it.
    tree.update_in(&mut h.cx, |tree, _, cx| tree.insert_level_below(2, cx));
    h.draw();
    check(&mut h, &[(0, 0, 0), (0, 1, 0), (1, 0, 0), (1, 0, 1)]);

    // Nor does one whose boxes are all taken out: the second classifier row's
    // only prompt left out, the arrows into it go.
    tree.update_in(&mut h.cx, |tree, _, cx| {
        let id = tree.levels(cx)[3].id;
        tree.remove_level(id, cx)
    });
    h.cx.update(|_, cx| {
        classifiers.update(cx, |classifiers, cx| {
            let prompt = classifiers.prompts()[existing[2]].id.clone();
            classifiers.exclude(second, &prompt, cx)
        })
    });
    h.draw();
    check(&mut h, &[(0, 0, 0), (0, 1, 0), (1, 0, 0), (1, 0, 1)]);
}

#[gpui_kit::test]
fn the_edit_rows_button_swaps_the_arrows_and_plus_buttons_for_row_controls(
    cx: &mut TestAppContext,
) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    h.switch_on(&[0, 1, 2]);
    let classifiers = h.ai_classifiers();
    let existing: Vec<usize> = h.cx.read(|cx| {
        let classifiers = classifiers.read(cx);
        classifiers.groups()[0]
            .1
            .iter()
            .map(|(ix, _)| *ix)
            .collect()
    });
    h.include_prompts(&existing[..2]);
    let tree = h.tree();
    let editing = |h: &mut Harness| h.cx.read(|cx| tree.read(cx).is_editing_rows());
    let edges = |h: &mut Harness| h.cx.read(|cx| tree.read(cx).edges().len());
    let boxes = [
        "tree-level-0-node-0",
        "tree-level-0-node-2",
        "tree-level-1-node-1",
        "tree-level-2-add",
    ];
    let before: Vec<_> = boxes.iter().map(|b| h.bounds(b.to_string())).collect();
    assert!(!editing(&mut h));
    assert_eq!(edges(&mut h), 6);
    for selector in [
        "tree-level-0-drag-handle",
        "tree-level-1-drag-handle",
        "tree-level-0-insert-below",
    ] {
        assert!(!h.drawn(selector.into()), "{selector}");
    }

    // The button sits in the page's top right corner, over the column of
    // remove buttons, in the space above the first row.
    let rows: Vec<_> = (0..3)
        .map(|ix| h.bounds(format!("tree-level-{ix}")))
        .collect();
    let page_top = rows[0].top() - unzoomed(LEVELS_TOP);
    let (column, edge) = control_columns(rows[0].right());
    let button = h.bounds("tree-edit-rows".into());
    assert_eq!(
        button.size,
        size(
            unzoomed(EDIT_ROWS_BUTTON_SIZE),
            unzoomed(EDIT_ROWS_BUTTON_SIZE)
        )
    );
    assert_eq!(
        button.center(),
        point(edge, page_top + unzoomed(TOP_BAR_HEIGHT) / 2.)
    );

    h.click(button.center(), MouseButton::Left);
    assert!(editing(&mut h));
    // No arrows, plus buttons or descriptions, and the boxes stay put.
    assert_eq!(edges(&mut h), 0);
    for selector in [
        "tree-level-0-add-button",
        "tree-level-1-add-button",
        "tree-level-2-description",
    ] {
        assert!(!h.drawn(selector.into()), "{selector}");
    }
    let after: Vec<_> = boxes.iter().map(|b| h.bounds(b.to_string())).collect();
    assert_eq!(after, before);
    // A handle on every row but the data sources', which stays first.
    assert!(!h.drawn("tree-level-0-drag-handle".into()));
    for ix in 1..3 {
        assert!(h.drawn(format!("tree-level-{ix}-drag-handle")));
    }
    // An insert button in each gap between rows, centred in it, and one
    // under the last row, as far under it.
    for ix in 0..3 {
        let insert = h.bounds(format!("tree-level-{ix}-insert-below"));
        assert_eq!(
            insert.size,
            size(unzoomed(ROW_CONTROL_SIZE), unzoomed(ROW_CONTROL_SIZE))
        );
        let gap = rows[ix].bottom() + unzoomed(LEVEL_GAP) / 2.;
        assert_eq!(insert.center(), point(column, gap));
        if ix < 2 {
            assert_eq!(rows[ix + 1].top() - rows[ix].bottom(), unzoomed(LEVEL_GAP));
        }
    }

    // Clicked again, the page is back as it was.
    h.click(button.center(), MouseButton::Left);
    assert!(!editing(&mut h));
    assert_eq!(edges(&mut h), 6);
    for selector in [
        "tree-level-0-add-button",
        "tree-level-1-add-button",
        "tree-level-2-description",
    ] {
        assert!(h.drawn(selector.into()), "{selector}");
    }
    for selector in [
        "tree-level-1-drag-handle",
        "tree-level-0-insert-below",
        "tree-level-1-insert-below",
        "tree-level-2-insert-below",
    ] {
        assert!(!h.drawn(selector.into()), "{selector}");
    }
}

#[gpui_kit::test]
fn an_insert_button_opens_a_row_offering_an_ai_classifier_or_ai_analysis(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    h.switch_on(&[0, 1, 2]);
    let classifiers = h.ai_classifiers();
    let existing: Vec<usize> = h.cx.read(|cx| {
        let classifiers = classifiers.read(cx);
        classifiers.groups()[0]
            .1
            .iter()
            .map(|(ix, _)| *ix)
            .collect()
    });
    h.include_prompts(&existing[..2]);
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
    let started = [
        (Some(LevelKind::DataSources), false),
        (Some(LevelKind::AiClassifiers), false),
        (Some(LevelKind::AiAnalysis), false),
    ];
    let button = h.bounds("tree-edit-rows".into()).center();
    h.click(button, MouseButton::Left);
    let classifier_boxes = h.bounds("tree-level-1-node-0".into());
    // Every row but the data sources' has a remove button, at the page's
    // edge, the rows the tree started with too.
    assert!(!h.drawn("tree-level-0-remove-row".into()));
    for ix in 1..3 {
        let row = h.bounds(format!("tree-level-{ix}"));
        let remove = h.bounds(format!("tree-level-{ix}-remove-row"));
        assert_eq!(
            remove.center(),
            point(control_columns(row.right()).1, row.center().y)
        );
    }

    // The insert button in the gap under the data sources inserts a row
    // there, with no kind yet.
    let insert = h.bounds("tree-level-0-insert-below".into()).center();
    h.click(insert, MouseButton::Left);
    assert_eq!(
        levels(&mut h),
        [started[0], (None, true), started[1], started[2]]
    );
    // The page keeps the focus as the button goes.
    let pane = h.active_pane();
    assert!(h.pane_focused(&pane));
    let rows: Vec<_> = (0..4)
        .map(|ix| h.bounds(format!("tree-level-{ix}")))
        .collect();
    let (column, edge) = control_columns(rows[0].right());
    // Its band spans the page, half a gap from the rows next to it, with
    // as much band above and below its boxes.
    assert_eq!(rows[1].left(), rows[0].left());
    assert_eq!(rows[1].right(), rows[0].right());
    assert_eq!(
        rows[1].top() - rows[0].bottom(),
        unzoomed(INSERTED_ROW_MARGIN)
    );
    assert_eq!(
        rows[2].top() - rows[1].bottom(),
        unzoomed(INSERTED_ROW_MARGIN)
    );
    assert_eq!(rows[3].top() - rows[2].bottom(), unzoomed(LEVEL_GAP));
    let classifier = h.bounds("tree-level-1-add-ai-classifier".into());
    let human = h.bounds("tree-level-1-add-human-classification".into());
    let analysis = h.bounds("tree-level-1-add-ai-analysis".into());
    for add in [classifier, human, analysis] {
        assert_eq!(add.size, size(unzoomed(NODE_WIDTH), unzoomed(NODE_HEIGHT)));
        assert_eq!(add.top() - rows[1].top(), unzoomed(INSERTED_ROW_MARGIN));
        assert_eq!(
            rows[1].bottom() - add.bottom(),
            unzoomed(INSERTED_ROW_MARGIN)
        );
    }
    // Its three add boxes stand as boxes do on a line, as far apart as the
    // AI Classifiers' boxes below it.
    let below = [0, 1].map(|n| h.bounds(format!("tree-level-2-node-{n}")));
    let step = below[1].left() - below[0].left();
    assert_eq!(human.left() - classifier.left(), step);
    assert_eq!(analysis.left() - human.left(), step);
    // Its handle stands where the insert button was, in the column of
    // handles, and its remove button right of it, at the page's edge.
    let handle = h.bounds("tree-level-1-drag-handle".into());
    assert_eq!(
        handle.size,
        size(unzoomed(ROW_CONTROL_SIZE), unzoomed(ROW_CONTROL_SIZE))
    );
    assert_eq!(handle.center(), point(column, rows[1].center().y));
    let remove = h.bounds("tree-level-1-remove-row".into());
    assert_eq!(
        remove.size,
        size(unzoomed(ROW_CONTROL_SIZE), unzoomed(ROW_CONTROL_SIZE))
    );
    assert_eq!(remove.center(), point(edge, rows[1].center().y));
    assert_eq!(remove.left() - handle.right(), unzoomed(ROW_CONTROL_GAP));
    // Insert buttons stand on its band's top and bottom edges, centred
    // between its boxes and those of the rows next to it.
    let above = h.bounds("tree-level-0-insert-below".into()).center();
    assert_eq!(above, point(column, rows[1].top()));
    let below = h.bounds("tree-level-1-insert-below".into()).center();
    assert_eq!(below, point(column, rows[1].bottom()));

    // One of them inserts another row next to it, half a gap from it, with
    // an insert button between the two.
    let above = h.bounds("tree-level-0-insert-below".into()).center();
    h.click(above, MouseButton::Left);
    assert_eq!(
        levels(&mut h),
        [
            started[0],
            (None, true),
            (None, true),
            started[1],
            started[2]
        ]
    );
    let (first, second) = (
        h.bounds("tree-level-1".into()),
        h.bounds("tree-level-2".into()),
    );
    assert_eq!(second.top() - first.bottom(), unzoomed(INSERTED_ROW_MARGIN));
    let between = h.bounds("tree-level-1-insert-below".into());
    assert_eq!(
        between.center(),
        point(column, (first.bottom() + second.top()) / 2.)
    );
    let remove_first = h.bounds("tree-level-1-remove-row".into()).center();
    h.click(remove_first, MouseButton::Left);
    assert_eq!(
        levels(&mut h),
        [started[0], (None, true), started[1], started[2]]
    );
    assert_eq!(h.bounds("tree-level-1".into()), rows[1]);
    // The AI Classifiers row has its handle in the same column, and its
    // remove button in the same column as the inserted row's.
    let classifiers_handle = h.bounds("tree-level-2-drag-handle".into());
    assert_eq!(classifiers_handle.center().x, column);
    let classifiers_remove = h.bounds("tree-level-2-remove-row".into());
    assert_eq!(classifiers_remove.center().x, remove.center().x);
    let below = h.bounds("tree-level-2-insert-below".into());
    assert_eq!(below.center().x, column);

    // Removed, the page is as it was.
    h.click(remove.center(), MouseButton::Left);
    assert_eq!(levels(&mut h), started);
    assert!(h.pane_focused(&pane));
    assert_eq!(h.bounds("tree-level-1-node-0".into()), classifier_boxes);
    assert!(h.drawn("tree-level-0-insert-below".into()));
    assert!(!h.drawn("tree-level-3".into()));
    assert!(!h.drawn("tree-level-0-drag-handle".into()));
}

/// How `edge`, one of `edges`, should run: through where the arrows from its
/// row run together, or else down a curve, after a [`FAN_STEM`] out of its
/// upper box if that is the row's only box and the lower row has more, else
/// a [`CURVE_LEAD`], and before a stem into its arrowhead if its lower box is
/// the only one and the upper row has more.
fn route(edges: &[Edge], edge: &Edge) -> Route {
    if let Some(junction) = junction(edges, edge.row) {
        return Route::Junction(junction);
    }
    let row: Vec<_> = edges.iter().filter(|other| other.row == edge.row).collect();
    let upper: BTreeSet<_> = row.iter().map(|other| other.from_box).collect();
    let lower: BTreeSet<_> = row.iter().map(|other| other.to_box).collect();
    let (stem, lead) = (unzoomed(FAN_STEM), unzoomed(CURVE_LEAD));
    let (fans, gathers) = (
        upper.len() == 1 && lower.len() > 1,
        lower.len() == 1 && upper.len() > 1,
    );
    let (out, into) = match (fans, gathers) {
        (true, _) => (stem.max(lead), px(0.)),
        (_, true) => (lead, stem),
        _ => (lead, px(0.)),
    };
    Route::Curve {
        start: point(edge.from.x, edge.from.y + out),
        end: point(edge.to.x, edge.to.y - unzoomed(ARROW_LENGTH) - into),
        fans,
        gathers,
    }
}

/// Where the arrows `edges` from the row at `row` should run together:
/// none where one of the rows has one box; else across, halfway from the
/// middle of their starts to that of their tips, and down,
/// [`JUNCTION_LENGTH`] about halfway from the lowest arrow's start to the
/// highest arrowhead's base.
fn junction(edges: &[Edge], row: usize) -> Option<Junction> {
    let edges: Vec<_> = edges.iter().filter(|edge| edge.row == row).collect();
    let upper: BTreeSet<_> = edges.iter().map(|edge| edge.from_box).collect();
    let lower: BTreeSet<_> = edges.iter().map(|edge| edge.to_box).collect();
    if upper.len() < 2 || lower.len() < 2 {
        return None;
    }
    let middle = |xs: Vec<Pixels>| (*xs.iter().min().unwrap() + *xs.iter().max().unwrap()) / 2.;
    let starts = middle(edges.iter().map(|edge| edge.from.x).collect());
    let tips = middle(edges.iter().map(|edge| edge.to.x).collect());
    let bottom = edges.iter().map(|edge| edge.from.y).max().unwrap();
    let base = edges.iter().map(|edge| edge.to.y).min().unwrap() - unzoomed(ARROW_LENGTH);
    let (middle, half) = ((bottom + base) / 2., unzoomed(JUNCTION_LENGTH) / 2.);
    Some(Junction {
        x: (starts + tips) / 2.,
        top: middle - half,
        bottom: middle + half,
    })
}
