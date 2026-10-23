//! Selects that look like selects. gpui-kit draws one as an input: an
//! input's field and a faint caret at its end, so it reads as a field to
//! type in. [`button`] draws it as a button to click, as Zed's and macOS's
//! pop-up buttons are: a lighter fill than the inputs', lighter still
//! under the pointer, which turns to a hand, and chevrons up and down at
//! its end.

use gpui_kit::component::Icon;
use gpui_kit::component::searchable_list::{SearchableListDelegate, SearchableListItem};
use gpui_kit::component::select::Select;
use gpui_kit::*;

use crate::{icons, theme};

/// A select's width where it picks among a few short options, rather than
/// the page's: its longest option and placeholder fit.
pub const WIDTH: Rems = rems(18.);
/// The corners' radius, the pages' buttons'.
const RADIUS: Rems = rems(0.375);
/// The chevrons' size, the pages' buttons' icons'.
const CHEVRONS_SIZE: Rems = rems(0.875);
/// Where the chevrons sit, from the right: where gpui-kit's caret sits.
const CHEVRONS_INSET: Pixels = px(10.);
/// Nothing, in the place of gpui-kit's caret, which is drawn small and
/// faint whatever icon it is given: it keeps the room the chevrons are
/// drawn over.
const NO_CARET: &[u8] =
    br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16"/>"#;

/// `select`, drawn as a button. It takes its container's width.
pub fn button<D>(select: Select<D>, colors: theme::ThemeColors) -> Div
where
    D: SearchableListDelegate + 'static,
    <D::Item as SearchableListItem>::Value: PartialEq + Clone,
{
    div()
        .relative()
        .rounded(RADIUS)
        .bg(colors.select_background)
        .hover(|style| style.bg(colors.select_hover_background))
        .cursor_pointer()
        .child(
            select
                .bg(transparent_black())
                .border_color(colors.border)
                .rounded(RADIUS)
                .icon(Icon::default().data(NO_CARET)),
        )
        // Drawn over the select, they take no clicks from it.
        .child(
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .right(CHEVRONS_INSET)
                .flex()
                .items_center()
                .child(
                    Icon::default()
                        .data(icons::CHEVRON_UP_DOWN)
                        .size(CHEVRONS_SIZE)
                        .text_color(colors.icon),
                ),
        )
}
