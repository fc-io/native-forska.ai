//! Actions and the key bindings from Zed's `default-macos.json`, limited to
//! tabs, panes and the left dock. Namespaces follow Zed (`pane::…`,
//! `workspace::…`) so the names match its keymap.

use gpui_kit::*;

pub mod pane {
    use gpui_kit::*;

    actions!(
        pane,
        [
            /// Closes the active item.
            CloseActiveItem,
            /// Closes every item except the active one.
            CloseOtherItems,
            /// Closes the items to the left of the active one.
            CloseItemsToTheLeft,
            /// Closes the items to the right of the active one.
            CloseItemsToTheRight,
            /// Closes every item in the pane.
            CloseAllItems,
            /// Activates the previous item, wrapping around.
            ActivatePreviousItem,
            /// Activates the next item, wrapping around.
            ActivateNextItem,
            /// Activates the last item.
            ActivateLastItem,
            /// Swaps the active item with the one to its left.
            SwapItemLeft,
            /// Swaps the active item with the one to its right.
            SwapItemRight,
            /// Reopens the most recently closed item.
            ReopenClosedItem,
            /// Splits left, cloning the active item.
            SplitLeft,
            /// Splits right, cloning the active item.
            SplitRight,
            /// Splits up, cloning the active item.
            SplitUp,
            /// Splits down, cloning the active item.
            SplitDown,
            /// Splits left, moving the active item into the new pane.
            SplitAndMoveLeft,
            /// Splits right, moving the active item into the new pane.
            SplitAndMoveRight,
            /// Splits up, moving the active item into the new pane.
            SplitAndMoveUp,
            /// Splits down, moving the active item into the new pane.
            SplitAndMoveDown,
        ]
    );

    /// Activates the item at the given index.
    #[derive(Clone, Debug, PartialEq, Action)]
    #[action(namespace = pane, no_json)]
    pub struct ActivateItem(pub usize);
}

pub mod workspace {
    use gpui_kit::*;

    actions!(
        workspace,
        [
            /// Opens or closes the left dock.
            ToggleLeftDock,
            /// Closes the dock that has focus.
            CloseActiveDock,
            /// Creates a new item in the active pane.
            NewFile,
            /// Closes every item and every split pane.
            CloseAllItemsAndPanes,
            /// Closes the other panes and the inactive items of the active one.
            CloseInactiveTabsAndPanes,
            /// Focuses the pane to the left.
            ActivatePaneLeft,
            /// Focuses the pane to the right.
            ActivatePaneRight,
            /// Focuses the pane above.
            ActivatePaneUp,
            /// Focuses the pane below.
            ActivatePaneDown,
            /// Swaps the active pane with the one to the left.
            SwapPaneLeft,
            /// Swaps the active pane with the one to the right.
            SwapPaneRight,
            /// Swaps the active pane with the one above.
            SwapPaneUp,
            /// Swaps the active pane with the one below.
            SwapPaneDown,
        ]
    );

    /// Focuses the pane at the given index, or splits the active pane when
    /// there is none.
    #[derive(Clone, Debug, PartialEq, Action)]
    #[action(namespace = workspace, no_json)]
    pub struct ActivatePane(pub usize);
}

/// Binds Zed's macOS shortcuts for the actions above.
pub fn bind_keys(cx: &mut App) {
    use pane::*;
    use workspace::*;

    let pane = Some("Pane");
    let ws = Some("Workspace");
    let mut bindings = vec![
        KeyBinding::new("alt-cmd-left", ActivatePreviousItem, pane),
        KeyBinding::new("cmd-{", ActivatePreviousItem, pane),
        KeyBinding::new("alt-cmd-right", ActivateNextItem, pane),
        KeyBinding::new("cmd-}", ActivateNextItem, pane),
        KeyBinding::new("ctrl-shift-pageup", SwapItemLeft, pane),
        KeyBinding::new("ctrl-shift-pagedown", SwapItemRight, pane),
        KeyBinding::new("cmd-w", CloseActiveItem, pane),
        KeyBinding::new("alt-cmd-t", CloseOtherItems, pane),
        KeyBinding::new("ctrl-alt-cmd-w", CloseInactiveTabsAndPanes, pane),
        KeyBinding::new("cmd-k e", CloseItemsToTheLeft, pane),
        KeyBinding::new("cmd-k t", CloseItemsToTheRight, pane),
        KeyBinding::new("cmd-k w", CloseAllItems, pane),
        KeyBinding::new("cmd-k cmd-w", CloseAllItemsAndPanes, pane),
        KeyBinding::new("ctrl-0", ActivateLastItem, pane),
        // Zed binds this in the "Editor" context; items here are not editors.
        // Bound first so menus show Zed's pane binding, cmd-k right.
        KeyBinding::new("cmd-\\", SplitRight, pane),
        KeyBinding::new("cmd-k up", SplitUp, pane),
        KeyBinding::new("cmd-k down", SplitDown, pane),
        KeyBinding::new("cmd-k left", SplitLeft, pane),
        KeyBinding::new("cmd-k right", SplitRight, pane),
        KeyBinding::new("cmd-b", ToggleLeftDock, ws),
        KeyBinding::new("cmd-shift-t", ReopenClosedItem, ws),
        KeyBinding::new("cmd-w", CloseActiveItem, ws),
        KeyBinding::new("ctrl-alt-w", CloseActiveDock, ws),
        KeyBinding::new("cmd-n", NewFile, ws),
        KeyBinding::new("cmd-k cmd-left", ActivatePaneLeft, ws),
        KeyBinding::new("cmd-k cmd-right", ActivatePaneRight, ws),
        KeyBinding::new("cmd-k cmd-up", ActivatePaneUp, ws),
        KeyBinding::new("cmd-k cmd-down", ActivatePaneDown, ws),
        KeyBinding::new("cmd-k shift-left", SwapPaneLeft, ws),
        KeyBinding::new("cmd-k shift-right", SwapPaneRight, ws),
        KeyBinding::new("cmd-k shift-up", SwapPaneUp, ws),
        KeyBinding::new("cmd-k shift-down", SwapPaneDown, ws),
    ];
    for ix in 0..9 {
        bindings.push(KeyBinding::new(
            &format!("ctrl-{}", ix + 1),
            ActivateItem(ix),
            pane,
        ));
        bindings.push(KeyBinding::new(
            &format!("cmd-{}", ix + 1),
            ActivatePane(ix),
            ws,
        ));
    }
    cx.bind_keys(bindings);
}
