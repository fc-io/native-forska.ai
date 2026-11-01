//! The app's menus in the title bar, on Linux and Windows, which draw no
//! menu bar of their own, after Zed's `ApplicationMenu` with its default
//! settings. macOS shows them in its menu bar instead (see [`shown`]).
//!
//! Left of the title, a button opens the first menu, the app's, and puts
//! the menus' names in its place until the menu closes. While one is
//! open, pointing at another name opens that one, a click on the open
//! one's name closes it, and the left and right keys step through them,
//! round from the last to the first. F10 opens the first, and F10 or
//! Escape closes it. A menu lists a submenu's items in its place, as
//! Zed's does, each with the key the keymap binds it to where the focus
//! was. An item applies there, and is greyed out where nothing handles
//! it, as the macOS menu bar greys it out.
//!
//! The menus are those the app gave `cx.set_menus`, read afresh each time
//! the button or F10 opens them.

use gpui_kit::base::actions::{SelectLeft, SelectRight};
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use ui::{icons, theme};

use crate::tab::TabBarButton;

/// Whether the title bar draws the menus, where [`set_shown`] says so.
struct Shown(bool);

impl Global for Shown {}

/// Whether the title bar draws the app's menus: on Linux and Windows, and
/// not on macOS, unless [`set_shown`] said otherwise.
pub fn shown(cx: &App) -> bool {
    cx.try_global::<Shown>()
        .map_or(cfg!(not(target_os = "macos")), |shown| shown.0)
}

/// Has the title bar draw the app's menus, or not, whatever the platform,
/// so tests on macOS see them as Linux and Windows do.
pub fn set_shown(shown: bool, cx: &mut App) {
    cx.set_global(Shown(shown));
    cx.refresh_windows();
}

/// The button and the menus' names, one per window.
pub(crate) struct ApplicationMenu {
    /// The app's menus, as they were when the button or F10 opened them.
    menus: Vec<OwnedMenu>,
    open: Option<OpenMenu>,
    /// What had the focus then: the items apply to it, and it has the
    /// focus back when the menu closes.
    action_context: Option<FocusHandle>,
}

struct OpenMenu {
    /// Its index in the menus.
    ix: usize,
    popup: Entity<PopupMenu>,
    _dismissed: Subscription,
}

impl ApplicationMenu {
    pub(crate) fn new() -> Self {
        Self {
            menus: Vec::new(),
            open: None,
            action_context: None,
        }
    }

    /// Opens the menu at `ix`, in place of the one open.
    pub(crate) fn open(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.open.is_none() {
            self.menus = cx.get_menus().unwrap_or_default();
            self.action_context = window.focused(cx);
        }
        let Some(menu) = self.menus.get(ix) else {
            return;
        };
        let popup = popup(menu, self.action_context.clone(), window, cx);
        popup.focus_handle(cx).focus(window, cx);
        // Choosing an item, Escape or a click elsewhere closes it. Replacing
        // it drops the subscription, so a menu closing as another opens
        // closes nothing.
        let dismissed = cx.subscribe_in(&popup, window, |menu, _, _: &DismissEvent, window, cx| {
            menu.close(window, cx)
        });
        self.open = Some(OpenMenu {
            ix,
            popup,
            _dismissed: dismissed,
        });
        cx.notify();
    }

    /// Closes the open menu, and gives the focus back unless an item moved
    /// it on, as to a dialog.
    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = self.open.take() else {
            return;
        };
        let context = self.action_context.take();
        if open.popup.focus_handle(cx).contains_focused(window, cx)
            && let Some(context) = context
        {
            context.focus(window, cx);
        }
        cx.notify();
    }

    fn toggle(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.open.as_ref().is_some_and(|open| open.ix == ix) {
            self.close(window, cx);
        } else {
            self.open(ix, window, cx);
        }
    }

    /// Opens the next menu to the right, or to the left, round the ends.
    fn step(&mut self, right: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = &self.open else {
            cx.propagate();
            return;
        };
        let count = self.menus.len();
        let ix = if right {
            (open.ix + 1) % count
        } else {
            (open.ix + count - 1) % count
        };
        self.open(ix, window, cx);
    }

    /// The button Zed shows while no menu is open, which opens the first.
    fn render_button(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        TabBarButton::new("application-menu-button", icons::MENU)
            .role(Role::Button)
            .aria_label("Application Menu")
            .debug_selector(|| "title-bar-menu-button".into())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|menu, _, window, cx| {
                    // Not a press that moves the window.
                    cx.stop_propagation();
                    window.prevent_default();
                    menu.open(0, window, cx);
                }),
            )
    }

    /// A menu's name, and below it the menu while it is open.
    fn render_name(
        &self,
        ix: usize,
        name: SharedString,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        let popup = self
            .open
            .as_ref()
            .filter(|open| open.ix == ix)
            .map(|open| open.popup.clone());
        let selector = format!("title-bar-menu-{name}");
        div()
            .child(
                div()
                    .id(ix)
                    .debug_selector(move || selector)
                    .role(Role::MenuItem)
                    .aria_label(name.clone())
                    .aria_expanded(popup.is_some())
                    .flex()
                    .items_center()
                    .h(rems(1.375))
                    .px(px(6.))
                    .rounded_sm()
                    .text_size(theme::TEXT_UI_SM_SIZE)
                    .cursor_pointer()
                    .map(|name| match popup {
                        Some(_) => name.bg(colors.ghost_element_active),
                        None => name.hover(|style| style.bg(colors.ghost_element_hover)),
                    })
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |menu, _, window, cx| {
                            cx.stop_propagation();
                            window.prevent_default();
                            menu.toggle(ix, window, cx);
                        }),
                    )
                    .on_hover(cx.listener(move |menu, hovered, window, cx| {
                        let other_open = menu.open.as_ref().is_some_and(|open| open.ix != ix);
                        if *hovered && other_open {
                            menu.open(ix, window, cx);
                        }
                    }))
                    .child(name),
            )
            .children(popup.map(|popup| {
                deferred(
                    anchored()
                        .anchor(Anchor::TopLeft)
                        .snap_to_window_with_margin(px(8.))
                        .child(div().occlude().top_1().child(popup)),
                )
            }))
    }
}

