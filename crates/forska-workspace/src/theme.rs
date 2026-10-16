//! Zed's default dark theme, One Dark (`assets/themes/one/one.json`), and its
//! UI font, IBM Plex Sans, which Zed ships as `.ZedSans`.
//!
//! The shell reads [`colors`]. gpui-component (context menus, popovers) reads
//! its own global theme, which [`init`] points at the same palette.

use std::{borrow::Cow, rc::Rc};

use gpui_kit::component::theme::{Theme, ThemeConfig, ThemeMode};
use gpui_kit::*;

/// Zed's UI font size. Zed sets the rem size to it, so spacing in rems
/// scales with it.
pub const UI_FONT_SIZE: Pixels = px(16.);
/// Zed's `text_ui` size, used for tab labels.
pub const TEXT_UI_SIZE: Pixels = px(14.);
/// Zed's `text_ui_sm` size.
pub const TEXT_UI_SM_SIZE: Pixels = px(12.);
pub const UI_FONT_FAMILY: &str = "IBM Plex Sans";

/// The One Dark colors the shell uses, named after Zed's theme keys.
#[derive(Clone, Copy, Debug)]
pub struct ThemeColors {
    pub background: Hsla,
    pub border: Hsla,
    pub border_variant: Hsla,
    pub border_focused: Hsla,
    pub text: Hsla,
    pub text_muted: Hsla,
    pub text_placeholder: Hsla,
    pub text_disabled: Hsla,
    /// Zed's `hidden` status color, used for tab labels in an unfocused pane.
    pub hidden: Hsla,
    pub icon: Hsla,
    pub icon_muted: Hsla,
    pub icon_disabled: Hsla,
    pub element_hover: Hsla,
    pub element_active: Hsla,
    pub ghost_element_hover: Hsla,
    pub ghost_element_active: Hsla,
    pub tab_bar_background: Hsla,
    pub tab_inactive_background: Hsla,
    pub tab_active_background: Hsla,
    pub panel_background: Hsla,
    pub pane_group_border: Hsla,
    pub drop_target_background: Hsla,
    pub drop_target_border: Hsla,
    pub editor_background: Hsla,
    pub title_bar_background: Hsla,
    /// The title bar of an inactive window, on Linux as in Zed.
    pub title_bar_inactive_background: Hsla,
    pub elevated_surface_background: Hsla,
}

impl ThemeColors {
    pub fn one_dark() -> Self {
        let border = rgba(0x464b57ff).into();
        Self {
            background: rgba(0x3b414dff).into(),
            border,
            border_variant: rgba(0x363c46ff).into(),
            border_focused: rgba(0x47679eff).into(),
            text: rgba(0xdce0e5ff).into(),
            text_muted: rgba(0xa9afbcff).into(),
            text_placeholder: rgba(0x878a98ff).into(),
            text_disabled: rgba(0x878a98ff).into(),
            hidden: rgba(0x878a98ff).into(),
            icon: rgba(0xdce0e5ff).into(),
            icon_muted: rgba(0xa9afbcff).into(),
            icon_disabled: rgba(0x878a98ff).into(),
            element_hover: rgba(0x363c46ff).into(),
            element_active: rgba(0x454a56ff).into(),
            ghost_element_hover: rgba(0x363c46ff).into(),
            ghost_element_active: rgba(0x454a56ff).into(),
            tab_bar_background: rgba(0x2f343eff).into(),
            tab_inactive_background: rgba(0x2f343eff).into(),
            tab_active_background: rgba(0x282c33ff).into(),
            panel_background: rgba(0x2f343eff).into(),
            // One Dark leaves `pane_group.border` unset; Zed falls back to `border`.
            pane_group_border: border,
            drop_target_background: rgba(0x83899480).into(),
            // Unset in One Dark; Zed's dark default is neutral step 12.
            drop_target_border: rgba(0xedeef0ff).into(),
            editor_background: rgba(0x282c33ff).into(),
            title_bar_background: rgba(0x3b414dff).into(),
            title_bar_inactive_background: rgba(0x2e343eff).into(),
            elevated_surface_background: rgba(0x2f343eff).into(),
        }
    }
}

impl Global for ThemeColors {}

pub fn colors(cx: &App) -> ThemeColors {
    *cx.global::<ThemeColors>()
}

/// gpui-component's theme, mapped onto One Dark so its menus match the shell.
const COMPONENT_THEME: &str = r##"{
  "name": "One Dark",
  "mode": "dark",
  "font.size": 16,
  "font.family": "IBM Plex Sans",
  "radius": 4,
  "radius.lg": 6,
  "shadow": true,
  "colors": {
    "background": "#282c33",
    "foreground": "#dce0e5",
    "border": "#464b57",
    "accent.background": "#363c46",
    "accent.foreground": "#dce0e5",
    "muted.background": "#2e343e",
    "muted.foreground": "#a9afbc",
    "popover.background": "#2f343e",
    "popover.foreground": "#dce0e5",
    "primary.background": "#74ade8",
    "primary.foreground": "#282c33",
    "primary.hover.background": "#85b8eb",
    "primary.active.background": "#5f9fe4",
    "secondary.background": "#2e343e",
    "secondary.foreground": "#dce0e5",
    "secondary.hover.background": "#363c46",
    "secondary.active.background": "#454a56",
    "button.background": "#2e343e",
    "button.foreground": "#dce0e5",
    "button.hover.background": "#363c46",
    "button.active.background": "#454a56",
    "input.border": "#464b57",
    "ring": "#47679e",
    "selection.background": "#74ade83d",
    "list.background": "#2f343e",
    "list.hover.background": "#363c46",
    "list.active.background": "#454a56",
    "list.active.border": "#47679e",
    "scrollbar.background": "#00000000",
    "scrollbar.thumb.background": "#c8ccd44c",
    "scrollbar.thumb.hover.background": "#c8ccd466",
    "drop_target.background": "#83899480",
    "drag.border": "#edeef0",
    "tab_bar.background": "#2f343e",
    "tab.background": "#2f343e",
    "tab.active.background": "#282c33",
    "tab.foreground": "#a9afbc",
    "tab.active.foreground": "#dce0e5",
    "title_bar.background": "#3b414d",
    "title_bar.border": "#464b57",
    "sidebar.background": "#2f343e",
    "sidebar.border": "#464b57",
    "sidebar.foreground": "#dce0e5",
    "window.border": "#464b57",
    "overlay": "#00000040"
  }
}"##;

/// Loads the UI font, installs the One Dark palette and points
/// gpui-component's theme at it. Call after `gpui_kit::init`.
pub fn init(cx: &mut App) {
    cx.text_system()
        .add_fonts(vec![
            Cow::Borrowed(include_bytes!("../assets/fonts/IBMPlexSans-Regular.ttf").as_slice()),
            Cow::Borrowed(include_bytes!("../assets/fonts/IBMPlexSans-SemiBold.ttf").as_slice()),
        ])
        .expect("the bundled IBM Plex Sans fonts load");
    cx.set_global(ThemeColors::one_dark());

    let config: ThemeConfig =
        serde_json::from_str(COMPONENT_THEME).expect("the bundled One Dark theme parses");
    Theme::global_mut(cx).dark_theme = Rc::new(config);
    Theme::change(ThemeMode::Dark, None, cx);
}
