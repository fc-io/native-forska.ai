//! Tabs and panes: dragging, splitting, closing and reopening tabs, the dock and the keymaps.

use super::*;

#[gpui_kit::test]
fn drags_a_tab_to_reorder(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx, &["A", "B", "C", "D", "E"]);
    let pane = h.active_pane();

    // Dragging right drops after the target, as in Zed.
    let (a, d) = (h.tab("A").center(), h.tab("D").center());
    h.drag(a, d);
    assert_eq!(h.labels(&pane), strings(&["B", "C", "D", "A", "E"]));
    assert_eq!(h.active_label(&pane).as_deref(), Some("A"));

    // Dragging left drops before the target.
    let (e, b) = (h.tab("E").center(), h.tab("B").center());
    h.drag(e, b);
    assert_eq!(h.labels(&pane), strings(&["E", "B", "C", "D", "A"]));

    // Dropping on the empty part of the tab bar moves the tab to the end.
    let target = h.bounds(format!("pane-{}-tab-bar-drop-target", pane.entity_id()));
    let from = h.tab("B").center();
    h.drag(from, target.center());
    assert_eq!(h.labels(&pane), strings(&["E", "C", "D", "A", "B"]));
    assert_eq!(h.panes().len(), 1);
}

#[gpui_kit::test]
fn drags_a_tab_onto_each_edge_to_split(cx: &mut TestAppContext) {
    for (direction, axis, new_pane_first) in [
        (SplitDirection::Left, Axis::Horizontal, true),
        (SplitDirection::Right, Axis::Horizontal, false),
        (SplitDirection::Up, Axis::Vertical, true),
        (SplitDirection::Down, Axis::Vertical, false),
    ] {
        let mut h = Harness::new(cx, &["A", "B", "C"]);
        let pane = h.active_pane();
        let content = h.content(&pane);
        let inset = px(10.);
        let target = match direction {
            SplitDirection::Left => point(content.left() + inset, content.center().y),
            SplitDirection::Right => point(content.right() - inset, content.center().y),
            SplitDirection::Up => point(content.center().x, content.top() + inset),
            SplitDirection::Down => point(content.center().x, content.bottom() - inset),
        };

        // While hovering, the pane shows where the tab would go.
        let from = h.tab("B").center();
        h.move_to(from, None);
        h.press(from, MouseButton::Left, 1);
        h.move_to(content.center(), Some(MouseButton::Left));
        h.move_to(target, Some(MouseButton::Left));
        let shown = h.cx.read(|cx| pane.read(cx).drag_split_direction());
        assert_eq!(
            shown,
            Some(direction),
            "overlay while dragging {direction:?}"
        );
        h.release(target, MouseButton::Left, 1);

        let (split_axis, panes) = h.root_split().expect("the drop splits the pane");
        assert_eq!(split_axis, axis, "{direction:?}");
        let expected = if new_pane_first {
            vec![strings(&["B"]), strings(&["A", "C"])]
        } else {
            vec![strings(&["A", "C"]), strings(&["B"])]
        };
        assert_eq!(panes, expected, "{direction:?}");

        // The moved tab's new pane is active and focused.
        let active = h.active_pane();
        assert_eq!(h.labels(&active), strings(&["B"]));
        assert!(h.pane_focused(&active));
    }
}

#[gpui_kit::test]
fn drops_into_another_pane_and_nests_splits(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx, &["A", "B", "C", "D"]);
    let first = h.active_pane();

    // D to the right half.
    let content = h.content(&first);
    let from = h.tab("D").center();
    h.drag(from, point(content.right() - px(10.), content.center().y));
    let right = h.active_pane();
    assert_ne!(right, first);

    // C onto the centre of the right pane moves it in, without a split,
    // at the active item's index.
    let right_content = h.content(&right);
    let from = h.tab("C").center();
    h.drag(from, right_content.center());
    assert_eq!(h.panes().len(), 2);
    assert_eq!(h.labels(&right), strings(&["C", "D"]));
    assert_eq!(h.labels(&first), strings(&["A", "B"]));

    // B onto the bottom of the right pane nests a vertical split in it.
    let right_content = h.content(&right);
    let from = h.tab("B").center();
    h.drag(
        from,
        point(right_content.center().x, right_content.bottom() - px(10.)),
    );
    let (axis, panes) = h.root_split().unwrap();
    assert_eq!(axis, Axis::Horizontal);
    assert_eq!(panes, vec![strings(&["A"]), strings(&["<axis>"])]);
    assert_eq!(h.panes().len(), 3);

    // A tab dropped on another pane's tab bar joins it at that position.
    let a = h.tab("A").center();
    let d = h.tab("D").center();
    h.drag(a, d);
    assert_eq!(h.labels(&right), strings(&["C", "A", "D"]));
    // The left pane lost its last item, so it is gone; the vertical split
    // is now the root.
    assert_eq!(h.panes().len(), 2);
    let (axis, panes) = h.root_split().unwrap();
    assert_eq!(axis, Axis::Vertical);
    assert_eq!(panes, vec![strings(&["C", "A", "D"]), strings(&["B"])]);
}

