//! Closing every tab, the window and the app, asking once about unsaved changes.

use super::*;

impl Workspace {
    /// Closes every unpinned item in every pane, so panes holding pinned
    /// items stay, as in Zed. With `retain_active_pane`, keeps the active
    /// pane's active item too. Panes with unsaved changes ask about them
    /// one pane after another.
    pub(super) fn close_all(
        &mut self,
        retain_active_pane: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let active_pane = self.active_pane.clone();
        let close = move |pane: &Entity<Pane>, window: &mut Window, cx: &mut App| {
            let retain = retain_active_pane && *pane == active_pane;
            pane.update(cx, |pane, cx| {
                let keep = pane.active_item().map(|item| item.item_id());
                let pinned = pane.pinned_item_ids();
                pane.close_items_with_intent(SaveIntent::Close, window, cx, &|id| {
                    (!retain || Some(id) != keep) && !pinned.contains(&id)
                })
            })
        };
        let panes = self.panes.clone();
        let any_dirty = panes
            .iter()
            .any(|pane| pane.read(cx).items().any(|item| item.is_dirty(cx)));
        if !any_dirty {
            for pane in &panes {
                close(pane, window, cx).detach();
            }
            return;
        }
        cx.spawn_in(window, async move |_, cx| {
            for pane in panes {
                if let Ok(task) = cx.update(|window, cx| close(&pane, window, cx)) {
                    task.await;
                }
            }
        })
        .detach();
    }

    /// Zed's `Pane::skip_save_on_close`: closing `item` loses nothing,
    /// because it has no unsaved changes or another tab shows its buffer.
    pub fn skip_save_on_close(&self, item: &dyn ItemHandle, cx: &App) -> bool {
        if !item.is_dirty(cx) {
            return true;
        }
        let Some(buffer_id) = item.buffer_id(cx) else {
            return false;
        };
        self.panes
            .iter()
            .flat_map(|pane| pane.read(cx).items())
            .any(|other| {
                other.item_id() != item.item_id() && other.buffer_id(cx) == Some(buffer_id)
            })
    }

    /// Whether closing would lose changes: an item other than a permanent
    /// one, which never closes, has unsaved changes.
    fn is_unsaved(item: &dyn ItemHandle, cx: &App) -> bool {
        item.is_dirty(cx) && !item.is_permanent(cx)
    }

    /// Zed's `save_all_internal` for closing: one prompt for several items
    /// with unsaved changes, one per item for a single one. Resolves to
    /// whether the window may close.
    pub fn prepare_to_close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Task<bool> {
        let mut buffers = HashSet::new();
        let dirty: Vec<(Entity<Pane>, Box<dyn ItemHandle>)> = self
            .panes
            .iter()
            .flat_map(|pane| {
                pane.read(cx)
                    .items()
                    .map(move |item| (pane.clone(), item.boxed_clone()))
            })
            .filter(|(_, item)| Self::is_unsaved(item.as_ref(), cx))
            // One per buffer: saving or discarding it settles its other tabs.
            .filter(|(_, item)| {
                buffers.insert(item.buffer_id(cx).unwrap_or_else(|| item.item_id()))
            })
            .collect();
        if dirty.is_empty() {
            return Task::ready(true);
        }
        cx.spawn_in(window, async move |_, cx| {
            let mut save_intent = SaveIntent::Close;
            if dirty.len() > 1 {
                let answer = cx.update(|window, cx| {
                    window.activate_window();
                    let items: Vec<_> = dirty.iter().map(|(_, item)| item.boxed_clone()).collect();
                    window.prompt(
                        PromptLevel::Warning,
                        "Do you want to save all changes in the following files?",
                        Some(&file_names_for_prompt(&items, cx)),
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
            for (pane, item) in dirty {
                if !Pane::save_item(pane, item.as_ref(), save_intent, cx)
                    .await
                    .unwrap_or(false)
                {
                    return false;
                }
            }
            true
        })
    }

    /// Zed's `CloseWindow`: closes at once when nothing is unsaved, else
    /// asks first and closes unless the user cancels. Returns whether the
    /// window may close now.
    pub fn close_window(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let unsaved = self.panes.iter().any(|pane| {
            pane.read(cx)
                .items()
                .any(|item| Self::is_unsaved(item.as_ref(), cx))
        });
        if !unsaved {
            return true;
        }
        let prepare = self.prepare_to_close(window, cx);
        cx.spawn_in(window, async move |_, cx| {
            if prepare.await {
                cx.update(|window, _| window.remove_window()).ok();
            }
        })
        .detach();
        false
    }
}
