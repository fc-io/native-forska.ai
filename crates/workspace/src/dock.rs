//! A dock at the edge of the workspace that shows one [`Panel`] at a time.
//!
//! Follows Zed's `workspace::Dock`: the panel's width is kept per panel, so
//! it survives closing and reopening; the resize handle straddles the inner
//! edge, and a double-click on it restores the panel's default width.
//!
//! [`Panel`]: crate::Panel

use std::sync::Arc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use ui::theme;

use crate::panel::PanelHandle;

/// The resize handle's width, and the narrowest a panel can get.
pub const RESIZE_HANDLE_SIZE: Pixels = px(6.);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DockPosition {
    Left,
    Right,
}

struct PanelEntry {
    panel: Arc<dyn PanelHandle>,
    /// None until the user resizes the panel, and after a reset.
    size: Option<Pixels>,
}

pub struct Dock {
    position: DockPosition,
    panel_entries: Vec<PanelEntry>,
    active_panel_index: Option<usize>,
    is_open: bool,
    focus_handle: FocusHandle,
}

impl Focusable for Dock {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

/// The payload of a resize-handle drag. The workspace turns its moves into
/// widths, since it knows where its edges are.
#[derive(Clone)]
pub struct DraggedDock(pub DockPosition);

impl Render for DraggedDock {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

impl Dock {
    pub fn new(position: DockPosition, cx: &mut Context<Self>) -> Self {
        Self {
            position,
            panel_entries: Vec::new(),
            active_panel_index: None,
            is_open: false,
            focus_handle: cx.focus_handle(),
        }
    }

    pub fn position(&self) -> DockPosition {
        self.position
    }

    pub fn is_open(&self) -> bool {
        self.is_open
    }

    pub fn set_open(&mut self, open: bool, window: &mut Window, cx: &mut Context<Self>) {
        if open != self.is_open {
            self.is_open = open;
            if let Some(panel) = self.active_panel() {
                panel.set_active(open, window, cx);
            }
            cx.notify();
        }
    }

    /// Adds a panel and returns its index. The first panel becomes active.
    pub fn add_panel(&mut self, panel: Arc<dyn PanelHandle>, cx: &mut Context<Self>) -> usize {
        self.panel_entries.push(PanelEntry { panel, size: None });
        let ix = self.panel_entries.len() - 1;
        if self.active_panel_index.is_none() {
            self.active_panel_index = Some(ix);
        }
        cx.notify();
        ix
    }

    pub fn activate_panel(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if ix >= self.panel_entries.len() || Some(ix) == self.active_panel_index {
            return;
        }
        if self.is_open {
            if let Some(previous) = self.active_panel() {
                previous.set_active(false, window, cx);
            }
            self.panel_entries[ix].panel.set_active(true, window, cx);
        }
        self.active_panel_index = Some(ix);
        cx.notify();
    }

    pub fn active_panel(&self) -> Option<Arc<dyn PanelHandle>> {
        self.active_entry().map(|entry| entry.panel.clone())
    }

    /// The active panel while the dock is open.
    pub fn visible_panel(&self) -> Option<Arc<dyn PanelHandle>> {
        self.is_open.then(|| self.active_panel()).flatten()
    }

    fn active_entry(&self) -> Option<&PanelEntry> {
        self.panel_entries.get(self.active_panel_index?)
    }

    /// The active panel's width, kept while the dock is closed.
    pub fn active_panel_size(&self, window: &Window, cx: &App) -> Option<Pixels> {
        let entry = self.active_entry()?;
        Some(
            entry
                .size
                .unwrap_or_else(|| entry.panel.default_size(window, cx)),
        )
    }

    /// The narrowest the active panel may get.
    pub fn active_panel_min_size(&self, window: &Window, cx: &App) -> Pixels {
        self.active_entry()
            .and_then(|entry| entry.panel.min_size(window, cx))
            .unwrap_or(RESIZE_HANDLE_SIZE)
            .max(RESIZE_HANDLE_SIZE)
    }

    /// Sets the active panel's width; None restores its default.
    pub fn resize_active_panel(
        &mut self,
        size: Option<Pixels>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let min = self.active_panel_min_size(window, cx);
        if let Some(ix) = self.active_panel_index
            && let Some(entry) = self.panel_entries.get_mut(ix)
        {
            entry.size = size.map(|size| size.max(min).round());
            cx.notify();
        }
    }

    /// Shrinks stored widths that no longer fit in `max_size`.
    pub fn clamp_panel_size(&mut self, max_size: Pixels, window: &Window, cx: &mut Context<Self>) {
        let max_size = (max_size - RESIZE_HANDLE_SIZE).max(RESIZE_HANDLE_SIZE);
        let mut clamped = false;
        for entry in &mut self.panel_entries {
            let size = entry
                .size
                .unwrap_or_else(|| entry.panel.default_size(window, cx));
            if size > max_size {
                entry.size = Some(max_size);
                clamped = true;
            }
        }
        if clamped {
            cx.notify();
        }
    }

    fn render_resize_handle(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let position = self.position;
        let label = match position {
            DockPosition::Left => "Resize Left Dock",
            DockPosition::Right => "Resize Right Dock",
        };
        let width = self.active_panel_size(window, cx).unwrap_or_default();
        let handle = div()
            .id("resize-handle")
            .debug_selector(|| "dock-resize-handle".into())
            // A splitter whose value is the dock's width, in pixels.
            .role(Role::Splitter)
            .aria_label(label)
            .aria_orientation(Orientation::Vertical)
            .aria_numeric_value(f64::from(width))
            .aria_min_numeric_value(f64::from(self.active_panel_min_size(window, cx)))
            .on_drag(DraggedDock(position), |dock, _, _, cx| {
                cx.stop_propagation();
                cx.new(|_| dock.clone())
            })
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|dock, event: &MouseUpEvent, window, cx| {
                    if event.click_count == 2 {
                        dock.resize_active_panel(None, window, cx);
                        cx.stop_propagation();
                    }
                }),
            )
            .occlude()
            .absolute()
            .top_0()
            .h_full()
            .w(RESIZE_HANDLE_SIZE)
            .cursor_col_resize();
        deferred(match position {
            DockPosition::Left => handle.right(-RESIZE_HANDLE_SIZE / 2.),
            DockPosition::Right => handle.left(-RESIZE_HANDLE_SIZE / 2.),
        })
    }
}

impl Render for Dock {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut key_context = KeyContext::new_with_defaults();
        key_context.add("Dock");
        let Some(panel) = self.visible_panel() else {
            return div()
                .id("dock-panel")
                .key_context(key_context)
                .track_focus(&self.focus_handle);
        };
        let colors = theme::colors(cx);
        div()
            .id("dock-panel")
            .key_context(key_context)
            .track_focus(&self.focus_handle)
            .flex()
            .flex_row()
            .size_full()
            .bg(colors.panel_background)
            .border_color(colors.border)
            .overflow_hidden()
            .map(|dock| match self.position {
                DockPosition::Left => dock.border_r_1(),
                DockPosition::Right => dock.border_l_1(),
            })
            .child(div().size_full().child(panel.to_any()))
            .child(self.render_resize_handle(window, cx))
    }
}
