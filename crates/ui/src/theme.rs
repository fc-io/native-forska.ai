//! Zed's default dark theme, One Dark (`assets/themes/one/one.json`), its
//! UI font, IBM Plex Sans, which Zed ships as `.ZedSans`, and its buffer font,
//! Lilex, which Zed ships as `.ZedMono`.
//!
//! The shell reads [`colors`]. gpui-component (context menus, popovers, the
//! code editor) reads its own global theme, which [`init`] points at the same
//! palette, One Dark's editor and syntax colors included.

use std::{borrow::Cow, rc::Rc};

use gpui_kit::component::theme::{Theme, ThemeConfig, ThemeMode};
use gpui_kit::*;

/// Zed's UI font size. Zed sets the rem size to it, so spacing in rems
/// scales with it.
pub const UI_FONT_SIZE: Pixels = px(16.);
/// Zed's `text_ui` size, used for tab labels: 14px at the 16px rem. The
/// text sizes are in rems, as Zed's `TextSize` is, so that they follow a
/// page's zoom.
pub const TEXT_UI_SIZE: Rems = rems(0.875);
/// Zed's `text_ui_sm` size, 12px.
pub const TEXT_UI_SM_SIZE: Rems = rems(0.75);
/// Zed's `text_ui_xs` size, 10px, used for a tab's path description.
pub const TEXT_UI_XS_SIZE: Rems = rems(0.625);
pub const UI_FONT_FAMILY: &str = "IBM Plex Sans";
/// Zed's `buffer_font_family` default, `.ZedMono`, is Lilex.
pub const BUFFER_FONT_FAMILY: &str = "Lilex";
/// Zed's `buffer_font_size` default.
pub const BUFFER_FONT_SIZE: Pixels = px(15.);
/// Zed's `buffer_line_height` default, `comfortable`.
pub const BUFFER_LINE_HEIGHT: f32 = 1.618;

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
    /// Zed's `Color::Accent`, the dirty tab's dot.
    pub text_accent: Hsla,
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
    /// The 🔬 page's boxes, React Flow's nodes in One Dark. Zed has no such
    /// keys: a box is filled with the editor's background, which hides the
    /// dot grid, and edged in `border`; hovered, it takes
    /// `ghost_element.hover` and the placeholder grey.
    pub node_background: Hsla,
    pub node_hover_background: Hsla,
    pub node_border: Hsla,
    pub node_hover_border: Hsla,
    /// The fill of a box's remove button: solid and darker than the box, so
    /// it stands out over the box's corner.
    pub node_remove_background: Hsla,
    /// The band of a row inserted on the 🔬 page: One Dark's darker
    /// background, from Atom's original, under the editor's.
    pub inserted_row_background: Hsla,
    /// The 🔬 page's arrows from the data sources to the AI Classifiers,
    /// React Flow's edges: the placeholder grey, lighter than the dot grid.
    pub edge: Hsla,
    /// The 🔬 page's revision hash: One Dark's yellow, the colour git gives
    /// a commit's hash, standing out from the muted "Revision:".
    pub revision: Hsla,
    /// Its revision number: One Dark's blue, the accent, apart from the
    /// hash.
    pub revision_number: Hsla,
    /// Zed's `error` status color: why the 🔬 tab's JSON page doesn't
    /// apply.
    pub error: Hsla,
    /// Zed's `error.background`, and its `warning` status color and its
    /// background: the Filter analysis page's Conflict and Duplicate
    /// badges.
    pub error_background: Hsla,
    pub warning: Hsla,
    pub warning_background: Hsla,
    /// Zed's `success` status color and its background: an article page's
    /// answers that agree with the human reviewers'.
    pub success: Hsla,
    pub success_background: Hsla,
    /// Zed's `element.background`, for filled buttons.
    pub element_background: Hsla,
    /// A select's fill, and under the pointer: lighter than the inputs',
    /// so that it reads as a button to click rather than a field to type in.
    pub select_background: Hsla,
    pub select_hover_background: Hsla,
    /// The data-source switches: the track takes the accent colour when on,
    /// so the state reads at a glance.
    pub switch_on_background: Hsla,
    pub switch_on_thumb: Hsla,
    pub switch_off_background: Hsla,
    pub switch_off_thumb: Hsla,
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
            text_accent: rgba(0x74ade8ff).into(),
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
            node_background: rgba(0x282c33ff).into(),
            node_hover_background: rgba(0x363c46ff).into(),
            node_border: border,
            node_hover_border: rgba(0x878a98ff).into(),
            node_remove_background: rgba(0x181a1fff).into(),
            inserted_row_background: rgba(0x21252bff).into(),
            edge: rgba(0x878a98ff).into(),
            revision: rgba(0xdfc184ff).into(),
            revision_number: rgba(0x74ade8ff).into(),
            error: rgba(0xd07277ff).into(),
            error_background: rgba(0xd072771a).into(),
            warning: rgba(0xdec184ff).into(),
            warning_background: rgba(0xdec1841a).into(),
            success: rgba(0xa1c181ff).into(),
            success_background: rgba(0xa1c1811a).into(),
            element_background: rgba(0x2e343eff).into(),
            select_background: rgba(0x3b414dff).into(),
            select_hover_background: rgba(0x454a56ff).into(),
            switch_on_background: rgba(0x74ade8ff).into(),
            switch_on_thumb: rgba(0xffffffff).into(),
            switch_off_background: rgba(0x464b57ff).into(),
            switch_off_thumb: rgba(0xa9afbcff).into(),
        }
    }
}

