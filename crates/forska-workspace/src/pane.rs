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

    /// Zed's `CloseActiveItem` with `close_pinned: false`, as every keymap
    /// binds it. A pinned item stays and the first unpinned tab activates
    /// instead, in this pane or another. A permanent item just stays.
    pub fn close_active_item(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = self.active_item() else {
            return;
        };
        if item.is_permanent(cx) {
            return;
        }
        if !self.is_tab_pinned(self.active_item_index) {
            self.close_item_by_id(item.item_id(), window, cx);
            return;
        }
        if self.has_unpinned_tabs() {
            // Zed doesn't move focus here. Focus in this pane would stay on
            // an item no longer shown, so the newly active one takes it.
            let focus = self.has_focus(window, cx);
            self.activate_item(self.pinned_tab_count, focus, focus, window, cx);
            return;
        }
        let this = cx.entity();
        let workspace = self.workspace.clone();
        cx.defer_in(window, move |_, window, cx| {
            workspace
                .update(cx, |workspace, cx| {
                    let other = workspace
                        .center()
                        .panes()
                        .into_iter()
                        .find(|pane| **pane != this && pane.read(cx).has_unpinned_tabs())
                        .cloned();
                    if let Some(pane) = other {
                        pane.update(cx, |pane, cx| {
                            let ix = pane.pinned_tab_count;
                            pane.activate_item(ix, true, true, window, cx);
                        });
                    }
                })
                .ok();
        });
    }

    fn has_unpinned_tabs(&self) -> bool {
        self.pinned_tab_count < self.items.len()
    }

    /// Zed's `TogglePinTab`: pins the active item, or unpins it.
    pub fn toggle_pin_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = self.active_item() else {
            return;
        };
        if self.is_tab_pinned(self.active_item_index) {
            self.unpin_item(item.item_id(), window, cx);
        } else {
            self.pin_item(item.item_id(), window, cx);
        }
    }

    /// Zed's `UnpinAllTabs`. Permanent items stay pinned.
    pub fn unpin_all_tabs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for item_id in self.pinned_item_ids().into_iter().rev() {
            self.unpin_item(item_id, window, cx);
        }
    }

    /// Pins an item: it moves to the end of the pinned tabs.
    pub fn pin_item(&mut self, item_id: EntityId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.index_for_item_id(item_id) else {
            return;
        };
        if self.is_tab_pinned(ix) {
            return;
        }
        let destination = self.pinned_tab_count;
        self.pinned_tab_count += 1;
        self.move_within(ix, destination, window, cx);
    }

    /// Unpins an item: it moves to the start of the unpinned tabs.
    pub fn unpin_item(&mut self, item_id: EntityId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.index_for_item_id(item_id) else {
            return;
        };
        if !self.is_tab_pinned(ix) || self.items[ix].is_permanent(cx) {
            return;
        }
        self.pinned_tab_count -= 1;
        let destination = self.pinned_tab_count;
        self.move_within(ix, destination, window, cx);
    }

    /// Moves the item at `from` to `to`, as Zed's `move_item` within one
    /// pane does after a pin or unpin: an active item stays active and
    /// takes focus, any other stays inactive.
    fn move_within(&mut self, from: usize, to: usize, window: &mut Window, cx: &mut Context<Self>) {
        let was_active = from == self.active_item_index;
        if from != to {
            let active_id = self.active_item().map(|item| item.item_id());
            let item = self.items.remove(from);
            self.items.insert(to, item);
            if let Some(ix) = active_id.and_then(|id| self.index_for_item_id(id)) {
                self.active_item_index = ix;
            }
        }
        if was_active {
            self.activate_item(to, true, true, window, cx);
        }
        cx.notify();
    }

    pub fn close_item_by_id(
        &mut self,
        item_id: EntityId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_items(window, cx, &|id| id == item_id);
    }

    /// Closes every unpinned item except `target`, or the active item.
    pub fn close_other_items(
        &mut self,
        target: Option<EntityId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(keep) = target.or_else(|| self.active_item().map(|item| item.item_id())) else {
            return;
        };
        let pinned = self.pinned_item_ids();
        self.close_items(window, cx, &|id| id != keep && !pinned.contains(&id));
    }

    /// Closes the unpinned items on one side of `target`, or of the active
    /// item.
    pub fn close_items_to_the_side(
        &mut self,
        target: Option<EntityId>,
        side: Side,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(target) = target.or_else(|| self.active_item().map(|item| item.item_id())) else {
            return;
        };
        let Some(target_ix) = self.index_for_item_id(target) else {
            return;
        };
        let ids: Vec<EntityId> = match side {
            Side::Left => self.items[..target_ix].iter(),
            Side::Right => self.items[target_ix + 1..].iter(),
        }
        .map(|item| item.item_id())
        .collect();
        let pinned = self.pinned_item_ids();
        self.close_items(window, cx, &|id| ids.contains(&id) && !pinned.contains(&id));
    }

    /// Closes every unpinned item.
    pub fn close_all_items(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let pinned = self.pinned_item_ids();
        self.close_items(window, cx, &|id| !pinned.contains(&id));
    }

    /// Closes the items `should_close` picks, asking about unsaved changes.
    /// Permanent items stay, whatever it picks.
    pub fn close_items(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        should_close: &dyn Fn(EntityId) -> bool,
    ) {
        self.close_items_with_intent(SaveIntent::Close, window, cx, should_close)
            .detach();
    }

    /// Zed's `Pane::close_items`: closes the items `should_close` picks,
    /// handling unsaved changes as `save_intent` says. With
    /// [`SaveIntent::Close`], several items with unsaved changes get one
    /// prompt for all, and a single one its own; an item whose buffer stays
    /// open in another tab closes without one. Resolves to whether every
    /// item closed.
    pub fn close_items_with_intent(
        &mut self,
        save_intent: SaveIntent,
        window: &mut Window,
        cx: &mut Context<Self>,
        should_close: &dyn Fn(EntityId) -> bool,
    ) -> Task<bool> {
        let active_id = self.active_item().map(|item| item.item_id());
        let mut to_close: Vec<Box<dyn ItemHandle>> = self
            .items
            .iter()
            .filter(|item| should_close(item.item_id()) && !item.is_permanent(cx))
            .cloned()
            .collect();
        // Close the active item last, so closing the others does not
        // activate their neighbours along the way. Zed asks about files in
        // path order, then about untitled ones.
        to_close.sort_by_cached_key(|item| {
            let path = item.abs_path(cx);
            (Some(item.item_id()) == active_id, path.is_none(), path)
        });
        let close_pane_if_empty = self.close_pane_if_empty;
        if !to_close.iter().any(|item| item.is_dirty(cx)) {
            // Nothing to ask about or save.
            for item in to_close {
                self.remove_item_inner(
                    item.item_id(),
                    false,
                    close_pane_if_empty,
                    None,
                    true,
                    window,
                    cx,
                );
            }
            cx.notify();
            return Task::ready(true);
        }

        let workspace = self.workspace.clone();
        cx.spawn_in(window, async move |pane, cx| {
            let mut save_intent = save_intent;
            let skip_save = |item: &dyn ItemHandle, cx: &mut AsyncWindowContext| {
                workspace
                    .read_with(cx, |workspace, cx| workspace.skip_save_on_close(item, cx))
                    .unwrap_or(false)
            };
            let mut dirty = Vec::new();
            for item in &to_close {
                if cx.update(|_, cx| item.is_dirty(cx)).unwrap_or(false)
                    && !skip_save(item.as_ref(), cx)
                {
                    dirty.push(item.boxed_clone());
                }
            }
            if save_intent == SaveIntent::Close && dirty.len() > 1 {
                let answer = pane.update_in(cx, |_, window, cx| {
                    window.prompt(
                        PromptLevel::Warning,
                        "Do you want to save changes to the following files?",
                        Some(&file_names_for_prompt(&dirty, cx)),
                        &["Save all", "Discard all", "Cancel"],
                        cx,
                    )
                });
                let Ok(answer) = answer else {
                    return false;
                };
                match answer.await {
                    Ok(0) => save_intent = SaveIntent::SaveAll,
                    Ok(1) => save_intent = SaveIntent::Skip,
                    _ => return false,
                }
            }

            let mut all_closed = true;
            for item in to_close {
                let mut should_close = true;
                // Asked about each in turn, as another tab of its buffer may
                // have closed meanwhile. Unlike Zed, "Discard all" leaves a
                // buffer alone that another tab still shows.
                let should_save = match save_intent {
                    SaveIntent::Close | SaveIntent::Skip => !skip_save(item.as_ref(), cx),
                    _ => true,
                };
                if should_save {
                    let Some(pane_entity) = pane.upgrade() else {
                        return false;
                    };
                    match Pane::save_item(pane_entity, item.as_ref(), save_intent, cx).await {
                        Ok(saved) => should_close = saved,
                        Err(err) => {
                            let answer = pane.update_in(cx, |_, window, cx| {
                                window.prompt(
                                    PromptLevel::Warning,
                                    &format!("Unable to save file: {err}"),
                                    Some(&file_names_for_prompt(&[item.boxed_clone()], cx)),
                                    &["Close Without Saving", "Cancel"],
                                    cx,
                                )
                            });
                            should_close = match answer {
                                Ok(answer) => matches!(answer.await, Ok(0)),
                                Err(_) => false,
                            };
                        }
                    }
                }
                if should_close {
                    pane.update_in(cx, |pane, window, cx| {
                        let close_pane_if_empty = pane.close_pane_if_empty;
                        pane.remove_item_inner(
                            item.item_id(),
                            false,
                            close_pane_if_empty,
                            None,
                            true,
                            window,
                            cx,
                        );
                    })
                    .ok();
                } else {
                    all_closed = false;
                }
            }
            pane.update(cx, |_, cx| cx.notify()).ok();
            all_closed
        })
    }

    /// Zed's `Pane::save_item`: saves `item` as `save_intent` says, asking
    /// first for [`SaveIntent::Close`] and for a path when it has none.
    /// Resolves to false when the user cancels.
    pub async fn save_item(
        pane: Entity<Pane>,
        item: &dyn ItemHandle,
        save_intent: SaveIntent,
        cx: &mut AsyncWindowContext,
    ) -> Result<bool> {
        if save_intent == SaveIntent::Skip {
            cx.update(|window, cx| item.discard_changes(window, cx))?;
            return Ok(true);
        }
        let item_id = item.item_id();
        let Some(item_ix) = pane.read_with(cx, |pane, _| pane.index_for_item_id(item_id)) else {
            return Ok(true);
        };
        let (mut is_dirty, mut can_save, can_save_as) =
            cx.update(|_, cx| (item.is_dirty(cx), item.can_save(cx), item.can_save_as(cx)))?;
        // Saving one item saves it even when it is clean.
        if save_intent == SaveIntent::Save {
            is_dirty = true;
        }
        if save_intent == SaveIntent::SaveAs {
            is_dirty = true;
            can_save = false;
        }
        if !is_dirty || !(can_save || can_save_as) {
            return Ok(true);
        }

        if save_intent == SaveIntent::Close {
            let answer = pane.update_in(cx, |pane, window, cx| {
                pane.save_modals_spawned.insert(item_id).then(|| {
                    pane.activate_item(item_ix, true, true, window, cx);
                    window.prompt(
                        PromptLevel::Warning,
                        &dirty_message(item, cx),
                        None,
                        &["Save", "Don't Save", "Cancel"],
                        cx,
                    )
                })
            })?;
            let Some(answer) = answer else {
                return Ok(false);
            };
            let answer = answer.await;
            pane.update(cx, |pane, _| pane.save_modals_spawned.remove(&item_id));
            match answer {
                Ok(0) => {}
                Ok(1) => {
                    cx.update(|window, cx| item.discard_changes(window, cx))?;
                    return Ok(true);
                }
                _ => return Ok(false),
            }
        }

        if can_save {
            cx.update(|window, cx| item.save(window, cx))?.await?;
        } else if can_save_as {
            let (directory, suggested_name) = cx.update(|_, cx| {
                let directory = item
                    .abs_path(cx)
                    .and_then(|path| path.parent().map(PathBuf::from))
                    .unwrap_or_else(default_save_directory);
                (directory, item.suggested_filename(cx))
            })?;
            let new_path =
                cx.update(|_, cx| cx.prompt_for_new_path(&directory, Some(&suggested_name)))?;
            let Some(new_path) = new_path.await.ok().and_then(Result::ok).flatten() else {
                return Ok(false);
            };
            let new_path = normalize_path(&new_path);
            pane.update_in(cx, |pane, window, cx| {
                // Another tab showing that file closes, as in Zed.
                let other = pane
                    .items
                    .iter()
                    .find(|other| {
                        other.item_id() != item_id && other.abs_path(cx).as_ref() == Some(&new_path)
                    })
                    .map(|other| other.item_id());
                if let Some(other) = other {
                    pane.remove_item_inner(other, false, false, None, false, window, cx);
                }
                item.save_as(new_path, window, cx)
            })?
            .await?;
        }
        Ok(true)
    }

    /// Removes the active item without closing it, to move it elsewhere. A
    /// permanent item stays.
    pub fn take_active_item(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Box<dyn ItemHandle>> {
        let item = self.active_item().filter(|item| !item.is_permanent(cx))?;
        self.remove_item_inner(item.item_id(), false, false, None, false, window, cx);
        Some(item)
    }

    /// Removes an item that is moving to `destination`, which gets focus if
    /// this pane empties and is removed.
    pub fn remove_item_for_move(
        &mut self,
        item_id: EntityId,
        destination: Entity<Pane>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let close_pane_if_empty = self.close_pane_if_empty;
        self.remove_item_inner(
            item_id,
            false,
            close_pane_if_empty,
            Some(destination),
            false,
            window,
            cx,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn remove_item_inner(
        &mut self,
        item_id: EntityId,
        activate_pane: bool,
        close_pane_if_empty: bool,
        focus_on_pane_if_closed: Option<Entity<Pane>>,
        closed: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(item_index) = self.index_for_item_id(item_id) else {
            return;
        };
        if self.items[item_index].is_permanent(cx) {
            return;
        }
        self.activation_history
            .retain(|entry| entry.entity_id != item_id);

        if item_index == self.active_item_index {
            // `activate_on_close: history`: the most recently active of the
            // remaining items, else the left neighbour.
            let left_neighbour = item_index.saturating_sub(1);
            let mut index_to_activate = self
                .activation_history
                .pop()
                .and_then(|entry| self.index_for_item_id(entry.entity_id))
                .unwrap_or(left_neighbour);
            if index_to_activate == item_index {
                index_to_activate = item_index + 1;
            }
            let should_activate = activate_pane || self.has_focus(window, cx);
            if self.items.len() == 1 && should_activate {
                window.focus(&self.focus_handle, cx);
            } else {
                self.activate_item(
                    index_to_activate,
                    should_activate,
                    should_activate,
                    window,
                    cx,
                );
            }
        }

        let item = self.items.remove(item_index);
        if self.is_tab_pinned(item_index) {
            self.pinned_tab_count -= 1;
        }
        if item_index < self.active_item_index {
            self.active_item_index -= 1;
        }
        item.deactivated(window, cx);
        cx.emit(Event::RemovedItem { item: item.clone() });
        if closed {
            cx.emit(Event::ItemClosed { item });
        }
        if self.items.is_empty() {
            self.active_item_index = 0;
            if close_pane_if_empty {
                cx.emit(Event::Remove {
                    focus_on_pane: focus_on_pane_if_closed,
                });
            }
        }
        cx.notify();
    }

    pub fn split(
        &mut self,
        direction: SplitDirection,
        mode: SplitMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let permanent = self.active_item().is_some_and(|item| item.is_permanent(cx));
        if permanent && mode == SplitMode::MovePane {
            // A permanent item doesn't move: the split clones it instead.
            cx.emit(Event::Split {
                direction,
                mode: SplitMode::ClonePane,
            });
        } else if self.items.len() <= 1 && mode == SplitMode::MovePane {
            // Moving the only item out would leave this pane empty, so Zed
            // splits an empty pane off the other side instead.
            cx.emit(Event::Split {
                direction: direction.opposite(),
                mode: SplitMode::EmptyPane,
            });
            if let Some(item) = self.active_item() {
                cx.defer_in(window, move |_, window, cx| {
                    window.focus(&item.item_focus_handle(cx), cx);
                });
            }
        } else {
            cx.emit(Event::Split { direction, mode });
        }
    }

    /// The split mode for the split button and menu entries: clone when the
    /// active item can, otherwise move it if another stays behind.
    fn split_menu_mode(&self, cx: &App) -> Option<SplitMode> {
        match self.active_item() {
            Some(item) if item.can_split(cx) => Some(SplitMode::ClonePane),
            Some(_) if self.items.len() > 1 => Some(SplitMode::MovePane),
            _ => None,
        }
    }

    fn handle_drag_move(
        &mut self,
        event: &DragMoveEvent<DraggedTab>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !event.bounds.contains(&event.event.position) {
            return;
        }
        let size = event.bounds.size;
        let edge = size.width.min(size.height) * DROP_TARGET_SIZE;
        let cursor = event.event.position - event.bounds.origin;
        let direction = if cursor.x < edge
            || cursor.x > size.width - edge
            || cursor.y < edge
            || cursor.y > size.height - edge
        {
            // The nearest edge wins.
            [
                (SplitDirection::Up, cursor.y),
                (SplitDirection::Right, size.width - cursor.x),
                (SplitDirection::Down, size.height - cursor.y),
                (SplitDirection::Left, cursor.x),
            ]
            .into_iter()
            .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(Ordering::Equal))
            .map(|(direction, _)| direction)
        } else {
            None
        };
        if direction != self.drag_split_direction {
            self.drag_split_direction = direction;
            cx.notify();
        }
    }

    /// Moves a dropped tab here, at `ix`, splitting first if the drop landed
    /// on an edge of the content. Option-drag clones a splittable item.
    pub fn handle_tab_drop(
        &mut self,
        dragged_tab: &DraggedTab,
        ix: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let split_direction = self.drag_split_direction.take();
        let to_pane = cx.entity();
        let from_pane = dragged_tab.pane.clone();
        let item_id = dragged_tab.item.item_id();
        let is_clone = window.modifiers().alt;
        let workspace = self.workspace.clone();
        window.defer(cx, move |window, cx| {
            workspace
                .update(cx, |workspace, cx| {
                    let to_pane = match split_direction {
                        Some(direction) => workspace.split_pane(to_pane, direction, window, cx),
                        None => to_pane,
                    };
                    let was_pinned = from_pane.read_with(cx, |pane, _| {
                        pane.index_for_item_id(item_id)
                            .is_some_and(|ix| pane.is_tab_pinned(ix))
                    });
                    let old_len = to_pane.read(cx).items.len();
                    let clone = is_clone
                        .then(|| {
                            let item = from_pane
                                .read(cx)
                                .items()
                                .find(|item| item.item_id() == item_id)
                                .cloned()?;
                            item.can_split(cx)
                                .then(|| item.clone_on_split(window, cx))
                                .flatten()
                        })
                        .flatten();
                    // A clone is a new tab, pinned only if dropped among
                    // the pinned ones.
                    let (placed_id, was_pinned, within_pane) = match clone {
                        Some(clone) => {
                            let clone_id = clone.item_id();
                            to_pane.update(cx, |pane, cx| {
                                pane.add_item(clone, true, true, Some(ix), window, cx)
                            });
                            (clone_id, false, false)
                        }
                        None => {
                            move_item(&from_pane, &to_pane, item_id, ix, true, window, cx);
                            (item_id, was_pinned, from_pane == to_pane)
                        }
                    };
                    to_pane.update(cx, |pane, cx| {
                        pane.pin_after_drop(placed_id, ix, was_pinned, within_pane, old_len, cx)
                    });
                })
                .ok();
        });
    }

    /// Zed's pinning after a tab drop at `ix`. Within the pane, a tab is
    /// pinned when it lands among the pinned tabs; from elsewhere, when it
    /// was dropped on a pinned tab, or was pinned and opens the pane or
    /// lands first. Unlike Zed, a drop on a permanent tab, which lands
    /// after it, pins too: there is no in front of it to drop into.
    fn pin_after_drop(
        &mut self,
        item_id: EntityId,
        ix: usize,
        was_pinned: bool,
        within_pane: bool,
        old_len: usize,
        cx: &mut Context<Self>,
    ) {
        let Some(actual_ix) = self.index_for_item_id(item_id) else {
            return;
        };
        let onto_permanent = ix < self.permanent_count(cx);
        if within_pane {
            let pinned = self.is_tab_pinned(actual_ix) || onto_permanent;
            if pinned && !was_pinned {
                self.pinned_tab_count += 1;
            } else if was_pinned && !pinned {
                self.pinned_tab_count -= 1;
            }
        } else if self.is_tab_pinned(ix) || (was_pinned && (old_len == 0 || ix == 0)) {
            self.pinned_tab_count += 1;
        }
        cx.notify();
    }

    #[allow(clippy::too_many_arguments)]
    fn render_tab(
        &self,
        ix: usize,
        item: &dyn ItemHandle,
        detail: usize,
        pane_has_focus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let is_active = ix == self.active_item_index;
        let item_id = item.item_id();
        let len = self.items.len();
        let is_pinned = self.is_tab_pinned(ix);
        let is_permanent = item.is_permanent(cx);
        let label_text = item.tab_content_text(cx);
        let accessibility_label = item.tab_accessibility_label(cx);
        let label = item.tab_content(
            TabContentParams {
                detail: Some(detail),
                selected: is_active,
                deemphasized: !pane_has_focus,
            },
            window,
            cx,
        );
        // Zed's tooltip on the tab's content: an editor's full path.
        let label = match item.tab_tooltip_text(cx) {
            Some(tooltip) => div()
                .id(("tab-content", item_id.as_u64()))
                .child(label)
                .tooltip(move |window, cx| Tooltip::new(tooltip.clone()).build(window, cx))
                .into_any_element(),
            None => label,
        };
        // Zed's `render_item_indicator`: a dot in the tab's start slot while
        // the item has unsaved changes.
        let indicator = item.is_dirty(cx).then(|| {
            dirty_indicator(cx)
                .debug_selector(|| format!("tab-dirty-{label_text}"))
                .into_any_element()
        });
        let position = if ix == 0 {
            TabPosition::First
        } else if ix == len - 1 {
            TabPosition::Last
        } else {
            TabPosition::Middle(ix.cmp(&self.active_item_index))
        };

        // Zed's end slot: the close button, shown on hover, or on a pinned
        // tab a pin, always shown, that unpins it. A permanent tab has
        // neither. Each is named after the tab, as a row of buttons all
        // called "Close Tab" is ambiguous out of context, as in a screen
        // reader's list.
        let end_slot = if is_permanent {
            None
        } else if is_pinned {
            Some(
                tab_button(("unpin-tab", item_id.as_u64()), icons::PIN, false, cx)
                    .role(Role::Button)
                    .aria_label(format!("Unpin {accessibility_label}"))
                    .debug_selector(|| format!("tab-unpin-{label_text}"))
                    .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                    .on_click(cx.listener(move |pane, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        pane.unpin_item(item_id, window, cx);
                    })),
            )
        } else {
            Some(
                tab_button(("close-tab", item_id.as_u64()), icons::CLOSE, true, cx)
                    .role(Role::Button)
                    .aria_label(format!("Close {accessibility_label}"))
                    .debug_selector(|| format!("tab-close-{label_text}"))
                    .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                    .on_click(cx.listener(move |pane, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        pane.close_item_by_id(item_id, window, cx);
                    })),
            )
        };

        let tab = Tab::new(ElementId::NamedInteger("tab".into(), item_id.as_u64()))
            .debug_selector(|| format!("tab-{label_text}"))
            .role(Role::Tab)
            .aria_label(accessibility_label)
            .aria_selected(is_active)
            .aria_position_in_set(ix + 1)
            .aria_size_of_set(len)
            .position(position)
            .selected(is_active)
            .on_click(cx.listener(move |pane, _: &ClickEvent, window, cx| {
                pane.activate_item(ix, true, true, window, cx);
            }))
            .on_aux_click(cx.listener(move |pane, event: &ClickEvent, window, cx| {
                // As in Zed, a middle click leaves a pinned tab open.
                if event.is_middle_click() && !is_pinned {
                    pane.close_item_by_id(item_id, window, cx);
                    cx.stop_propagation();
                }
            }))
            .when(!is_permanent, |tab| {
                tab.on_drag(
                    DraggedTab {
                        pane: cx.entity(),
                        item: item.boxed_clone(),
                        ix,
                        is_active,
                    },
                    |tab, _, _, cx| cx.new(|_| tab.clone()),
                )
            })
            .drag_over::<DraggedTab>(move |style, dragged_tab, _, cx| {
                let colors = theme::colors(cx);
                let style = style
                    .bg(colors.drop_target_background)
                    .border_color(colors.drop_target_border)
                    .border_0();
                if is_permanent {
                    // Nothing goes in front of it: a drop lands after it.
                    return style.border_r_2();
                }
                match ix.cmp(&dragged_tab.ix) {
                    Ordering::Less => style.border_l_2(),
                    Ordering::Greater => style.border_r_2(),
                    Ordering::Equal => style,
                }
            })
            .on_drop(
                cx.listener(move |pane, dragged_tab: &DraggedTab, window, cx| {
                    pane.drag_split_direction = None;
                    pane.handle_tab_drop(dragged_tab, ix, window, cx);
                }),
            )
            .start_slot(indicator)
            .when_some(end_slot, |tab, end_slot| tab.end_slot(end_slot))
            .child(label);

        let pane = cx.entity().downgrade();
        let pane_focus = self.focus_handle.clone();
        let split_mode = self.split_menu_mode(cx);
        tab.context_menu(move |menu, _, _| {
            let on = |f: fn(&mut Pane, EntityId, &mut Window, &mut Context<Pane>)| {
                let pane = pane.clone();
                move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                    if let Some(pane) = pane.upgrade() {
                        pane.update(cx, |pane, cx| {
                            f(pane, item_id, window, cx);
                            // Leave focus in the pane, not on a closed item.
                            pane.focus(window, cx);
                        });
                    }
                }
            };
            let split = |direction: SplitDirection| {
                let pane = pane.clone();
                move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                    if let (Some(pane), Some(mode)) = (pane.upgrade(), split_mode) {
                        pane.update(cx, |pane, cx| {
                            if let Some(ix) = pane.index_for_item_id(item_id) {
                                pane.activate_item(ix, true, true, window, cx);
                            }
                            pane.split(direction, mode, window, cx);
                        });
                    }
                }
            };
            let entry = |label: &'static str, action: Box<dyn Action>| {
                menu_entry(label, Some(action), pane_focus.clone())
            };
            let split_entry = |label: &'static str, direction: SplitDirection| {
                let action = split_mode.map(|mode| split_action(direction, mode));
                menu_entry(label, action, pane_focus.clone())
                    .disabled(split_mode.is_none())
                    .on_click(split(direction))
            };
            let menu = menu
                .action_context(pane_focus.clone())
                // As in Zed, "Close" closes a pinned tab too.
                .item(
                    entry("Close", Box::new(CloseActiveItem))
                        .disabled(is_permanent)
                        .on_click(on(|pane, id, window, cx| {
                            pane.close_item_by_id(id, window, cx)
                        })),
                )
                .item(
                    entry("Close Others", Box::new(CloseOtherItems))
                        .disabled(len == 1)
                        .on_click(on(|pane, id, window, cx| {
                            pane.close_other_items(Some(id), window, cx)
                        })),
                )
                .separator()
                .item(
                    entry("Close Left", Box::new(CloseItemsToTheLeft))
                        .disabled(ix == 0)
                        .on_click(on(|pane, id, window, cx| {
                            pane.close_items_to_the_side(Some(id), Side::Left, window, cx)
                        })),
                )
                .item(
                    entry("Close Right", Box::new(CloseItemsToTheRight))
                        .disabled(ix + 1 == len)
                        .on_click(on(|pane, id, window, cx| {
                            pane.close_items_to_the_side(Some(id), Side::Right, window, cx)
                        })),
                )
                .separator()
                .item(
                    entry("Close All", Box::new(CloseAllItems))
                        .on_click(on(|pane, _, window, cx| pane.close_all_items(window, cx))),
                );
            // Zed's pin entries, after the close ones. A permanent tab
            // can't be unpinned.
            let menu = match (is_permanent, is_pinned) {
                (true, _) => menu,
                (false, true) => menu.separator().item(
                    entry("Unpin Tab", Box::new(TogglePinTab)).on_click(on(Pane::unpin_item)),
                ),
                (false, false) => menu
                    .separator()
                    .item(entry("Pin Tab", Box::new(TogglePinTab)).on_click(on(Pane::pin_item))),
            };
            menu.separator()
                .item(split_entry("Split Right", SplitDirection::Right))
                .item(split_entry("Split Left", SplitDirection::Left))
                .item(split_entry("Split Up", SplitDirection::Up))
                .item(split_entry("Split Down", SplitDirection::Down))
        })
    }

    fn render_tab_bar_drop_target(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let pane_id = cx.entity_id();
        div()
            .id("tab-bar-drop-target")
            .debug_selector(move || format!("pane-{pane_id}-tab-bar-drop-target"))
            .min_w_6()
            .h(TAB_CONTAINER_HEIGHT)
            .flex_grow(1.)
            .drag_over::<DraggedTab>(|style, _, _, cx| {
                style.bg(theme::colors(cx).drop_target_background)
            })
            .on_drop(cx.listener(|pane, dragged_tab: &DraggedTab, window, cx| {
                pane.drag_split_direction = None;
                let end = pane.items.len();
                pane.handle_tab_drop(dragged_tab, end, window, cx);
            }))
            .on_click(cx.listener(|_, event: &ClickEvent, window, cx| {
                if event.click_count() == 2 {
                    window.dispatch_action(Box::new(NewFile), cx);
                }
            }))
    }

    fn render_tab_bar_buttons(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        let pane_focus = self.focus_handle.clone();
        let split_mode = self.split_menu_mode(cx);
        let new_menu_focus = pane_focus.clone();
        let pane = cx.entity().downgrade();
        let on_open_change = move |open: &bool, _: &mut Window, cx: &mut App| {
            let open = *open;
            pane.update(cx, |pane, cx| {
                pane.tab_bar_menu_open = open;
                cx.notify();
            })
            .ok();
        };
        let pane_id = cx.entity_id();
        // Labelled with Zed's tooltips for these buttons.
        let split_button = TabBarButton::new("split", icons::SPLIT)
            .role(Role::Button)
            .aria_label("Split Pane")
            .debug_selector(move || format!("pane-{pane_id}-split-button"))
            .disabled(split_mode.is_none());
        div()
            .id("tab-bar-buttons")
            .debug_selector(move || format!("pane-{pane_id}-tab-bar-buttons"))
            .flex()
            .flex_none()
            .items_center()
            .gap_1()
            .px(px(6.))
            .border_b_1()
            .border_l_1()
            .border_color(colors.border)
            .child(
                TabBarButton::new("plus", icons::PLUS)
                    .role(Role::Button)
                    .aria_label("New…")
                    .dropdown_menu_with_anchor(Anchor::TopRight, move |menu: PopupMenu, _, _| {
                        menu.action_context(new_menu_focus.clone())
                            .item(action_entry("New File", Box::new(NewFile), &new_menu_focus))
                    })
                    .on_open_change(on_open_change.clone()),
            )
            .map(|bar| match split_mode {
                None => bar.child(split_button),
                Some(mode) => bar.child(
                    split_button
                        .dropdown_menu_with_anchor(
                            Anchor::TopRight,
                            move |menu: PopupMenu, _, _| {
                                let entry = |label, direction| {
                                    action_entry(label, split_action(direction, mode), &pane_focus)
                                };
                                menu.action_context(pane_focus.clone())
                                    .item(entry("Split Right", SplitDirection::Right))
                                    .item(entry("Split Left", SplitDirection::Left))
                                    .item(entry("Split Up", SplitDirection::Up))
                                    .item(entry("Split Down", SplitDirection::Down))
                            },
                        )
                        .on_open_change(on_open_change),
                ),
            })
    }

    fn render_tab_bar(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        let pane_has_focus = self.has_focus(window, cx);
        let details = tab_details(&self.items, cx);
        let mut unpinned_tabs: Vec<AnyElement> = self
            .items
            .iter()
            .zip(details)
            .enumerate()
            .map(|(ix, (item, detail))| {
                self.render_tab(ix, item.as_ref(), detail, pane_has_focus, window, cx)
                    .into_any_element()
            })
            .collect();
        let pinned_tabs: Vec<AnyElement> = unpinned_tabs.drain(..self.pinned_tab_count).collect();
        // Zed's single-row tab bar: the pinned tabs stay put while the others
        // scroll, with a border between them once they have scrolled.
        let pinned_tabs = (!pinned_tabs.is_empty()).then(|| {
            let scroll = &self.tab_bar_scroll_handle;
            let scrolled = scroll.offset().x < px(0.) && scroll.max_offset().x > px(2.);
            let active_unpinned = self.active_item_index >= self.pinned_tab_count;
            div()
                .id("pinned-tabs")
                .flex()
                .flex_row()
                .flex_none()
                .children(pinned_tabs)
                .when(scrolled, |tabs| {
                    let tabs = tabs.border_color(colors.border);
                    if active_unpinned {
                        tabs.border_r_2()
                    } else {
                        tabs.border_r_1()
                    }
                })
        });
        let unpinned_tabs = div()
            .id("unpinned-tabs")
            .flex()
            .flex_row()
            .w_full()
            .overflow_x_scroll()
            .track_scroll(&self.tab_bar_scroll_handle)
            .children(unpinned_tabs)
            .child(self.render_tab_bar_drop_target(cx));
        div()
            .id("tab-bar")
            .flex()
            .flex_none()
            .w_full()
            .h(TAB_CONTAINER_HEIGHT)
            .bg(colors.tab_bar_background)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .h_full()
                    .overflow_x_hidden()
                    // The bar's bottom border, which the active tab covers.
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .left_0()
                            .size_full()
                            .border_b_1()
                            .border_color(colors.border),
                    )
                    .child(
                        div()
                            .id("tabs")
                            .role(Role::TabList)
                            .aria_label("Tabs")
                            .aria_orientation(Orientation::Horizontal)
                            .flex()
                            .flex_row()
                            .w_full()
                            .children(pinned_tabs)
                            .child(unpinned_tabs),
                    ),
            )
            .when(pane_has_focus || self.tab_bar_menu_open, |bar| {
                bar.child(self.render_tab_bar_buttons(cx))
            })
    }
}

