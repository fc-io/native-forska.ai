//! Actions and the key bindings from Zed's default keymaps
//! (`assets/keymaps/default-{macos,linux,windows}.json`), limited to quitting,
//! zoom, minimizing the window, files and project files, tabs, panes, the
//! left dock, the agent panel, the title bar's menus and text editing.
//! Namespaces follow Zed (`pane::…`, `workspace::…`, `agent::…`) so the names
//! match its keymap.
//!
//! Zed's `editor::…` bindings map onto gpui-component's editor actions,
//! bound in the editor's input ("Editor > Input"), where they outrank the
//! bindings gpui-component makes for the platform it was built for. So the
//! Linux and Windows keymaps edit the same way on every platform, in tests
//! too.

use gpui_kit::component::input as text;
use gpui_kit::*;

pub mod app {
    use gpui_kit::*;

    actions!(
        app,
        [
            /// Quits the app. Zed's `zed::Quit`; the app handles it.
            Quit,
            /// Opens the settings page, or shows the open one. Zed's
            /// `zed::OpenSettings`.
            OpenSettings,
            /// Opens the project settings page, or shows the open one.
            /// Zed's `zed::OpenProjectSettings`.
            OpenProjectSettings,
            /// Opens the folder of the project files in the system's file
            /// manager; the app handles it, with or without a window open.
            OpenSettingsFolder,
            /// Zooms the pages in a step, or the agent panel while it has
            /// the focus. Zed's `zed::IncreaseBufferFontSize` with
            /// `persist: false`: for the session only, as nothing is saved
            /// yet.
            IncreaseBufferFontSize,
            /// Zooms the pages, or the focused agent panel, out a step.
            /// Zed's `zed::DecreaseBufferFontSize`, `persist: false`.
            DecreaseBufferFontSize,
            /// Puts the pages', or the focused agent panel's, zoom back.
            /// Zed's `zed::ResetBufferFontSize`, `persist: false`.
            ResetBufferFontSize,
            /// Puts every zoom back, the pages' and the agent panel's.
            /// Zed's `zed::ResetAllZoom`, `persist: false`.
            ResetAllZoom,
            /// Minimizes the window. Zed's `zed::Minimize`; a workspace
            /// handles it, for its window.
            Minimize,
            /// Zooms the window, the platform's way: macOS's zoom; on Linux
            /// it maximizes the window or puts it back, on Windows it
            /// maximizes it. Zed's `zed::Zoom`; a workspace handles it, for
            /// its window.
            Zoom,
        ]
    );
}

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
            /// Pins the active item, or unpins it.
            TogglePinTab,
            /// Unpins every item in the pane.
            UnpinAllTabs,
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
            /// Asks for a name, then makes a new project of that name, a
            /// new 🔬 project's layout in a file named for it, and opens it
            /// in a window of its own. The app handles it, with or without
            /// a window open.
            NewProject,
            /// Opens a project, picked from those the app keeps, in a
            /// window of its own, or shows the window it is open in. The app
            /// handles it.
            OpenProject,
            /// Asks for a new name for the project of the window in front,
            /// whose file follows it. Only a project window handles it.
            RenameProject,
            /// Creates a new item in the active pane: a double-click on the
            /// tab bar, as in Zed. No key or button makes one: cmd-n makes
            /// a project.
            NewFile,
            /// Gives the active item, while it has never been saved to a
            /// file, its first: picked in the save dialog, or for the
            /// untitled project named for the name asked. What has a file
            /// writes it by itself, so it has nothing to save; the workspace
            /// handles the action only while the active item has none (see
            /// [`crate::Item::can_save_as`]). Zed's `workspace::Save`.
            Save,
            /// Save As: what Save does, as an item that can be saved has no
            /// file yet. Zed's `workspace::SaveAs`.
            SaveAs,
            /// Closes the window, once what it holds is written out.
            CloseWindow,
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

pub mod agent {
    use gpui_kit::*;

    actions!(
        agent,
        [
            /// Starts a new, empty thread in the agent panel. Zed's
            /// `agent::NewThread`.
            NewThread,
        ]
    );
}

pub mod app_menu {
    use gpui_kit::*;

