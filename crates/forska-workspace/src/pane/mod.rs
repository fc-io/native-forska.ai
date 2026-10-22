//! A pane: a tab bar over the active item.
//!
//! Behaviour follows Zed's `workspace::Pane` with its default settings:
//! the close button shows on hover (`show_close_button: hover`), closing the
//! active tab activates the previously active one (`activate_on_close:
//! history`), tabs drag to reorder or onto another pane's tab bar, and onto
//! a pane's content to split it (`drop_target_size: 0.2`). Closing an item
//! with unsaved changes asks whether to save them first, with Zed's prompts.
//!
//! Pinned tabs are Zed's too: they sit left of the others and don't scroll
//! with them, show a pin in place of the close button, and only the tab's
//! own "Close" closes one (the keymap's `close_pinned: false`). A permanent
//! item (see [`crate::Item::is_permanent`]) is pinned first and never closes.

mod closing;
mod moving;
mod render;

use std::{
    cmp::Ordering,
    collections::{BTreeSet, HashSet},
    path::PathBuf,
};

use gpui_kit::component::kbd::Kbd;
use gpui_kit::component::menu::{ContextMenuExt, DropdownMenu, PopupMenu, PopupMenuItem};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::{
    actions::{pane::*, workspace::NewFile},
    editor::normalize_path,
    icons,
    item::{ItemHandle, SaveIntent, TabContentParams, tab_details},
    pane_group::SplitDirection,
    tab::{TAB_CONTAINER_HEIGHT, Tab, TabBarButton, TabPosition, dirty_indicator, tab_button},
    theme,
    workspace::Workspace,
    zoom,
};

pub(crate) use closing::file_names_for_prompt;
pub use moving::move_item;
pub(crate) use render::menu_entry;

/// The share of a pane's shorter side, from each edge, that splits when a
/// tab is dropped there. Zed's `drop_target_size` default.
pub const DROP_TARGET_SIZE: f32 = 0.2;

/// How a split fills the new pane, following Zed's `SplitMode`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SplitMode {
    /// Put a clone of the active item in the new pane.
    #[default]
    ClonePane,
    /// Leave the new pane empty.
    EmptyPane,
    /// Move the active item into the new pane.
    MovePane,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

pub enum Event {
    AddItem {
        item: Box<dyn ItemHandle>,
    },
    ActivateItem {
        local: bool,
        focus_changed: bool,
    },
    /// The item left the pane, closed or moved elsewhere.
    RemovedItem {
        item: Box<dyn ItemHandle>,
    },
    /// The user closed the item.
    ItemClosed {
        item: Box<dyn ItemHandle>,
    },
    /// The pane is empty and asks to be removed from the group.
    Remove {
        focus_on_pane: Option<Entity<Pane>>,
    },
    Split {
        direction: SplitDirection,
        mode: SplitMode,
    },
    Focus,
}

/// The payload of a tab drag.
#[derive(Clone)]
pub struct DraggedTab {
    pub pane: Entity<Pane>,
    pub item: Box<dyn ItemHandle>,
    pub ix: usize,
    pub is_active: bool,
}

struct ActivationHistoryEntry {
    entity_id: EntityId,
    timestamp: usize,
}

pub struct Pane {
    focus_handle: FocusHandle,
    items: Vec<Box<dyn ItemHandle>>,
    /// The first this many items are pinned.
    pinned_tab_count: usize,
    active_item_index: usize,
    activation_history: Vec<ActivationHistoryEntry>,
    next_activation_timestamp: usize,
    was_focused: bool,
    close_pane_if_empty: bool,
    drag_split_direction: Option<SplitDirection>,
    tab_bar_scroll_handle: ScrollHandle,
    /// A tab bar button's menu is open. Its menu takes focus away from the
    /// pane before it is drawn, so the buttons must not hide meanwhile.
    tab_bar_menu_open: bool,
    /// Items with a "save changes?" prompt open, so one item gets one.
    save_modals_spawned: HashSet<EntityId>,
    workspace: WeakEntity<Workspace>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<Event> for Pane {}

impl Focusable for Pane {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Pane {
    pub fn new(
        workspace: WeakEntity<Workspace>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus_handle = cx.focus_handle();
        let subscriptions = vec![
            cx.on_focus_in(&focus_handle, window, Pane::focus_in),
            cx.on_focus_out(&focus_handle, window, Pane::focus_out),
        ];
        Self {
            focus_handle,
            items: Vec::new(),
            pinned_tab_count: 0,
            active_item_index: 0,
            activation_history: Vec::new(),
            next_activation_timestamp: 0,
            was_focused: false,
            close_pane_if_empty: true,
            drag_split_direction: None,
            tab_bar_scroll_handle: ScrollHandle::new(),
            tab_bar_menu_open: false,
            save_modals_spawned: HashSet::default(),
            workspace,
            _subscriptions: subscriptions,
        }
    }