/// The action behind a split in `mode`, for the split menus.
fn split_action(direction: SplitDirection, mode: SplitMode) -> Box<dyn Action> {
    match (mode, direction) {
        (SplitMode::MovePane, SplitDirection::Left) => Box::new(SplitAndMoveLeft),
        (SplitMode::MovePane, SplitDirection::Right) => Box::new(SplitAndMoveRight),
        (SplitMode::MovePane, SplitDirection::Up) => Box::new(SplitAndMoveUp),
        (SplitMode::MovePane, SplitDirection::Down) => Box::new(SplitAndMoveDown),
        (_, SplitDirection::Left) => Box::new(SplitLeft),
        (_, SplitDirection::Right) => Box::new(SplitRight),
        (_, SplitDirection::Up) => Box::new(SplitUp),
        (_, SplitDirection::Down) => Box::new(SplitDown),
    }
}

/// Zed's `dirty_message_for`: the question asked before closing an item
/// with unsaved changes. Zed names the file by its path in the project; with
/// no project, this names it by its file name.
fn dirty_message(item: &dyn ItemHandle, cx: &App) -> String {
    match item.abs_path(cx).and_then(|path| {
        path.file_name()
            .map(|name| name.to_string_lossy().into_owned())
    }) {
        Some(name) => format!("{name} contains unsaved edits. Do you want to save it?"),
        None => "This buffer contains unsaved edits. Do you want to save it?".to_string(),
    }
}

