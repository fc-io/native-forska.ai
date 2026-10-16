//! The 🌳 tab: a permanent first tab whose page will hold a node graph in
//! the manner of React Flow. For now the page is the graph's empty canvas,
//! with React Flow's dot-grid background in One Dark's colours.

use gpui_kit::*;

use crate::{item::Item, theme};

/// The tab's title.
pub const TREE_TITLE: &str = "🌳";
/// What screen readers call the tab, rather than reading out the emoji.
pub const TREE_LABEL: &str = "Tree";
/// The distance between dots: React Flow's `Background` default gap.
const GRID_GAP: Pixels = px(20.);
/// The dots' diameter.
const DOT_SIZE: Pixels = px(2.);

/// The tree page. It is a permanent item: always the first tab of its pane.
pub struct TreeItem {
    focus_handle: FocusHandle,
}

impl TreeItem {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
        }
    }
}

impl Focusable for TreeItem {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Item for TreeItem {
    fn tab_content_text(&self, _: &App) -> SharedString {
        TREE_TITLE.into()
    }

    fn tab_accessibility_label(&self, _: &App) -> SharedString {
        TREE_LABEL.into()
    }

    fn is_permanent(&self) -> bool {
        true
    }
}

impl Render for TreeItem {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme::colors(cx);
        let dot_color = colors.border;
        div()
            .id("tree-item")
            .track_focus(&self.focus_handle)
            .size_full()
            .bg(colors.editor_background)
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| paint_dot_grid(bounds, dot_color, window),
                )
                .size_full(),
            )
    }
}

/// React Flow's dots background: a dot every [`GRID_GAP`] across and down,
/// the first half a gap in from the top-left corner, on whole pixels.
fn paint_dot_grid(bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let radius = DOT_SIZE / 2.;
    let start = |edge: Pixels| (edge + GRID_GAP / 2.).round();
    let mut y = start(bounds.top());
    while y < bounds.bottom() {
        let mut x = start(bounds.left());
        while x < bounds.right() {
            let dot = Bounds::new(point(x - radius, y - radius), size(DOT_SIZE, DOT_SIZE));
            window.paint_quad(fill(dot, color).corner_radii(radius));
            x += GRID_GAP;
        }
        y += GRID_GAP;
    }
}