#[gpui_kit::test]
fn closes_with_button_middle_click_and_cmd_w(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx, &["A", "B", "C", "D"]);
    let pane = h.active_pane();

    // The close button on a hovered, inactive tab.
    let tab = h.tab("B").center();
    h.move_to(tab, None);
    let close = h.bounds("tab-close-B".into()).center();
    h.click(close, MouseButton::Left);
    assert_eq!(h.labels(&pane), strings(&["A", "C", "D"]));
    assert_eq!(
        h.active_label(&pane).as_deref(),
        Some("D"),
        "closing an inactive tab keeps the active one"
    );

    // A middle click.
    let tab = h.tab("C").center();
    h.click(tab, MouseButton::Middle);
    assert_eq!(h.labels(&pane), strings(&["A", "D"]));

    // cmd-w closes the active item.
    h.keys("cmd-w");
    assert_eq!(h.labels(&pane), strings(&["A"]));
    assert!(h.pane_focused(&pane));

    // Closing the last item leaves the only pane, empty and focused.
    h.keys("cmd-w");
    assert_eq!(h.labels(&pane), Vec::<String>::new());
    assert_eq!(h.panes().len(), 1);
    assert!(h.pane_focused(&pane));

    // cmd-shift-t brings items back, most recent first.
    h.keys("cmd-shift-t");
    assert_eq!(h.labels(&pane), strings(&["A"]));
    h.keys("cmd-shift-t");
    assert_eq!(h.labels(&pane), strings(&["A", "D"]));
}

#[gpui_kit::test]
fn activates_the_previous_tab_on_close(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx, &["A", "B", "C", "D", "E"]);
    let pane = h.active_pane();

    let b = h.tab("B").center();
    h.click(b, MouseButton::Left);
    let d = h.tab("D").center();
    h.click(d, MouseButton::Left);
    assert_eq!(h.active_label(&pane).as_deref(), Some("D"));

    // History, not a neighbour: B was active before D.
    h.keys("cmd-w");
    assert_eq!(h.active_label(&pane).as_deref(), Some("B"));
    // Then E, the one before B.
    h.keys("cmd-w");
    assert_eq!(h.active_label(&pane).as_deref(), Some("E"));
    assert_eq!(h.labels(&pane), strings(&["A", "C", "E"]));
}

#[gpui_kit::test]
fn right_click_menu_closes_relative_to_the_clicked_tab(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx, &["A", "B", "C", "D", "E"]);
    let pane = h.active_pane();

    // "Close Others" on C, which is not the active tab.
    let c = h.tab("C").center();
    h.click(c, MouseButton::Right);
    h.keys("down down enter");
    assert_eq!(h.labels(&pane), strings(&["C"]));
    assert!(h.pane_focused(&pane));

    // "Close" on an inactive tab keeps the active one.
    h.keys("cmd-n cmd-n");
    assert_eq!(h.labels(&pane), strings(&["C", "New", "New"]));
    let c = h.tab("C").center();
    h.click(c, MouseButton::Right);
    h.keys("down enter");
    assert_eq!(h.labels(&pane).len(), 2);
    assert_eq!(h.active_label(&pane).as_deref(), Some("New"));

    // "Split Right" clones the clicked item into a new pane.
    let tab = h.tab("New").center();
    h.click(tab, MouseButton::Right);
    // Close, Close Others, Close Left, Close All, Pin Tab, Split Right:
    // Close Right is disabled on the last tab.
    h.keys("down down down down down down enter");
    assert_eq!(h.panes().len(), 2);
    assert_eq!(h.root_split().unwrap().0, Axis::Horizontal);
}

