//! Pinned tabs, and the 🔬 tab, which is always pinned first.

use super::*;

#[gpui_kit::test]
fn pins_and_unpins_from_the_menu_and_the_keyboard(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx, &["A", "B", "C", "D"]);
    let pane = h.active_pane();

    // "Pin Tab" on an inactive tab moves it to the front, and the active tab
    // stays active. Close, Close Others, Close Left, Close Right, Close All,
    // Pin Tab.
    h.menu("C", 6);
    assert_eq!(h.labels(&pane), strings(&["C", "A", "B", "D"]));
    assert_eq!(h.pinned(&pane), 1);
    assert_eq!(h.active_label(&pane).as_deref(), Some("D"));

    // A pinned tab shows a pin where the close button would be.
    let c = h.tab("C").center();
    h.move_to(c, None);
    assert!(h.drawn("tab-unpin-C".into()));
    assert!(!h.drawn("tab-close-C".into()));

    // cmd-k shift-enter pins the active tab after the pinned ones.
    h.keys("cmd-k shift-enter");
    assert_eq!(h.labels(&pane), strings(&["C", "D", "A", "B"]));
    assert_eq!(h.pinned(&pane), 2);
    assert_eq!(h.active_label(&pane).as_deref(), Some("D"));

    // The pin unpins: the tab moves to the start of the unpinned ones.
    let unpin = h.bounds("tab-unpin-C".into()).center();
    h.click(unpin, MouseButton::Left);
    assert_eq!(h.labels(&pane), strings(&["D", "C", "A", "B"]));
    assert_eq!(h.pinned(&pane), 1);
    assert_eq!(h.active_label(&pane).as_deref(), Some("D"));
    assert!(h.drawn("tab-close-C".into()));

    // So do the toggle and "Unpin Tab", fifth in the first tab's menu, as
    // Close Left is disabled there.
    h.keys("cmd-k shift-enter");
    assert_eq!(h.pinned(&pane), 0);
    h.keys("cmd-k shift-enter");
    assert_eq!(h.pinned(&pane), 1);
    h.menu("D", 5);
    assert_eq!(h.pinned(&pane), 0);
    assert_eq!(h.labels(&pane), strings(&["D", "C", "A", "B"]));

    // UnpinAllTabs, which Zed doesn't bind, keeps the order.
    h.menu("A", 6);
    h.menu("B", 5);
    assert_eq!(h.labels(&pane), strings(&["A", "B", "D", "C"]));
    assert_eq!(h.pinned(&pane), 2);
    h.cx.dispatch_action(UnpinAllTabs);
    h.draw();
    assert_eq!(h.labels(&pane), strings(&["A", "B", "D", "C"]));
    assert_eq!(h.pinned(&pane), 0);
}

#[gpui_kit::test]
fn closing_leaves_pinned_tabs_open(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx, &["A", "B", "C", "D", "E"]);
    let pane = h.active_pane();
    h.keys("ctrl-1 cmd-k shift-enter ctrl-2 cmd-k shift-enter");
    assert_eq!(h.pinned(&pane), 2);

    // Zed's `close_pinned: false`: a middle click, Close Left, Close Right,
    // Close Others and Close All leave pinned tabs open.
    let a = h.tab("A").center();
    h.click(a, MouseButton::Middle);
    assert_eq!(h.labels(&pane).len(), 5);
    let d = h.tab("D").center();
    h.click(d, MouseButton::Left);
    h.keys("cmd-k e");
    assert_eq!(h.labels(&pane), strings(&["A", "B", "D", "E"]));
    h.keys("ctrl-1 cmd-k t");
    assert_eq!(h.labels(&pane), strings(&["A", "B"]));
    h.new_files(2);
    h.keys("alt-cmd-t");
    assert_eq!(h.labels(&pane), strings(&["A", "B", "New"]));
    h.new_files(1);
    h.keys("cmd-k w");
    assert_eq!(h.labels(&pane), strings(&["A", "B"]));

    // cmd-w on a pinned tab activates the first unpinned one instead, which
    // the next cmd-w closes.
    h.new_files(2);
    h.keys("ctrl-1 cmd-w");
    assert_eq!(h.labels(&pane), strings(&["A", "B", "New", "New"]));
    assert_eq!(h.cx.read(|cx| pane.read(cx).active_item_index()), 2);
    assert!(h.pane_focused(&pane));
    h.keys("cmd-w");
    assert_eq!(h.labels(&pane), strings(&["A", "B", "New"]));

    // The tab's own "Close" closes it, pinned or not, as in Zed.
    h.menu("B", 1);
    assert_eq!(h.labels(&pane), strings(&["A", "New"]));
    assert_eq!(h.pinned(&pane), 1);

    // Closing every item and pane keeps pinned tabs, and so their pane.
    h.keys("cmd-k cmd-w");
    assert_eq!(h.labels(&pane), strings(&["A"]));
    assert_eq!(h.panes(), vec![pane.clone()]);
}

