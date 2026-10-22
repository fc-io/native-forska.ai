//! What a tab shows. Implement [`Item`] for a view and add it to a pane as a
//! `Box<dyn ItemHandle>` (`Box::new(entity)`).

use std::{io, path::PathBuf};

use gpui_kit::*;
use ui::theme;

use crate::workspace::Workspace;

/// How a tab label should look, following Zed's `TabContentParams`.
#[derive(Clone, Copy, Debug, Default)]
pub struct TabContentParams {
    /// How many path components tell this tab apart from others with the
    /// same title (see [`Item::tab_disambiguation_text`]); `None` when
    /// nothing needs telling apart, as for a dragged tab.
    pub detail: Option<usize>,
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

/// What closing or saving an item does about unsaved changes, following
/// Zed's `SaveIntent`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveIntent {
    /// Ask whether to save a dirty item, then close it.
    Close,
    /// Save without asking, prompting for a path where there is none.
    SaveAll,
    /// Save even if clean (cmd-s).
    Save,
    /// Prompt for a new path and save there (cmd-shift-s).
    SaveAs,
    /// Discard the changes.
    Skip,
}

/// A view that lives in a tab.
pub trait Item: Focusable + Render + Sized {
    /// The tab label.
    fn tab_content_text(&self, cx: &App) -> SharedString;

    /// Zed's `tab_content_text(detail)`: the label with `detail` more
    /// components of the item's path, used to tell apart tabs with the same
    /// label. Items without a path return the label.
    fn tab_disambiguation_text(&self, _detail: usize, cx: &App) -> SharedString {
        self.tab_content_text(cx)
    }

    /// The muted text after the label that tells it apart from others with
    /// the same label: the `detail` closest parent directories.
    fn tab_description(&self, _detail: usize, _cx: &App) -> Option<SharedString> {
        None
    }

    /// The tab's tooltip.
    fn tab_tooltip_text(&self, _cx: &App) -> Option<SharedString> {
        None
    }

    /// What screen readers call the tab, its close button and its content.
    /// The label, unless it is a symbol that reads badly aloud.
    fn tab_accessibility_label(&self, cx: &App) -> SharedString {
        self.tab_content_text(cx)
    }

    /// A permanent item is always pinned, first in its pane, and stays: no
    /// close path closes it, and it can't be dragged or unpinned. A split
    /// from it, even one that would move it, clones it: the clone opens
    /// pinned in the new pane and should not be permanent, so that pane can
    /// close. Zed has no such items.
    fn is_permanent(&self) -> bool {
        false
    }

