//! The window's contents: the left dock beside the centre pane group.

mod closing;
mod files;
mod render;
mod session;

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    rc::Rc,
    sync::Arc,
    time::Duration,
};

use db::Db;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde::{Deserialize, Serialize};
use ui::{
    theme,
    zoom::{self, ZOOM_STEP, Zoom},
};

use crate::{
    actions::{
        app::{
            DecreaseBufferFontSize, IncreaseBufferFontSize, Minimize, ResetAllZoom,
            ResetBufferFontSize, Zoom as ZoomWindow,
        },
        app_menu::OpenApplicationMenu,
        pane::*,
        workspace::*,
    },
    application_menu::{self, ApplicationMenu},
    dock::{Dock, DockPosition, DraggedDock, RESIZE_HANDLE_SIZE},
    item::{Item, ItemHandle, SerializedItem},
    pane::{self, Pane, SplitMode},
    pane_group::{Member, PaneAxis, PaneGroup, SplitDirection},
    panel::{Panel, PanelHandle},
    window_controls,
};

pub use closing::{FLUSH_TIMEOUT, quit};
pub use files::normalize_path;
pub use session::{
    CLOSED_ITEM_MAX_AGE_MS, SerializedClosed, SerializedMember, SerializedPane, SerializedTab,
    SerializedWorkspace, register_item_deserializer, window_session_key,
};
use session::{ClosedEntry, ClosedItem};

/// Zed's title bar height: 1.75 rem, at least 34px, and 32px on Windows.
#[cfg(not(target_os = "windows"))]
pub const TITLE_BAR_HEIGHT: Pixels = px(34.);
#[cfg(target_os = "windows")]
pub const TITLE_BAR_HEIGHT: Pixels = px(32.);
/// The most recently closed items each pane keeps for `pane::ReopenClosedItem`.
const MAX_CLOSED_ITEMS: usize = 1024;

type NewItemFn = Rc<dyn Fn(&mut Window, &mut App) -> Box<dyn ItemHandle>>;

/// An action handler a crate registered with [`Workspace::register_action`],
/// attached to the workspace's root element when it renders.
type WorkspaceAction = Box<dyn Fn(Div, &mut Window, &mut Context<Workspace>) -> Div>;

/// Opens a file as an item, for [`Workspace::open_paths`].
type OpenPath = Rc<dyn Fn(&Path, &mut Window, &mut App) -> Task<Result<Box<dyn ItemHandle>>>>;

/// What opens files as items: the editor's, which it registers in its
/// `init`, as Zed's project items register how they open
/// (`register_project_item`).
struct PathOpener(OpenPath);

impl Global for PathOpener {}

/// Makes `open` what [`Workspace::open_paths`] opens each file with: it
/// builds the item that shows the file, or fails with why it can't.
pub fn register_path_opener(
    cx: &mut App,
    open: impl Fn(&Path, &mut Window, &mut App) -> Task<Result<Box<dyn ItemHandle>>> + 'static,
) {
    cx.set_global(PathOpener(Rc::new(open)));
}

/// The open workspaces and their windows, for quitting.
#[derive(Default)]
struct Workspaces(Vec<(AnyWindowHandle, WeakEntity<Workspace>)>);