#[gpui_kit::test]
fn cmd_w_on_a_pinned_tab_goes_to_an_unpinned_tab_in_another_pane(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx, &["A", "B"]);
    let first = h.active_pane();
    let content = h.content(&first);
    let from = h.tab("B").center();
    h.drag(from, point(content.right() - px(10.), content.center().y));
    let second = h.active_pane();
    assert_ne!(second, first);

    let a = h.tab("A").center();
    h.click(a, MouseButton::Left);
    h.keys("cmd-k shift-enter cmd-w");
    assert_eq!(h.labels(&first), strings(&["A"]));
    assert_eq!(h.active_pane(), second);
    assert!(h.pane_focused(&second));
}

#[gpui_kit::test]
fn drags_into_the_pinned_tabs_pin_and_out_unpin(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx, &["A", "B", "C", "D"]);
    let pane = h.active_pane();
    h.keys("ctrl-1 cmd-k shift-enter ctrl-2 cmd-k shift-enter");
    assert_eq!(h.pinned(&pane), 2);

    // Onto a pinned tab: pinned, in front of it.
    let (d, a) = (h.tab("D").center(), h.tab("A").center());
    h.drag(d, a);
    assert_eq!(h.labels(&pane), strings(&["D", "A", "B", "C"]));
    assert_eq!(h.pinned(&pane), 3);

    // A pinned tab onto an unpinned one: unpinned, after it.
    let (a, c) = (h.tab("A").center(), h.tab("C").center());
    h.drag(a, c);
    assert_eq!(h.labels(&pane), strings(&["D", "B", "C", "A"]));
    assert_eq!(h.pinned(&pane), 2);

    // Among the pinned tabs, a pinned tab stays pinned.
    let (d, b) = (h.tab("D").center(), h.tab("B").center());
    h.drag(d, b);
    assert_eq!(h.labels(&pane), strings(&["B", "D", "C", "A"]));
    assert_eq!(h.pinned(&pane), 2);

    // Onto the empty part of the tab bar: last, unpinned.
    let target = h.bounds(format!("pane-{}-tab-bar-drop-target", pane.entity_id()));
    let b = h.tab("B").center();
    h.drag(b, target.center());
    assert_eq!(h.labels(&pane), strings(&["D", "C", "A", "B"]));
    assert_eq!(h.pinned(&pane), 1);
}

#[gpui_kit::test]
fn pinned_tabs_move_between_panes_like_zeds(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx, &["A", "B", "C", "D"]);
    let first = h.active_pane();
    let content = h.content(&first);
    let from = h.tab("D").center();
    h.drag(from, point(content.right() - px(10.), content.center().y));
    let second = h.active_pane();
    let a = h.tab("A").center();
    h.click(a, MouseButton::Left);
    h.keys("cmd-k shift-enter ctrl-2 cmd-k shift-enter");
    assert_eq!(h.labels(&first), strings(&["A", "B", "C"]));
    assert_eq!(h.pinned(&first), 2);

    // A pinned tab dropped first in another pane stays pinned.
    let (a, d) = (h.tab("A").center(), h.tab("D").center());
    h.drag(a, d);
    assert_eq!(h.labels(&second), strings(&["A", "D"]));
    assert_eq!(h.pinned(&second), 1);
    assert_eq!(h.labels(&first), strings(&["B", "C"]));
    assert_eq!(h.pinned(&first), 1);

    // An unpinned tab dropped on a pinned tab there is pinned.
    let (c, a) = (h.tab("C").center(), h.tab("A").center());
    h.drag(c, a);
    assert_eq!(h.labels(&second), strings(&["C", "A", "D"]));
    assert_eq!(h.pinned(&second), 2);

    // A pinned tab dropped after another pane's pinned tabs is not.
    let target = h.bounds(format!("pane-{}-tab-bar-drop-target", second.entity_id()));
    let b = h.tab("B").center();
    h.drag(b, target.center());
    assert_eq!(h.panes(), vec![second.clone()]);
    assert_eq!(h.labels(&second), strings(&["C", "A", "D", "B"]));
    assert_eq!(h.pinned(&second), 2);

    // Dropped on an edge, a pinned tab is pinned in the new pane.
    let content = h.content(&second);
    let c = h.tab("C").center();
    h.drag(c, point(content.left() + px(10.), content.center().y));
    let third = h.active_pane();
    assert_eq!(h.labels(&third), strings(&["C"]));
    assert_eq!(h.pinned(&third), 1);
    assert_eq!(h.pinned(&second), 1);
}

