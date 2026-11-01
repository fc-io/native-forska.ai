//! Editing branched rows: insert buttons on each side of the sets' edges,
//! and rows dragged into branches and out of them above their set, but never
//! under a set.

use super::branches::{branch_borders, outline, scrolled_into_view};
use super::*;

/// Clicks the 🔬 page's button that turns editing rows on or off.
fn toggle_editing(h: &mut Harness) {
    let edit = h.bounds("tree-edit-rows".into()).center();
    h.click(edit, MouseButton::Left);
}

/// Clicks the insert button `selector`, scrolled into view.
fn insert(h: &mut Harness, selector: &str) {
    let button = scrolled_into_view(h, selector).center();
    h.click(button, MouseButton::Left);
}

#[gpui_kit::test]
fn a_sets_top_edge_has_an_insert_button_on_each_side(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    row_menu(&mut h, 1, 4);
    assert_eq!(outline(&mut h), "B1: 1 {B2: 2 3 | B3: 4 5}");
    let [(3, before)] = branch_borders(&mut h)[..] else {
        panic!("one border");
    };
    toggle_editing(&mut h);
    // Over the set's top edge, a button that adds to Branch 1, and under it
    // one that adds to the tab, in the column of handles, the edges moved
    // apart to make room for them. Under the last row, one button, which
    // adds to the tab: nothing goes under the set.
    let [(3, border)] = branch_borders(&mut h)[..] else {
        panic!("one border");
    };
    let buttons = [
        "tree-level-0-insert-below",
        "tree-level-0-insert-below-1",
        "tree-level-2-insert-below",
    ]
    .map(|selector| h.bounds(selector.into()));
    assert!(!h.drawn("tree-level-2-insert-below-1".into()));
    let column = h.bounds("tree-level-1-drag-handle".into()).center().x;
    assert!(buttons.iter().all(|button| button.center().x == column));
    assert!(buttons[0].bottom() < border.top() && border.top() < buttons[1].top());
    assert!(buttons[2].bottom() < border.bottom());
    assert!(border.size.height > before.size.height);
    // Done editing, the set is as it was.
    toggle_editing(&mut h);
    assert_eq!(branch_borders(&mut h), [(3, before)]);

    toggle_editing(&mut h);
    insert(&mut h, "tree-level-0-insert-below-1");
    assert_eq!(outline(&mut h), "B1: 1 {B2: 2 3 | B3: 6 4 5}");
    insert(&mut h, "tree-level-3-insert-below");
    assert_eq!(outline(&mut h), "B1: 1 {B2: 2 3 | B3: 6 4 5 7}");
    insert(&mut h, "tree-level-0-insert-below");
    assert_eq!(outline(&mut h), "B1: 1 8 {B2: 2 3 | B3: 6 4 5 7}");
}

#[gpui_kit::test]
fn under_the_last_row_one_button_goes_inside_every_set_it_ends(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    // A set in a tab of a set, both ending on the last row.
    row_menu(&mut h, 1, 4);
    row_menu(&mut h, 2, 4);
    assert_eq!(outline(&mut h), "B1: 1 {B2: 2 3 | B3: 4 {B4: 5 | B5: 6}}");
    toggle_editing(&mut h);
    let [(3, _), (5, inner)] = branch_borders(&mut h)[..] else {
        panic!("two borders");
    };
    let button = h.bounds("tree-level-2-insert-below".into());
    assert!(button.bottom() < inner.bottom());
    assert!(!h.drawn("tree-level-2-insert-below-1".into()));
    assert!(!h.drawn("tree-level-2-insert-below-2".into()));
    insert(&mut h, "tree-level-2-insert-below");
    assert_eq!(outline(&mut h), "B1: 1 {B2: 2 3 | B3: 4 {B4: 5 | B5: 6 7}}");
}

