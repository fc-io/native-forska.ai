//! Saving the active item, and opening files as items.

use super::*;

impl Workspace {
    /// Zed's `Save` and `SaveAs` for the active item. A failed write shows
    /// the error. Resolves to whether the item saved.
    pub fn save_active_item(
        &mut self,
        save_intent: SaveIntent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Task<bool> {
        let pane = self.active_pane.clone();
        let Some(item) = pane.read(cx).active_item() else {
            return Task::ready(true);
        };
        cx.spawn_in(window, async move |_, cx| {
            match Pane::save_item(pane, item.as_ref(), save_intent, cx).await {
                Ok(saved) => saved,
                Err(err) => {
                    let answer = cx.update(|window, cx| {
                        window.prompt(
                            PromptLevel::Critical,
                            &format!("Unable to save file: {err}"),
                            None,
                            &["OK"],
                            cx,
                        )
                    });
                    if let Ok(answer) = answer {
                        answer.await.ok();
                    }
                    false
                }
            }
        })
    }

    /// Zed's `OpenFiles`: the platform's open dialog, then [`Self::open_paths`].
    pub fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: None,
        });
        cx.spawn_in(window, async move |workspace, cx| {
            let Ok(Ok(Some(paths))) = paths.await else {
                return;
            };
            if let Ok(open) = workspace.update_in(cx, |workspace, window, cx| {
                workspace.open_paths(paths, window, cx)
            }) {
                open.await;
            }
        })
        .detach();
    }

    /// Opens each file in the active pane, as the item the registered path
    /// opener builds (see [`register_path_opener`]): in the app an editor.
    /// A file the pane already shows activates its tab, as in Zed; one open
    /// in another pane gets a second editor on the same buffer.
    pub fn open_paths(
        &mut self,
        paths: Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Task<()> {
        let pane = self.active_pane.clone();
        let open_path = cx.try_global::<PathOpener>().map(|opener| opener.0.clone());
        cx.spawn_in(window, async move |_, cx| {
            let Some(open_path) = open_path else {
                return;
            };
            for path in paths {
                let path = normalize_path(&path);
                let existing = pane.read_with(cx, |pane, cx| {
                    pane.items()
                        .position(|item| item.abs_path(cx).as_ref() == Some(&path))
                });
                if let Some(ix) = existing {
                    pane.update_in(cx, |pane, window, cx| {
                        pane.activate_item(ix, true, true, window, cx)
                    })
                    .ok();
                    continue;
                }
                let Ok(open) = cx.update(|window, cx| open_path(&path, window, cx)) else {
                    return;
                };
                match open.await {
                    Ok(item) => {
                        pane.update_in(cx, |pane, window, cx| {
                            pane.add_item(item, true, true, None, window, cx);
                        })
                        .ok();
                    }
                    Err(err) => {
                        let answer = cx.update(|window, cx| {
                            window.prompt(
                                PromptLevel::Critical,
                                &format!("Could not open {}", path.display()),
                                Some(&err.to_string()),
                                &["OK"],
                                cx,
                            )
                        });
                        if let Ok(answer) = answer {
                            answer.await.ok();
                        }
                    }
                }
            }
        })
    }
}

/// The path with symbolic links and `..` resolved, so one file has one
/// buffer. A file that doesn't exist yet keeps its name in its resolved
/// directory.
pub fn normalize_path(path: &Path) -> PathBuf {
    if let Ok(path) = fs::canonicalize(path) {
        return path;
    }
    match (path.parent(), path.file_name()) {
        (Some(parent), Some(name)) if !parent.as_os_str().is_empty() => fs::canonicalize(parent)
            .map(|parent| parent.join(name))
            .unwrap_or_else(|_| path.to_path_buf()),
        _ => path.to_path_buf(),
    }
}
