//! The menu bar, after Zed's `app_menus`: the app menu, with Zed's Settings
//! submenu, which ends with Open Settings Folder, File, which starts with Create New Project… and Open Project…
//! (see [`crate::projects`]), then has Save, Save As… and Rename Project…
//! and no New File or Open…, and a View menu that starts, as Zed's does, with Zoom In, Zoom
//! Out, Reset Zoom and Reset All Zoom, and after a separator for now holds
//! only Toggle Left Dock. A new untitled file comes from a double-click on
//! a pane's tab bar, as in Zed; no button makes one.
//!
//! Save and Save As apply only while the focused window's active tab has
//! never been saved to a file, the untitled 🔬 project or an untitled
//! editor, and do the same: the name dialog for the project, the save
//! dialog for the editor. What has a file writes it by itself, so for it
//! they are greyed out, as GPUI greys out an item no element on the focused
//! path handles (see [`workspace::Item::can_save_as`]), and with no window
//! open. Rename Project… applies only in a project window, whose workspace
//! alone handles it (see [`crate::window`]).
//!
//! macOS shows each item's shortcut beside it: GPUI picks the action's
//! first binding with no context or one a workspace's editor matches, not
//! the last, which wins and which the app's own menus show. So Create New
//! Project… reads ⌘N (Zed's New File key), Open Project… ⌘O (Zed's Open…),
//! Save ⌘S, Save As… ⇧⌘S, Rename Project… no key, Zoom In ⌘+ (bound before ⌘=, unlike Zed), Zoom
//! Out ⌘-, Reset Zoom ⌘0, Toggle Left Dock ⌘B and Open Settings ⌘,; Reset
//! All Zoom has no key, as in Zed.
//!
//! Linux and Windows have no menu bar: there each window's title bar draws
//! these menus, as Zed's does (see [`workspace::application_menu`]), with
//! the Settings submenu's items in its place and each item's last binding.

use gpui_kit::*;
use workspace::actions::{
    app::{
        DecreaseBufferFontSize, IncreaseBufferFontSize, OpenProjectSettings, OpenSettings,
        OpenSettingsFolder, Quit, ResetAllZoom, ResetBufferFontSize,
    },
    workspace::{
        CloseWindow, NewProject, OpenProject, RenameProject, Save, SaveAs, ToggleLeftDock,
    },
};

/// The app's name, as the menu bar, the window and the bundles show it.
pub const APP_NAME: &str = "forska.ai";

