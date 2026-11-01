//! A workspace shell modelled on Zed's: tabbed panes that split and nest by
//! dragging tabs, and a left dock toggled with cmd-b (ctrl-b on Linux and
//! Windows).
//!
//! Content plugs in through two traits: [`Item`] for what a tab shows and
//! [`Panel`] for what the dock shows. The crates that depend on this one
//! supply them: the editor's text editor, the project's 🔬 tab and pages,
//! and the agent's chat panel. [`actions`] holds every action and the
//! keymap, as Zed's `zed_actions` and default keymaps do. An action this
//! crate binds but another handles, such as Open Settings, is registered by
//! that crate with [`Workspace::register_action`], and files open as the
//! item the editor registers with [`register_path_opener`].
//!
//! Items keep what they hold as it changes, and the workspace keeps its
//! panes and tabs in the session, in `db`, to bring them back on the next
//! launch. Save and Save As only give an item that has never been saved to
//! a file its first ([`Item::can_save_as`]); the workspace handles them
//! only while the active item is one, so the menu bar greys them out
//! otherwise. The menu bar is macOS's; on Linux and Windows the title bar
//! draws the menus the app sets ([`application_menu`]), as Zed's does.
//!
//! It depends on `ui` and `db`.
//!
//! ```no_run
//! use gpui_kit::*;
//! use workspace::{Workspace, placeholder::{PlaceholderItem, PlaceholderPanel}};
//!
//! gpui_kit::application().run(|cx| {
//!     gpui_kit::init(cx);
//!     ui::init(cx);
//!     workspace::init(cx);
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

pub mod actions;
pub mod application_menu;
mod dock;
mod item;
mod pane;
mod pane_group;
mod panel;
pub mod placeholder;
mod tab;
mod window_controls;
mod workspace;

pub use actions::{
    Keymap, agent as agent_actions, app as app_actions, bind_keymap, bind_keys,
    pane as pane_actions, workspace as workspace_actions,
};
pub use dock::{Dock, DockPosition, DraggedDock, RESIZE_HANDLE_SIZE};
pub use item::{
    Item, ItemHandle, SerializedItem, Severity, TabContentParams, TabIndicator, UNSAVED_LABEL,
    tab_details,
};
pub use pane::{
    DROP_TARGET_SIZE, DraggedTab, Event as PaneEvent, Pane, Side, SplitMode, binding_label,
    menu_entry, move_item,
};
pub use pane_group::{HANDLE_HITBOX_SIZE, Member, PaneAxis, PaneGroup, SplitDirection};
pub use panel::{DEFAULT_PANEL_WIDTH, Panel, PanelHandle};
pub use tab::{TAB_CONTAINER_HEIGHT, TAB_CONTENT_HEIGHT, TabBarButton};
pub use workspace::{
    CLOSED_ITEM_MAX_AGE_MS, FLUSH_TIMEOUT, SerializedClosed, SerializedMember, SerializedPane,
    SerializedTab, SerializedWorkspace, TITLE_BAR_HEIGHT, Workspace, normalize_path, quit,
    register_item_deserializer, register_path_opener, window_session_key,
};

/// Binds this platform's keys. Call after `ui::init`.
pub fn init(cx: &mut gpui_kit::App) {
    init_with_keymap(cx, Keymap::current());
}

/// [`init`] with a given keymap, so tests see the same keys on every
/// platform.
pub fn init_with_keymap(cx: &mut gpui_kit::App, keymap: Keymap) {
    actions::bind_keymap(cx, keymap);
}
