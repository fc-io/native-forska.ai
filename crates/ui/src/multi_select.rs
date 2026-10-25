//! Selects that pick any number of their options, as the web app's
//! `MultiSelect` does: gpui-kit's combobox in its multiple mode, whose
//! options each toggle as they are clicked, or picked with the arrow keys
//! and enter, while its list stays open, until escape or a click outside
//! closes it. It is drawn as [`select`](crate::select) draws a select, as a
//! button, holding a chip for each option picked, in the options' order,
//! whose cross unpicks it, then once any are picked a cross that unpicks
//! them all, then the chevrons. With none picked it reads its placeholder,
//! such as "All". It grows taller as its chips wrap.

use gpui_kit::component::combobox::{
    Combobox, ComboboxEvent, ComboboxState, ComboboxTriggerContext,
};
use gpui_kit::component::searchable_list::SearchableListItem;
use gpui_kit::component::{Icon, IndexPath};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::{icons, theme};

/// The select at its shortest, with one line of chips or none: as tall as
/// the pages' buttons and inputs.
pub const HEIGHT: Rems = rems(2.);
/// The corners' radius, the pages' buttons'.
const RADIUS: Rems = rems(0.375);
/// The room over and under its chips: with them and its border, it is
/// [`HEIGHT`] tall.
const PADDING_Y: Rems = rems(0.25);
/// The widest a chip's label gets before it is cut short.
const CHIP_MAX_WIDTH: Rems = rems(10.);
/// The crosses' and the chevrons' squares.
const BUTTON_SIZE: Rems = rems(1.25);
const CROSS_SIZE: Rems = rems(0.75);
const CHEVRONS_SIZE: Rems = rems(0.875);
/// How tall its list gets before it scrolls.
const MENU_MAX_HEIGHT: Rems = rems(15.);

/// An option of a multi-select: its label, which is also its value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MultiSelectOption {
    pub label: SharedString,
    /// The debug selector of its row in the list.
    selector: SharedString,
}

impl SearchableListItem for MultiSelectOption {
    type Value = SharedString;

    fn title(&self) -> SharedString {
        self.label.clone()
    }

    fn value(&self) -> &SharedString {
        &self.label
    }

    fn render(&self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let selector = self.selector.clone();
        div()
            .debug_selector(move || selector.to_string())
            .child(self.label.clone())
    }
}

/// A multi-select's state: its options and those picked, and whether its
/// list shows.
pub type MultiSelectState = ComboboxState<Vec<MultiSelectOption>>;
/// What a multi-select says: [`ComboboxEvent::Change`], with the labels
/// picked, each time one is picked or unpicked, and
/// [`ComboboxEvent::Confirm`] as its list closes.
pub type MultiSelectEvent = ComboboxEvent<Vec<MultiSelectOption>>;

/// A multi-select's state over `options`, those in `picked` picked. The
/// row of its `ix`th option in its list is drawn with the debug selector
/// `{selector}-option-{ix}`.
pub fn state(
    options: &[SharedString],
    picked: &[SharedString],
    selector: &str,
    window: &mut Window,
    cx: &mut App,
) -> Entity<MultiSelectState> {
    let items: Vec<MultiSelectOption> = options
        .iter()
        .enumerate()
        .map(|(ix, label)| MultiSelectOption {
            label: label.clone(),
            selector: format!("{selector}-option-{ix}").into(),
        })
        .collect();
    let picked = options
        .iter()
        .enumerate()
        .filter(|(_, option)| picked.contains(option))
        .map(|(ix, _)| IndexPath::new(ix))
        .collect();
    cx.new(|cx| ComboboxState::new(items, picked, window, cx).multiple(true))
}

/// The multi-select of `state`, as wide as its container, which screen
/// readers call `label`. It is drawn with the debug selector `selector`, a
/// chip's cross with `{selector}-chip-{ix}-remove` for the `ix`th option
/// and the cross that unpicks them all with `{selector}-clear`.
pub fn render(
    state: &Entity<MultiSelectState>,
    selector: impl Into<SharedString>,
    label: impl Into<SharedString>,
    placeholder: impl Into<SharedString>,
    colors: theme::ThemeColors,
) -> Stateful<Div> {
    let selector = selector.into();
    let placeholder = placeholder.into();
    let weak = state.downgrade();
    let trigger_selector = selector.clone();
    let combobox = Combobox::new(state)
        .placeholder(placeholder.clone())
        .menu_max_h(MENU_MAX_HEIGHT)
        .h_auto()
        .min_h(HEIGHT)
        .py(PADDING_Y)
        .bg(transparent_black())
        .border_color(colors.border)
        .rounded(RADIUS)
        .render_trigger(move |trigger, _, _| {
            render_trigger(trigger, &weak, &trigger_selector, &placeholder, colors)
        });
    div()
        .id(ElementId::Name(selector.clone()))
        .debug_selector(move || selector.to_string())
        .role(Role::Group)
        .aria_label(label.into())
        .w_full()
        .rounded(RADIUS)
        .bg(colors.select_background)
        .hover(|style| style.bg(colors.select_hover_background))
        .cursor_pointer()
        .child(combobox)
}