impl Global for ThemeColors {}

pub fn colors(cx: &App) -> ThemeColors {
    *cx.global::<ThemeColors>()
}

/// The colours of the 🔬 page's branches, by their numbers from 1: One Dark's
/// accents, which Zed gives its collaborators' cursors, ordered so that
/// branches made one after the other differ the most. Each is light enough for
/// the editor's background to read on it, as a branch's tab's text does.
pub const BRANCH_PALETTE: [u32; 7] = [
    0x74ade8, // blue
    0xa1c181, // green
    0xb477cf, // purple
    0xdec184, // yellow
    0x6eb4bf, // cyan
    0xd07277, // red
    0xbf956a, // orange
];

/// The colour of the branch numbered `number`: its colour in
/// [`BRANCH_PALETTE`], and past its end, hues a golden angle apart, which
/// never meet, a little lighter than the palette's so that none matches one
/// of them, so that no two branches share a colour.
pub fn branch_color(number: usize) -> Hsla {
    match number.checked_sub(1).and_then(|ix| BRANCH_PALETTE.get(ix)) {
        Some(&rgb) => rgba(rgb << 8 | 0xff).into(),
        None => {
            const GOLDEN_ANGLE: f64 = 137.507_764;
            let turns = (number as f64 * GOLDEN_ANGLE / 360.).fract();
            hsla(turns as f32, 0.6, 0.78, 1.)
        }
    }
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
  },
  "highlight": {
    "editor.foreground": "#acb2be",
    "editor.background": "#282c33",
    "editor.gutter.background": "#282c33",
    "editor.active_line.background": "#2f343ebf",
    "editor.line_number": "#4e5a5f",
    "editor.active_line_number": "#d0d4da",
    "editor.invisible": "#4e5a5f",
    "syntax": {
      "attribute": { "color": "#74ade8" },
      "boolean": { "color": "#bf956a" },
      "comment": { "color": "#5d636f" },
      "comment.doc": { "color": "#878e98" },
      "constant": { "color": "#dfc184" },
      "constructor": { "color": "#73ade9" },
      "embedded": { "color": "#dce0e5" },
      "emphasis": { "color": "#74ade8" },
      "emphasis.strong": { "color": "#bf956a", "font_weight": 700 },
      "enum": { "color": "#6eb4bf" },
      "function": { "color": "#73ade9" },
      "hint": { "color": "#788ca6" },
      "keyword": { "color": "#b477cf" },
      "label": { "color": "#74ade8" },
      "link_text": { "color": "#73ade9", "font_style": "italic" },
      "link_uri": { "color": "#6eb4bf" },
      "number": { "color": "#bf956a" },
      "operator": { "color": "#6eb4bf" },
      "predictive": { "color": "#5a6a87", "font_style": "italic" },
      "preproc": { "color": "#b477cf" },
      "primary": { "color": "#acb2be" },
      "property": { "color": "#d07277" },
      "punctuation": { "color": "#acb2be" },
      "punctuation.bracket": { "color": "#b2b9c6" },
      "punctuation.delimiter": { "color": "#b2b9c6" },
      "punctuation.list_marker": { "color": "#d07277" },
      "punctuation.special": { "color": "#b1574b" },
      "string": { "color": "#a1c181" },
      "string.escape": { "color": "#878e98" },
      "string.regex": { "color": "#bf956a" },
      "string.special": { "color": "#bf956a" },
      "string.special.symbol": { "color": "#bf956a" },
      "tag": { "color": "#74ade8" },
      "text.literal": { "color": "#a1c181" },
      "text.code.span": { "color": "#a1c181" },
      "title": { "color": "#d07277", "font_weight": 400 },
      "type": { "color": "#6eb4bf" },
      "variable": { "color": "#acb2be" },
      "variable.special": { "color": "#bf956a" },
      "variant": { "color": "#73ade9" }
    }
  }
}"##;

