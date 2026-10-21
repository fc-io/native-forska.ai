//! The window's contents: the left dock beside the centre pane group.

use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    rc::Rc,
    sync::Arc,
};

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::{
    actions::{
        app::{
            DecreaseBufferFontSize, IncreaseBufferFontSize, OpenProjectSettings, OpenSettings,
            ResetAllZoom, ResetBufferFontSize,
        },
        pane::*,
        workspace::*,
    },
    dock::{Dock, DockPosition, DraggedDock, RESIZE_HANDLE_SIZE},
    editor::{Buffer, Editor, normalize_path},
    item::{Item, ItemHandle, SaveIntent},
    pane::{self, Pane, SplitMode, file_names_for_prompt},
    pane_group::{PaneGroup, SplitDirection},
    panel::{Panel, PanelHandle},
    settings::{SettingsPage, SettingsScope},
    theme, window_controls,
    zoom::{self, ZOOM_STEP, Zoom},
};

/// Zed's title bar height: 1.75 rem, at least 34px, and 32px on Windows.
#[cfg(not(target_os = "windows"))]
pub const TITLE_BAR_HEIGHT: Pixels = px(34.);
#[cfg(target_os = "windows")]
pub const TITLE_BAR_HEIGHT: Pixels = px(32.);
/// The most recently closed items each pane keeps for `pane::ReopenClosedItem`.
const MAX_CLOSED_ITEMS: usize = 1024;

type NewItemFn = Rc<dyn Fn(&mut Window, &mut App) -> Box<dyn ItemHandle>>;

/// The open workspaces and their windows, for quitting.
#[derive(Default)]
struct Workspaces(Vec<(AnyWindowHandle, WeakEntity<Workspace>)>);

impl Global for Workspaces {}

/// Zed's `zed::Quit`: asks each window's workspace about unsaved changes,
/// as closing it would, then quits unless the user cancels.
pub fn quit(cx: &mut App) {
    let workspaces = cx
        .try_global::<Workspaces>()
        .map(|workspaces| workspaces.0.clone())
        .unwrap_or_default();
    cx.spawn(async move |cx| {
        for (window, workspace) in workspaces {
            let prepare = window.update(cx, |_, window, cx| {
                workspace
                    .update(cx, |workspace, cx| workspace.prepare_to_close(window, cx))
                    .ok()
            });
            if let Ok(Some(prepare)) = prepare
                && !prepare.await
            {
                return;
            }
        }
        cx.update(|cx| cx.quit());
    })
    .detach();
}

pub struct Workspace {
    weak_self: WeakEntity<Self>,
    focus_handle: FocusHandle,
    center: PaneGroup,
    panes: Vec<Entity<Pane>>,
    active_pane: Entity<Pane>,
    last_active_center_pane: Option<WeakEntity<Pane>>,
    left_dock: Entity<Dock>,
    bounds: Bounds<Pixels>,
    previous_dock_drag_coordinates: Option<Point<Pixels>>,
    /// Closed items per pane, most recent last, for `pane::ReopenClosedItem`.
    /// Like Zed's per-pane closed stack, a pane's history goes with the pane.
    closed_items: HashMap<EntityId, Vec<Box<dyn ItemHandle>>>,
    new_item: Option<NewItemFn>,
    title_bar_should_move: bool,
    pane_subscriptions: Vec<(EntityId, Subscription)>,
}

impl Focusable for Workspace {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Workspace {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let weak_self = cx.entity().downgrade();
        let pane = cx.new(|cx| Pane::new(weak_self.clone(), window, cx));
        let left_dock = cx.new(|cx| Dock::new(DockPosition::Left, cx));
        let mut workspace = Self {
            weak_self,
            focus_handle: cx.focus_handle(),
            center: PaneGroup::new(pane.clone()),
            panes: Vec::new(),
            active_pane: pane.clone(),
            last_active_center_pane: Some(pane.downgrade()),
            left_dock,
            bounds: Bounds::default(),
            previous_dock_drag_coordinates: None,
            closed_items: HashMap::default(),
            new_item: None,
            title_bar_should_move: false,
            pane_subscriptions: Vec::new(),
        };
        workspace.register_pane(pane, window, cx);

