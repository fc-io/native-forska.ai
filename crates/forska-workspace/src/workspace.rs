//! The window's contents: the left dock beside the centre pane group.

use std::{collections::HashMap, rc::Rc, sync::Arc};

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::{
    actions::{pane::*, workspace::*},
    dock::{Dock, DockPosition, DraggedDock, RESIZE_HANDLE_SIZE},
    item::ItemHandle,
    pane::{self, Pane, SplitMode},
    pane_group::{PaneGroup, SplitDirection},
    panel::{Panel, PanelHandle},
    theme, window_controls,
};

/// Zed's title bar height: 1.75 rem, at least 34px, and 32px on Windows.
#[cfg(not(target_os = "windows"))]
pub const TITLE_BAR_HEIGHT: Pixels = px(34.);
#[cfg(target_os = "windows")]
pub const TITLE_BAR_HEIGHT: Pixels = px(32.);
/// The most recently closed items each pane keeps for `pane::ReopenClosedItem`.
const MAX_CLOSED_ITEMS: usize = 1024;

type NewItemFn = Rc<dyn Fn(&mut Window, &mut App) -> Box<dyn ItemHandle>>;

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
    pub fn panes(&self) -> &[Entity<Pane>] {
        &self.panes
    }

    pub fn active_pane(&self) -> &Entity<Pane> {
        &self.active_pane
    }

    pub fn left_dock(&self) -> &Entity<Dock> {
        &self.left_dock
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
                    self.split_pane(pane.clone(), *direction, window, cx);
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
    /// nothing when the item cannot be cloned, as in Zed.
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
        let clone = item.clone_on_split(window, cx)?;
        let new_pane = self.add_pane(window, cx);
        new_pane.update(cx, |pane, cx| {
            pane.add_item(clone, true, true, None, window, cx)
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

    /// Closes every item in every pane. With `retain_active_pane`, keeps the
    /// active pane and its active item instead.
    fn close_all(&mut self, retain_active_pane: bool, window: &mut Window, cx: &mut Context<Self>) {
        let active_pane = self.active_pane.clone();
        for pane in self.panes.clone() {
            if retain_active_pane && pane == active_pane {
                pane.update(cx, |pane, cx| pane.close_other_items(None, window, cx));
            } else {
                pane.update(cx, |pane, cx| pane.close_all_items(window, cx));
            }
        }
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
            .on_action(cx.listener(|ws, _: &NewFile, window, cx| ws.new_file(window, cx)))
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