#[gpui_kit::test]
fn context_menu_and_keyboard_close_actions(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx, &["A", "B", "C", "D", "E"]);
    let pane = h.active_pane();
    let c = h.tab("C").center();
    h.click(c, MouseButton::Left);

    h.keys("cmd-k e");
    assert_eq!(h.labels(&pane), strings(&["C", "D", "E"]));
    h.keys("cmd-k t");
    assert_eq!(h.labels(&pane), strings(&["C"]));
    h.keys("cmd-n cmd-n");
    assert_eq!(h.labels(&pane).len(), 3);
    h.keys("alt-cmd-t");
    assert_eq!(h.labels(&pane), strings(&["New"]));
    h.keys("cmd-n");
    h.keys("cmd-k w");
    assert!(h.labels(&pane).is_empty());
}

#[gpui_kit::test]
fn keyboard_moves_between_tabs_and_panes(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx, &["A", "B", "C"]);
    let first = h.active_pane();

    h.keys("ctrl-1");
    assert_eq!(h.active_label(&first).as_deref(), Some("A"));
    h.keys("cmd-{");
    assert_eq!(h.active_label(&first).as_deref(), Some("C"), "wraps around");
    h.keys("cmd-}");
    assert_eq!(h.active_label(&first).as_deref(), Some("A"));
    h.keys("ctrl-0");
    assert_eq!(h.active_label(&first).as_deref(), Some("C"));

    // cmd-k right clones the active item into a pane on the right.
    h.keys("cmd-k right");
    assert_eq!(h.panes().len(), 2);
    let second = h.active_pane();
    assert_ne!(second, first);
    assert_eq!(h.labels(&second), strings(&["C"]));
    assert!(h.pane_focused(&second));

    h.keys("cmd-k cmd-left");
    assert_eq!(h.active_pane(), first);
    assert!(h.pane_focused(&first));
    h.keys("cmd-2");
    assert_eq!(h.active_pane(), second);

    // Clicking a tab in the other pane focuses that pane.
    let a = h.tab("A").center();
    h.click(a, MouseButton::Left);
    assert_eq!(h.active_pane(), first);
    assert!(h.pane_focused(&first));
    assert!(!h.pane_focused(&second));
}

#[gpui_kit::test]
fn removes_a_split_pane_when_its_last_item_closes(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx, &["A", "B", "C"]);
    let first = h.active_pane();
    let content = h.content(&first);
    let from = h.tab("C").center();
    h.drag(from, point(content.right() - px(10.), content.center().y));
    assert_eq!(h.panes().len(), 2);
    let second = h.active_pane();

    h.keys("cmd-w");
    assert_eq!(h.panes(), vec![first.clone()]);
    assert!(h.root_split().is_none());
    assert_eq!(h.active_pane(), first);
    assert!(
        h.pane_focused(&first),
        "focus falls back to the remaining pane"
    );
    assert!(!h.panes().contains(&second));
}

#[gpui_kit::test]
fn cmd_b_toggles_the_dock_and_keeps_its_width(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx, &["A", "B"]);
    let pane = h.active_pane();
    assert!(!h.dock_open());

    // Opening focuses the panel.
    h.keys("cmd-b");
    assert!(h.dock_open());
    assert!(h.panel_focused());
    assert_eq!(h.dock_width(), Some(DEFAULT_PANEL_WIDTH));
    assert_eq!(h.bounds("left-dock".into()).size.width, DEFAULT_PANEL_WIDTH);

    // Drag the handle on its right edge.
    let handle = h.bounds("dock-resize-handle".into()).center();
    h.drag(handle, point(px(360.), handle.y));
    assert_eq!(h.dock_width(), Some(px(360.)));
    assert_eq!(h.bounds("left-dock".into()).size.width, px(360.));

    // Closing with the panel focused returns focus to the active pane.
    h.keys("cmd-b");
    assert!(!h.dock_open());
    assert!(h.pane_focused(&pane));

    // The width survives the toggle.
    h.keys("cmd-b");
    assert_eq!(h.bounds("left-dock".into()).size.width, px(360.));

    // Closing while the centre has focus leaves focus there.
    let a = h.tab("A").center();
    h.click(a, MouseButton::Left);
    assert!(h.pane_focused(&pane));
    h.keys("cmd-b");
    assert!(!h.dock_open());
    assert!(h.pane_focused(&pane));

    // A double-click on the handle restores the default width.
    h.keys("cmd-b");
    let handle = h.bounds("dock-resize-handle".into()).center();
    h.double_click(handle);
    assert_eq!(h.dock_width(), Some(DEFAULT_PANEL_WIDTH));
    assert_eq!(h.bounds("left-dock".into()).size.width, DEFAULT_PANEL_WIDTH);

    // Dragging far left stops at the handle's width, Zed's floor.
    let handle = h.bounds("dock-resize-handle".into()).center();
    h.drag(handle, point(px(1.), handle.y));
    assert_eq!(h.dock_width(), Some(workspace::RESIZE_HANDLE_SIZE));

    // cmd-w with the panel focused closes the centre's active item.
    h.keys("cmd-b cmd-b");
    assert!(h.panel_focused());
    h.keys("cmd-w");
    assert_eq!(h.labels(&pane), strings(&["B"]));
    assert!(h.panel_focused());
}