impl Global for Workspaces {}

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
    /// Closed items per pane, most recent last, for `pane::ReopenClosedItem`,
    /// as Zed's per-pane closed stack. Unlike Zed's, a pane's history isn't
    /// lost with the pane: it joins the pane that takes over, so a closed
    /// untitled buffer, which only the journal keeps, can always come back.
    closed_items: HashMap<EntityId, Vec<ClosedEntry>>,
    new_item: Option<NewItemFn>,
    /// The workspace keeps its session in the database once it has
    /// restored the last one (see [`Self::restore_session`]).
    keeps_session: bool,
    /// The key it keeps its session under (see [`window_session_key`]).
    session_key: String,
    /// What the title bar shows in its middle, as a project window shows
    /// its file's name.
    title: Option<SharedString>,
    /// The window is closing, once its items have written out.
    closing: bool,
    title_bar_should_move: bool,
    /// The menus the title bar draws on Linux and Windows.
    application_menu: Entity<ApplicationMenu>,
    pane_subscriptions: Vec<(EntityId, Subscription)>,
    workspace_actions: Vec<WorkspaceAction>,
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
            keeps_session: false,
            session_key: window_session_key(None),
            title: None,
            closing: false,
            title_bar_should_move: false,
            application_menu: cx.new(|_| ApplicationMenu::new()),
            pane_subscriptions: Vec::new(),
            workspace_actions: Vec::new(),
        };
        workspace.register_pane(pane, window, cx);

        // Closing the window writes out what is pending first.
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

    /// What `workspace::NewFile` (a double-click on an empty tab bar) adds
    /// to the active pane.
    pub fn set_new_item(
        &mut self,
        new_item: impl Fn(&mut Window, &mut App) -> Box<dyn ItemHandle> + 'static,
    ) {
        self.new_item = Some(Rc::new(new_item));
    }

    /// Shows `title` in the middle of the title bar, or nothing there.
    pub fn set_title(&mut self, title: Option<SharedString>, cx: &mut Context<Self>) {
        self.title = title;
        cx.notify();
    }

    pub fn title(&self) -> Option<&SharedString> {
        self.title.as_ref()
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

    /// Whether Save and Save As apply: the active item has never been saved
    /// to a file (see [`Item::can_save_as`]).
    pub fn can_save_active_item(&self, cx: &App) -> bool {
        self.active_pane
            .read(cx)
            .active_item()
            .is_some_and(|item| item.can_save_as(cx))
    }

    /// Save and Save As: gives the active item its first file, if it has
    /// none.
    pub fn save_active_item(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let item = self.active_pane.read(cx).active_item();
        if let Some(item) = item.filter(|item| item.can_save_as(cx)) {
            item.save_as(window, cx);
        }
    }

    /// Handles `A` on the workspace, as Zed's `Workspace::register_action`
    /// does: for actions the workspace binds but a crate that depends on it
    /// handles, such as Open Settings. That crate registers them from its
    /// `init`, on each new workspace (`cx.observe_new::<Workspace>`), and the
    /// workspace's root element listens for them.
    pub fn register_action<A: Action>(
        &mut self,
        callback: impl Fn(&mut Self, &A, &mut Window, &mut Context<Self>) + 'static,
    ) -> &mut Self {
        let callback = Rc::new(callback);
        self.workspace_actions.push(Box::new(move |div, _, cx| {
            let callback = callback.clone();
            div.on_action(cx.listener(move |workspace, action: &A, window, cx| {
                callback(workspace, action, window, cx)
            }))
        }));
        self
    }

    /// Attaches the [`Self::register_action`] handlers to `div`, as Zed's
    /// `add_workspace_actions_listeners`.
    fn add_workspace_actions_listeners(
        &self,
        mut div: Div,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        for action in &self.workspace_actions {
            div = action(div, window, cx);
        }
        div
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
                closed.push(ClosedEntry {
                    item: ClosedItem::Item(item.clone()),
                    closed_at: db::now_millis(),
                });
            }
            pane::Event::AddItem { item } => {
                item.added_to_workspace(self, window, cx);
                let item_id = item.item_id();
                for closed in self.closed_items.values_mut() {
                    closed.retain(|closed| {
                        !matches!(&closed.item, ClosedItem::Item(closed) if closed.item_id() == item_id)
                    });
                }
            }
            pane::Event::RemovedItem { .. } => {}
        }
        self.save_session(cx);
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
        // Its closed tabs join the pane that takes over, in the order they
        // were closed.
        let closed = self.closed_items.remove(&pane.entity_id());
        let heir = focus_on
            .clone()
            .filter(|_| removing_active_pane)
            .or_else(|| (!removing_active_pane).then(|| self.active_pane.clone()))
            .unwrap_or_else(|| self.panes.last().expect("one pane remains").clone());
        if let Some(closed) = closed.filter(|closed| !closed.is_empty()) {
            let stack = self.closed_items.entry(heir.entity_id()).or_default();
            stack.extend(closed);
            stack.sort_by_key(|entry| entry.closed_at);
            let excess = stack.len().saturating_sub(MAX_CLOSED_ITEMS);
            stack.drain(..excess);
        }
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
    /// reopens from that pane's own closed stack: the item itself, or one
    /// closed before the last launch, as its session kept it.
    pub fn reopen_closed_item(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(entry) = self
            .closed_items
            .get_mut(&self.active_pane.entity_id())
            .and_then(Vec::pop)
        else {
            return;
        };
        match entry.item {
            ClosedItem::Item(item) => self.add_item_to_active_pane(item, true, window, cx),
            ClosedItem::Serialized(serialized) => {
                let Some(open) = session::deserialize(&serialized, window, cx) else {
                    return;
                };
                let pane = self.active_pane.clone();
                cx.spawn_in(window, async move |_, cx| match open.await {
                    Ok(item) => {
                        pane.update_in(cx, |pane, window, cx| {
                            pane.add_item(item, true, true, None, window, cx)
                        })
                        .ok();
                    }
                    Err(err) => eprintln!("forska: couldn't reopen a closed tab: {err}"),
                })
                .detach();
            }
        }
    }

    /// The closed items still held, which may have writes pending.
    fn closed_items(&self) -> Vec<Box<dyn ItemHandle>> {
        self.closed_items
            .values()
            .flatten()
            .filter_map(|entry| match &entry.item {
                ClosedItem::Item(item) => Some(item.boxed_clone()),
                ClosedItem::Serialized(_) => None,
            })
            .collect()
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
}