    /// The tab's content. The default is the label at Zed's `text_ui` size,
    /// followed by the description at Zed's `XSmall` size.
    fn tab_content(&self, params: TabContentParams, _window: &Window, cx: &App) -> AnyElement {
        let label = div()
            .text_size(theme::TEXT_UI_SIZE)
            .text_color(params.text_color(cx))
            .whitespace_nowrap()
            .child(self.tab_content_text(cx));
        let description = params
            .detail
            .filter(|detail| *detail > 0)
            .and_then(|detail| self.tab_description(detail, cx));
        match description {
            None => label.into_any_element(),
            Some(description) => div()
                .flex()
                .flex_row()
                .items_center()
                .gap_1()
                .child(label)
                .child(
                    div()
                        .text_size(theme::TEXT_UI_XS_SIZE)
                        .text_color(theme::colors(cx).text_muted)
                        .whitespace_nowrap()
                        .child(description),
                )
                .into_any_element(),
        }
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

    /// Called each time the item is added to one of `workspace`'s panes, as
    /// Zed's `Item::added_to_workspace`, so it can act on the workspace later.
    fn added_to_workspace(
        &mut self,
        _workspace: &mut Workspace,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
    }

    /// The item has changes that are not saved.
    fn is_dirty(&self, _cx: &App) -> bool {
        false
    }

    /// The item has a file to save to.
    fn can_save(&self, _cx: &App) -> bool {
        false
    }

    /// The item can be saved to a new path.
    fn can_save_as(&self, _cx: &App) -> bool {
        false
    }

    /// Saves to the item's file.
    fn save(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> Task<io::Result<()>> {
        Task::ready(Ok(()))
    }

    /// Saves to `path`, which becomes the item's file.
    fn save_as(
        &mut self,
        _path: PathBuf,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Task<io::Result<()>> {
        Task::ready(Ok(()))
    }

    /// Discards unsaved changes, as Zed's `reload` after "Don't Save".
    fn discard_changes(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {}

    /// The file name the save dialog suggests.
    fn suggested_filename(&self, cx: &App) -> SharedString {
        self.tab_content_text(cx)
    }

    /// The file the item shows, if any.
    fn abs_path(&self, _cx: &App) -> Option<PathBuf> {
        None
    }

    /// The entity holding what the item edits, shared by every view of it,
    /// like Zed's project items. Closing one view of it while another stays
    /// open loses nothing, so it doesn't ask to save.
    fn buffer_id(&self, _cx: &App) -> Option<EntityId> {
        None
    }
}

/// A type-erased [`Item`], as stored by panes.
pub trait ItemHandle: 'static {
    fn item_id(&self) -> EntityId;
    fn tab_content(&self, params: TabContentParams, window: &Window, cx: &App) -> AnyElement;
    fn tab_content_text(&self, cx: &App) -> SharedString;
    fn tab_disambiguation_text(&self, detail: usize, cx: &App) -> SharedString;
    fn tab_tooltip_text(&self, cx: &App) -> Option<SharedString>;
    fn tab_accessibility_label(&self, cx: &App) -> SharedString;
    fn is_permanent(&self, cx: &App) -> bool;
    fn item_focus_handle(&self, cx: &App) -> FocusHandle;
    fn to_any_view(&self) -> AnyView;
    fn boxed_clone(&self) -> Box<dyn ItemHandle>;
    fn can_split(&self, cx: &App) -> bool;
    fn clone_on_split(&self, window: &mut Window, cx: &mut App) -> Option<Box<dyn ItemHandle>>;
    fn deactivated(&self, window: &mut Window, cx: &mut App);
    fn added_to_workspace(
        &self,
        workspace: &mut Workspace,
        window: &mut Window,
        cx: &mut Context<Workspace>,
    );
    fn is_dirty(&self, cx: &App) -> bool;
    fn can_save(&self, cx: &App) -> bool;
    fn can_save_as(&self, cx: &App) -> bool;
    fn save(&self, window: &mut Window, cx: &mut App) -> Task<io::Result<()>>;
    fn save_as(&self, path: PathBuf, window: &mut Window, cx: &mut App) -> Task<io::Result<()>>;
    fn discard_changes(&self, window: &mut Window, cx: &mut App);
    fn suggested_filename(&self, cx: &App) -> SharedString;
    fn abs_path(&self, cx: &App) -> Option<PathBuf>;
    fn buffer_id(&self, cx: &App) -> Option<EntityId>;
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

    fn tab_disambiguation_text(&self, detail: usize, cx: &App) -> SharedString {
        self.read(cx).tab_disambiguation_text(detail, cx)
    }

    fn tab_tooltip_text(&self, cx: &App) -> Option<SharedString> {
        self.read(cx).tab_tooltip_text(cx)
    }

    fn tab_accessibility_label(&self, cx: &App) -> SharedString {
        self.read(cx).tab_accessibility_label(cx)
    }

    fn is_permanent(&self, cx: &App) -> bool {
        self.read(cx).is_permanent()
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

    fn added_to_workspace(
        &self,
        workspace: &mut Workspace,
        window: &mut Window,
        cx: &mut Context<Workspace>,
    ) {
        self.update(cx, |item, cx| {
            item.added_to_workspace(workspace, window, cx)
        });
    }

    fn is_dirty(&self, cx: &App) -> bool {
        self.read(cx).is_dirty(cx)
    }

    fn can_save(&self, cx: &App) -> bool {
        self.read(cx).can_save(cx)
    }

    fn can_save_as(&self, cx: &App) -> bool {
        self.read(cx).can_save_as(cx)
    }

    fn save(&self, window: &mut Window, cx: &mut App) -> Task<io::Result<()>> {
        self.update(cx, |item, cx| item.save(window, cx))
    }

    fn save_as(&self, path: PathBuf, window: &mut Window, cx: &mut App) -> Task<io::Result<()>> {
        self.update(cx, |item, cx| item.save_as(path, window, cx))
    }

    fn discard_changes(&self, window: &mut Window, cx: &mut App) {
        self.update(cx, |item, cx| item.discard_changes(window, cx));
    }

    fn suggested_filename(&self, cx: &App) -> SharedString {
        self.read(cx).suggested_filename(cx)
    }

    fn abs_path(&self, cx: &App) -> Option<PathBuf> {
        self.read(cx).abs_path(cx)
    }

    fn buffer_id(&self, cx: &App) -> Option<EntityId> {
        self.read(cx).buffer_id(cx)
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

/// How many path components each item's tab needs to tell it apart from
/// the others: Zed's `compute_disambiguation_details`. Items whose labels
/// collide get one more component until none do, or until more components
/// change nothing.
pub fn tab_details(items: &[Box<dyn ItemHandle>], cx: &App) -> Vec<usize> {
    let mut details = vec![0; items.len()];
    let mut texts: Vec<SharedString> = items
        .iter()
        .map(|item| item.tab_disambiguation_text(0, cx))
        .collect();
    loop {
        let mut by_text: std::collections::HashMap<SharedString, Vec<usize>> =
            std::collections::HashMap::default();
        for (ix, item) in items.iter().enumerate() {
            if details[ix] > 0 {
                let text = item.tab_disambiguation_text(details[ix], cx);
                if text == texts[ix] {
                    // More components no longer change anything.
                    continue;
                }
                texts[ix] = text;
            }
            by_text.entry(texts[ix].clone()).or_default().push(ix);
        }
        let mut collided = false;
        for indices in by_text.into_values().filter(|indices| indices.len() > 1) {
            collided = true;
            for ix in indices {
                details[ix] += 1;
            }
        }
        if !collided {
            return details;
        }
    }
}
