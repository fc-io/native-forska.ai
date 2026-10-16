//! A pane: a tab bar over the active item.
//!
//! Behaviour follows Zed's `workspace::Pane` with its default settings:
//! the close button shows on hover (`show_close_button: hover`), closing the
//! active tab activates the previously active one (`activate_on_close:
//! history`), tabs drag to reorder or onto another pane's tab bar, and onto
//! a pane's content to split it (`drop_target_size: 0.2`).

use std::cmp::Ordering;

use gpui_kit::component::kbd::Kbd;
use gpui_kit::component::menu::{ContextMenuExt, DropdownMenu, PopupMenu, PopupMenuItem};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::{
    actions::{pane::*, workspace::NewFile},
    icons,
    item::{ItemHandle, TabContentParams},
    pane_group::SplitDirection,
    tab::{TAB_CONTAINER_HEIGHT, Tab, TabBarButton, TabPosition, close_button},
    theme,
    workspace::Workspace,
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
            active_item_index: 0,
            activation_history: Vec::new(),
            next_activation_timestamp: 0,
            was_focused: false,
            close_pane_if_empty: true,
            drag_split_direction: None,
            tab_bar_scroll_handle: ScrollHandle::new(),
            tab_bar_menu_open: false,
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

    /// Where a tab dragged over the content would split this pane.
    pub fn drag_split_direction(&self) -> Option<SplitDirection> {
        self.drag_split_direction
    }

    /// Adds an item after the active one, or at `destination_index`. An item
    /// already in the pane moves there instead.
    pub fn add_item(
        &mut self,
        item: Box<dyn ItemHandle>,
        activate_pane: bool,
        focus_item: bool,
        destination_index: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut insertion_index = destination_index
            .unwrap_or(self.active_item_index + 1)
            .min(self.items.len());

        if let Some(existing_index) = self.index_for_item_id(item.item_id()) {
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

    fn update_active_tab(&mut self, index: usize) {
        self.tab_bar_scroll_handle.scroll_to_item(index);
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

    pub fn swap_item_left(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let index = self.active_item_index;
        if index == 0 || self.items.is_empty() {
            return;
        }
        self.items.swap(index, index - 1);
        self.activate_item(index - 1, true, true, window, cx);
    }

    pub fn swap_item_right(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let index = self.active_item_index;
        if index + 1 >= self.items.len() {
            return;
        }
        self.items.swap(index, index + 1);
        self.activate_item(index + 1, true, true, window, cx);
    }

    pub fn close_active_item(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(item) = self.active_item() {
            self.close_item_by_id(item.item_id(), window, cx);
        }
    }

    pub fn close_item_by_id(
        &mut self,
        item_id: EntityId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_items(window, cx, &|id| id == item_id);
    }

    /// Closes every item except `target`, or the active item.
    pub fn close_other_items(
        &mut self,
        target: Option<EntityId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(keep) = target.or_else(|| self.active_item().map(|item| item.item_id())) else {
            return;
        };
        self.close_items(window, cx, &|id| id != keep);
    }

    /// Closes the items on one side of `target`, or of the active item.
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
        self.close_items(window, cx, &|id| ids.contains(&id));
    }

    pub fn close_all_items(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_items(window, cx, &|_| true);
    }

    pub fn close_items(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        should_close: &dyn Fn(EntityId) -> bool,
    ) {
        let active_id = self.active_item().map(|item| item.item_id());
        let mut to_close: Vec<EntityId> = self
            .items
            .iter()
            .map(|item| item.item_id())
            .filter(|id| should_close(*id))
            .collect();
        // Close the active item last, so closing the others does not
        // activate their neighbours along the way.
        to_close.sort_by_key(|id| Some(*id) == active_id);
        let close_pane_if_empty = self.close_pane_if_empty;
        for id in to_close {
            self.remove_item_inner(id, false, close_pane_if_empty, None, true, window, cx);
        }
        cx.notify();
    }

    /// Removes the active item without closing it, to move it elsewhere.
    pub fn take_active_item(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Box<dyn ItemHandle>> {
        let item = self.active_item()?;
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
        if self.items.len() <= 1 && mode == SplitMode::MovePane {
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
                    match clone {
                        Some(clone) => to_pane.update(cx, |pane, cx| {
                            pane.add_item(clone, true, true, Some(ix), window, cx)
                        }),
                        None => move_item(&from_pane, &to_pane, item_id, ix, true, window, cx),
                    }
                })
                .ok();
        });
    }

    fn render_tab(
        &self,
        ix: usize,
        item: &dyn ItemHandle,
        pane_has_focus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let is_active = ix == self.active_item_index;
        let item_id = item.item_id();
        let len = self.items.len();
        let label_text = item.tab_content_text(cx);
        let label = item.tab_content(
            TabContentParams {
                selected: is_active,
                deemphasized: !pane_has_focus,
            },
            window,
            cx,
        );
        let position = if ix == 0 {
            TabPosition::First
        } else if ix == len - 1 {
            TabPosition::Last
        } else {
            TabPosition::Middle(ix.cmp(&self.active_item_index))
        };

        // Named after the tab, as a row of buttons all called "Close Tab"
        // is ambiguous out of context, as in a screen reader's list.
        let close = close_button(("close-tab", item_id.as_u64()), true, cx)
            .role(Role::Button)
            .aria_label(format!("Close {label_text}"))
            .debug_selector(|| format!("tab-close-{label_text}"))
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .on_click(cx.listener(move |pane, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                pane.close_item_by_id(item_id, window, cx);
            }));

        let tab = Tab::new(ElementId::NamedInteger("tab".into(), item_id.as_u64()))
            .debug_selector(|| format!("tab-{label_text}"))
            .role(Role::Tab)
            .aria_label(label_text.clone())
            .aria_selected(is_active)
            .aria_position_in_set(ix + 1)
            .aria_size_of_set(len)
            .position(position)
            .selected(is_active)
            .on_click(cx.listener(move |pane, _: &ClickEvent, window, cx| {
                pane.activate_item(ix, true, true, window, cx);
            }))
            .on_aux_click(cx.listener(move |pane, event: &ClickEvent, window, cx| {
                if event.is_middle_click() {
                    pane.close_item_by_id(item_id, window, cx);
                    cx.stop_propagation();
                }
            }))
            .on_drag(
                DraggedTab {
                    pane: cx.entity(),
                    item: item.boxed_clone(),
                    ix,
                    is_active,
                },
                |tab, _, _, cx| cx.new(|_| tab.clone()),
            )
            .drag_over::<DraggedTab>(move |style, dragged_tab, _, cx| {
                let colors = theme::colors(cx);
                let style = style
                    .bg(colors.drop_target_background)
                    .border_color(colors.drop_target_border)
                    .border_0();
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
            .end_slot(close)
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
            menu.action_context(pane_focus.clone())
                .item(entry("Close", Box::new(CloseActiveItem)).on_click(on(
                    |pane, id, window, cx| pane.close_item_by_id(id, window, cx),
                )))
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
                )
                .separator()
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
        let tabs: Vec<AnyElement> = self
            .items
            .iter()
            .enumerate()
            .map(|(ix, item)| {
                self.render_tab(ix, item.as_ref(), pane_has_focus, window, cx)
                    .into_any_element()
            })
            .collect();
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
                            .overflow_x_scroll()
                            .track_scroll(&self.tab_bar_scroll_handle)
                            .children(tabs)
                            .child(self.render_tab_bar_drop_target(cx)),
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
fn menu_entry(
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
                            .aria_label(item.tab_content_text(cx))
                            .flex()
                            .flex_col()
                            .size_full()
                            .child(item.to_any_view()),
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
