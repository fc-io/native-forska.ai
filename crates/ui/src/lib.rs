//! The look the app's crates share: One Dark's colours and the fonts
//! ([`theme`]), the shell's icons ([`icons`]), zoom ([`zoom`]), the page
//! chrome that the settings and project pages share ([`list_page`]),
//! selects drawn as buttons ([`select`]), selects that pick any number of
//! options ([`multi_select`]), and textareas that grow with their text
//! ([`textarea`]).
//!
//! It depends on none of the app's crates, and every other crate may
//! depend on it.

pub mod icons;
pub mod list_page;
pub mod multi_select;
pub mod select;
pub mod textarea;
pub mod theme;
pub mod zoom;

/// Loads the fonts and the theme. Call after `gpui_kit::init`.
pub fn init(cx: &mut gpui_kit::App) {
    theme::init(cx);
}