    fn focus_in(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.was_focused {
            self.was_focused = true;
            self.update_history(self.active_item_index);
            if self.items.get(self.active_item_index).is_some() {
                self.update_active_tab(self.active_item_index);
            }
            cx.emit(Event::Focus);
            cx.notify();
        }
        // Focus that lands on the pane itself, from a click on the tab bar
        // or a keyboard move, goes on to the active item.
        if self.focus_handle.is_focused(window)
            && let Some(item) = self.active_item()
        {
            item.item_focus_handle(cx).focus(window, cx);
        }
    }

    fn focus_out(&mut self, _: FocusOutEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.was_focused = false;
        cx.notify();
    }

    pub fn has_focus(&self, window: &Window, cx: &App) -> bool {
        // Focus can sit on an item activated since the last frame, which the
        // last frame's dispatch tree does not yet place inside this pane.
        // Zed checks the active item for the same reason.
        self.focus_handle.contains_focused(window, cx)
            || self
                .active_item()
                .is_some_and(|item| item.item_focus_handle(cx).contains_focused(window, cx))
    }

    pub fn items(&self) -> impl DoubleEndedIterator<Item = &Box<dyn ItemHandle>> {
        self.items.iter()
    }

    pub fn items_len(&self) -> usize {
        self.items.len()
    }

    pub fn active_item(&self) -> Option<Box<dyn ItemHandle>> {
        self.items.get(self.active_item_index).cloned()
    }

    pub fn active_item_index(&self) -> usize {
        self.active_item_index
    }

    pub fn item_for_index(&self, ix: usize) -> Option<&dyn ItemHandle> {
        self.items.get(ix).map(|item| item.as_ref())
    }

    pub fn index_for_item_id(&self, item_id: EntityId) -> Option<usize> {
        self.items.iter().position(|item| item.item_id() == item_id)
    }

    /// How many items, from the first, are pinned.
    pub fn pinned_count(&self) -> usize {
        self.pinned_tab_count
    }

    pub fn is_tab_pinned(&self, ix: usize) -> bool {
        ix < self.pinned_tab_count
    }

    pub(crate) fn pinned_item_ids(&self) -> Vec<EntityId> {
        self.items[..self.pinned_tab_count]
            .iter()
            .map(|item| item.item_id())
            .collect()
    }

    /// How many permanent items lead the pane. Nothing goes in front of
    /// them.
    fn permanent_count(&self, cx: &App) -> usize {
        self.items
            .iter()
            .take_while(|item| item.is_permanent(cx))
            .count()
    }

    /// Where a tab dragged over the content would split this pane.
    pub fn drag_split_direction(&self) -> Option<SplitDirection> {
        self.drag_split_direction
    }

    /// Adds an item after the active one (after the pinned ones, if the
    /// active one is pinned), or at `destination_index`. An item already in
    /// the pane moves there instead. A permanent item goes first, pinned,
    /// and stays where it is once added; others go after it.
    pub fn add_item(
        &mut self,
        item: Box<dyn ItemHandle>,
        activate_pane: bool,
        focus_item: bool,
        destination_index: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let existing_index = self.index_for_item_id(item.item_id());
        let permanent_count = self.permanent_count(cx);
        let mut insertion_index = if item.is_permanent(cx) {
            existing_index.unwrap_or(permanent_count)
        } else {
            destination_index
                .unwrap_or((self.active_item_index + 1).max(self.pinned_tab_count))
                .max(permanent_count)
                .min(self.items.len())
        };

        if let Some(existing_index) = existing_index {
            if existing_index != insertion_index {
                let existing_is_active = existing_index == self.active_item_index;
                if existing_is_active && destination_index.is_none() {
                    insertion_index = existing_index;
                } else {
                    self.items.remove(existing_index);
                    if existing_index < self.active_item_index {
                        self.active_item_index -= 1;
                    }
                    insertion_index = insertion_index.min(self.items.len());
                    self.items.insert(insertion_index, item.clone());
                    if existing_is_active {
                        self.active_item_index = insertion_index;
                    } else if insertion_index <= self.active_item_index {
                        self.active_item_index += 1;
                    }
                }
                cx.notify();
            }
            self.activate_item(insertion_index, activate_pane, focus_item, window, cx);
        } else {
            self.items.insert(insertion_index, item.clone());
            if item.is_permanent(cx) {
                self.pinned_tab_count += 1;
            }
            if insertion_index <= self.active_item_index && self.items.len() > 1 {
                self.active_item_index += 1;
            }
            self.activate_item(insertion_index, activate_pane, focus_item, window, cx);
            cx.notify();
        }
        cx.emit(Event::AddItem { item });
    }

