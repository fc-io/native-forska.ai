//! The settings pages that the app menu's Settings submenu opens, as Zed's
//! Open Settings and Open Project Settings do: a tab for each, shown again
//! rather than opened twice. They have no content yet.

use gpui_kit::*;

use crate::{item::Item, theme};

/// Whose settings a page holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsScope {
    /// The user's, for every project.
    User,
    /// The open project's.
    Project,
}

impl SettingsScope {
    /// The page's tab title.
    pub fn title(self) -> &'static str {
        match self {
            Self::User => "Settings",
            Self::Project => "Project Settings",
        }
    }
}

pub struct SettingsPage {
    scope: SettingsScope,
    focus_handle: FocusHandle,
}

impl SettingsPage {
    pub fn new(scope: SettingsScope, cx: &mut Context<Self>) -> Self {
        Self {
            scope,
            focus_handle: cx.focus_handle(),
        }
    }

    pub fn scope(&self) -> SettingsScope {
        self.scope
    }
}

impl Focusable for SettingsPage {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Item for SettingsPage {
    fn tab_content_text(&self, _: &App) -> SharedString {
        self.scope.title().into()
    }

    fn can_split(&self) -> bool {
        true
    }

    fn clone_on_split(&self, _: &mut Window, cx: &mut Context<Self>) -> Option<Entity<Self>> {
        let scope = self.scope;
        Some(cx.new(|cx| Self::new(scope, cx)))
    }
}

impl Render for SettingsPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("settings-page")
            .track_focus(&self.focus_handle)
            .size_full()
            .bg(theme::colors(cx).editor_background)
    }
}
