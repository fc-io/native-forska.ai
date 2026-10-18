//! The Row Settings page, which the "Row Settings" item of a 🔬 row's "…"
//! menu opens, or shows where it is open. It has no content yet.

use gpui_kit::*;

use crate::{item::Item, theme, workspace::Workspace};

/// The page's tab title, and the menu item that opens it.
pub const ROW_SETTINGS_TITLE: &str = "Row Settings";

pub struct RowSettingsPage {
    focus_handle: FocusHandle,
}

impl RowSettingsPage {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
        }
    }
}

/// Shows the Row Settings page: the open one, in the active pane first,
/// else a new one after the active pane's active tab.
pub fn open_row_settings(
    workspace: &mut Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    workspace.show_or_add_item(
        |_: &RowSettingsPage| true,
        |_, cx| RowSettingsPage::new(cx),
        window,
        cx,
    );
}

impl Focusable for RowSettingsPage {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Item for RowSettingsPage {
    fn tab_content_text(&self, _: &App) -> SharedString {
        ROW_SETTINGS_TITLE.into()
    }

    fn can_split(&self) -> bool {
        true
    }

    fn clone_on_split(&self, _: &mut Window, cx: &mut Context<Self>) -> Option<Entity<Self>> {
        Some(cx.new(Self::new))
    }
}

impl Render for RowSettingsPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("row-settings-page")
            .track_focus(&self.focus_handle)
            .size_full()
            .bg(theme::colors(cx).editor_background)
    }
}