/// The menus to install with `cx.set_menus`, in Zed's order.
pub fn app_menus() -> Vec<Menu> {
    vec![
        Menu {
            name: APP_NAME.into(),
            items: vec![
                MenuItem::submenu(Menu {
                    name: "Settings".into(),
                    items: vec![
                        MenuItem::action("Open Settings", OpenSettings),
                        MenuItem::action("Open Project Settings", OpenProjectSettings),
                        MenuItem::separator(),
                        // The folder of the project files, in Finder, File
                        // Explorer or the Linux file manager (see
                        // `project::app_folders`).
                        MenuItem::action("Open Settings Folder", OpenSettingsFolder),
                    ],
                    disabled: false,
                }),
                MenuItem::separator(),
                MenuItem::action(format!("Quit {APP_NAME}"), Quit),
            ],
            disabled: false,
        },
        Menu {
            name: "File".into(),
            items: vec![
                // Each opens a dialog, then a window of its own on the
                // project (see `projects`).
                MenuItem::action("Create New Project…", NewProject),
                MenuItem::action("Open Project…", OpenProject),
                MenuItem::separator(),
                // Only for what has never been saved to a file; the rest
                // saves itself, and they are greyed out.
                MenuItem::action("Save", Save),
                MenuItem::action("Save As…", SaveAs),
                // Only in a project window.
                MenuItem::action("Rename Project…", RenameProject),
                MenuItem::separator(),
                MenuItem::action("Close Window", CloseWindow),
            ],
            disabled: false,
        },
        Menu {
            name: "View".into(),
            items: vec![
                MenuItem::action("Zoom In", IncreaseBufferFontSize),
                MenuItem::action("Zoom Out", DecreaseBufferFontSize),
                MenuItem::action("Reset Zoom", ResetBufferFontSize),
                MenuItem::action("Reset All Zoom", ResetAllZoom),
                MenuItem::separator(),
                MenuItem::action("Toggle Left Dock", ToggleLeftDock),
            ],
            disabled: false,
        },
    ]
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Action, KeyBinding, KeyContext, Keystroke, MenuItem};

    use super::app_menus;
    use workspace::{actions::Keymap, binding_label};

    /// The binding the macOS menu bar shows for `action`, picked as GPUI's
    /// `create_menu_item` does: the first with no context or one that a
    /// workspace's pane's editor matches, else the first.
    fn menu_bar_binding(keymap: Keymap, action: &dyn Action) -> Option<KeyBinding> {
        let mut workspace = KeyContext::new_with_defaults();
        workspace.add("Workspace");
        let mut pane = KeyContext::new_with_defaults();
        pane.add("Pane");
        let mut editor = KeyContext::new_with_defaults();
        editor.add("Editor");
        pane.extend(&editor);
        workspace.extend(&pane);
        let contexts = [workspace];
        let bindings: Vec<_> = keymap
            .bindings()
            .into_iter()
            .filter(|binding| binding.action().partial_eq(action))
            .collect();
        bindings
            .iter()
            .find(|binding| {
                let predicate = binding.predicate();
                predicate.is_none_or(|predicate| predicate.eval(&contexts))
            })
            .or(bindings.first())
            .cloned()
    }

    #[test]
    fn the_file_menu_opens_and_saves_projects() {
        let file = app_menus()
            .into_iter()
            .find(|menu| menu.name.as_ref() == "File")
            .expect("a File menu");
        // Each row's name, and `None` for a separator.
        let names: Vec<_> = file
            .items
            .iter()
            .map(|item| match item {
                MenuItem::Action { name, .. } => Some(name.as_ref()),
                MenuItem::Separator => None,
                _ => panic!("File holds actions and separators"),
            })
            .collect();
        assert_eq!(
            names,
            [
                Some("Create New Project…"),
                Some("Open Project…"),
                None,
                Some("Save"),
                Some("Save As…"),
                Some("Rename Project…"),
                None,
                Some("Close Window"),
            ]
        );
        // The project items have Zed's New File and Open… keys, and Save
        // and Save As Zed's.
        let keyed = [
            &file.items[0],
            &file.items[1],
            &file.items[3],
            &file.items[4],
        ];
        for (keymap, keys) in [
            (Keymap::MacOs, ["cmd-n", "cmd-o", "cmd-s", "cmd-shift-s"]),
            (
                Keymap::Linux,
                ["ctrl-n", "ctrl-o", "ctrl-s", "ctrl-shift-s"],
            ),
            (
                Keymap::Windows,
                ["ctrl-n", "ctrl-o", "ctrl-s", "ctrl-shift-s"],
            ),
        ] {
            let bound: Vec<_> = keyed
                .iter()
                .map(|item| {
                    let MenuItem::Action { action, .. } = item else {
                        unreachable!()
                    };
                    let binding = menu_bar_binding(keymap, &**action).expect("a key");
                    binding.keystrokes()[0].inner().clone()
                })
                .collect();
            let keys = keys.map(|key| Keystroke::parse(key).unwrap());
            assert_eq!(bound, keys, "{keymap:?}");
        }
        if cfg!(target_os = "macos") {
            let labels: Vec<_> = keyed
                .iter()
                .map(|item| {
                    let MenuItem::Action { action, .. } = item else {
                        unreachable!()
                    };
                    menu_bar_binding(Keymap::MacOs, &**action).map(|b| binding_label(&b))
                })
                .collect();
            let labels: Vec<_> = labels.iter().map(|label| label.as_deref()).collect();
            assert_eq!(labels, [Some("⌘N"), Some("⌘O"), Some("⌘S"), Some("⇧⌘S")]);
        }
        // Rename Project… has no key.
        let MenuItem::Action { action, .. } = &file.items[5] else {
            unreachable!()
        };
        for keymap in [Keymap::MacOs, Keymap::Linux, Keymap::Windows] {
            assert!(menu_bar_binding(keymap, &**action).is_none(), "{keymap:?}");
        }
        // A new file has no key: a double-click on the tab bar makes one.
        for keymap in [Keymap::MacOs, Keymap::Linux, Keymap::Windows] {
            let bound = keymap
                .bindings()
                .into_iter()
                .any(|binding| binding.action().name() == "workspace::NewFile");
            assert!(!bound, "{keymap:?} binds a new file");
        }
    }

    #[test]
    fn the_view_menu_shows_the_zoom_shortcuts() {
        let view = app_menus()
            .into_iter()
            .find(|menu| menu.name.as_ref() == "View")
            .expect("a View menu");
        // Each row's name and binding; `None` for the separator.
        let rows: Vec<_> = view
            .items
            .iter()
            .map(|item| match item {
                MenuItem::Action { name, action, .. } => {
                    Some((name.as_ref(), menu_bar_binding(Keymap::MacOs, &**action)))
                }
                MenuItem::Separator => None,
                _ => panic!("View holds actions and separators"),
            })
            .collect();

        // Compared as keystrokes, which read the same on every platform.
        let keys: Vec<_> = rows
            .iter()
            .map(|row| {
                row.as_ref().map(|(name, binding)| {
                    let key = binding.as_ref().map(|b| b.keystrokes()[0].inner().clone());
                    (*name, key)
                })
            })
            .collect();
        let key = |key: &str| Some(Keystroke::parse(key).unwrap());
        assert_eq!(
            keys,
            [
                Some(("Zoom In", key("cmd-+"))),
                Some(("Zoom Out", key("cmd--"))),
                Some(("Reset Zoom", key("cmd-0"))),
                Some(("Reset All Zoom", None)),
                None,
                Some(("Toggle Left Dock", key("cmd-b"))),
            ]
        );

        // And as the menu bar writes them, which only macOS has.
        if cfg!(target_os = "macos") {
            let labels: Vec<_> = rows
                .iter()
                .flatten()
                .map(|(name, binding)| (*name, binding.as_ref().map(binding_label)))
                .collect();
            let label = |label: &str| Some(label.to_string());
            assert_eq!(
                labels,
                [
                    ("Zoom In", label("⌘+")),
                    ("Zoom Out", label("⌘-")),
                    ("Reset Zoom", label("⌘0")),
                    ("Reset All Zoom", None),
                    ("Toggle Left Dock", label("⌘B")),
                ]
            );
        }
    }
}
