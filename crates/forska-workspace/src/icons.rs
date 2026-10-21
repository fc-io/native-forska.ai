//! The few icons the shell draws: 16px SVGs in the style of Zed's, and
//! 24px ones from Iconify where Zed has none.

pub const CLOSE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none"><path d="M4.5 4.5L11.5 11.5M11.5 4.5L4.5 11.5" stroke="black" stroke-width="1.2" stroke-linecap="round"/></svg>"#;

pub const PLUS: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none"><path d="M8 3.5V12.5M3.5 8H12.5" stroke="black" stroke-width="1.2" stroke-linecap="round"/></svg>"#;

/// A push pin: a pinned tab's button, in place of its close button.
pub const PIN: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none"><rect x="5.6" y="3" width="4.8" height="1.8" rx="0.9" fill="black"/><path d="M6.7 4.5V7.1L5.1 8.8V10H10.9V8.8L9.3 7.1V4.5" fill="black" stroke="black" stroke-width="1.2" stroke-linejoin="round"/><path d="M8 10V13" stroke="black" stroke-width="1.2" stroke-linecap="round"/></svg>"#;

/// A disclosure chevron, pointing right when closed and down when open.
pub const CHEVRON_RIGHT: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none"><path d="M6.5 4.5L10 8L6.5 11.5" stroke="black" stroke-width="1.2" stroke-linecap="round" stroke-linejoin="round"/></svg>"#;

pub const CHEVRON_DOWN: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none"><path d="M4.5 6.5L8 10L11.5 6.5" stroke="black" stroke-width="1.2" stroke-linecap="round" stroke-linejoin="round"/></svg>"#;

/// Runs the 🔬 page's tree, and pauses it.
pub const PLAY: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none"><path d="M5 4L12 8L5 12V4Z" fill="black" stroke="black" stroke-width="1.2" stroke-linecap="round" stroke-linejoin="round"/></svg>"#;

pub const PAUSE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none"><rect x="5" y="4" width="2" height="8" rx="0.5" fill="black" stroke="black" stroke-width="1.2" stroke-linejoin="round"/><rect x="9" y="4" width="2" height="8" rx="0.5" fill="black" stroke="black" stroke-width="1.2" stroke-linejoin="round"/></svg>"#;

/// What the play button shows once there is nothing to run: Zed's `stop`.
pub const STOP: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none"><path d="M4.5 11.2667V4.73333C4.5 4.60446 4.60446 4.5 4.73333 4.5H11.2667C11.3956 4.5 11.5 4.60446 11.5 4.73333V11.2667C11.5 11.3956 11.3956 11.5 11.2667 11.5H4.73333C4.60446 11.5 4.5 11.3956 4.5 11.2667Z" fill="black" stroke="black" stroke-width="1.2" stroke-linejoin="round"/></svg>"#;

/// Curly braces, Zed's `json`: the 🔬 page's button that shows its layout
/// as JSON.
pub const BRACES: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none"><path d="M5.78125 3C3.90625 3 3.90625 4.5 3.90625 5.5C3.90625 6.5 3.40625 7.50106 2.40625 8C3.40625 8.50106 3.90625 9.5 3.90625 10.5C3.90625 11.5 3.90625 13 5.78125 13" stroke="black" stroke-width="1.2" stroke-linecap="round" stroke-linejoin="round"/><path d="M10.2422 3C12.1172 3 12.1172 4.5 12.1172 5.5C12.1172 6.5 12.6172 7.50106 13.6172 8C12.6172 8.50106 12.1172 9.5 12.1172 10.5C12.1172 11.5 12.1172 13 10.2422 13" stroke="black" stroke-width="1.2" stroke-linecap="round" stroke-linejoin="round"/></svg>"#;

/// A closed padlock, Zed's `lock`: a data source the project has no access
/// to.
pub const LOCK: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none"><path d="M5 5C5 3.89543 5.89543 3 7 3H9C10.1046 3 11 3.89543 11 5V6H5V5Z" stroke="black" stroke-width="1.2"/><path d="M8 9V11" stroke="black" stroke-width="1.2" stroke-linecap="round"/><circle cx="8" cy="9" r="1" fill="black"/><rect x="3.75" y="5.75" width="8.5" height="7.5" rx="1.25" stroke="black" stroke-width="1.2" stroke-linejoin="round"/></svg>"#;

/// A paper plane: the agent panel's send button, as Zed's `send`.
pub const SEND: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none"><path d="M13.5 2.5L2.5 6.9L7.1 8.9L9.1 13.5L13.5 2.5Z" stroke="black" stroke-width="1.2" stroke-linejoin="round"/><path d="M13.5 2.5L7.1 8.9" stroke="black" stroke-width="1.2" stroke-linecap="round"/></svg>"#;

/// A crossed circle: an error in the agent panel's thread, as Zed's
/// `x_circle`.
pub const X_CIRCLE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none"><circle cx="8" cy="8" r="5.9" stroke="black" stroke-width="1.2"/><path d="M6 6L10 10M10 6L6 10" stroke="black" stroke-width="1.2" stroke-linecap="round"/></svg>"#;