/// What the select holds: its chips, or with none its placeholder, then
/// the crosses and the chevrons.
fn render_trigger(
    trigger: &ComboboxTriggerContext<Vec<MultiSelectOption>>,
    state: &WeakEntity<MultiSelectState>,
    selector: &SharedString,
    placeholder: &SharedString,
    colors: theme::ThemeColors,
) -> impl IntoElement + use<> {
    let mut picked: Vec<(usize, SharedString)> = trigger
        .selection()
        .iter()
        .map(|(ix, option)| (ix.row, option.label.clone()))
        .collect();
    picked.sort_by_key(|(ix, _)| *ix);
    let any = !picked.is_empty();
    let chips: Vec<AnyElement> = picked
        .into_iter()
        .map(|(ix, label)| render_chip(ix, label, state, selector, colors).into_any_element())
        .collect();
    let clear = any.then(|| {
        let state = state.clone();
        cross(
            format!("{selector}-clear").into(),
            "Clear selection".into(),
            colors,
        )
        .on_click(move |_, _, cx| {
            cx.stop_propagation();
            state.update(cx, |state, cx| state.clear_selection(cx)).ok();
        })
    });
    div()
        .w_full()
        .flex()
        .items_center()
        .gap_1()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_1()
                .map(|this| {
                    if any {
                        this.children(chips)
                    } else {
                        this.child(
                            div()
                                .text_color(colors.text_placeholder)
                                .child(placeholder.clone()),
                        )
                    }
                }),
        )
        .children(clear)
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(BUTTON_SIZE)
                .child(
                    Icon::default()
                        .data(icons::CHEVRON_UP_DOWN)
                        .size(CHEVRONS_SIZE)
                        .text_color(colors.icon),
                ),
        )
}

/// The chip of the `ix`th option, `label`: the label, cut short if long,
/// and a cross that unpicks it.
fn render_chip(
    ix: usize,
    label: SharedString,
    state: &WeakEntity<MultiSelectState>,
    selector: &SharedString,
    colors: theme::ThemeColors,
) -> impl IntoElement + use<> {
    let chip_selector = format!("{selector}-chip-{ix}");
    let state = state.clone();
    let remove = cross(
        format!("{chip_selector}-remove").into(),
        format!("Remove {label}").into(),
        colors,
    )
    .on_click({
        let label = label.clone();
        move |_, window, cx| {
            cx.stop_propagation();
            state
                .update(cx, |state, cx| unpick(state, &label, window, cx))
                .ok();
        }
    });
    div()
        .debug_selector(move || chip_selector)
        .flex()
        .flex_none()
        .items_center()
        .gap_0p5()
        .pl_1p5()
        .rounded(rems(0.25))
        .border_1()
        .border_color(colors.border)
        .bg(colors.element_background)
        .text_size(theme::TEXT_UI_SM_SIZE)
        .text_color(colors.text)
        .child(div().max_w(CHIP_MAX_WIDTH).truncate().child(label))
        .child(remove)
}

/// A small square button holding a cross, which screen readers call
/// `label`. The caller adds what a click does.
fn cross(selector: SharedString, label: SharedString, colors: theme::ThemeColors) -> Stateful<Div> {
    div()
        .id(ElementId::Name(selector.clone()))
        .debug_selector(move || selector.to_string())
        .role(Role::Button)
        .aria_label(label)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(BUTTON_SIZE)
        .rounded(rems(0.25))
        .hover(|style| style.bg(colors.element_hover))
        .child(
            Icon::default()
                .data(icons::CLOSE)
                .size(CROSS_SIZE)
                .text_color(colors.icon),
        )
}

/// Unpicks `label`, as its chip's cross does, and says so.
fn unpick(
    state: &mut MultiSelectState,
    label: &SharedString,
    window: &mut Window,
    cx: &mut Context<MultiSelectState>,
) {
    let picked: Vec<SharedString> = state
        .selected_values()
        .into_iter()
        .filter(|picked| picked != label)
        .collect();
    state.set_selected_values(&picked, window, cx);
    cx.emit(ComboboxEvent::Change(picked));
}