        // Closing the window asks about unsaved changes first, as in Zed.
        let this = workspace.weak_self.clone();
        window.on_window_should_close(cx, move |window, cx| {
            this.update(cx, |workspace, cx| workspace.close_window(window, cx))
                .unwrap_or(true)
        });
        let handle = window.window_handle();
        let workspaces = cx.default_global::<Workspaces>();
        workspaces
            .0
            .retain(|(_, workspace)| workspace.upgrade().is_some());
        workspaces.0.push((handle, workspace.weak_self.clone()));
        workspace
    }

    /// What `workspace::NewFile` (cmd-n, the "+" menu, a double-click on an
    /// empty tab bar) adds to the active pane.
    pub fn set_new_item(
        &mut self,
        new_item: impl Fn(&mut Window, &mut App) -> Box<dyn ItemHandle> + 'static,
    ) {
        self.new_item = Some(Rc::new(new_item));
    }

    pub fn center(&self) -> &PaneGroup {
        &self.center
    }

    /// The centre panes, in the order they were created.
    pub fn weak_handle(&self) -> WeakEntity<Self> {
        self.weak_self.clone()
    }

    pub fn panes(&self) -> &[Entity<Pane>] {
        &self.panes
    }

    pub fn active_pane(&self) -> &Entity<Pane> {
        &self.active_pane
    }

    pub fn left_dock(&self) -> &Entity<Dock> {
        &self.left_dock
    }

    /// Shows the first item of type `T` that `matches`, looking in the
    /// active pane first, or else adds the one `build` makes to the active
    /// pane: how Zed opens its settings and other one-of-a-kind pages.
    pub fn show_or_add_item<T: Item>(
        &mut self,
        matches: impl Fn(&T) -> bool,
        build: impl FnOnce(&mut Window, &mut Context<T>) -> T,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let active = self.active_pane.clone();
        let others = self.panes.iter().filter(|pane| **pane != active).cloned();
        let panes: Vec<_> = std::iter::once(active.clone()).chain(others).collect();
        for pane in panes {
            let ix = pane.read(cx).items().position(|item| {
                item.to_any_view()
                    .downcast::<T>()
                    .is_ok_and(|item| matches(item.read(cx)))
            });
            if let Some(ix) = ix {
                pane.update(cx, |pane, cx| {
                    pane.activate_item(ix, true, true, window, cx)
                });
                return;
            }
        }
        let item = cx.new(|cx| build(window, cx));
        self.add_item_to_active_pane(Box::new(item), true, window, cx);
    }

    /// Zed's Open Settings and Open Project Settings: the page for `scope`,
    /// opened in the active pane or shown where it is open.
    pub fn open_settings(
        &mut self,
        scope: SettingsScope,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_or_add_item(
            |page: &SettingsPage| page.scope() == scope,
            |window, cx| SettingsPage::new(scope, window, cx),
            window,
            cx,
        );
    }

    pub fn add_item_to_active_pane(
        &mut self,
        item: Box<dyn ItemHandle>,
        focus_item: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.active_pane.update(cx, |pane, cx| {
            pane.add_item(item, true, focus_item, None, window, cx)
        });
    }

    /// Adds a panel to the left dock.
    pub fn add_panel<T: Panel>(
        &mut self,
        panel: Entity<T>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.add_panel_handle(Arc::new(panel), window, cx);
    }

    pub fn add_panel_handle(
        &mut self,
        panel: Arc<dyn PanelHandle>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.left_dock.update(cx, |dock, cx| {
            dock.add_panel(panel, cx);
        });
    }

    fn register_pane(&mut self, pane: Entity<Pane>, window: &mut Window, cx: &mut Context<Self>) {
        let subscription = cx.subscribe_in(&pane, window, Self::handle_pane_event);
        self.pane_subscriptions
            .push((pane.entity_id(), subscription));
        self.panes.push(pane);
    }