    pub fn activate_item(
        &mut self,
        index: usize,
        activate_pane: bool,
        focus_item: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if index >= self.items.len() {
            return;
        }
        let previous = std::mem::replace(&mut self.active_item_index, index);
        if previous != index
            && let Some(previous_item) = self.items.get(previous).cloned()
        {
            previous_item.deactivated(window, cx);
        }
        self.update_history(index);
        if focus_item {
            self.focus_active_item(window, cx);
        }
        cx.emit(Event::ActivateItem {
            local: activate_pane,
            focus_changed: focus_item,
        });
        self.update_active_tab(index);
        cx.notify();
    }

    /// Scrolls an unpinned tab into view. Pinned tabs don't scroll.
    fn update_active_tab(&mut self, index: usize) {
        if !self.is_tab_pinned(index) {
            self.tab_bar_scroll_handle
                .scroll_to_item(index - self.pinned_tab_count);
        }
    }

    fn update_history(&mut self, index: usize) {
        if let Some(item) = self.items.get(index) {
            let entity_id = item.item_id();
            self.activation_history
                .retain(|entry| entry.entity_id != entity_id);
            self.activation_history.push(ActivationHistoryEntry {
                entity_id,
                timestamp: self.next_activation_timestamp,
            });
            self.next_activation_timestamp += 1;
        }
    }

    /// Item ids from least to most recently activated.
    pub fn activation_history(&self) -> Vec<EntityId> {
        let mut entries: Vec<_> = self
            .activation_history
            .iter()
            .map(|entry| (entry.timestamp, entry.entity_id))
            .collect();
        entries.sort();
        entries.into_iter().map(|(_, id)| id).collect()
    }

    pub fn focus_active_item(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(item) = self.active_item() {
            window.focus(&item.item_focus_handle(cx), cx);
        }
    }

    /// Focuses the active item, or the pane itself when it is empty.
    pub fn focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.active_item() {
            Some(item) => window.focus(&item.item_focus_handle(cx), cx),
            None => window.focus(&self.focus_handle, cx),
        }
    }

    pub fn activate_previous_item(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.items.is_empty() {
            return;
        }
        let index = if self.active_item_index > 0 {
            self.active_item_index - 1
        } else {
            self.items.len() - 1
        };
        self.activate_item(index, true, true, window, cx);
    }

    pub fn activate_next_item(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.items.is_empty() {
            return;
        }
        let index = if self.active_item_index + 1 < self.items.len() {
            self.active_item_index + 1
        } else {
            0
        };
        self.activate_item(index, true, true, window, cx);
    }

    /// Swaps the active item with its left neighbour. As in Zed, the pinned
    /// tabs stay as many; permanent items don't move.
    pub fn swap_item_left(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let index = self.active_item_index;
        if index <= self.permanent_count(cx) || self.items.is_empty() {
            return;
        }
        self.items.swap(index, index - 1);
        self.activate_item(index - 1, true, true, window, cx);
    }

    pub fn swap_item_right(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let index = self.active_item_index;
        if index + 1 >= self.items.len() || index < self.permanent_count(cx) {
            return;
        }
        self.items.swap(index, index + 1);
        self.activate_item(index + 1, true, true, window, cx);
    }
}

/// A binding as menus show it, chords included: "⌘K E" on macOS and
/// "Ctrl+K E" elsewhere, in gpui-component's notation for the platform.
pub(crate) fn binding_label(binding: &KeyBinding) -> String {
    binding
        .keystrokes()
        .iter()
        .map(|keystroke| Kbd::format(keystroke.as_keystroke()))
        .collect::<Vec<_>>()
        .join(" ")
}