#[gpui_kit::test]
fn the_tree_tab_never_closes(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A", "B", "C"]);
    let pane = h.active_pane();
    assert_eq!(h.labels(&pane), strings(&[TREE_TITLE, "A", "B", "C"]));
    assert_eq!(h.pinned(&pane), 1);
    assert_eq!(h.active_label(&pane).as_deref(), Some("C"));

    // Neither a close button nor a pin, hovered and active.
    let tree = h.tab(TREE_TITLE).center();
    h.click(tree, MouseButton::Left);
    assert_eq!(h.active_label(&pane).as_deref(), Some(TREE_TITLE));
    assert!(!h.drawn(format!("tab-close-{TREE_TITLE}")));
    assert!(!h.drawn(format!("tab-unpin-{TREE_TITLE}")));

    // cmd-w and a middle click do nothing.
    h.keys("cmd-w");
    h.click(tree, MouseButton::Middle);
    assert_eq!(h.labels(&pane), strings(&[TREE_TITLE, "A", "B", "C"]));
    assert_eq!(h.active_label(&pane).as_deref(), Some(TREE_TITLE));
    assert!(h.pane_focused(&pane));

    // Its menu's "Close", where the first down key lands, is disabled, and
    // the next is "Close Others".
    h.menu(TREE_TITLE, 1);
    assert_eq!(h.labels(&pane), strings(&[TREE_TITLE, "A", "B", "C"]));
    h.cx.simulate_keystrokes("escape");
    h.menu(TREE_TITLE, 2);
    assert_eq!(h.labels(&pane), strings(&[TREE_TITLE]));

    // Close All leaves it, and so does closing every item and pane.
    h.new_files(2);
    h.keys("cmd-k w");
    assert_eq!(h.labels(&pane), strings(&[TREE_TITLE]));
    h.new_files(1);
    h.keys("cmd-k cmd-w");
    assert_eq!(h.labels(&pane), strings(&[TREE_TITLE]));
    assert_eq!(h.panes(), vec![pane.clone()]);

    // It can't be unpinned.
    h.keys("ctrl-1 cmd-k shift-enter");
    h.cx.dispatch_action(UnpinAllTabs);
    h.draw();
    assert_eq!(h.pinned(&pane), 1);
}

#[gpui_kit::test]
fn the_tree_tab_stays_first(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A", "B", "C"]);
    let pane = h.active_pane();

    // Pinned tabs go after it, and neither swaps with it.
    h.keys("cmd-k shift-enter");
    assert_eq!(h.labels(&pane), strings(&[TREE_TITLE, "C", "A", "B"]));
    assert_eq!(h.pinned(&pane), 2);
    h.keys("ctrl-shift-pageup");
    h.keys("ctrl-1 ctrl-shift-pagedown");
    assert_eq!(h.labels(&pane), strings(&[TREE_TITLE, "C", "A", "B"]));

    // It doesn't drag.
    let (tree, b) = (h.tab(TREE_TITLE).center(), h.tab("B").center());
    h.move_to(tree, None);
    h.press(tree, MouseButton::Left, 1);
    h.move_to(point(tree.x + px(40.), tree.y), Some(MouseButton::Left));
    h.move_to(b, Some(MouseButton::Left));
    assert!(!h.dragging());
    h.release(b, MouseButton::Left, 1);
    assert_eq!(h.labels(&pane), strings(&[TREE_TITLE, "C", "A", "B"]));

    // A tab dropped in front of it lands after it, pinned, as it was
    // dropped on a pinned tab.
    let (b, tree) = (h.tab("B").center(), h.tab(TREE_TITLE).center());
    h.drag(b, tree);
    assert_eq!(h.labels(&pane), strings(&[TREE_TITLE, "B", "C", "A"]));
    assert_eq!(h.pinned(&pane), 3);

    // So does one from another pane.
    let content = h.content(&pane);
    let a = h.tab("A").center();
    h.drag(a, point(content.right() - px(10.), content.center().y));
    assert_eq!(h.panes().len(), 2);
    let (a, tree) = (h.tab("A").center(), h.tab(TREE_TITLE).center());
    h.drag(a, tree);
    assert_eq!(h.panes(), vec![pane.clone()]);
    assert_eq!(h.labels(&pane), strings(&[TREE_TITLE, "A", "B", "C"]));
    assert_eq!(h.pinned(&pane), 4);
}