/// Loads the UI and buffer fonts, installs the One Dark palette and points
/// gpui-component's theme at it. Call after `gpui_kit::init`.
pub fn init(cx: &mut App) {
    cx.text_system()
        .add_fonts(vec![
            Cow::Borrowed(include_bytes!("../assets/fonts/IBMPlexSans-Regular.ttf").as_slice()),
            Cow::Borrowed(include_bytes!("../assets/fonts/IBMPlexSans-SemiBold.ttf").as_slice()),
            Cow::Borrowed(include_bytes!("../assets/fonts/Lilex-Regular.ttf").as_slice()),
            Cow::Borrowed(include_bytes!("../assets/fonts/Lilex-Bold.ttf").as_slice()),
            Cow::Borrowed(include_bytes!("../assets/fonts/Lilex-Italic.ttf").as_slice()),
            Cow::Borrowed(include_bytes!("../assets/fonts/Lilex-BoldItalic.ttf").as_slice()),
        ])
        .expect("the bundled IBM Plex Sans and Lilex fonts load");
    cx.set_global(ThemeColors::one_dark());

    let config: ThemeConfig =
        serde_json::from_str(COMPONENT_THEME).expect("the bundled One Dark theme parses");
    Theme::global_mut(cx).dark_theme = Rc::new(config);
    Theme::change(ThemeMode::Dark, None, cx);
}

#[cfg(test)]
mod tests {
    use super::{BRANCH_PALETTE, branch_color};

    #[test]
    fn every_branch_has_a_colour_of_its_own() {
        let colors: Vec<_> = (0..=60).map(branch_color).collect();
        for (a, first) in colors.iter().enumerate() {
            for (b, second) in colors.iter().enumerate().skip(a + 1) {
                let apart = (first.h - second.h)
                    .abs()
                    .min(1. - (first.h - second.h).abs());
                let lighter = (first.l - second.l).abs();
                assert!(
                    apart > 0.003 || lighter > 0.02,
                    "branches {a} and {b} share a colour: {first:?}"
                );
            }
        }
        assert_eq!(
            branch_color(1),
            gpui_kit::rgba(BRANCH_PALETTE[0] << 8 | 0xff).into()
        );
    }
}
