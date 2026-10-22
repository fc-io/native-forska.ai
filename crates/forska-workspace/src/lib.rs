//! A workspace shell modelled on Zed's: tabbed panes that split and nest by
//! dragging tabs, and a left dock toggled with cmd-b (ctrl-b on Linux and
//! Windows).
//!
//! Content plugs in through two traits: [`Item`] for what a tab shows and
//! [`Panel`] for what the dock shows. [`editor::Editor`] is a text editor
//! item, after Zed's, and [`tree::TreeItem`] the permanent 🔬 tab;
//! [`agent::AgentPanel`] is a chat about the app's contents, after Zed's
//! agent panel.
//!
//! ```no_run
//! use forska_workspace::{Workspace, placeholder::{PlaceholderItem, PlaceholderPanel}};
//! use gpui_kit::*;
//!
//! gpui_kit::application().run(|cx| {
//!     gpui_kit::init(cx);
//!     forska_workspace::init(cx);
//!     gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
//!         cx.new(|cx| {
//!             let mut workspace = Workspace::new(window, cx);
//!             let item = cx.new(PlaceholderItem::untitled);
//!             workspace.add_item_to_active_pane(Box::new(item), true, window, cx);
//!             workspace.add_panel(cx.new(PlaceholderPanel::new), window, cx);
//!             workspace
//!         })
//!     })
//!     .unwrap();
//! });
//! ```

mod actions;
pub mod agent;
pub mod ai_classifiers;
pub mod analyses;
pub mod data_sources;
mod dock;
pub mod editor;
pub mod groups;
mod icons;
mod item;
pub mod layout;
pub mod level;
mod list_page;
mod menus;
mod pane;
mod pane_group;
mod panel;
pub mod placeholder;
pub mod records;
pub mod reviews;
pub mod rows;
pub mod settings;
pub mod setup;
mod tab;
pub mod theme;
pub mod tree;
mod window_controls;
mod workspace;
pub mod zoom;

pub use actions::{
    Keymap, agent as agent_actions, app as app_actions, bind_keymap, bind_keys,
    pane as pane_actions, workspace as workspace_actions,
};
pub use dock::{Dock, DockPosition, DraggedDock, RESIZE_HANDLE_SIZE};
pub use item::{Item, ItemHandle, SaveIntent, TabContentParams, tab_details};
pub use menus::{APP_NAME, app_menus};
pub use pane::{
    DROP_TARGET_SIZE, DraggedTab, Event as PaneEvent, Pane, Side, SplitMode, move_item,
};
pub use pane_group::{HANDLE_HITBOX_SIZE, Member, PaneAxis, PaneGroup, SplitDirection};
pub use panel::{DEFAULT_PANEL_WIDTH, Panel, PanelHandle};
pub use tab::{TAB_CONTAINER_HEIGHT, TAB_CONTENT_HEIGHT};
pub use workspace::{TITLE_BAR_HEIGHT, Workspace, normalize_path, quit, register_path_opener};

/// Loads the font and theme and binds this platform's keys. Call after
/// `gpui_kit::init`.
pub fn init(cx: &mut gpui_kit::App) {
    init_with_keymap(cx, Keymap::current());
}

/// [`init`] with a given keymap, so tests see the same keys on every
/// platform.
pub fn init_with_keymap(cx: &mut gpui_kit::App, keymap: Keymap) {
    theme::init(cx);
    actions::bind_keymap(cx, keymap);
    editor::init(cx);
    settings::init(cx);
}
