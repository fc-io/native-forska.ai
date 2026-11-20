//! What the level pages share, in the manner of Zed's settings: a header
//! with the page's name and a summary on the left and a button top right,
//! a centred, scrolling column of groups below it, and switches.

use gpui_kit::component::Icon;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::{icons, theme};

/// The header's height, as Zed's toolbars.
const HEADER_HEIGHT: Rems = rems(2.5);
/// The list column's widest, centred in wider panes.
const LIST_MAX_WIDTH: Rems = rems(45.);
/// The switch: a track with a thumb that sits right when on.
const SWITCH_WIDTH: Rems = rems(2.25);
const SWITCH_HEIGHT: Rems = rems(1.25);
const SWITCH_THUMB: Rems = rems(1.);
/// The side of a [`check_box`].
pub const CHECKBOX_SIZE: Rems = rems(0.875);

/// A page: the header, with any `summary` after the title and any `button`
/// top right, then `groups` in a column that scrolls. `name` prefixes the
/// parts' selectors: "{name}-header", "{name}-summary" and "{name}-list".
pub fn render_page(
    name: &'static str,
    title: impl Into<SharedString>,
    summary: Option<String>,
    button: Option<AnyElement>,
    groups: Vec<AnyElement>,
    colors: theme::ThemeColors,
) -> impl IntoElement {
    render_page_within(
        name,
        title,
        summary,
        button,
        groups,
        Some(LIST_MAX_WIDTH),
        colors,
    )
}

/// [`render_page`] with its column as wide as the pane, for a table.
pub fn render_wide_page(
    name: &'static str,
    title: impl Into<SharedString>,
    summary: Option<String>,
    button: Option<AnyElement>,
    groups: Vec<AnyElement>,
    colors: theme::ThemeColors,
) -> impl IntoElement {
    render_page_within(name, title, summary, button, groups, None, colors)
}

/// [`render_page`] with its column at most `max_width` wide, centred, or
/// with none, as wide as the pane.
fn render_page_within(
    name: &'static str,
    title: impl Into<SharedString>,
    summary: Option<String>,
    button: Option<AnyElement>,
    groups: Vec<AnyElement>,
    max_width: Option<Rems>,
    colors: theme::ThemeColors,
) -> impl IntoElement {
    div()
        .id(SharedString::from(format!("{name}-page")))
        .size_full()
        .flex()
        .flex_col()
        .bg(colors.editor_background)
        .text_size(theme::TEXT_UI_SIZE)
        .child(
            div()
                .debug_selector(move || format!("{name}-header"))
                .flex()
                .flex_none()
                .items_center()
                .justify_between()
                .h(HEADER_HEIGHT)
                .px_4()
                .border_b_1()
                .border_color(colors.border_variant)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(div().text_color(colors.text).child(title.into()))
                        .children(summary.map(|summary| {
                            div()
                                .debug_selector(move || format!("{name}-summary"))
                                .text_size(theme::TEXT_UI_SM_SIZE)
                                .text_color(colors.text_muted)
                                .child(summary)
                        })),
                )
                .children(button),
        )
        .child(
            div()
                .id(SharedString::from(format!("{name}-list")))
                .debug_selector(move || format!("{name}-list"))
                .flex_1()
                .overflow_y_scroll()
                // A wide page's table scrolls sideways: a sideways swipe
                // over it scrolls only the table.
                .when(max_width.is_none(), |list| list.restrict_scroll_to_axis())
                .child(
                    div()
                        .mx_auto()
                        .w_full()
                        .when_some(max_width, |column, width| column.max_w(width))
                        .p_4()
                        .flex()
                        .flex_col()
                        .gap_5()
                        .children(groups),
                ),
        )
}