#[gpui_kit::test]
fn cmd_shift_t_reopens_closed_tabs_most_recent_first(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx, &["A", "B", "C", "D", "E"]);
    let pane = h.active_pane();

    // Nothing has closed yet.
    h.keys("cmd-shift-t");
    assert_eq!(h.labels(&pane), strings(&["A", "B", "C", "D", "E"]));

    // B with its close button, D with a middle click and E, the active
    // tab, with cmd-w. Focus moves to C, the most recently active left.
    let b = h.tab("B").center();
    h.move_to(b, None);
    let close = h.bounds("tab-close-B".into()).center();
    h.click(close, MouseButton::Left);
    let d = h.tab("D").center();
    h.click(d, MouseButton::Middle);
    h.keys("cmd-w");
    assert_eq!(h.labels(&pane), strings(&["A", "C"]));
    assert_eq!(h.active_label(&pane).as_deref(), Some("C"));

    // Each reopens after the active tab, becomes active and has focus.
    for (label, labels) in [
        ("E", &["A", "C", "E"][..]),
        ("D", &["A", "C", "E", "D"]),
        ("B", &["A", "C", "E", "D", "B"]),
    ] {
        h.keys("cmd-shift-t");
        assert_eq!(h.labels(&pane), strings(labels));
        assert_eq!(h.active_label(&pane).as_deref(), Some(label));
        assert!(h.pane_focused(&pane), "{label} has focus");
    }

    // A reopened tab leaves the history: there is nothing more to reopen.
    h.keys("cmd-shift-t");
    assert_eq!(h.labels(&pane), strings(&["A", "C", "E", "D", "B"]));
}

#[gpui_kit::test]
fn each_pane_reopens_its_own_closed_tabs_and_those_of_panes_it_outlived(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx, &["A", "B"]);
    let first = h.active_pane();
    // Split right: the new pane gets a copy of B and becomes active.
    h.keys("cmd-k right");
    let second = h.active_pane();
    assert_ne!(first, second);

    // Close B in the first pane.
    h.keys("cmd-k cmd-left");
    assert_eq!(h.active_pane(), first);
    h.keys("cmd-w");
    assert_eq!(h.labels(&first), strings(&["A"]));

    // The second pane has closed nothing, so there is nothing to reopen.
    h.keys("cmd-k cmd-right");
    assert_eq!(h.active_pane(), second);
    h.keys("cmd-shift-t");
    assert_eq!(h.labels(&second), strings(&["B"]));
    assert_eq!(h.labels(&first), strings(&["A"]));

    // The first pane gets B back.
    h.keys("cmd-k cmd-left");
    h.keys("cmd-shift-t");
    assert_eq!(h.labels(&first), strings(&["A", "B"]));
    assert_eq!(h.labels(&second), strings(&["B"]));

    // Unlike Zed, a pane's history isn't lost with it: closing the second
    // pane's last tab removes the pane, and its closed tab joins the first
    // pane's, so that nothing closed is beyond reach.
    h.keys("cmd-k cmd-right cmd-w");
    assert_eq!(h.panes(), vec![first.clone()]);
    h.keys("cmd-shift-t");
    assert_eq!(h.labels(&first), strings(&["A", "B", "B"]));
    h.keys("cmd-shift-t");
    assert_eq!(h.labels(&first), strings(&["A", "B", "B"]));
}