/// Zed's `file_names_for_prompt`: the names of the dirty items' files, one
/// per line, "untitled" for those without one, and at most six lines.
pub(crate) fn file_names_for_prompt(items: &[Box<dyn ItemHandle>], cx: &App) -> String {
    let names: BTreeSet<String> = items
        .iter()
        .filter(|item| item.is_dirty(cx))
        .map(|item| {
            item.abs_path(cx)
                .and_then(|path| {
                    path.file_name()
                        .map(|name| name.to_string_lossy().into_owned())
                })
                .unwrap_or_else(|| "untitled".to_string())
        })
        .collect();
    if names.len() > 6 {
        let mut lines: Vec<String> = names.iter().take(5).cloned().collect();
        lines.push(format!(".. and {} more", names.len() - 5));
        lines.join("\n")
    } else {
        names.into_iter().collect::<Vec<_>>().join("\n")
    }
}

/// Where the save dialog starts for an untitled item: the home directory,
/// as in Zed without a project.
fn default_save_directory() -> PathBuf {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .map(PathBuf::from)
        .filter(|home| !home.as_os_str().is_empty())
        .unwrap_or_else(|| PathBuf::from("."))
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

/// A menu row with the label and, like Zed's, the action's whole key
/// binding on the right (see [`binding_label`]). gpui-component's own rows
/// show only a binding's first keystroke.
pub(crate) fn menu_entry(
    label: &'static str,
    action: Option<Box<dyn Action>>,
    focus: FocusHandle,
) -> PopupMenuItem {
    PopupMenuItem::element(move |window, cx| {
        let binding = action
            .as_ref()
            .and_then(|action| {
                window.highest_precedence_binding_for_action_in(action.as_ref(), &focus)
            })
            .map(|binding| binding_label(&binding));
        div()
            .flex()
            .flex_1()
            .items_center()
            .justify_between()
            .gap_4()
            .child(label)
            .children(binding.map(|binding| {
                div()
                    .text_size(theme::TEXT_UI_SM_SIZE)
                    .text_color(theme::colors(cx).text_muted)
                    .child(binding)
            }))
    })
}

/// A menu row that dispatches `action` to the pane.
fn action_entry(
    label: &'static str,
    action: Box<dyn Action>,
    focus: &FocusHandle,
) -> PopupMenuItem {
    let focus = focus.clone();
    menu_entry(label, Some(action.boxed_clone()), focus.clone()).on_click(move |_, window, cx| {
        window.focus(&focus, cx);
        window.dispatch_action(action.boxed_clone(), cx);
    })
}

/// Moves an item between panes, or within one, to `destination_index`.
/// Permanent items don't move.
pub fn move_item(
    source: &Entity<Pane>,
    destination: &Entity<Pane>,
    item_id: EntityId,
    destination_index: usize,
    activate: bool,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(item) = source
        .read(cx)
        .items()
        .find(|item| item.item_id() == item_id)
        .cloned()
    else {
        // The tab closed during the drag.
        return;
    };
    if item.is_permanent(cx) {
        return;
    }
    if source != destination {
        source.update(cx, |source, cx| {
            source.remove_item_for_move(item_id, destination.clone(), window, cx);
        });
    }
    destination.update(cx, |destination, cx| {
        destination.add_item(
            item,
            activate,
            activate,
            Some(destination_index),
            window,
            cx,
        );
        if activate {
            destination.focus(window, cx);
        }
    });
}

impl Render for Pane {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut key_context = KeyContext::new_with_defaults();
        key_context.add("Pane");
        if self.items.is_empty() {
            key_context.add("EmptyPane");
        }
        let colors = theme::colors(cx);
        let pane_id = cx.entity_id();

        div()
            .flex()
            .flex_col()
            .key_context(key_context)
            .track_focus(&self.focus_handle)
            .size_full()
            .flex_none()
            .overflow_hidden()
            .on_action(cx.listener(|pane, _: &CloseActiveItem, window, cx| {
                pane.close_active_item(window, cx)
            }))
            .on_action(cx.listener(|pane, _: &CloseOtherItems, window, cx| {
                pane.close_other_items(None, window, cx)
            }))
            .on_action(cx.listener(|pane, _: &CloseItemsToTheLeft, window, cx| {
                pane.close_items_to_the_side(None, Side::Left, window, cx)
            }))
            .on_action(cx.listener(|pane, _: &CloseItemsToTheRight, window, cx| {
                pane.close_items_to_the_side(None, Side::Right, window, cx)
            }))
            .on_action(
                cx.listener(|pane, _: &CloseAllItems, window, cx| pane.close_all_items(window, cx)),
            )
            .on_action(cx.listener(|pane, _: &ActivatePreviousItem, window, cx| {
                pane.activate_previous_item(window, cx)
            }))
            .on_action(cx.listener(|pane, _: &ActivateNextItem, window, cx| {
                pane.activate_next_item(window, cx)
            }))
            .on_action(cx.listener(|pane, _: &ActivateLastItem, window, cx| {
                let last = pane.items.len().saturating_sub(1);
                pane.activate_item(last, true, true, window, cx)
            }))
            .on_action(cx.listener(|pane, action: &ActivateItem, window, cx| {
                let ix = action.0.min(pane.items.len().saturating_sub(1));
                pane.activate_item(ix, true, true, window, cx)
            }))
            .on_action(
                cx.listener(|pane, _: &TogglePinTab, window, cx| pane.toggle_pin_tab(window, cx)),
            )
            .on_action(
                cx.listener(|pane, _: &UnpinAllTabs, window, cx| pane.unpin_all_tabs(window, cx)),
            )
            .on_action(
                cx.listener(|pane, _: &SwapItemLeft, window, cx| pane.swap_item_left(window, cx)),
            )
            .on_action(
                cx.listener(|pane, _: &SwapItemRight, window, cx| pane.swap_item_right(window, cx)),
            )
            .on_action(cx.listener(|pane, _: &SplitLeft, window, cx| {
                pane.split(SplitDirection::Left, SplitMode::ClonePane, window, cx)
            }))
            .on_action(cx.listener(|pane, _: &SplitRight, window, cx| {
                pane.split(SplitDirection::Right, SplitMode::ClonePane, window, cx)
            }))
            .on_action(cx.listener(|pane, _: &SplitUp, window, cx| {
                pane.split(SplitDirection::Up, SplitMode::ClonePane, window, cx)
            }))
            .on_action(cx.listener(|pane, _: &SplitDown, window, cx| {
                pane.split(SplitDirection::Down, SplitMode::ClonePane, window, cx)
            }))
            .on_action(cx.listener(|pane, _: &SplitAndMoveLeft, window, cx| {
                pane.split(SplitDirection::Left, SplitMode::MovePane, window, cx)
            }))
            .on_action(cx.listener(|pane, _: &SplitAndMoveRight, window, cx| {
                pane.split(SplitDirection::Right, SplitMode::MovePane, window, cx)
            }))
            .on_action(cx.listener(|pane, _: &SplitAndMoveUp, window, cx| {
                pane.split(SplitDirection::Up, SplitMode::MovePane, window, cx)
            }))
            .on_action(cx.listener(|pane, _: &SplitAndMoveDown, window, cx| {
                pane.split(SplitDirection::Down, SplitMode::MovePane, window, cx)
            }))
            .on_key_down(cx.listener(|_, event: &KeyDownEvent, window, cx| {
                // Escape cancels a tab drag, like Zed's `menu::Cancel`.
                if event.keystroke.key == "escape" && cx.stop_active_drag(window) {
                    cx.stop_propagation();
                }
            }))
            .when(self.active_item().is_some(), |pane| {
                pane.child(self.render_tab_bar(window, cx))
            })
            .child(
                div()
                    .id("pane-content")
                    .debug_selector(move || format!("pane-{pane_id}-content"))
                    .flex_1()
                    .relative()
                    .group("pane-content")
                    .overflow_hidden()
                    .on_drag_move::<DraggedTab>(cx.listener(Self::handle_drag_move))
                    .map(|content| match self.active_item() {
                        Some(item) => content
                            .role(Role::TabPanel)
                            .aria_label(item.tab_accessibility_label(cx))
                            .flex()
                            .flex_col()
                            .size_full()
                            // Every page at the pages' zoom; the tab bar
                            // above stays as it is.
                            .child(
                                zoom::zoomed_page(cx)
                                    .flex()
                                    .flex_col()
                                    .child(item.to_any_view()),
                            ),
                        None => content.size_full().on_click(cx.listener(
                            |_, event: &ClickEvent, window, cx| {
                                if event.click_count() == 2 {
                                    window.dispatch_action(Box::new(NewFile), cx);
                                }
                            },
                        )),
                    })
                    .child(
                        // Where a dropped tab will go: the half it splits
                        // off, or the whole pane to move into it.
                        div()
                            .invisible()
                            .absolute()
                            .bg(colors.drop_target_background)
                            .group_drag_over::<DraggedTab>("pane-content", |style| style.visible())
                            .on_drop(cx.listener(|pane, dragged_tab: &DraggedTab, window, cx| {
                                let ix = pane.active_item_index;
                                pane.handle_tab_drop(dragged_tab, ix, window, cx);
                            }))
                            .map(|overlay| {
                                let half = relative(0.5);
                                match self.drag_split_direction {
                                    None => overlay.top_0().right_0().bottom_0().left_0(),
                                    Some(SplitDirection::Up) => {
                                        overlay.top_0().left_0().right_0().h(half)
                                    }
                                    Some(SplitDirection::Down) => {
                                        overlay.left_0().bottom_0().right_0().h(half)
                                    }
                                    Some(SplitDirection::Left) => {
                                        overlay.top_0().left_0().bottom_0().w(half)
                                    }
                                    Some(SplitDirection::Right) => {
                                        overlay.top_0().bottom_0().right_0().w(half)
                                    }
                                }
                            }),
                    ),
            )
    }
}

impl Render for DraggedTab {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let label = self.item.tab_content(
            TabContentParams {
                detail: None,
                selected: false,
                deemphasized: false,
            },
            window,
            cx,
        );
        Tab::new("dragged-tab")
            .selected(self.is_active)
            .font_family(theme::UI_FONT_FAMILY)
            .text_size(theme::TEXT_UI_SIZE)
            .child(label)
    }
}
