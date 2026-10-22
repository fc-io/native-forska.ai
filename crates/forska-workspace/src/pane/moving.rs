//! Moving tabs: taking them out, splitting, and dragging and dropping them.

use super::*;

impl Pane {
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
    pub(super) fn remove_item_inner(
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
    pub(super) fn split_menu_mode(&self, cx: &App) -> Option<SplitMode> {
        match self.active_item() {
            Some(item) if item.can_split(cx) => Some(SplitMode::ClonePane),
            Some(_) if self.items.len() > 1 => Some(SplitMode::MovePane),
            _ => None,
        }
    }

    pub(super) fn handle_drag_move(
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
