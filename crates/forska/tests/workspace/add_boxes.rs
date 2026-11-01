//! The 🔬 page's add boxes and the pages they open.

use super::*;

#[gpui_kit::test]
fn the_tree_page_shows_an_add_box_on_each_level(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);

    // Three empty levels: data sources, AI Classifiers, Analysis or transformation.
    let tree = h.tree();
    let levels: Vec<_> = h.cx.read(|cx| {
        let levels = tree.read(cx).levels(cx);
        levels
            .iter()
            .map(|level| (level.kind, level.inserted))
            .collect()
    });
    let kinds = [
        LevelKind::DataSources,
        LevelKind::AiClassifiers,
        LevelKind::AiAnalysis,
    ];
    assert_eq!(levels, kinds.map(|kind| (Some(kind), false)));
    assert_eq!(
        kinds.map(LevelKind::add_label),
        [
            "Add Data Source",
            "Add AI Classifier",
            "Add analysis or transformation"
        ]
    );
    // Once a level has boxes, the plus-minus button right of them both
    // adds and takes away.
    assert_eq!(
        kinds.map(LevelKind::edit_label),
        [
            "Add or remove data sources",
            "Add or remove AI Classifiers",
            "Add or remove analyses or transformations"
        ]
    );

    // Its row holds the add box and, to its right, the level's description
    // in a narrow wrapping column. The two are centred together across the
    // page, a gap below the tab bar.
    let content = h.content(&pane);
    let row = h.bounds("tree-level-0".into());
    let add = h.bounds("tree-level-0-add".into());
    assert!(!h.drawn("tree-level-3".into()));
    assert_eq!(add.size, size(unzoomed(NODE_WIDTH), unzoomed(NODE_HEIGHT)));
    assert_eq!(row.top(), content.top() + unzoomed(LEVELS_TOP));

    // In it, the plus above the label, both centred.
    let icon = h.bounds("tree-level-0-add-icon".into());
    let label = h.bounds("tree-level-0-add-label".into());
    assert!(icon.bottom() <= label.top());
    assert!(add.top() < icon.top() && label.bottom() < add.bottom());
    for part in [icon, label] {
        assert!((part.center().x - add.center().x).abs() <= px(0.5));
    }
    assert!(icon.size.width >= px(28.), "a big plus: {icon:?}");

    // On every level: the description starts a gap right of the box and
    // wraps onto several lines; box and description are centred on each
    // other vertically, and together across the page. The rows are a level
    // gap apart, and their boxes line up.
    let mut above: Option<Bounds<Pixels>> = None;
    for ix in 0..3 {
        let row = h.bounds(format!("tree-level-{ix}"));
        let group = h.bounds(format!("tree-level-{ix}-content"));
        let next = h.bounds(format!("tree-level-{ix}-add"));
        let description = h.bounds(format!("tree-level-{ix}-description"));
        assert_eq!(next.size, add.size);
        assert_eq!(next.left(), add.left());
        assert_eq!(description.left(), next.right() + unzoomed(DESCRIPTION_GAP));
        assert_eq!(description.size.width, unzoomed(DESCRIPTION_WIDTH));
        if ix == 0 {
            // The data-sources text is long enough to wrap.
            assert!(
                description.size.height >= px(28.),
                "wrapped: {description:?}"
            );
        }
        assert!((description.center().y - next.center().y).abs() <= px(0.5));
        assert_eq!(
            (group.left(), group.right()),
            (next.left(), description.right())
        );
        assert!((group.center().x - content.center().x).abs() <= px(0.5));
        if let Some(above) = above {
            assert_eq!(row.top() - above.bottom(), unzoomed(LEVEL_GAP));
        }
        above = Some(row);
    }
}

#[gpui_kit::test]
fn a_description_that_doesnt_fit_beside_its_add_box_is_hidden(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let window = px(1200.);
    let chrome = window - h.bounds("tree-level-0".into()).size.width;
    // The narrowest page the add box, the gap and the description fit on,
    // clear of the column of controls at either end.
    let controls =
        unzoomed(ROW_CONTROLS_INSET) + unzoomed(ROW_CONTROL_SIZE) + unzoomed(ROW_CONTROL_GAP);
    let fits = unzoomed(NODE_WIDTH)
        + unzoomed(DESCRIPTION_GAP)
        + unzoomed(DESCRIPTION_WIDTH)
        + controls * 2.;
    assert!(description_fits(fits, UI_FONT_SIZE));
    assert!(!description_fits(fits - px(1.), UI_FONT_SIZE));
    let resize = |h: &mut Harness, page: Pixels| {
        h.cx.simulate_resize(size(page + chrome, px(800.)));
        h.draw();
        assert_eq!(h.bounds("tree-level-0".into()).size.width, page);
    };

    // Just wide enough: each description shows, ending a control gap short
    // of its row's "…" button.
    resize(&mut h, fits);
    for ix in 0..3 {
        let description = h.bounds(format!("tree-level-{ix}-description"));
        let actions = h.bounds(format!("tree-level-{ix}-actions"));
        assert!(
            (actions.left() - description.right() - unzoomed(ROW_CONTROL_GAP)).abs() <= px(0.5),
            "{description:?} {actions:?}"
        );
    }

    // A pixel narrower, none does, and each add box is centred alone on
    // its row, which keeps a box's height.
    resize(&mut h, fits - px(1.));
    for ix in 0..3 {
        assert!(!h.drawn(format!("tree-level-{ix}-description")));
        let row = h.bounds(format!("tree-level-{ix}"));
        let add = h.bounds(format!("tree-level-{ix}-add"));
        assert!((add.center().x - row.center().x).abs() <= px(0.5));
        assert_eq!(row.size.height, unzoomed(NODE_HEIGHT));
    }

    // Nor while editing rows, where its place would otherwise be kept.
    let button = h.bounds("tree-edit-rows".into()).center();
    h.click(button, MouseButton::Left);
    let row = h.bounds("tree-level-0".into());
    let add = h.bounds("tree-level-0-add".into());
    assert!((add.center().x - row.center().x).abs() <= px(0.5));
    h.click(button, MouseButton::Left);

    // Wider again, they are back.
    resize(&mut h, fits + px(100.));
    for ix in 0..3 {
        assert!(h.drawn(format!("tree-level-{ix}-description")));
    }
}