#[gpui_kit::test]
fn double_click_on_the_dock_handle_resets_its_width(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx, &["A"]);
    h.keys("cmd-b");
    let handle = h.bounds("dock-resize-handle".into()).center();
    h.drag(handle, point(px(420.), handle.y));
    assert_eq!(h.dock_width(), Some(px(420.)));

    // A single click is not a reset.
    let handle = h.bounds("dock-resize-handle".into()).center();
    h.click(handle, MouseButton::Left);
    assert_eq!(h.dock_width(), Some(px(420.)));

    h.double_click(handle);
    assert_eq!(h.dock_width(), Some(DEFAULT_PANEL_WIDTH));
    assert_eq!(h.bounds("left-dock".into()).size.width, DEFAULT_PANEL_WIDTH);
    // The handle follows the edge back.
    let handle = h.bounds("dock-resize-handle".into());
    assert!(
        (handle.center().x - DEFAULT_PANEL_WIDTH).abs() <= px(1.),
        "{handle:?}"
    );

    // The default sticks across a close and reopen.
    h.keys("cmd-b cmd-b");
    assert_eq!(h.bounds("left-dock".into()).size.width, DEFAULT_PANEL_WIDTH);
}

#[gpui_kit::test]
fn cmd_b_moves_focus_like_zeds_toggle_left_dock(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx, &["A", "B"]);
    let first = h.active_pane();
    // Split, so the active pane is not the first one.
    h.keys("cmd-k right");
    let second = h.active_pane();
    assert_ne!(first, second);
    assert!(h.pane_focused(&second));

    // Opening focuses the panel.
    h.keys("cmd-b");
    assert!(h.dock_open());
    assert!(h.panel_focused());
    assert!(!h.pane_focused(&first) && !h.pane_focused(&second));

    // Closing with the panel focused focuses the active pane, not the first.
    h.keys("cmd-b");
    assert!(!h.dock_open());
    assert!(h.pane_focused(&second));
    assert!(!h.panel_focused());

    // Opening focuses the panel even when a pane had focus. Clicking into
    // the centre takes focus back, and closing then leaves it there.
    h.keys("cmd-b");
    assert!(h.panel_focused());
    let a = h.tab("A").center();
    h.click(a, MouseButton::Left);
    assert!(h.pane_focused(&first));
    h.keys("cmd-b");
    assert!(!h.dock_open());
    assert!(h.pane_focused(&first));
    assert_eq!(h.active_pane(), first);

    // From the open panel, cmd-k cmd-right returns to the last active pane.
    h.keys("cmd-b");
    assert!(h.panel_focused());
    h.keys("cmd-k cmd-right");
    assert!(h.dock_open(), "moving focus does not close the dock");
    assert!(h.pane_focused(&first));

    // ctrl-alt-w closes the dock only while it has focus, and returns focus
    // to the active pane.
    h.keys("ctrl-alt-w");
    assert!(h.dock_open());
    h.keys("cmd-k cmd-left");
    assert!(h.panel_focused());
    h.keys("ctrl-alt-w");
    assert!(!h.dock_open());
    assert!(h.pane_focused(&first));
}

#[gpui_kit::test]
fn drags_a_divider_to_resize_panes(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx, &["A", "B"]);
    let first = h.active_pane();
    let content = h.content(&first);
    let from = h.tab("B").center();
    h.drag(from, point(content.right() - px(10.), content.center().y));
    assert_eq!(h.root_flexes(), vec![1., 1.]);

    let left = h.content(&first);
    let divider = point(left.right(), left.center().y);
    h.drag(divider, point(divider.x - px(200.), divider.y));
    let flexes = h.root_flexes();
    let left_after = h.content(&first);
    assert!(
        (left_after.size.width - (left.size.width - px(200.))).abs() <= px(2.),
        "left pane {left:?} -> {left_after:?}"
    );
    assert!((flexes[0] + flexes[1] - 2.).abs() < 0.001 && flexes[0] < 1.);

    // Panes keep at least 80px.
    let divider = point(left_after.right(), left_after.center().y);
    h.drag(divider, point(px(0.), divider.y));
    assert_eq!(h.content(&first).size.width, px(80.));

    // A double-click restores equal shares.
    let left = h.content(&first);
    h.double_click(point(left.right(), left.center().y));
    assert_eq!(h.root_flexes(), vec![1., 1.]);
}

