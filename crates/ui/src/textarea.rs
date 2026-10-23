//! Textareas that grow with their text ([`TextareaState::auto_grow`]).
//!
//! gpui-kit's textarea counts its rows as it is drawn, once it knows the
//! width its text wraps at, and notifies itself to be drawn again at the
//! new height. GPUI drops a notify made while a window draws, though, so
//! the new height only shows once something else draws the window again: a
//! page opened on a long prompt showed its first eight lines and scrolled
//! the rest inside. [`auto_grow`] asks for the next frame whenever what the
//! rows were counted for, the width and the line height, changes.

use std::panic::Location;

use gpui_kit::component::input::{Textarea, TextareaState};
use gpui_kit::*;

/// The [`Textarea`] of `state`, as `style` makes it, drawn again at its
/// height once it has counted its rows. `state` grows with its text.
pub fn auto_grow(
    state: &Entity<TextareaState>,
    style: impl FnOnce(Textarea) -> Textarea,
) -> AutoGrow {
    AutoGrow {
        state: state.clone(),
        textarea: style(Textarea::new(state)).into_any_element(),
    }
}

pub struct AutoGrow {
    state: Entity<TextareaState>,
    textarea: AnyElement,
}

impl IntoElement for AutoGrow {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

/// The width and line height a textarea's rows were last counted for.
type CountedFor = (Pixels, Option<Pixels>);

impl Element for AutoGrow {
    type RequestLayoutState = ();
    type PrepaintState = ();

    /// Keyed by the state, whose rows the element keeps track of.
    fn id(&self) -> Option<ElementId> {
        Some(("auto-grow", self.state.entity_id()).into())
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.textarea.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        // The textarea counts its rows here, laid out at the rows it had.
        self.textarea.prepaint(window, cx);
        let counted_for = (bounds.size.width, self.state.read(cx).line_height());
        let id = id.expect("the element has an id");
        let recounted = window.with_element_state(id, |last: Option<CountedFor>, _| {
            (last != Some(counted_for), counted_for)
        });
        if recounted {
            let state = self.state.clone();
            window.on_next_frame(move |_, cx| state.update(cx, |_, cx| cx.notify()));
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.textarea.paint(window, cx);
    }
}