    actions!(
        app_menu,
        [
            /// Opens the first of the menus the title bar draws on Linux and
            /// Windows, the app's (see [`crate::application_menu`]). Zed's
            /// `app_menu::OpenApplicationMenu`, which F10 binds with the
            /// name of Zed's first menu.
            OpenApplicationMenu,
        ]
    );
}

/// Where the title bar's menus' bindings apply: in the open menu, as Zed's
/// "ApplicationMenu" context.
const APPLICATION_MENU: Option<&str> = Some("ApplicationMenu");

/// Where the agent panel's bindings apply: anywhere in it, its composer
/// too, as Zed's "AgentPanel" context.
const AGENT_PANEL: Option<&str> = Some("AgentPanel");

/// One of Zed's default keymaps. macOS binds `cmd`, which on Linux and
/// Windows would be the Super or Windows key; the others bind `ctrl` and
/// `alt`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keymap {
    /// `default-macos.json`.
    MacOs,
    /// `default-linux.json`.
    Linux,
    /// `default-windows.json`: Linux's, but close-others is ctrl-shift-alt-t,
    /// and zoom in ctrl-shift-= rather than ctrl-+.
    Windows,
}

impl Keymap {
    /// The keymap for the platform this was built for.
    pub fn current() -> Self {
        if cfg!(target_os = "macos") {
            Self::MacOs
        } else if cfg!(target_os = "windows") {
            Self::Windows
        } else {
            Self::Linux
        }
    }

    /// The bindings in Zed's order. When an action has several, the last
    /// one bound wins, and it is the one the app's own menus show; the
    /// macOS menu bar shows the first.
    pub fn bindings(self) -> Vec<KeyBinding> {
        let mut bindings = match self {
            Self::MacOs => macos_bindings(),
            Self::Linux => linux_windows_bindings("ctrl-alt-t", "ctrl-+"),
            Self::Windows => linux_windows_bindings("ctrl-shift-alt-t", "ctrl-shift-="),
        };
        bindings.extend(match self {
            Self::MacOs => macos_editor_bindings(),
            Self::Linux | Self::Windows => linux_windows_editor_bindings(),
        });
        if self == Self::Windows {
            bindings.push(KeyBinding::new(
                "alt-f4",
                workspace::CloseWindow,
                Some("Workspace"),
            ));
        }
        bindings
    }
}

/// Where editor bindings apply: the text input inside an editor.
const EDITOR_INPUT: Option<&str> = Some("Editor > Input");

/// Zed's macOS `Editor` bindings that gpui-component's editor has actions
/// for. Its arrow keys, backspace, delete, enter and tab are the same on
/// every platform and stay gpui-component's.
fn macos_editor_bindings() -> Vec<KeyBinding> {
    use text::*;
    let ed = EDITOR_INPUT;
    vec![
        KeyBinding::new("ctrl-h", Backspace, ed),
        KeyBinding::new("ctrl-d", Delete, ed),
        KeyBinding::new("cmd-backspace", DeleteToBeginningOfLine, ed),
        KeyBinding::new("cmd-delete", DeleteToEndOfLine, ed),
        KeyBinding::new("alt-backspace", DeleteToPreviousWordStart, ed),
        KeyBinding::new("ctrl-w", DeleteToPreviousWordStart, ed),
        KeyBinding::new("alt-delete", DeleteToNextWordEnd, ed),
        KeyBinding::new("cmd-x", Cut, ed),
        KeyBinding::new("cmd-c", Copy, ed),
        KeyBinding::new("cmd-v", Paste, ed),
        KeyBinding::new("cmd-z", Undo, ed),
        KeyBinding::new("cmd-shift-z", Redo, ed),
        KeyBinding::new("ctrl-p", MoveUp, ed),
        KeyBinding::new("ctrl-n", MoveDown, ed),
        KeyBinding::new("ctrl-b", MoveLeft, ed),
        KeyBinding::new("ctrl-f", MoveRight, ed),
        KeyBinding::new("alt-left", MoveToPreviousWord, ed),
        KeyBinding::new("alt-right", MoveToNextWord, ed),
        KeyBinding::new("cmd-left", MoveHome, ed),
        KeyBinding::new("ctrl-a", MoveHome, ed),
        KeyBinding::new("home", MoveHome, ed),
        KeyBinding::new("cmd-right", MoveEnd, ed),
        KeyBinding::new("ctrl-e", MoveEnd, ed),
        KeyBinding::new("end", MoveEnd, ed),
        KeyBinding::new("cmd-up", MoveToStart, ed),
        KeyBinding::new("cmd-down", MoveToEnd, ed),
        KeyBinding::new("cmd-home", MoveToStart, ed),
        KeyBinding::new("cmd-end", MoveToEnd, ed),
        KeyBinding::new("alt-shift-left", SelectToPreviousWordStart, ed),
        KeyBinding::new("alt-shift-right", SelectToNextWordEnd, ed),
        KeyBinding::new("cmd-shift-up", SelectToStart, ed),
        KeyBinding::new("cmd-shift-down", SelectToEnd, ed),
        KeyBinding::new("cmd-a", SelectAll, ed),
        KeyBinding::new("cmd-shift-left", SelectToStartOfLine, ed),
        KeyBinding::new("shift-home", SelectToStartOfLine, ed),
        KeyBinding::new("ctrl-shift-a", SelectToStartOfLine, ed),
        KeyBinding::new("cmd-shift-right", SelectToEndOfLine, ed),
        KeyBinding::new("shift-end", SelectToEndOfLine, ed),
        KeyBinding::new("ctrl-shift-e", SelectToEndOfLine, ed),
        KeyBinding::new("ctrl-cmd-space", ShowCharacterPalette, ed),
        KeyBinding::new("cmd-[", Outdent, ed),
        KeyBinding::new("cmd-]", Indent, ed),
        // `buffer_search::Deploy`: gpui-component's find bar.
        KeyBinding::new("cmd-f", Search, ed),
    ]
}

