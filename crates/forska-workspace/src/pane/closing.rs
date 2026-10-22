//! Closing tabs, with the unsaved-changes prompts, and pinning them.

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