/// Three dots: a button for a menu of actions, after Zed's `ellipsis`.
pub const ELLIPSIS: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none"><circle cx="3.5" cy="8" r="1.1" fill="black"/><circle cx="8" cy="8" r="1.1" fill="black"/><circle cx="12.5" cy="8" r="1.1" fill="black"/></svg>"#;

pub const SPLIT:&[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none"><rect x="2.6" y="3.1" width="10.8" height="9.8" rx="1.4" stroke="black" stroke-width="1.2"/><path d="M8 3.1V12.9" stroke="black" stroke-width="1.2"/></svg>"#;

// The 🔬 page's row editing, which Zed has no icons for: Fluent UI System
// Icons' `table_insert_row_24_regular` (MIT), Hugeicons' `row-insert` (MIT)
// and Material Icons' `round-drag-handle` (Apache-2.0), from Iconify.

/// The button that turns row editing on and off.
pub const TABLE_INSERT_ROW: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path fill="black" d="M20.25 3H3.75a.75.75 0 0 0 0 1.5h16.5a.75.75 0 0 0 0-1.5M3 9.75A2.25 2.25 0 0 1 5.25 7.5h13.5A2.25 2.25 0 0 1 21 9.75v4.5a2.25 2.25 0 0 1-2.25 2.25H5.25A2.25 2.25 0 0 1 3 14.25zM5.25 9a.75.75 0 0 0-.75.75v4.5c0 .414.336.75.75.75H8.5V9zM14 15V9h-4v6zm1.5 0h3.25a.75.75 0 0 0 .75-.75v-4.5a.75.75 0 0 0-.75-.75H15.5zM3.75 19.5h16.5a.75.75 0 0 1 0 1.5H3.75a.75.75 0 0 1 0-1.5"/></svg>"#;

/// The button between two rows that inserts one there.
pub const ROW_INSERT: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><g fill="none" stroke="black" stroke-width="1.5"><path d="M7 6.5c0-1.404 0-2.107.337-2.611a2 2 0 0 1 .552-.552C8.393 3 9.096 3 10.5 3h8c1.404 0 2.107 0 2.611.337a2 2 0 0 1 .552.552C22 4.393 22 5.096 22 6.5s0 2.107-.337 2.611a2 2 0 0 1-.552.552C20.607 10 19.904 10 18.5 10h-8c-1.404 0-2.107 0-2.611-.337a2 2 0 0 1-.552-.552C7 8.607 7 7.904 7 6.5Zm0 11c0-1.404 0-2.107.337-2.611a2 2 0 0 1 .552-.552C8.393 14 9.096 14 10.5 14h8c1.404 0 2.107 0 2.611.337c.218.146.406.334.552.552c.337.504.337 1.207.337 2.611s0 2.107-.337 2.611a2 2 0 0 1-.552.552C20.607 21 19.904 21 18.5 21h-8c-1.404 0-2.107 0-2.611-.337a2 2 0 0 1-.552-.552C7 19.607 7 18.904 7 17.5Z"/><path stroke-linecap="round" stroke-linejoin="round" d="m2 9l1.533 1.586c.645.666.967 1 .967 1.414s-.322.748-.967 1.414L2 15"/></g></svg>"#;

/// A row's handle, to drag it up or down.
pub const DRAG_HANDLE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path fill="black" d="M19 9H5c-.55 0-1 .45-1 1s.45 1 1 1h14c.55 0 1-.45 1-1s-.45-1-1-1M5 15h14c.55 0 1-.45 1-1s-.45-1-1-1H5c-.55 0-1 .45-1 1s.45 1 1 1"/></svg>"#;

/// The button right of a 🔬 level's boxes, which opens the level's page to
/// add more or take some out: Andrés Raxón's `plus-minus` (MIT), from
/// Iconify.
pub const PLUS_MINUS: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path fill="none" stroke="black" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M10.5 6.62H2.72m18.55 10.53h-7.21M6.62 2.74v7.76m14.34-7.45L3.04 20.96"/></svg>"#;

// The Linux window controls, after Zed's `generic_*` icons.

#[cfg(target_os = "linux")]
pub const MINIMIZE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none"><path d="M4 8H12" stroke="black" stroke-width="1.2"/></svg>"#;

#[cfg(target_os = "linux")]
pub const MAXIMIZE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none"><path d="M11.5 4.5H4.5V11.5H11.5V4.5Z" stroke="black" stroke-width="1.2"/></svg>"#;

#[cfg(target_os = "linux")]
pub const RESTORE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none"><path d="M9.5 6.5H3.5V12.5H9.5V6.5Z" stroke="black" stroke-width="1.2"/><path d="M10 8.5H12.5V3.5H7.5V6" stroke="black" stroke-width="1.2"/></svg>"#;

#[cfg(target_os = "linux")]
pub const WINDOW_CLOSE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none"><path d="M11.5 4.5L4.5 11.5M4.5 4.5L11.5 11.5" stroke="black" stroke-width="1.2" stroke-linecap="square"/></svg>"#;
