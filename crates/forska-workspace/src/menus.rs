//! The menu bar, after Zed's `app_menus`: the app menu, with Zed's Settings
//! submenu, File, and a View menu that starts, as Zed's does, with Zoom In,
//! Zoom Out, Reset Zoom and Reset All Zoom, and for now then holds only
//! Toggle Left Dock. macOS shows each item's bound shortcut beside it, so
//! Toggle Left Dock reads ⌘B and Open Settings ⌘,.

use gpui_kit::*;

use crate::actions::{
    app::{
        DecreaseBufferFontSize, IncreaseBufferFontSize, OpenProjectSettings, OpenSettings, Quit,
        ResetAllZoom, ResetBufferFontSize,
    },
    workspace::{CloseWindow, NewFile, Open, Save, SaveAs, ToggleLeftDock},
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
