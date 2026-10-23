//! Closing every tab, the window and the app. Nothing asks first: items
//! keep what they hold as it changes, and the window and the app wait, at
//! most [`FLUSH_TIMEOUT`], for them to write out what is still pending.

use super::*;

/// The longest closing the window or quitting waits for the items to write
/// out what is pending, so a hung disk can't hold the app open.
pub const FLUSH_TIMEOUT: Duration = Duration::from_secs(2);

impl Workspace {
    /// Closes every unpinned item in every pane, so panes holding pinned
    /// items stay, as in Zed. With `retain_active_pane`, keeps the active
    /// pane's active item too.
    pub(super) fn close_all(
        &mut self,
        retain_active_pane: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let active_pane = self.active_pane.clone();
        for pane in self.panes.clone() {
            let retain = retain_active_pane && pane == active_pane;
            pane.update(cx, |pane, cx| {
                let keep = pane.active_item().map(|item| item.item_id());
                let pinned = pane.pinned_item_ids();
                pane.close_items(window, cx, &|id| {
                    (!retain || Some(id) != keep) && !pinned.contains(&id)
                })
            });
        }
    }

    /// Has every item write out what is pending, and keeps the session as
    /// it is. Resolves once they are done, or after [`FLUSH_TIMEOUT`].
    pub fn flush(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Task<()> {
        self.save_session(cx);
        let items: Vec<Box<dyn ItemHandle>> = self
            .panes
            .iter()
            .flat_map(|pane| pane.read(cx).items().cloned().collect::<Vec<_>>())
            .chain(self.closed_items())
            .collect();
        let flushes: Vec<Task<()>> = items
            .into_iter()
            .map(|item| item.flush(window, cx))
            .collect();
        let executor = cx.background_executor().clone();
        cx.spawn(async move |_, _| {
            let all = futures::future::join_all(flushes);
            if all.with_timeout(FLUSH_TIMEOUT, &executor).await.is_err() {
                eprintln!("forska: gave up waiting for the tabs to write out");
            }
        })
    }

    /// Zed's `CloseWindow`, without asking: writes out what is pending,
    /// then closes the window. Returns false, as the window closes once
    /// that is done.
    pub fn close_window(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.closing {
            return false;
        }
        self.closing = true;
        let flush = self.flush(window, cx);
        cx.spawn_in(window, async move |_, cx| {
            flush.await;
            cx.update(|window, _| window.remove_window()).ok();
        })
        .detach();
        false
    }
}

/// Zed's `zed::Quit`, without asking: has each window write out what is
/// pending, commits the database, then quits.
pub fn quit(cx: &mut App) {
    let workspaces = cx
        .try_global::<Workspaces>()
        .map(|workspaces| workspaces.0.clone())
        .unwrap_or_default();
    cx.spawn(async move |cx| {
        let mut flushes = Vec::new();
        for (window, workspace) in workspaces {
            let flush = window.update(cx, |_, window, cx| {
                workspace
                    .update(cx, |workspace, cx| workspace.flush(window, cx))
                    .ok()
            });
            if let Ok(Some(flush)) = flush {
                flushes.push(flush);
            }
        }
        futures::future::join_all(flushes).await;
        cx.update(|cx| {
            if let Some(db) = Db::global(cx) {
                db.flush(FLUSH_TIMEOUT);
            }
            cx.quit();
        });
    })
    .detach();
}
