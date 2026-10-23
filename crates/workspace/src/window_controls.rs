//! Minimize, maximize and close buttons for the title bar, after Zed's
//! `platform_title_bar` crate. macOS draws its own traffic lights. Windows
//! gets caption buttons that the system hit-tests through
//! `WindowControlArea`. Linux gets them only with client-side decorations,
//! on the sides and in the order the desktop's button layout asks for.

use gpui_kit::*;

/// The controls on the left of the title bar, if any.
pub(crate) fn left(window: &Window, cx: &App) -> Option<AnyElement> {
    #[cfg(target_os = "linux")]
    return linux::controls("left-window-controls", linux::Side::Left, window, cx);
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (window, cx);
        None
    }
}

/// The controls on the right of the title bar, if any.
pub(crate) fn right(window: &Window, cx: &App) -> Option<AnyElement> {
    if window.is_fullscreen() {
        return None;
    }
    #[cfg(target_os = "linux")]
    return linux::controls("right-window-controls", linux::Side::Right, window, cx);
    #[cfg(target_os = "windows")]
    return Some(windows::controls(window, cx));
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = cx;
        None
    }
}

#[cfg(target_os = "windows")]
mod windows {
    use gpui_kit::prelude::FluentBuilder as _;
    use gpui_kit::*;

    use ui::theme;

    /// Windows 11's caption glyphs; Windows 10 has the same code points in
    /// Segoe MDL2 Assets.
    fn icon_font() -> &'static str {
        use std::sync::OnceLock;
        use windows_sys::Wdk::System::SystemServices::RtlGetVersion;