#[gpui_kit::test]
fn the_tab_bar_scrolls_the_active_tab_into_view(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx, &["A", "B", "C", "Untitled 4", "Untitled 5"]);
    let pane = h.active_pane();
    h.keys("cmd-b");
    let tab = h.tab("Untitled 5").center();
    h.click(tab, MouseButton::Left);
    for _ in 0..12 {
        h.keys("cmd-n");
        let buttons = h.bounds(format!("pane-{}-tab-bar-buttons", pane.entity_id()));
        let active = h.tab("New");
        assert!(
            active.right() <= buttons.left(),
            "{active:?} is under the buttons {buttons:?}"
        );
    }

    // Activating the first tab scrolls back.
    h.keys("ctrl-1");
    let first = h.tab("A");
    let content = h.content(&pane);
    assert!(first.left() >= content.left(), "{first:?} vs {content:?}");
}

#[gpui_kit::test]
fn the_split_button_menu_splits_the_pane(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx, &["A", "B"]);
    let pane = h.active_pane();
    // The menu takes focus from the pane before it is drawn; the button,
    // and the menu anchored to it, must stay.
    let button = h
        .bounds(format!("pane-{}-split-button", pane.entity_id()))
        .center();
    h.click(button, MouseButton::Left);
    h.keys("down enter");
    assert_eq!(h.panes().len(), 2);
    let (axis, panes) = h.root_split().unwrap();
    assert_eq!(axis, Axis::Horizontal);
    assert_eq!(panes, vec![strings(&["A", "B"]), strings(&["B"])]);
    let active = h.active_pane();
    assert!(h.pane_focused(&active));
}

#[gpui_kit::test]
fn linux_keymap_drives_the_same_actions(cx: &mut TestAppContext) {
    ctrl_and_alt_drive_the_same_actions(cx, Keymap::Linux);
}

#[gpui_kit::test]
fn windows_keymap_drives_the_same_actions(cx: &mut TestAppContext) {
    ctrl_and_alt_drive_the_same_actions(cx, Keymap::Windows);
}

/// Zed's Linux and Windows keymaps use ctrl and alt where macOS uses cmd.
fn ctrl_and_alt_drive_the_same_actions(cx: &mut TestAppContext, keymap: Keymap) {
    let mut h = Harness::with_keymap(cx, &["A", "B", "C"], keymap);
    let first = h.active_pane();

    // Inside a pane, alt-N picks a tab: "Pane" is deeper than "Workspace".
    h.keys("alt-2");
    assert_eq!(h.active_label(&first).as_deref(), Some("B"));
    h.keys("ctrl-pagedown");
    assert_eq!(h.active_label(&first).as_deref(), Some("C"));
    h.keys("ctrl-pagedown");
    assert_eq!(h.active_label(&first).as_deref(), Some("A"), "wraps around");
    h.keys("ctrl-pageup");
    assert_eq!(h.active_label(&first).as_deref(), Some("C"));
    h.keys("ctrl-tab");
    assert_eq!(h.active_label(&first).as_deref(), Some("A"));
    h.keys("alt-0");
    assert_eq!(h.active_label(&first).as_deref(), Some("C"));

    h.keys("ctrl-w");
    assert_eq!(h.labels(&first), strings(&["A", "B"]));
    // Closing C activated A, the tab active before it, and C reopens next to it.
    h.keys("ctrl-shift-t");
    assert_eq!(h.labels(&first), strings(&["A", "C", "B"]));
    assert_eq!(h.active_label(&first).as_deref(), Some("C"));

    h.keys("ctrl-k right");
    assert_eq!(h.panes().len(), 2);
    let second = h.active_pane();
    assert_eq!(h.labels(&second), strings(&["C"]));
    assert!(h.pane_focused(&second));
    h.keys("ctrl-k ctrl-left");
    assert_eq!(h.active_pane(), first);

    // From the dock, alt-N picks a pane.
    h.keys("ctrl-b");
    assert!(h.dock_open());
    assert!(h.panel_focused());
    h.keys("alt-2");
    assert_eq!(h.active_pane(), second);
    assert!(h.pane_focused(&second));
    h.keys("ctrl-b");
    assert!(!h.dock_open());
}
