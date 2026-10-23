//! Closing tabs, and pinning them.

use super::*;

impl Pane {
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

    /// Closes the items `should_close` picks, at once: nothing is lost by
    /// closing, as each item keeps what it holds as it changes, and a tab
    /// closing writes out what is pending (see [`crate::Item::flush`]).
    /// Permanent items stay, whatever it picks.
    pub fn close_items(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        should_close: &dyn Fn(EntityId) -> bool,
    ) {
        let active_id = self.active_item().map(|item| item.item_id());
        let mut to_close: Vec<Box<dyn ItemHandle>> = self
            .items
            .iter()
            .filter(|item| should_close(item.item_id()) && !item.is_permanent(cx))
            .cloned()
            .collect();
        // Close the active item last, so closing the others does not
        // activate their neighbours along the way.
        to_close.sort_by_key(|item| Some(item.item_id()) == active_id);
        let close_pane_if_empty = self.close_pane_if_empty;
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
    }
}