    fn add_pane(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<Pane> {
        let pane = cx.new(|cx| Pane::new(self.weak_self.clone(), window, cx));
        self.register_pane(pane.clone(), window, cx);
        pane
    }

    fn handle_pane_event(
        &mut self,
        pane: &Entity<Pane>,
        event: &pane::Event,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            pane::Event::Split { direction, mode } => match mode {
                SplitMode::ClonePane => {
                    self.split_and_clone(pane.clone(), *direction, window, cx);
                }
                SplitMode::EmptyPane => {
                    // Zed focuses a new pane as it adds it.
                    let new_pane = self.split_pane(pane.clone(), *direction, window, cx);
                    new_pane.update(cx, |pane, cx| pane.focus(window, cx));
                }
                SplitMode::MovePane => self.split_and_move(pane.clone(), *direction, window, cx),
            },
            pane::Event::Remove { focus_on_pane } => {
                self.remove_pane(pane.clone(), focus_on_pane.clone(), window, cx)
            }
            pane::Event::ActivateItem { local, .. } => {
                if *local && pane != &self.active_pane {
                    self.set_active_pane(pane, cx);
                }
            }
            pane::Event::Focus => self.handle_pane_focused(pane.clone(), cx),
            pane::Event::ItemClosed { item } => {
                let closed = self.closed_items.entry(pane.entity_id()).or_default();
                if closed.len() >= MAX_CLOSED_ITEMS {
                    closed.remove(0);
                }
                closed.push(item.clone());
            }
            pane::Event::AddItem { item } => {
                item.added_to_workspace(self, window, cx);
                let item_id = item.item_id();
                for closed in self.closed_items.values_mut() {
                    closed.retain(|closed| closed.item_id() != item_id);
                }
            }
            pane::Event::RemovedItem { .. } => {}
        }
        cx.notify();
    }

    fn handle_pane_focused(&mut self, pane: Entity<Pane>, cx: &mut Context<Self>) {
        if self.active_pane != pane {
            self.set_active_pane(&pane, cx);
        }
    }

    fn set_active_pane(&mut self, pane: &Entity<Pane>, cx: &mut Context<Self>) {
        self.active_pane = pane.clone();
        self.last_active_center_pane = Some(pane.downgrade());
        cx.notify();
    }

