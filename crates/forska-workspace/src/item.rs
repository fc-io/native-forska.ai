//! What a tab shows. Implement [`Item`] for a view and add it to a pane as a
//! `Box<dyn ItemHandle>` (`Box::new(entity)`).

use gpui_kit::*;

use crate::theme;

/// How a tab label should look, following Zed's `TabContentParams`.
#[derive(Clone, Copy, Debug, Default)]
pub struct TabContentParams {
    /// The tab is the pane's active tab.
    pub selected: bool,
    /// The pane does not have focus.
    pub deemphasized: bool,
}

impl TabContentParams {
    /// Zed's label colors: full text for the active tab of the focused pane,
    /// muted for the others, and one step dimmer in unfocused panes.
    pub fn text_color(&self, cx: &App) -> Hsla {
        let colors = theme::colors(cx);
        match (self.deemphasized, self.selected) {
            (false, true) => colors.text,
            (false, false) | (true, true) => colors.text_muted,
            (true, false) => colors.hidden,
        }
    }
}

/// A view that lives in a tab.
pub trait Item: Focusable + Render + Sized {
    /// The tab label.
    fn tab_content_text(&self, cx: &App) -> SharedString;

    /// The tab's content. The default is the label at Zed's `text_ui` size.
    fn tab_content(&self, params: TabContentParams, _window: &Window, cx: &App) -> AnyElement {
        div()
            .text_size(theme::TEXT_UI_SIZE)
            .text_color(params.text_color(cx))
            .whitespace_nowrap()
            .child(self.tab_content_text(cx))
            .into_any_element()
    }

    /// Whether splitting with a clone (Zed's default split mode) is supported.
    fn can_split(&self) -> bool {
        false
    }

    /// Returns a copy of this item for the new pane of a split.
    fn clone_on_split(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Entity<Self>> {
        None
    }

    /// Called when the item stops being its pane's active item.
    fn deactivated(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {}
}

/// A type-erased [`Item`], as stored by panes.
pub trait ItemHandle: 'static {
    fn item_id(&self) -> EntityId;
    fn tab_content(&self, params: TabContentParams, window: &Window, cx: &App) -> AnyElement;
    fn tab_content_text(&self, cx: &App) -> SharedString;
    fn item_focus_handle(&self, cx: &App) -> FocusHandle;
    fn to_any_view(&self) -> AnyView;
    fn boxed_clone(&self) -> Box<dyn ItemHandle>;
    fn can_split(&self, cx: &App) -> bool;
    fn clone_on_split(&self, window: &mut Window, cx: &mut App) -> Option<Box<dyn ItemHandle>>;
    fn deactivated(&self, window: &mut Window, cx: &mut App);
}

impl<T: Item> ItemHandle for Entity<T> {
    fn item_id(&self) -> EntityId {
        self.entity_id()
    }

    fn tab_content(&self, params: TabContentParams, window: &Window, cx: &App) -> AnyElement {
        self.read(cx).tab_content(params, window, cx)
    }

    fn tab_content_text(&self, cx: &App) -> SharedString {
        self.read(cx).tab_content_text(cx)
    }

    fn item_focus_handle(&self, cx: &App) -> FocusHandle {
        self.read(cx).focus_handle(cx)
    }

    fn to_any_view(&self) -> AnyView {
        self.clone().into()
    }

    fn boxed_clone(&self) -> Box<dyn ItemHandle> {
        Box::new(self.clone())
    }

    fn can_split(&self, cx: &App) -> bool {
        self.read(cx).can_split()
    }

    fn clone_on_split(&self, window: &mut Window, cx: &mut App) -> Option<Box<dyn ItemHandle>> {
        self.update(cx, |item, cx| item.clone_on_split(window, cx))
            .map(|clone| Box::new(clone) as Box<dyn ItemHandle>)
    }

    fn deactivated(&self, window: &mut Window, cx: &mut App) {
        self.update(cx, |item, cx| item.deactivated(window, cx));
    }
}

impl Clone for Box<dyn ItemHandle> {
    fn clone(&self) -> Self {
        self.boxed_clone()
    }
}

impl PartialEq for dyn ItemHandle {
    fn eq(&self, other: &Self) -> bool {
        self.item_id() == other.item_id()
    }
}

impl std::fmt::Debug for dyn ItemHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ItemHandle")
            .field("item_id", &self.item_id())
            .finish()
    }
}
