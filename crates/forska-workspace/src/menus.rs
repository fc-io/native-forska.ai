//! The menu bar, after Zed's `app_menus`: the app menu, File, and a View
//! menu that for now holds only Toggle Left Dock. macOS shows each item's
//! bound shortcut beside it, so Toggle Left Dock reads ⌘B.

use gpui_kit::*;

use crate::actions::{
    app::Quit,
    workspace::{CloseWindow, NewFile, Open, Save, SaveAs, ToggleLeftDock},
};

/// The menus to install with `cx.set_menus`, in Zed's order.
pub fn app_menus() -> Vec<Menu> {
    vec![
        Menu {
            name: "Forska".into(),
            items: vec![MenuItem::action("Quit Forska", Quit)],
            disabled: false,
        },
        Menu {
            name: "File".into(),
            items: vec![
                MenuItem::action("New File", NewFile),
                MenuItem::action("Open…", Open),
                MenuItem::separator(),
                MenuItem::action("Save", Save),
                MenuItem::action("Save As…", SaveAs),
                MenuItem::separator(),
                MenuItem::action("Close Window", CloseWindow),
            ],
            disabled: false,
        },
        Menu {
            name: "View".into(),
            items: vec![MenuItem::action("Toggle Left Dock", ToggleLeftDock)],
            disabled: false,
        },
    ]
}