#[gpui_kit::test]
fn a_split_from_the_tree_tab_clones_it_pinned(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let first = h.active_pane();
    let tree = h.tab(TREE_TITLE).center();
    h.click(tree, MouseButton::Left);
    let original = h.tree();

    // cmd-k right clones it, as Zed clones the active item: the new pane
    // shows a pinned 🔬 tab, with its tab bar, on the same setup, focused.
    h.keys("cmd-k right");
    let (axis, panes) = h.root_split().expect("a split");
    assert_eq!(axis, Axis::Horizontal);
    assert_eq!(
        panes,
        vec![strings(&[TREE_TITLE, "A"]), strings(&[TREE_TITLE])]
    );
    let second = h.active_pane();
    assert_ne!(second, first);
    assert!(h.pane_focused(&second));
    assert_eq!(h.pinned(&second), 1);
    let clone = h.cx.read(|cx| {
        let item = second.read(cx).active_item().expect("the clone");
        assert!(!item.is_permanent(cx), "only the first 🔬 tab is permanent");
        item.to_any_view().downcast::<TreeItem>().expect("a 🔬 tab")
    });
    assert_ne!(clone, original);
    h.cx.read(|cx| {
        let (clone, original) = (clone.read(cx), original.read(cx));
        assert_eq!(clone.data_sources(), original.data_sources());
        assert_eq!(clone.ai_classifiers(), original.ai_classifiers());
    });
    // The rows are the project's: a row inserted on one page shows on both.
    original.update_in(&mut h.cx, |tree, _, cx| tree.insert_level_below(0, cx));
    h.cx.read(|cx| {
        assert_eq!(clone.read(cx).levels(cx).len(), 4);
        assert_eq!(clone.read(cx).levels(cx), original.read(cx).levels(cx));
    });
    original.update_in(&mut h.cx, |tree, _, cx| {
        let id = tree.levels(cx)[1].id;
        tree.remove_level(id, cx)
    });
    assert!(h.drawn(format!("pane-{}-split-button", second.entity_id())));

    // So does the split button's menu.
    h.click(tree, MouseButton::Left);
    let button = h
        .bounds(format!("pane-{}-split-button", first.entity_id()))
        .center();
    h.click(button, MouseButton::Left);
    h.keys("down enter");
    assert_eq!(h.panes().len(), 3);
    assert_eq!(h.labels(&first), strings(&[TREE_TITLE, "A"]));
    let third = h.active_pane();
    assert_eq!(h.labels(&third), strings(&[TREE_TITLE]));
    assert_eq!(h.pinned(&third), 1);
    assert!(h.pane_focused(&third));

    // Unlike the original, the clone unpins and closes, and its pane with
    // it.
    h.keys("cmd-k shift-enter");
    assert_eq!(h.pinned(&third), 0);
    h.keys("cmd-w");
    assert_eq!(h.panes().len(), 2);
    assert!(!h.panes().contains(&third));

    // Splitting to move it leaves it where it is and clones it too.
    h.click(tree, MouseButton::Left);
    h.cx.dispatch_action(SplitAndMoveRight);
    h.draw();
    assert_eq!(h.panes().len(), 3);
    assert_eq!(h.labels(&first), strings(&[TREE_TITLE, "A"]));
    let fourth = h.active_pane();
    assert_eq!(h.labels(&fourth), strings(&[TREE_TITLE]));
    assert_eq!(h.pinned(&fourth), 1);
}

#[gpui_kit::test]
fn pinned_tabs_stay_put_while_the_others_scroll(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A", "B", "C", "Untitled 4", "Untitled 5"]);
    let pane = h.active_pane();
    h.keys("ctrl-2 cmd-k shift-enter ctrl-0");
    assert_eq!(h.pinned(&pane), 2);
    let content = h.content(&pane);
    for _ in 0..12 {
        h.new_files(1);
    }
    let buttons = h.bounds(format!("pane-{}-tab-bar-buttons", pane.entity_id()));
    let active = h.tab("New");
    assert!(
        active.right() <= buttons.left(),
        "{active:?} vs {buttons:?}"
    );
    let (tree, a, b) = (h.tab(TREE_TITLE), h.tab("A"), h.tab("B"));
    assert_eq!(tree.left(), content.left());
    assert_eq!(a.left(), tree.right());
    assert!(b.right() <= a.right(), "B scrolled under the pinned tabs");
}