        static FONT: OnceLock<&'static str> = OnceLock::new();
        FONT.get_or_init(|| {
            // SAFETY: RtlGetVersion fills in the struct whose size it is given.
            let mut version = unsafe {
                std::mem::zeroed::<windows_sys::Win32::System::SystemInformation::OSVERSIONINFOW>()
            };
            version.dwOSVersionInfoSize = size_of_val(&version) as u32;
            let status = unsafe { RtlGetVersion(&mut version) };
            if status >= 0 && version.dwBuildNumber >= 22000 {
                "Segoe Fluent Icons"
            } else {
                "Segoe MDL2 Assets"
            }
        })
    }

    pub(super) fn controls(window: &Window, cx: &App) -> AnyElement {
        let maximize = if window.is_maximized() {
            Button::Restore
        } else {
            Button::Maximize
        };
        div()
            .id("windows-window-controls")
            .font_family(icon_font())
            .flex()
            .flex_row()
            .justify_center()
            .content_stretch()
            .h_full()
            .child(Button::Minimize.render(window, cx))
            .child(maximize.render(window, cx))
            .child(Button::Close.render(window, cx))
            .into_any_element()
    }

    #[derive(Clone, Copy)]
    enum Button {
        Minimize,
        Restore,
        Maximize,
        Close,
    }

    impl Button {
        fn render(self, window: &Window, cx: &App) -> impl IntoElement + use<> {
            let colors = theme::colors(cx);
            let (id, glyph, area, label, enabled) = match self {
                Self::Minimize => (
                    "minimize",
                    "\u{e921}",
                    WindowControlArea::Min,
                    "Minimize",
                    window.is_minimizable(),
                ),
                Self::Restore => (
                    "restore",
                    "\u{e923}",
                    WindowControlArea::Max,
                    "Restore",
                    window.is_resizable(),
                ),
                Self::Maximize => (
                    "maximize",
                    "\u{e922}",
                    WindowControlArea::Max,
                    "Maximize",
                    window.is_resizable(),
                ),
                Self::Close => ("close", "\u{e8bb}", WindowControlArea::Close, "Close", true),
            };
            let (hover_bg, hover_fg, active_bg, active_fg) = match self {
                Self::Close => {
                    let red: Hsla = rgb(0xe81120).into();
                    (red, white(), red.opacity(0.8), white().opacity(0.8))
                }
                _ => (
                    colors.ghost_element_hover,
                    colors.text,
                    colors.ghost_element_active,
                    colors.text,
                ),
            };
            div()
                .id(id)
                .role(Role::Button)
                .aria_label(label)
                .flex()
                .flex_row()
                .justify_center()
                .content_center()
                .items_center()
                .occlude()
                .w(px(36.))
                .h_full()
                .text_size(px(10.))
                .text_color(colors.text)
                .when(!enabled, |button| button.text_color(colors.text_disabled))
                .when(enabled, |button| {
                    button
                        .hover(|style| style.bg(hover_bg).text_color(hover_fg))
                        .active(|style| style.bg(active_bg).text_color(active_fg))
                })
                .window_control_area(area)
                .child(glyph)
        }
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use gpui_kit::prelude::FluentBuilder as _;
    use gpui_kit::*;

    use ui::{icons, theme, theme::ThemeColors};

    use crate::actions::workspace::CloseWindow;

    pub(super) enum Side {
        Left,
        Right,
    }

    pub(super) fn controls(
        id: &'static str,
        side: Side,
        window: &Window,
        cx: &App,
    ) -> Option<AnyElement> {
        // Under server-side decorations the window manager draws them.
        if !matches!(window.window_decorations(), Decorations::Client { .. }) {
            return None;
        }
        let layout = cx.button_layout()?;
        let buttons = match side {
            Side::Left => layout.left,
            Side::Right => layout.right,
        };
        let supported = window.window_controls();
        let colors = theme::colors(cx);
        let buttons: Vec<AnyElement> = buttons
            .into_iter()
            .flatten()
            .filter(|button| match button {
                WindowButton::Minimize => supported.minimize,
                WindowButton::Maximize => supported.maximize,
                WindowButton::Close => true,
            })
            .map(|button| control(button, window, colors))
            .collect();
        if buttons.is_empty() {
            return None;
        }
        Some(
            div()
                .id(id)
                .flex()
                .flex_row()
                .items_center()
                .gap(px(12.))
                .px(px(12.))
                // Keep a press on a button from moving the window.
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .children(buttons)
                .into_any_element(),
        )
    }

    fn control(button: WindowButton, window: &Window, colors: ThemeColors) -> AnyElement {
        let maximized = window.is_maximized();
        let (icon, label, enabled): (&'static [u8], _, _) = match button {
            WindowButton::Minimize => (icons::MINIMIZE, "Minimize", window.is_minimizable()),
            WindowButton::Maximize if maximized => {
                (icons::RESTORE, "Restore", window.is_resizable())
            }
            WindowButton::Maximize => (icons::MAXIMIZE, "Maximize", window.is_resizable()),
            WindowButton::Close => (icons::WINDOW_CLOSE, "Close", true),
        };
        div()
            .id(button.id())
            .role(Role::Button)
            .aria_label(label)
            .flex()
            .justify_center()
            .items_center()
            .size(px(20.))
            .rounded_full()
            .when(enabled, |control| {
                control
                    .cursor_pointer()
                    .hover(|style| style.bg(colors.ghost_element_hover))
                    .active(|style| style.bg(colors.ghost_element_hover))
            })
            .child(
                component::Icon::default()
                    .data(icon)
                    .size(px(16.))
                    .text_color(if enabled {
                        colors.icon
                    } else {
                        colors.icon_disabled
                    }),
            )
            .on_mouse_move(|_, _, cx| cx.stop_propagation())
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                if !enabled {
                    return;
                }
                match button {
                    WindowButton::Minimize => window.minimize_window(),
                    WindowButton::Maximize => window.zoom_window(),
                    // As in Zed, through CloseWindow, which writes out what
                    // is pending first.
                    WindowButton::Close => window.dispatch_action(Box::new(CloseWindow), cx),
                }
            })
            .into_any_element()
    }
}