/// Zed's Linux `Editor` bindings that gpui-component's editor has actions
/// for. Windows binds the same keys.
fn linux_windows_editor_bindings() -> Vec<KeyBinding> {
    use text::*;
    let ed = EDITOR_INPUT;
    vec![
        KeyBinding::new("ctrl-backspace", DeleteToPreviousWordStart, ed),
        KeyBinding::new("ctrl-delete", DeleteToNextWordEnd, ed),
        KeyBinding::new("shift-delete", Cut, ed),
        KeyBinding::new("ctrl-x", Cut, ed),
        KeyBinding::new("ctrl-insert", Copy, ed),
        KeyBinding::new("ctrl-c", Copy, ed),
        KeyBinding::new("shift-insert", Paste, ed),
        KeyBinding::new("ctrl-v", Paste, ed),
        KeyBinding::new("ctrl-z", Undo, ed),
        KeyBinding::new("ctrl-y", Redo, ed),
        KeyBinding::new("ctrl-shift-z", Redo, ed),
        KeyBinding::new("home", MoveHome, ed),
        KeyBinding::new("end", MoveEnd, ed),
        KeyBinding::new("ctrl-left", MoveToPreviousWord, ed),
        KeyBinding::new("ctrl-right", MoveToNextWord, ed),
        KeyBinding::new("ctrl-home", MoveToStart, ed),
        KeyBinding::new("ctrl-end", MoveToEnd, ed),
        KeyBinding::new("ctrl-shift-left", SelectToPreviousWordStart, ed),
        KeyBinding::new("ctrl-shift-right", SelectToNextWordEnd, ed),
        KeyBinding::new("ctrl-shift-home", SelectToStart, ed),
        KeyBinding::new("ctrl-shift-end", SelectToEnd, ed),
        KeyBinding::new("ctrl-a", SelectAll, ed),
        KeyBinding::new("shift-home", SelectToStartOfLine, ed),
        KeyBinding::new("shift-end", SelectToEndOfLine, ed),
        KeyBinding::new("ctrl-[", Outdent, ed),
        KeyBinding::new("ctrl-]", Indent, ed),
        // `buffer_search::Deploy` and `buffer_search::DeployReplace`.
        KeyBinding::new("ctrl-f", Search, ed),
        KeyBinding::new("ctrl-h", Replace, ed),
    ]
}

/// Binds the keymap for the platform this was built for.
pub fn bind_keys(cx: &mut App) {
    bind_keymap(cx, Keymap::current());
}

