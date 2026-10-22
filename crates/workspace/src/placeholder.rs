//! Stand-in content for the demo binary and tests. The shell does not use
//! these; it only sees [`Item`] and [`Panel`].

use std::sync::atomic::{AtomicUsize, Ordering};

use gpui_kit::*;
use ui::theme;

use crate::{item::Item, panel::Panel};

static NEXT_UNTITLED: AtomicUsize = AtomicUsize::new(1);

/// An empty document tab.
pub struct PlaceholderItem {
    title: SharedString,
    focus_handle: FocusHandle,
}

impl PlaceholderItem {
    pub fn new(title: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        Self {
            title: title.into(),
            focus_handle: cx.focus_handle(),
        }
    }

    /// "Untitled 1", "Untitled 2", … numbered across the process.
    pub fn untitled(cx: &mut Context<Self>) -> Self {
        let n = NEXT_UNTITLED.fetch_add(1, Ordering::Relaxed);
        Self::new(format!("Untitled {n}"), cx)
    }

    pub fn title(&self) -> &SharedString {
        &self.title
    }
}

impl Focusable for PlaceholderItem {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Item for PlaceholderItem {
    fn tab_content_text(&self, _: &App) -> SharedString {
        self.title.clone()
    }

    fn can_split(&self) -> bool {
        true
    }

    fn clone_on_split(&self, _: &mut Window, cx: &mut Context<Self>) -> Option<Entity<Self>> {
        let title = self.title.clone();
        Some(cx.new(|cx| Self::new(title, cx)))
    }
}

impl Render for PlaceholderItem {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme::colors(cx);
        div()
            .id("placeholder-item")
            .track_focus(&self.focus_handle)
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(colors.editor_background)
            .text_size(theme::TEXT_UI_SIZE)
            .text_color(colors.text_placeholder)
            .child(self.title.clone())
    }
}

/// An empty panel for the left dock.
pub struct PlaceholderPanel {
    focus_handle: FocusHandle,
}

impl PlaceholderPanel {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
        }
    }
}

impl Focusable for PlaceholderPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Panel for PlaceholderPanel {}

impl Render for PlaceholderPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme::colors(cx);
        div()
            .id("placeholder-panel")
            .track_focus(&self.focus_handle)
            .size_full()
            .flex()
            .flex_col()
            .text_size(theme::TEXT_UI_SIZE)
            .text_color(colors.text_placeholder)
            .p_2()
            .child("Panel")
    }
}