impl Render for ApplicationMenu {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let bar = div()
            .id("application-menu")
            .flex()
            .flex_row()
            .items_center()
            .gap_1()
            // Over the title bar's drag area, which Windows hit-tests.
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
        if self.open.is_none() {
            return bar.child(self.render_button(cx));
        }
        let names: Vec<SharedString> = self.menus.iter().map(|menu| menu.name.clone()).collect();
        bar.role(Role::MenuBar)
            .aria_label("Application Menu")
            // Bindings for the open menu, whose focus is inside.
            .key_context("ApplicationMenu")
            // The open menu leaves these to the bar, having no submenus.
            .on_action(cx.listener(|menu, _: &SelectLeft, window, cx| menu.step(false, window, cx)))
            .on_action(cx.listener(|menu, _: &SelectRight, window, cx| menu.step(true, window, cx)))
            .children(
                names
                    .into_iter()
                    .enumerate()
                    .map(|(ix, name)| self.render_name(ix, name, cx)),
            )
    }
}

/// `menu` as a popup: a separator between groups of items, never two in a
/// row or one at an end, and a submenu's items in its place, as Zed's
/// title bar lists them.
fn popup(
    menu: &OwnedMenu,
    context: Option<FocusHandle>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<PopupMenu> {
    let mut items = Vec::new();
    flatten(&menu.items, &mut items);
    if matches!(items.last(), Some(OwnedMenuItem::Separator)) {
        items.pop();
    }
    PopupMenu::build(window, cx, move |popup, window, cx| {
        let popup = popup.when_some(context.clone(), PopupMenu::action_context);
        items.into_iter().fold(popup, |popup, item| match item {
            OwnedMenuItem::Action {
                name,
                action,
                checked,
                disabled,
                ..
            } => {
                let handled = applies(action.as_ref(), context.as_ref(), window, cx);
                popup.item(
                    PopupMenuItem::new(name.clone())
                        .checked(*checked)
                        .disabled(*disabled || !handled)
                        .action(action.boxed_clone()),
                )
            }
            _ => popup.separator(),
        })
    })
}

/// Appends `items` to `flat`, submenus' items in their place.
fn flatten<'a>(items: &'a [OwnedMenuItem], flat: &mut Vec<&'a OwnedMenuItem>) {
    for item in items {
        match item {
            OwnedMenuItem::Separator => {
                if flat
                    .last()
                    .is_some_and(|last| !matches!(last, OwnedMenuItem::Separator))
                {
                    flat.push(item);
                }
            }
            OwnedMenuItem::Action { .. } => flat.push(item),
            OwnedMenuItem::Submenu(submenu) => flatten(&submenu.items, flat),
            // A platform's own menu, which the title bar has none of.
            OwnedMenuItem::SystemMenu(_) => {}
        }
    }
}

/// Whether anything handles `action` where the focus was: an element on
/// its path, or the app, as the macOS menu bar asks.
fn applies(
    action: &dyn Action,
    context: Option<&FocusHandle>,
    window: &Window,
    cx: &mut App,
) -> bool {
    let on_path = match context {
        Some(context) => window.is_action_available_in(action, context),
        None => window.is_action_available(action, cx),
    };
    // GPUI can't look into this window while it is updating, so this
    // asks the app's own handlers.
    on_path || cx.is_action_available(action)
}
