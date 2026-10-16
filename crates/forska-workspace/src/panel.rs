//! What a dock shows. Implement [`Panel`] for a view and add it with
//! [`crate::Workspace::add_panel`].

use gpui_kit::*;

/// Zed's project panel `default_width`.
pub const DEFAULT_PANEL_WIDTH: Pixels = px(240.);

/// A view that lives in a dock.
pub trait Panel: Focusable + Render + Sized {
    /// The panel's width, before the user resizes it, and after a
    /// double-click on the resize handle.
    fn default_size(&self, _window: &Window, _cx: &App) -> Pixels {
        DEFAULT_PANEL_WIDTH
    }

    /// The narrowest the panel may get. Zed's panels have none, so the
    /// dock's floor is the resize handle's width.
    fn min_size(&self, _window: &Window, _cx: &App) -> Option<Pixels> {
        None
    }

    /// Called when the dock opens or closes with this panel active.
    fn set_active(&mut self, _active: bool, _window: &mut Window, _cx: &mut Context<Self>) {}

    /// What to focus when the dock opens.
    fn activation_focus_handle(&self, cx: &App) -> FocusHandle {
        self.focus_handle(cx)
    }
}

/// A type-erased [`Panel`], as stored by docks.
pub trait PanelHandle: 'static {
    fn panel_id(&self) -> EntityId;
    fn default_size(&self, window: &Window, cx: &App) -> Pixels;
    fn min_size(&self, window: &Window, cx: &App) -> Option<Pixels>;
    fn set_active(&self, active: bool, window: &mut Window, cx: &mut App);
    fn panel_focus_handle(&self, cx: &App) -> FocusHandle;
    fn activation_focus_handle(&self, cx: &App) -> FocusHandle;
    fn to_any(&self) -> AnyView;
}

impl<T: Panel> PanelHandle for Entity<T> {
    fn panel_id(&self) -> EntityId {
        self.entity_id()
    }

    fn default_size(&self, window: &Window, cx: &App) -> Pixels {
        self.read(cx).default_size(window, cx)
    }

    fn min_size(&self, window: &Window, cx: &App) -> Option<Pixels> {
        self.read(cx).min_size(window, cx)
    }

    fn set_active(&self, active: bool, window: &mut Window, cx: &mut App) {
        self.update(cx, |panel, cx| panel.set_active(active, window, cx));
    }

    fn panel_focus_handle(&self, cx: &App) -> FocusHandle {
        self.read(cx).focus_handle(cx)
    }

    fn activation_focus_handle(&self, cx: &App) -> FocusHandle {
        self.read(cx).activation_focus_handle(cx)
    }

    fn to_any(&self) -> AnyView {
        self.clone().into()
    }
}
