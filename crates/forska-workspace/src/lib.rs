//! A workspace shell modelled on Zed's: tabbed panes that split and nest by
//! dragging tabs, and a left dock toggled with cmd-b.
//!
//! Content plugs in through two traits: [`Item`] for what a tab shows and
//! [`Panel`] for what the dock shows. The shell itself has no content.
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
mod dock;
mod icons;
mod item;
mod pane;
mod pane_group;
mod panel;
pub mod placeholder;
mod tab;
pub mod theme;
mod workspace;

pub use actions::{bind_keys, pane as pane_actions, workspace as workspace_actions};
pub use dock::{Dock, DockPosition, DraggedDock, RESIZE_HANDLE_SIZE};
pub use item::{Item, ItemHandle, TabContentParams};
pub use pane::{
    DROP_TARGET_SIZE, DraggedTab, Event as PaneEvent, Pane, Side, SplitMode, move_item,
};
pub use pane_group::{HANDLE_HITBOX_SIZE, Member, PaneAxis, PaneGroup, SplitDirection};
pub use panel::{DEFAULT_PANEL_WIDTH, Panel, PanelHandle};
pub use tab::{TAB_CONTAINER_HEIGHT, TAB_CONTENT_HEIGHT};
pub use workspace::{TITLE_BAR_HEIGHT, Workspace};

/// Loads the font and theme and binds the keys. Call after `gpui_kit::init`.
pub fn init(cx: &mut gpui_kit::App) {
    theme::init(cx);
    actions::bind_keys(cx);
}
