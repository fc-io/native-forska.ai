//! A row as its parts are drawn, and the handle that drags one.

use super::*;

/// A row with a kind, as its parts are drawn: where it is, its id and what
/// its boxes stand for.
#[derive(Clone, Copy, Debug)]
pub(super) struct RowRef {
    pub(super) ix: usize,
    pub(super) id: usize,
    pub(super) kind: LevelKind,
}

/// What a row's handle drags: the row, by its id, on the page it is on.
#[derive(Clone)]
pub struct DraggedRow {
    pub(super) tree: EntityId,
    pub(super) id: usize,
}

impl Render for DraggedRow {
    /// The handle, lifted: where the pointer took it, raised over the page,
    /// at the page's zoom, though the window draws it outside the page.
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme::colors(cx);
        WithRemSize::new(zoom::zoom(cx).page_rem_size()).child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .size(ROW_CONTROL_SIZE)
                .rounded(ROW_CONTROL_RADIUS)
                .border_1()
                .border_color(colors.border)
                .bg(colors.elevated_surface_background)
                .shadow_md()
                .text_color(colors.text)
                .child(
                    Icon::default()
                        .data(icons::DRAG_HANDLE)
                        .size(ROW_CONTROL_ICON_SIZE),
                ),
        )
    }
}