/// The header's button: a plus and `label`, which screen readers read too.
/// The caller adds what a click does.
pub fn header_button(
    id: &'static str,
    label: &'static str,
    colors: theme::ThemeColors,
) -> Stateful<Div> {
    div()
        .id(id)
        .debug_selector(move || id.into())
        .role(Role::Button)
        .aria_label(label)
        .focusable()
        .flex()
        .items_center()
        .gap_1()
        .h(rems(1.5))
        .px_2()
        .rounded(rems(0.375))
        .border_1()
        .border_color(colors.border)
        .bg(colors.element_background)
        .text_color(colors.text)
        .cursor_pointer()
        .hover(|style| style.bg(colors.element_hover))
        .active(|style| style.bg(colors.element_active))
        .focus_visible(|style| style.border_color(colors.border_focused))
        .child(
            Icon::default()
                .data(icons::PLUS)
                .size(rems(0.875))
                .text_color(colors.icon),
        )
        .child(label)
}

/// A small button holding `label`, as Zed's outlined buttons. The caller
/// adds what a click does.
pub fn text_button(
    id: impl Into<ElementId>,
    label: &'static str,
    colors: theme::ThemeColors,
) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .focusable()
        .flex()
        .flex_none()
        .items_center()
        .h(rems(1.375))
        .px_2()
        .rounded(rems(0.25))
        .border_1()
        .border_color(colors.border_variant)
        .text_size(theme::TEXT_UI_SM_SIZE)
        .text_color(colors.text)
        .cursor_pointer()
        .hover(|style| style.bg(colors.ghost_element_hover))
        .active(|style| style.bg(colors.element_active))
        .focus_visible(|style| style.border_color(colors.border_focused))
        .child(label)
}

/// A section's heading: its name, in the UI size and semibold, over an
/// optional line saying what it holds.
pub fn section_heading(
    title: &'static str,
    description: Option<&'static str>,
    colors: theme::ThemeColors,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_0p5()
        .px_1()
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(colors.text)
                .child(title),
        )
        .children(description.map(|description| {
            div()
                .text_size(theme::TEXT_UI_SM_SIZE)
                .text_color(colors.text_muted)
                .child(description)
        }))
}

/// A group's heading row: its name on the left, in small semibold muted
/// text, and on the right how many of its rows are on.
pub fn group_heading(
    label: &'static str,
    on: usize,
    total: usize,
    colors: theme::ThemeColors,
) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .px_1()
        .text_size(theme::TEXT_UI_SM_SIZE)
        .text_color(colors.text_muted)
        .child(div().font_weight(FontWeight::SEMIBOLD).child(label))
        .child(format!("{on} / {total}"))
}

/// A group's heading with its name alone, as [`group_heading`] shows it.
pub fn group_label(label: impl Into<SharedString>, colors: theme::ThemeColors) -> Div {
    div()
        .px_1()
        .text_size(theme::TEXT_UI_SM_SIZE)
        .text_color(colors.text_muted)
        .font_weight(FontWeight::SEMIBOLD)
        .child(label.into())
}

/// A group's rows in a bordered box, read out as a list called `label`.
pub fn group_rows(
    id: SharedString,
    label: impl Into<SharedString>,
    colors: theme::ThemeColors,
) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::List)
        .aria_label(label)
        .flex()
        .flex_col()
        .rounded(rems(0.375))
        .border_1()
        .border_color(colors.border_variant)
        .overflow_hidden()
}

/// A row of a group that is only read, called `label`: a divider under all
/// but the last.
pub fn list_row(
    id: ElementId,
    label: SharedString,
    last: bool,
    colors: theme::ThemeColors,
) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::ListItem)
        .aria_label(label)
        .flex()
        .gap_3()
        .px_3()
        .py_2()
        .when(!last, |row| {
            row.border_b_1().border_color(colors.border_variant)
        })
}

/// A row of a group, switched on and off by a click or enter or space: a
/// subtle hover and a divider under all but the last.
pub fn switch_row(
    id: ElementId,
    label: SharedString,
    on: bool,
    last: bool,
    colors: theme::ThemeColors,
) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::Switch)
        .aria_label(label)
        .aria_toggled(if on { Toggled::True } else { Toggled::False })
        .focusable()
        .flex()
        .gap_3()
        .px_3()
        .py_2()
        .cursor_pointer()
        .when(!last, |row| {
            row.border_b_1().border_color(colors.border_variant)
        })
        .hover(|style| style.bg(colors.ghost_element_hover))
        .focus_visible(|style| style.bg(colors.ghost_element_hover))
}