    /// Adds an empty pane next to `pane_to_split` and returns it.
    pub fn split_pane(
        &mut self,
        pane_to_split: Entity<Pane>,
        direction: SplitDirection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<Pane> {
        let new_pane = self.add_pane(window, cx);
        self.center.split(&pane_to_split, &new_pane, direction);
        cx.notify();
        new_pane
    }

    /// Moves `pane`'s active item into a new pane next to it.
    pub fn split_and_move(
        &mut self,
        pane: Entity<Pane>,
        direction: SplitDirection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(item) = pane.update(cx, |pane, cx| pane.take_active_item(window, cx)) else {
            return;
        };
        let new_pane = self.add_pane(window, cx);
        new_pane.update(cx, |pane, cx| {
            pane.add_item(item, true, true, None, window, cx)
        });
        self.center.split(&pane, &new_pane, direction);
        cx.notify();
    }

    /// Puts a clone of `pane`'s active item in a new pane next to it. Does
    /// nothing when the item cannot be cloned, as in Zed. A permanent item's
    /// clone is pinned, so it leads the new pane as the item leads its own.
    pub fn split_and_clone(
        &mut self,
        pane: Entity<Pane>,
        direction: SplitDirection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Entity<Pane>> {
        let item = pane.read(cx).active_item()?;
        if !item.can_split(cx) {
            return None;
        }
        let pin = item.is_permanent(cx);
        let clone = item.clone_on_split(window, cx)?;
        let new_pane = self.add_pane(window, cx);
        new_pane.update(cx, |pane, cx| {
            let clone_id = clone.item_id();
            pane.add_item(clone, true, true, None, window, cx);
            if pin {
                pane.pin_item(clone_id, window, cx);
            }
        });
        self.center.split(&pane, &new_pane, direction);
        cx.notify();
        Some(new_pane)
    }

    fn remove_pane(
        &mut self,
        pane: Entity<Pane>,
        focus_on: Option<Entity<Pane>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The last pane stays, empty.
        if !self.center.remove(&pane) {
            return;
        }
        let removing_active_pane = self.active_pane == pane;
        self.panes.retain(|p| p != &pane);
        self.pane_subscriptions
            .retain(|(id, _)| *id != pane.entity_id());
        self.closed_items.remove(&pane.entity_id());
        if let Some(focus_on) = focus_on {
            if removing_active_pane {
                self.set_active_pane(&focus_on, cx);
            }
            focus_on.update(cx, |pane, cx| pane.focus(window, cx));
        } else if removing_active_pane {
            let fallback = self.panes.last().expect("one pane remains").clone();
            self.set_active_pane(&fallback, cx);
            fallback.update(cx, |pane, cx| pane.focus(window, cx));
        }
        if self
            .last_active_center_pane
            .as_ref()
            .is_some_and(|last| last == &pane.downgrade())
        {
            self.last_active_center_pane = None;
        }
        cx.notify();
    }

    /// Zed's `ToggleLeftDock`: opening focuses the panel; closing returns
    /// focus to the active pane if the panel had it.
    pub fn toggle_left_dock(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut focus_center = false;
        self.left_dock.update(cx, |dock, cx| {
            let was_open = dock.is_open();
            dock.set_open(!was_open, window, cx);
            if let Some(panel) = dock.active_panel() {
                if was_open {
                    focus_center = panel.panel_focus_handle(cx).contains_focused(window, cx);
                } else {
                    window.focus(&panel.activation_focus_handle(cx), cx);
                }
            }
        });
        if focus_center {
            self.active_pane
                .update(cx, |pane, cx| window.focus(&pane.focus_handle(cx), cx));
        }
        cx.notify();
    }

    /// Opens or closes the left dock without moving focus.
    pub fn set_left_dock_open(&mut self, open: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.left_dock
            .update(cx, |dock, cx| dock.set_open(open, window, cx));
        cx.notify();
    }

    /// Focuses the active pane's active item, or the pane when it is empty.
    pub fn focus_active_pane(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.active_pane
            .update(cx, |pane, cx| pane.focus(window, cx));
    }

    /// The open dock that has focus.
    fn active_dock(&self, window: &Window, cx: &App) -> Option<&Entity<Dock>> {
        let dock = &self.left_dock;
        (dock.read(cx).is_open() && dock.focus_handle(cx).contains_focused(window, cx))
            .then_some(dock)
    }

    fn close_active_dock(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(dock) = self.active_dock(window, cx).cloned() {
            dock.update(cx, |dock, cx| dock.set_open(false, window, cx));
            self.active_pane
                .update(cx, |pane, cx| window.focus(&pane.focus_handle(cx), cx));
        }
    }

    pub fn resize_left_dock(
        &mut self,
        new_size: Pixels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let size = new_size.min(self.bounds.size.width - RESIZE_HANDLE_SIZE);
        self.left_dock.update(cx, |dock, cx| {
            dock.resize_active_panel(Some(size), window, cx)
        });
    }

    fn new_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(new_item) = self.new_item.clone() {
            let item = new_item(window, cx);
            self.add_item_to_active_pane(item, true, window, cx);
        }
    }

    /// Reopens the item most recently closed in the active pane, as Zed
    /// reopens from that pane's own closed stack.
    pub fn reopen_closed_item(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = self
            .closed_items
            .get_mut(&self.active_pane.entity_id())
            .and_then(Vec::pop)
        else {
            return;
        };
        self.add_item_to_active_pane(item, true, window, cx);
    }

    fn find_pane_in_direction(&self, direction: SplitDirection) -> Option<Entity<Pane>> {
        self.center
            .find_pane_in_direction(&self.active_pane, direction)
            .cloned()
    }

    /// Zed's `ActivatePaneLeft` and friends, for the centre and left dock.
    pub fn activate_pane_in_direction(
        &mut self,
        direction: SplitDirection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let left_dock_focused = self.active_dock(window, cx).is_some();
        if left_dock_focused {
            if direction == SplitDirection::Right
                && let Some(pane) = self
                    .last_active_center_pane
                    .clone()
                    .and_then(|p| p.upgrade())
            {
                pane.update(cx, |pane, cx| pane.focus(window, cx));
            }
            return;
        }
        if let Some(pane) = self.find_pane_in_direction(direction) {
            pane.update(cx, |pane, cx| pane.focus(window, cx));
        } else if direction == SplitDirection::Left && self.left_dock.read(cx).is_open() {
            let dock = self.left_dock.clone();
            window.defer(cx, move |window, cx| {
                if let Some(panel) = dock.read(cx).active_panel() {
                    window.focus(&panel.activation_focus_handle(cx), cx);
                }
            });
        }
    }

    pub fn swap_pane_in_direction(&mut self, direction: SplitDirection, cx: &mut Context<Self>) {
        if let Some(to) = self.find_pane_in_direction(direction) {
            let from = self.active_pane.clone();
            self.center.swap(&from, &to);
            cx.notify();
        }
    }

    fn activate_pane_at_index(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let pane = self.center.panes().get(ix).map(|pane| (*pane).clone());
        match pane {
            Some(pane) => pane.update(cx, |pane, cx| pane.focus(window, cx)),
            None => {
                self.split_and_clone(self.active_pane.clone(), SplitDirection::Right, window, cx);
            }
        }
    }

    /// Closes every unpinned item in every pane, so panes holding pinned
    /// items stay, as in Zed. With `retain_active_pane`, keeps the active
    /// pane's active item too. Panes with unsaved changes ask about them
    /// one pane after another.
    fn close_all(&mut self, retain_active_pane: bool, window: &mut Window, cx: &mut Context<Self>) {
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

    /// Opens each file in an editor in the active pane. A file the pane
    /// already shows activates its tab, as in Zed; one open in another pane
    /// gets a second editor on the same buffer.
    pub fn open_paths(
        &mut self,
        paths: Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Task<()> {
        let pane = self.active_pane.clone();
        cx.spawn_in(window, async move |_, cx| {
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
                let Ok(open) = cx.update(|_, cx| Buffer::open(&path, cx)) else {
                    return;
                };
                match open.await {
                    Ok(buffer) => {
                        pane.update_in(cx, |pane, window, cx| {
                            let editor = cx.new(|cx| Editor::new(buffer, window, cx));
                            pane.add_item(Box::new(editor), true, true, None, window, cx);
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

    fn render_dock(&self, window: &Window, cx: &App) -> impl IntoElement + use<> {
        let dock = self.left_dock.read(cx);
        div()
            .id("left-dock")
            .debug_selector(|| "left-dock".into())
            .flex()
            .flex_none()
            .overflow_hidden()
            .child(self.left_dock.clone())
            .when(dock.visible_panel().is_some(), |container| {
                let size = dock.active_panel_size(window, cx).unwrap_or_default();
                container
                    .role(Role::Group)
                    .aria_label("Left Dock")
                    .w(size)
                    .min_w(dock.active_panel_min_size(window, cx))
                    // Give way when the window is too narrow, keeping the
                    // stored width for when it widens again.
                    .flex_shrink(1.)
            })
    }

    /// Zed's `PlatformTitleBar`: it moves the window, a double-click zooms
    /// it the platform's way, and on Windows and on Linux with client-side
    /// decorations it holds the window controls.
    fn render_title_bar(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        let background = if cfg!(target_os = "linux") && !window.is_window_active() {
            colors.title_bar_inactive_background
        } else {
            colors.title_bar_background
        };
        let supported = window.window_controls();
        let client_decorated = matches!(window.window_decorations(), Decorations::Client { .. });
        div()
            .id("title-bar")
            .flex()
            .flex_row()
            .items_center()
            .flex_none()
            .w_full()
            .h(TITLE_BAR_HEIGHT)
            .bg(background)
            .window_control_area(WindowControlArea::Drag)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|workspace, _, _, _| workspace.title_bar_should_move = true),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|workspace, _, _, _| workspace.title_bar_should_move = false),
            )
            .on_mouse_down_out(
                cx.listener(|workspace, _, _, _| workspace.title_bar_should_move = false),
            )
            .on_mouse_move(cx.listener(|workspace, _, window, _| {
                if workspace.title_bar_should_move {
                    workspace.title_bar_should_move = false;
                    window.start_window_move();
                }
            }))
            // Windows handles double-clicks on the caption itself.
            .when(cfg!(target_os = "macos"), |bar| {
                bar.on_click(|event, window, _| {
                    if event.click_count() == 2 {
                        window.titlebar_double_click();
                    }
                })
            })
            .when(
                cfg!(target_os = "linux") && supported.maximize && window.is_resizable(),
                |bar| {
                    bar.on_click(|event, window, _| {
                        if event.click_count() == 2 {
                            window.zoom_window();
                        }
                    })
                },
            )
            .when(
                cfg!(target_os = "linux") && client_decorated && supported.window_menu,
                |bar| {
                    bar.on_mouse_down(MouseButton::Right, |event, window, _| {
                        window.show_window_menu(event.position)
                    })
                },
            )
            .children(window_controls::left(window, cx))
            .child(div().flex_1())
            .children(window_controls::right(window, cx))
    }
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut key_context = KeyContext::new_with_defaults();
        key_context.add("Workspace");
        let colors = theme::colors(cx);
        let this = cx.entity();

        div()
            .key_context(key_context)
            .track_focus(&self.focus_handle)
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .font_family(theme::UI_FONT_FAMILY)
            .text_size(theme::UI_FONT_SIZE)
            .text_color(colors.text)
            .overflow_hidden()
            .on_action(
                cx.listener(|ws, _: &ToggleLeftDock, window, cx| ws.toggle_left_dock(window, cx)),
            )
            .on_action(
                cx.listener(|ws, _: &CloseActiveDock, window, cx| ws.close_active_dock(window, cx)),
            )
            .on_action(cx.listener(|ws, _: &OpenSettings, window, cx| {
                ws.open_settings(SettingsScope::User, window, cx)
            }))
            .on_action(cx.listener(|ws, _: &OpenProjectSettings, window, cx| {
                ws.open_settings(SettingsScope::Project, window, cx)
            }))
            // Zed's zoom, for every page at once: the agent panel, focused,
            // takes the first three itself.
            .on_action(|_: &IncreaseBufferFontSize, _, cx| {
                zoom::update_zoom(cx, |zoom| {
                    zoom.adjust_buffer_font_size(|size| size + ZOOM_STEP)
                })
            })
            .on_action(|_: &DecreaseBufferFontSize, _, cx| {
                zoom::update_zoom(cx, |zoom| {
                    zoom.adjust_buffer_font_size(|size| size - ZOOM_STEP)
                })
            })
            .on_action(|_: &ResetBufferFontSize, _, cx| {
                zoom::update_zoom(cx, Zoom::reset_buffer_font_size)
            })
            .on_action(|_: &ResetAllZoom, _, cx| zoom::update_zoom(cx, Zoom::reset_all))
            .on_action(cx.listener(|ws, _: &NewFile, window, cx| ws.new_file(window, cx)))
            .on_action(cx.listener(|ws, _: &Open, window, cx| ws.open(window, cx)))
            .on_action(cx.listener(|ws, _: &Save, window, cx| {
                ws.save_active_item(SaveIntent::Save, window, cx).detach()
            }))
            .on_action(cx.listener(|ws, _: &SaveAs, window, cx| {
                ws.save_active_item(SaveIntent::SaveAs, window, cx).detach()
            }))
            .on_action(cx.listener(|ws, _: &CloseWindow, window, cx| {
                if ws.close_window(window, cx) {
                    window.remove_window();
                }
            }))
            .on_action(
                cx.listener(|ws, _: &ReopenClosedItem, window, cx| {
                    ws.reopen_closed_item(window, cx)
                }),
            )
            .on_action(cx.listener(|ws, _: &CloseActiveItem, window, cx| {
                // With a dock panel focused, cmd-w closes the centre's active
                // item and leaves focus where it is.
                if ws.active_dock(window, cx).is_some() {
                    ws.active_pane
                        .update(cx, |pane, cx| pane.close_active_item(window, cx));
                } else {
                    cx.propagate();
                }
            }))
            .on_action(cx.listener(|ws, _: &CloseAllItemsAndPanes, window, cx| {
                ws.close_all(false, window, cx)
            }))
            .on_action(
                cx.listener(|ws, _: &CloseInactiveTabsAndPanes, window, cx| {
                    ws.close_all(true, window, cx)
                }),
            )
            .on_action(cx.listener(|ws, _: &ActivatePaneLeft, window, cx| {
                ws.activate_pane_in_direction(SplitDirection::Left, window, cx)
            }))
            .on_action(cx.listener(|ws, _: &ActivatePaneRight, window, cx| {
                ws.activate_pane_in_direction(SplitDirection::Right, window, cx)
            }))
            .on_action(cx.listener(|ws, _: &ActivatePaneUp, window, cx| {
                ws.activate_pane_in_direction(SplitDirection::Up, window, cx)
            }))
            .on_action(cx.listener(|ws, _: &ActivatePaneDown, window, cx| {
                ws.activate_pane_in_direction(SplitDirection::Down, window, cx)
            }))
            .on_action(cx.listener(|ws, _: &SwapPaneLeft, _, cx| {
                ws.swap_pane_in_direction(SplitDirection::Left, cx)
            }))
            .on_action(cx.listener(|ws, _: &SwapPaneRight, _, cx| {
                ws.swap_pane_in_direction(SplitDirection::Right, cx)
            }))
            .on_action(cx.listener(|ws, _: &SwapPaneUp, _, cx| {
                ws.swap_pane_in_direction(SplitDirection::Up, cx)
            }))
            .on_action(cx.listener(|ws, _: &SwapPaneDown, _, cx| {
                ws.swap_pane_in_direction(SplitDirection::Down, cx)
            }))
            .on_action(cx.listener(|ws, action: &ActivatePane, window, cx| {
                ws.activate_pane_at_index(action.0, window, cx)
            }))
            .child(self.render_title_bar(window, cx))
            .child(
                div()
                    .id("workspace")
                    .relative()
                    .flex_1()
                    .w_full()
                    .flex()
                    .flex_row()
                    .overflow_hidden()
                    .bg(colors.background)
                    .border_t_1()
                    .border_color(colors.border)
                    .child(
                        canvas(
                            move |bounds, window, cx| {
                                this.update(cx, |workspace, cx| {
                                    if workspace.bounds != bounds {
                                        workspace.bounds = bounds;
                                        workspace.left_dock.update(cx, |dock, cx| {
                                            dock.clamp_panel_size(bounds.size.width, window, cx)
                                        });
                                    }
                                })
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .size_full(),
                    )
                    .on_drag_move(cx.listener(
                        |ws, event: &DragMoveEvent<DraggedDock>, window, cx| {
                            if ws.previous_dock_drag_coordinates != Some(event.event.position) {
                                ws.previous_dock_drag_coordinates = Some(event.event.position);
                                let size = event.event.position.x - ws.bounds.left();
                                ws.resize_left_dock(size, window, cx);
                            }
                        },
                    ))
                    .child(self.render_dock(window, cx))
                    .child(
                        div()
                            .id("center")
                            .flex()
                            .flex_1()
                            .size_full()
                            .overflow_hidden()
                            .child(self.center.render(cx)),
                    ),
            )
    }
}