#[gpui_kit::test]
fn each_add_box_emits_its_level_event(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let (events, _subscription) = h.tree_events();
    for ix in [2, 0, 1] {
        // Each click opens a page, so go back to the 🔬 tab first.
        h.click(tab, MouseButton::Left);
        let add = h.bounds(format!("tree-level-{ix}-add")).center();
        h.click(add, MouseButton::Left);
    }
    assert_eq!(
        *events.borrow(),
        [
            TreeEvent::AddAiAnalysis,
            TreeEvent::AddDataSource,
            TreeEvent::AddAiClassifier,
        ]
    );
}

#[gpui_kit::test]
fn each_add_box_opens_its_page_or_shows_the_open_one(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A", "B"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let (events, _subscription) = h.tree_events();

    // A click emits the level's event and opens its page, titled as the
    // box without "Add", after the active tab. The page is active and
    // focused; it has no content.
    let add = h.bounds("tree-level-0-add".into()).center();
    h.click(add, MouseButton::Left);
    assert_eq!(*events.borrow(), [TreeEvent::AddDataSource]);
    assert_eq!(
        h.labels(&pane),
        strings(&[TREE_TITLE, "Data Source", "A", "B"])
    );
    assert_eq!(h.active_label(&pane).as_deref(), Some("Data Source"));
    assert_eq!(h.panes(), vec![pane.clone()]);
    assert!(h.pane_focused(&pane));

    // Each box opens its own page.
    for (ix, title) in [(1, "AI Classifier"), (2, "Analysis or transformation")] {
        h.click(tab, MouseButton::Left);
        let add = h.bounds(format!("tree-level-{ix}-add")).center();
        h.click(add, MouseButton::Left);
        assert_eq!(h.active_label(&pane).as_deref(), Some(title));
    }
    assert_eq!(
        h.labels(&pane),
        strings(&[
            TREE_TITLE,
            "Analysis or transformation",
            "AI Classifier",
            "Data Source",
            "A",
            "B"
        ])
    );

    // A box whose page is open shows it rather than opening another.
    h.click(tab, MouseButton::Left);
    h.click(add, MouseButton::Left);
    assert_eq!(h.labels(&pane).len(), 6);
    assert_eq!(h.active_label(&pane).as_deref(), Some("Data Source"));
    assert!(h.pane_focused(&pane));

    // Focused, the box takes enter and space too. A press on it focuses it
    // without a click when the mouse comes up elsewhere.
    h.keys("cmd-w");
    h.click(tab, MouseButton::Left);
    let content = h.content(&pane);
    let elsewhere = point(content.center().x, content.bottom() - px(40.));
    h.press(add, MouseButton::Left, 1);
    h.release(elsewhere, MouseButton::Left, 1);
    assert_eq!(h.active_label(&pane).as_deref(), Some(TREE_TITLE));
    h.tap("enter");
    assert_eq!(h.active_label(&pane).as_deref(), Some("Data Source"));
    assert_eq!(h.labels(&pane).len(), 6);
    assert_eq!(events.borrow().len(), 5);
}

#[gpui_kit::test]
fn an_add_box_shows_its_page_in_the_pane_that_has_it(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let first = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let add = h.bounds("tree-level-1-add".into()).center();
    h.click(add, MouseButton::Left);
    assert_eq!(h.active_label(&first).as_deref(), Some("AI Classifier"));

    // Move the page to a pane of its own, then go back to the 🔬 tab.
    h.cx.dispatch_action(SplitAndMoveRight);
    h.draw();
    let second = h.active_pane();
    assert_ne!(second, first);
    assert_eq!(h.labels(&second), strings(&["AI Classifier"]));
    h.click(tab, MouseButton::Left);
    assert!(h.pane_focused(&first));

    // The box shows the page there, focusing that pane, and opens no other.
    let add = h.bounds("tree-level-1-add".into()).center();
    h.click(add, MouseButton::Left);
    assert_eq!(h.labels(&first), strings(&[TREE_TITLE, "A"]));
    assert_eq!(h.active_pane(), second);
    assert!(h.pane_focused(&second));
}