/// A switch in Zed's manner, larger and with the track filled in the accent
/// colour when on, so the state reads at a glance. `name` prefixes its
/// selectors: "{name}-switch" and "{name}-thumb".
pub fn render_switch(name: SharedString, on: bool, colors: theme::ThemeColors) -> impl IntoElement {
    let thumb = name.clone();
    div()
        .debug_selector(move || format!("{name}-switch"))
        .flex()
        .flex_none()
        .items_center()
        .w(SWITCH_WIDTH)
        .h(SWITCH_HEIGHT)
        .px(rems(0.125))
        .rounded_full()
        .map(|track| {
            if on {
                track.justify_end().bg(colors.switch_on_background)
            } else {
                track.justify_start().bg(colors.switch_off_background)
            }
        })
        .child(
            div()
                .debug_selector(move || format!("{thumb}-thumb"))
                .size(SWITCH_THUMB)
                .rounded_full()
                .bg(if on {
                    colors.switch_on_thumb
                } else {
                    colors.switch_off_thumb
                }),
        )
}

/// A checkbox in Zed's manner, filled with the accent colour while checked
/// and holding a dash while `state` is mixed, with `label` after it when
/// `show_label`. The caller adds what a click does.
pub fn checkbox(
    id: impl Into<ElementId>,
    label: SharedString,
    state: Toggled,
    show_label: bool,
    colors: theme::ThemeColors,
) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::CheckBox)
        .aria_label(label.clone())
        .aria_toggled(state)
        .focusable()
        .flex()
        .flex_none()
        .items_center()
        .gap_2()
        .rounded(rems(0.25))
        .cursor_pointer()
        .text_color(colors.text)
        .focus_visible(|style| style.bg(colors.ghost_element_hover))
        .child(check_box(state, colors))
        .when(show_label, |checkbox| checkbox.child(label))
}

/// The box of a [`checkbox`], alone, for a row that is a checkbox as a
/// whole: filled with the accent colour and ticked while checked, holding a
/// dash while mixed.
pub fn check_box(state: Toggled, colors: theme::ThemeColors) -> Div {
    let mark = match state {
        Toggled::True => Some(icons::CHECK),
        Toggled::Mixed => Some(icons::DASH),
        _ => None,
    };
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(CHECKBOX_SIZE)
        .rounded(rems(0.1875))
        .border_1()
        .map(|check| match mark {
            Some(_) => check
                .border_color(colors.switch_on_background)
                .bg(colors.switch_on_background),
            None => check
                .border_color(colors.border)
                .bg(colors.element_background),
        })
        .children(mark.map(|mark| {
            Icon::default()
                .data(mark)
                .size(rems(0.75))
                .text_color(colors.editor_background)
        }))
}

/// A radio button in the manner of [`checkbox`]: a round box, filled with
/// the accent colour and holding a dot while `on`, with `label` after it.
/// The caller adds what a click does.
pub fn radio(
    id: impl Into<ElementId>,
    label: SharedString,
    on: bool,
    colors: theme::ThemeColors,
) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::RadioButton)
        .aria_label(label.clone())
        .aria_toggled(if on { Toggled::True } else { Toggled::False })
        .focusable()
        .flex()
        .flex_none()
        .items_center()
        .gap_2()
        .rounded(rems(0.25))
        .cursor_pointer()
        .text_color(colors.text)
        .focus_visible(|style| style.bg(colors.ghost_element_hover))
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(CHECKBOX_SIZE)
                .rounded_full()
                .border_1()
                .map(|radio| {
                    if on {
                        radio
                            .border_color(colors.switch_on_background)
                            .bg(colors.switch_on_background)
                    } else {
                        radio
                            .border_color(colors.border)
                            .bg(colors.element_background)
                    }
                })
                .when(on, |radio| {
                    radio.child(
                        div()
                            .size(rems(0.375))
                            .rounded_full()
                            .bg(colors.editor_background),
                    )
                }),
        )
        .child(label)
}