/// Binds `keymap`, whatever the platform. Tests bind [`Keymap::MacOs`].
pub fn bind_keymap(cx: &mut App, keymap: Keymap) {
    cx.bind_keys(keymap.bindings());
}

fn macos_bindings() -> Vec<KeyBinding> {
    use pane::*;
    use workspace::*;

    let pane = Some("Pane");
    let ws = Some("Workspace");
    let mut bindings = vec![
        KeyBinding::new("cmd-q", app::Quit, None),
        KeyBinding::new("cmd-m", app::Minimize, None),
        KeyBinding::new("cmd-,", app::OpenSettings, None),
        // Zed binds = as well as +, which is shift-= on a US layout, = first.
        // The macOS menu bar shows an action's first binding, so + goes
        // first here, for View's Zoom In to read ⌘+ (Zed's reads ⌘=).
        KeyBinding::new("cmd-+", app::IncreaseBufferFontSize, None),
        KeyBinding::new("cmd-=", app::IncreaseBufferFontSize, None),
        KeyBinding::new("cmd--", app::DecreaseBufferFontSize, None),
        KeyBinding::new("cmd-0", app::ResetBufferFontSize, None),
        KeyBinding::new("cmd-o", OpenProject, None),
        KeyBinding::new("cmd-shift-w", CloseWindow, None),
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
        KeyBinding::new("cmd-k shift-enter", TogglePinTab, pane),
        KeyBinding::new("ctrl-0", ActivateLastItem, pane),
        // Zed's "Editor" binding: it splits an editor, not the 🔬 tab or an
        // empty pane. Bound first so menus show Zed's pane binding, cmd-k
        // right.
        KeyBinding::new("cmd-\\", SplitRight, Some("Editor")),
        KeyBinding::new("cmd-k up", SplitUp, pane),
        KeyBinding::new("cmd-k down", SplitDown, pane),
        KeyBinding::new("cmd-k left", SplitLeft, pane),
        KeyBinding::new("cmd-k right", SplitRight, pane),
        KeyBinding::new("cmd-b", ToggleLeftDock, ws),
        KeyBinding::new("cmd-shift-t", ReopenClosedItem, ws),
        KeyBinding::new("cmd-w", CloseActiveItem, ws),
        KeyBinding::new("ctrl-alt-w", CloseActiveDock, ws),
        // Bound in the workspace, not without a context, which would match
        // as deep as any context and so beat the agent panel's cmd-n. The
        // macOS menu bar shows it all the same, and the app handles it.
        KeyBinding::new("cmd-n", NewProject, ws),
        KeyBinding::new("cmd-s", Save, ws),
        KeyBinding::new("cmd-shift-s", SaveAs, ws),
        KeyBinding::new("cmd-k cmd-left", ActivatePaneLeft, ws),
        KeyBinding::new("cmd-k cmd-right", ActivatePaneRight, ws),
        KeyBinding::new("cmd-k cmd-up", ActivatePaneUp, ws),
        KeyBinding::new("cmd-k cmd-down", ActivatePaneDown, ws),
        KeyBinding::new("cmd-k shift-left", SwapPaneLeft, ws),
        KeyBinding::new("cmd-k shift-right", SwapPaneRight, ws),
        KeyBinding::new("cmd-k shift-up", SwapPaneUp, ws),
        KeyBinding::new("cmd-k shift-down", SwapPaneDown, ws),
        KeyBinding::new("cmd-n", agent::NewThread, AGENT_PANEL),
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
    bindings
}

/// Linux and Windows agree except for close-others, which Windows moves off
/// ctrl-alt (AltGr on many layouts), and the second key for zooming in,
/// which Windows binds as ctrl-shift-=.
fn linux_windows_bindings(close_other_items: &str, zoom_in: &str) -> Vec<KeyBinding> {
    use pane::*;
    use workspace::*;

    let pane = Some("Pane");
    let ws = Some("Workspace");
    let mut bindings = vec![
        KeyBinding::new("ctrl-q", app::Quit, None),
        KeyBinding::new("ctrl-,", app::OpenSettings, None),
        KeyBinding::new("ctrl-=", app::IncreaseBufferFontSize, None),
        KeyBinding::new(zoom_in, app::IncreaseBufferFontSize, None),
        KeyBinding::new("ctrl--", app::DecreaseBufferFontSize, None),
        KeyBinding::new("ctrl-0", app::ResetBufferFontSize, None),
        KeyBinding::new("ctrl-o", OpenProject, None),
        KeyBinding::new("ctrl-shift-w", CloseWindow, None),
        // Zed binds ctrl-tab to its tab switcher, which the shell lacks; the
        // switcher's own context steps through tabs with it.
        KeyBinding::new("ctrl-shift-tab", ActivatePreviousItem, pane),
        KeyBinding::new("ctrl-tab", ActivateNextItem, pane),
        KeyBinding::new("ctrl-pageup", ActivatePreviousItem, pane),
        KeyBinding::new("ctrl-pagedown", ActivateNextItem, pane),
        KeyBinding::new("ctrl-shift-pageup", SwapItemLeft, pane),
        KeyBinding::new("ctrl-shift-pagedown", SwapItemRight, pane),
        KeyBinding::new("ctrl-f4", CloseActiveItem, pane),
        KeyBinding::new("ctrl-w", CloseActiveItem, pane),
        KeyBinding::new(close_other_items, CloseOtherItems, pane),
        KeyBinding::new("ctrl-alt-shift-w", CloseInactiveTabsAndPanes, pane),
        KeyBinding::new("ctrl-k e", CloseItemsToTheLeft, pane),
        KeyBinding::new("ctrl-k t", CloseItemsToTheRight, pane),
        KeyBinding::new("ctrl-k w", CloseAllItems, pane),
        KeyBinding::new("ctrl-k ctrl-w", CloseAllItemsAndPanes, pane),
        KeyBinding::new("ctrl-k shift-enter", TogglePinTab, pane),
        KeyBinding::new("alt-0", ActivateLastItem, pane),
        // As on macOS: Zed's "Editor" binding, bound first.
        KeyBinding::new("ctrl-\\", SplitRight, Some("Editor")),
        KeyBinding::new("ctrl-k up", SplitUp, pane),
        KeyBinding::new("ctrl-k down", SplitDown, pane),
        KeyBinding::new("ctrl-k left", SplitLeft, pane),
        KeyBinding::new("ctrl-k right", SplitRight, pane),
        // In the workspace, as on macOS.
        KeyBinding::new("ctrl-n", NewProject, ws),
        KeyBinding::new("ctrl-n", agent::NewThread, AGENT_PANEL),
        KeyBinding::new("ctrl-s", Save, ws),
        KeyBinding::new("ctrl-shift-s", SaveAs, ws),
        KeyBinding::new("ctrl-b", ToggleLeftDock, ws),
        KeyBinding::new("ctrl-shift-t", ReopenClosedItem, ws),
        KeyBinding::new("ctrl-k ctrl-left", ActivatePaneLeft, ws),
        KeyBinding::new("ctrl-k ctrl-right", ActivatePaneRight, ws),
        KeyBinding::new("ctrl-k ctrl-up", ActivatePaneUp, ws),
        KeyBinding::new("ctrl-k ctrl-down", ActivatePaneDown, ws),
        KeyBinding::new("ctrl-k shift-left", SwapPaneLeft, ws),
        KeyBinding::new("ctrl-k shift-right", SwapPaneRight, ws),
        KeyBinding::new("ctrl-k shift-up", SwapPaneUp, ws),
        KeyBinding::new("ctrl-k shift-down", SwapPaneDown, ws),
        KeyBinding::new("ctrl-f4", CloseActiveItem, ws),
        KeyBinding::new("ctrl-w", CloseActiveItem, ws),
        KeyBinding::new("ctrl-alt-w", CloseActiveDock, ws),
        // The title bar's menus, which macOS draws in its menu bar instead.
        // In an open menu F10 closes it, and the left and right keys,
        // which it leaves to the bar, step through the menus.
        KeyBinding::new("f10", app_menu::OpenApplicationMenu, ws),
        KeyBinding::new("f10", base::actions::Cancel, APPLICATION_MENU),
    ];
    // The same keys in both contexts: inside a pane, "Pane" is the deeper
    // context and picks a tab; elsewhere (the dock) they pick a pane.
    for ix in 0..9 {
        bindings.push(KeyBinding::new(
            &format!("alt-{}", ix + 1),
            ActivateItem(ix),
            pane,
        ));
        bindings.push(KeyBinding::new(
            &format!("alt-{}", ix + 1),
            ActivatePane(ix),
            ws,
        ));
    }
    bindings
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Action, Keystroke};

    use super::{Keymap, app, pane::*};
    use crate::pane::binding_label;

    /// The label a menu shows for `action`: its last binding, which wins.
    fn label(keymap: Keymap, action: &dyn Action) -> Option<String> {
        keymap
            .bindings()
            .iter()
            .rev()
            .find(|binding| binding.action().partial_eq(action))
            .map(binding_label)
    }

    #[test]
    fn menu_labels_come_from_the_keymap_in_the_platform_notation() {
        if cfg!(target_os = "macos") {
            assert_eq!(label(Keymap::MacOs, &CloseItemsToTheLeft).unwrap(), "⌘K E");
            assert_eq!(label(Keymap::MacOs, &SplitRight).unwrap(), "⌘K →");
            assert_eq!(label(Keymap::Linux, &CloseItemsToTheLeft).unwrap(), "⌃K E");
        } else {
            assert_eq!(
                label(Keymap::Linux, &CloseItemsToTheLeft).unwrap(),
                "Ctrl+K E"
            );
            assert_eq!(label(Keymap::Linux, &SplitRight).unwrap(), "Ctrl+K Right");
            assert_eq!(label(Keymap::Linux, &CloseActiveItem).unwrap(), "Ctrl+W");
            assert_eq!(
                label(Keymap::Linux, &CloseOtherItems).unwrap(),
                "Ctrl+Alt+T"
            );
            assert_eq!(
                label(Keymap::Windows, &CloseOtherItems).unwrap(),
                "Ctrl+Alt+Shift+T"
            );
        }
    }

    #[test]
    fn quit_is_bound_per_platform() {
        let quit = |keymap: Keymap| {
            keymap
                .bindings()
                .iter()
                .find(|binding| binding.action().partial_eq(&app::Quit))
                .map(|binding| binding.keystrokes()[0].inner().clone())
        };
        let cmd_q = Keystroke::parse("cmd-q").unwrap();
        let ctrl_q = Keystroke::parse("ctrl-q").unwrap();
        assert_eq!(quit(Keymap::MacOs), Some(cmd_q));
        assert_eq!(quit(Keymap::Linux), Some(ctrl_q.clone()));
        assert_eq!(quit(Keymap::Windows), Some(ctrl_q));
    }

    #[test]
    fn zoom_is_bound_as_in_zed() {
        // Compared as keystrokes: the platform modifier prints as "super"
        // off macOS.
        let keys = |keymap: Keymap, action: &dyn Action| -> Vec<Keystroke> {
            keymap
                .bindings()
                .iter()
                .filter(|binding| binding.action().partial_eq(action))
                .map(|binding| binding.keystrokes()[0].inner().clone())
                .collect()
        };
        let parse = |keys: &[&str]| -> Vec<Keystroke> {
            keys.iter()
                .map(|key| Keystroke::parse(key).unwrap())
                .collect()
        };
        let zoom_in = app::IncreaseBufferFontSize;
        // + first on macOS, for the menu bar (see `menus.rs`'s tests).
        let macos = keys(Keymap::MacOs, &zoom_in);
        assert_eq!(macos, parse(&["cmd-+", "cmd-="]));
        let linux = keys(Keymap::Linux, &zoom_in);
        assert_eq!(linux, parse(&["ctrl-=", "ctrl-+"]));
        let windows = keys(Keymap::Windows, &zoom_in);
        assert_eq!(windows, parse(&["ctrl-=", "ctrl-shift-="]));
        for (keymap, modifier) in [
            (Keymap::MacOs, "cmd"),
            (Keymap::Linux, "ctrl"),
            (Keymap::Windows, "ctrl"),
        ] {
            let out = keys(keymap, &app::DecreaseBufferFontSize);
            assert_eq!(out, parse(&[&format!("{modifier}--")]));
            let reset = keys(keymap, &app::ResetBufferFontSize);
            assert_eq!(reset, parse(&[&format!("{modifier}-0")]));
            // Reset All Zoom is in the View menu only, as in Zed.
            assert!(keys(keymap, &app::ResetAllZoom).is_empty());
        }
    }
}
