//! Editing grouped rows: insert buttons on each side of the sets' edges, and
//! rows dragged into and out of groups.

use super::groups::{group_borders, outline};
use super::*;

/// Clicks the 🔬 page's button that turns editing rows on or off.
fn toggle_editing(h: &mut Harness) {
    let edit = h.bounds("tree-edit-rows".into()).center();
    h.click(edit, MouseButton::Left);
}

/// Clicks the insert button `selector`.
fn insert(h: &mut Harness, selector: &str) {
    let button = h.bounds(selector.into()).center();
    h.click(button, MouseButton::Left);
}

#[gpui_kit::test]
fn a_sets_edges_have_an_insert_button_on_each_side(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    row_menu(&mut h, 1, 4);
    assert_eq!(outline(&mut h), "G1: 1 {G2: 2 | G3: 4} 3");
    let [(3, before)] = group_borders(&mut h)[..] else {
        panic!("one border");
    };
    toggle_editing(&mut h);
    // Over the set's top edge, a button that adds to Group 1, and under it
    // one that adds to the tab; over its bottom edge one that adds to the
    // tab, and under it one that adds to Group 1, all in the column of
    // handles, the edges moved apart to make room for them.
    let [(3, border)] = group_borders(&mut h)[..] else {
        panic!("one border");
    };
    let buttons = [
        "tree-level-0-insert-below",
        "tree-level-0-insert-below-1",
        "tree-level-1-insert-below",
        "tree-level-1-insert-below-1",
    ]
    .map(|selector| h.bounds(selector.into()));
    let column = h.bounds("tree-level-1-drag-handle".into()).center().x;
    assert!(buttons.iter().all(|button| button.center().x == column));
    assert!(buttons[0].bottom() < border.top() && border.top() < buttons[1].top());
    assert!(buttons[2].bottom() < border.bottom() && border.bottom() < buttons[3].top());
    assert!(border.size.height > before.size.height);
    // Done editing, the set is as it was.
    toggle_editing(&mut h);
    assert_eq!(group_borders(&mut h), [(3, before)]);

    toggle_editing(&mut h);
    insert(&mut h, "tree-level-0-insert-below-1");
    assert_eq!(outline(&mut h), "G1: 1 {G2: 2 | G3: 5 4} 3");
    insert(&mut h, "tree-level-2-insert-below-1");
    assert_eq!(outline(&mut h), "G1: 1 {G2: 2 | G3: 5 4} 6 3");
    insert(&mut h, "tree-level-0-insert-below");
    assert_eq!(outline(&mut h), "G1: 1 7 {G2: 2 | G3: 5 4} 6 3");
}

#[gpui_kit::test]
fn under_the_last_row_a_button_goes_inside_and_outside_each_set_it_ends(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    // A set in a tab of a set, both ending on the last row.
    row_menu(&mut h, 1, 5);
    row_menu(&mut h, 2, 5);
    assert_eq!(outline(&mut h), "G1: 1 {G2: 2 3 | G3: 4 {G4: 5 | G5: 6}}");
    toggle_editing(&mut h);
    let [(3, outer), (5, inner)] = group_borders(&mut h)[..] else {
        panic!("two borders");
    };
    let buttons = [
        "tree-level-2-insert-below",
        "tree-level-2-insert-below-1",
        "tree-level-2-insert-below-2",
    ]
    .map(|selector| h.bounds(selector.into()));
    assert!(buttons[0].bottom() < inner.bottom() && inner.bottom() < buttons[1].top());
    assert!(buttons[1].bottom() < outer.bottom() && outer.bottom() < buttons[2].top());
    // Outside both, in Group 1, then inside the outer one, after the inner.
    insert(&mut h, "tree-level-2-insert-below-2");
    assert_eq!(outline(&mut h), "G1: 1 {G2: 2 3 | G3: 4 {G4: 5 | G5: 6}} 7");
    insert(&mut h, "tree-level-2-insert-below-1");
    assert_eq!(
        outline(&mut h),
        "G1: 1 {G2: 2 3 | G3: 4 {G4: 5 | G5: 6} 8} 7"
    );
}