/// Drags the row at `ix` by its handle straight up or down to `to`.
fn drag(h: &mut Harness, ix: usize, to: Pixels) {
    let handle = h.bounds(format!("tree-level-{ix}-drag-handle")).center();
    h.drag(handle, point(handle.x, to));
}

/// The border of the one set shown, by the id of its tab shown.
fn border(h: &mut Harness) -> (usize, Bounds<Pixels>) {
    let [border] = branch_borders(h)[..] else {
        panic!("one border");
    };
    border
}

#[gpui_kit::test]
fn a_dragged_row_goes_into_a_tab_and_out_of_it_above_its_set(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    row_menu(&mut h, 1, 4);
    toggle_editing(&mut h);
    // Every row but the data sources' has a handle: the tab's last too.
    assert!(!h.drawn("tree-level-0-drag-handle".into()));
    assert!(h.drawn("tree-level-1-drag-handle".into()));
    assert!(h.drawn("tree-level-2-drag-handle".into()));
    insert(&mut h, "tree-level-0-insert-below");
    assert_eq!(outline(&mut h), "B1: 1 6 {B2: 2 3 | B3: 4 5}");

    // Down past the middle of the tab's first row, the row above the set
    // goes into the tab, under that row.
    let row = h.bounds("tree-level-2".into());
    drag(&mut h, 1, row.center().y + px(10.));
    assert_eq!(outline(&mut h), "B1: 1 {B2: 2 3 | B3: 4 6 5}");
    // Up past the set's top edge, which comes up to the row as it goes
    // first in the tab, it goes out of the tab again, above the set.
    let sources = h.bounds("tree-level-0".into());
    drag(&mut h, 2, sources.bottom() + px(10.));
    assert_eq!(outline(&mut h), "B1: 1 6 {B2: 2 3 | B3: 4 5}");
}

#[gpui_kit::test]
fn a_dragged_row_crosses_a_sets_top_edge_but_never_goes_under_it(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    // A set from the AI Classifiers row down: no row under it, and only the
    // data sources row above it.
    row_menu(&mut h, 1, 4);
    assert_eq!(outline(&mut h), "B1: 1 {B2: 2 3 | B3: 4 5}");
    toggle_editing(&mut h);

    // Down past the set's bottom edge, the tab's last row stays in it:
    // nothing goes under a set.
    let (3, set) = border(&mut h) else {
        panic!("Branch 3's border");
    };
    drag(&mut h, 2, set.bottom() + px(20.));
    assert_eq!(outline(&mut h), "B1: 1 {B2: 2 3 | B3: 4 5}");
    // Up past its top edge, the tab's first row goes out of it, under the
    // data sources row, and back down past it, into the tab, first.
    let (_, set) = border(&mut h);
    drag(&mut h, 1, set.top() - px(10.));
    assert_eq!(outline(&mut h), "B1: 1 4 {B2: 2 3 | B3: 5}");
    let (_, set) = border(&mut h);
    drag(&mut h, 1, set.top() + px(10.));
    assert_eq!(outline(&mut h), "B1: 1 {B2: 2 3 | B3: 4 5}");
    // A row alone in its tab stays in it.
    let (_, set) = border(&mut h);
    drag(&mut h, 1, set.top() - px(10.));
    let (_, set) = border(&mut h);
    drag(&mut h, 2, set.top() - px(10.));
    assert_eq!(outline(&mut h), "B1: 1 4 {B2: 2 3 | B3: 5}");
}

#[gpui_kit::test]
fn a_row_is_never_dragged_under_the_top_sets_tabs(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    // Every row in Branch 1's tabs.
    row_menu(&mut h, 0, 4);
    assert_eq!(outline(&mut h), "B1: 1 2 3 | B2: 4 5 6");
    toggle_editing(&mut h);
    let (2, set) = border(&mut h) else {
        panic!("Branch 2's border");
    };
    drag(&mut h, 2, set.bottom() + px(20.));
    assert_eq!(outline(&mut h), "B1: 1 2 3 | B2: 4 5 6");
}
