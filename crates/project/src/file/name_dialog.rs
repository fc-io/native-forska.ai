//! The dialog that asks for a project's name, over the window it opens in
//! (gpui-component's): its title, a "Name" field holding the name offered,
//! selected, and Cancel and the button that takes the name, which is off
//! while the name is blank. Enter takes the name, as the button does, and
//! Escape closes the dialog, as Cancel does. File > Create New Project…,
//! Save on the untitled project and Rename Project… show it.

use std::{cell::Cell, rc::Rc};

use gpui_kit::component::{
    Disableable as _, WindowExt as _,
    button::{Button, ButtonVariants as _},
    dialog::DialogFooter,
    input::{Input, InputState},
};
use gpui_kit::*;
use ui::theme;

/// What the name field is called, on screen and to screen readers.
pub const NAME_FIELD_LABEL: &str = "Name";

/// Shows the name dialog titled `title` over `window`, its field holding
/// `name`, selected, and its button saying `submit`. The name typed, its
/// spaces around trimmed, goes to `on_submit` as the dialog closes.
pub fn open_name_dialog(
    title: &str,
    submit: &str,
    name: &str,
    on_submit: impl Fn(String, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let input = cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder(NAME_FIELD_LABEL)
            .default_value(name.to_string())
    });
    // Takes the name, unless it is blank; returns whether it did.
    let take = Rc::new({
        let input = input.clone();
        move |window: &mut Window, cx: &mut App| {
            let name = input.read(cx).value().trim().to_string();
            if name.is_empty() {
                return false;
            }
            on_submit(name, window, cx);
            true
        }
    });
    let (title, submit) = (
        SharedString::from(title.to_string()),
        SharedString::from(submit.to_string()),
    );
    let first = Cell::new(true);
    window.open_dialog(cx, move |dialog, window, cx| {
        if first.replace(false) {
            input.update(cx, |input, cx| {
                input.focus(window, cx);
                input.select_all(window, cx);
            });
        }
        let blank = input.read(cx).value().trim().is_empty();
        let colors = theme::colors(cx);
        dialog
            .title(title.clone())
            .w(px(380.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(
                        div()
                            .text_sm()
                            .text_color(colors.text_muted)
                            .child(NAME_FIELD_LABEL),
                    )
                    .child(Input::new(&input).aria_label(NAME_FIELD_LABEL)),
            )
            .footer(
                DialogFooter::new()
                    .child(
                        Button::new("name-dialog-cancel")
                            .label("Cancel")
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        Button::new("name-dialog-submit")
                            .primary()
                            .label(submit.clone())
                            .disabled(blank)
                            .on_click({
                                let take = take.clone();
                                move |_, window, cx| {
                                    if take(window, cx) {
                                        window.close_dialog(cx);
                                    }
                                }
                            }),
                    ),
            )
            .on_ok({
                let take = take.clone();
                move |_, window, cx| take(window, cx)
            })
    });
}