#[gpui_kit::test]
fn a_dragged_row_goes_into_and_out_of_a_tab(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    row_menu(&mut h, 1, 4);
    toggle_editing(&mut h);
    // Every row but the data sources' has a handle: the one alone in its
    // tab and the last too.
    assert!(!h.drawn("tree-level-0-drag-handle".into()));
    assert!(h.drawn("tree-level-1-drag-handle".into()));
    assert!(h.drawn("tree-level-2-drag-handle".into()));
    insert(&mut h, "tree-level-2-insert-below");
    assert_eq!(outline(&mut h), "G1: 1 {G2: 2 | G3: 4} 3 5");
    let drag = |h: &mut Harness, ix: usize, to: Pixels| {
        let handle = h.bounds(format!("tree-level-{ix}-drag-handle")).center();
        h.drag(handle, point(handle.x, to));
    };

    // Up past the middle of the tab's row, the AI analysis row goes into the
    // tab, above it.
    let row = h.bounds("tree-level-1".into());
    drag(&mut h, 2, row.center().y - px(10.));
    assert_eq!(outline(&mut h), "G1: 1 {G2: 2 | G3: 3 4} 5");
    // Down past the middle of the row under the set, the tab's last row goes
    // out of it, under that row.
    let row = h.bounds("tree-level-3".into());
    drag(&mut h, 2, row.center().y + px(10.));
    assert_eq!(outline(&mut h), "G1: 1 {G2: 2 | G3: 3} 5 4");
    // A row alone in its tab stays in it.
    let row = h.bounds("tree-level-2".into());
    drag(&mut h, 1, row.center().y + px(10.));
    assert_eq!(outline(&mut h), "G1: 1 {G2: 2 | G3: 3} 5 4");
}

/// Drags the row at `ix` by its handle straight up or down to `to`.
fn drag(h: &mut Harness, ix: usize, to: Pixels) {
    let handle = h.bounds(format!("tree-level-{ix}-drag-handle")).center();
    h.drag(handle, point(handle.x, to));
}

/// The border of the one set shown, by the id of its tab shown.
fn border(h: &mut Harness) -> (usize, Bounds<Pixels>) {
    let [border] = group_borders(h)[..] else {
        panic!("one border");
    };
    border
}

#[gpui_kit::test]
fn a_dragged_row_crosses_a_sets_edge_with_no_row_beyond_it(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    // A set from the AI Classifiers row down: no row under it, and only the
    // data sources row above it.
    row_menu(&mut h, 1, 5);
    assert_eq!(outline(&mut h), "G1: 1 {G2: 2 3 | G3: 4 5}");
    toggle_editing(&mut h);

    // Down past the set's bottom edge, the tab's last row goes out of it,
    // and back up past it, into the tab again, last.
    let (3, set) = border(&mut h) else {
        panic!("Group 3's border");
    };
    drag(&mut h, 2, set.bottom() + px(20.));
    assert_eq!(outline(&mut h), "G1: 1 {G2: 2 3 | G3: 4} 5");
    let (_, set) = border(&mut h);
    drag(&mut h, 2, set.bottom() - px(20.));
    assert_eq!(outline(&mut h), "G1: 1 {G2: 2 3 | G3: 4 5}");
    // Up past its top edge, the tab's first row goes out of it, under the
    // data sources row, and back down past it, into the tab, first.
    let (_, set) = border(&mut h);
    drag(&mut h, 1, set.top() - px(10.));
    assert_eq!(outline(&mut h), "G1: 1 4 {G2: 2 3 | G3: 5}");
    let (_, set) = border(&mut h);
    drag(&mut h, 1, set.top() + px(10.));
    assert_eq!(outline(&mut h), "G1: 1 {G2: 2 3 | G3: 4 5}");
}

#[gpui_kit::test]
fn a_row_dragged_under_the_top_sets_tabs_goes_under_every_tab(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    // Every row in Group 1's tabs.
    row_menu(&mut h, 0, 5);
    assert_eq!(outline(&mut h), "G1: 1 2 3 | G2: 4 5 6");
    toggle_editing(&mut h);
    let (2, set) = border(&mut h) else {
        panic!("Group 2's border");
    };
    drag(&mut h, 2, set.bottom() + px(20.));
    assert_eq!(outline(&mut h), "G3: {G1: 1 2 3 | G2: 4 5} 6");
    // Back in, the group around the tabs goes.
    let (_, set) = border(&mut h);
    drag(&mut h, 2, set.bottom() - px(20.));
    assert_eq!(outline(&mut h), "G1: 1 2 3 | G2: 4 5 6");
}
