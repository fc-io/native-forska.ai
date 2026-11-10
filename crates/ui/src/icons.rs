//! The few icons the shell draws: 16px SVGs in the style of Zed's, and
//! 24px ones from Iconify where Zed has none.

pub const CLOSE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none"><path d="M4.5 4.5L11.5 11.5M11.5 4.5L4.5 11.5" stroke="black" stroke-width="1.2" stroke-linecap="round"/></svg>"#;

pub const PLUS: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none"><path d="M8 3.5V12.5M3.5 8H12.5" stroke="black" stroke-width="1.2" stroke-linecap="round"/></svg>"#;

/// A push pin: a pinned tab's button, in place of its close button.
pub const PIN: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none"><rect x="5.6" y="3" width="4.8" height="1.8" rx="0.9" fill="black"/><path d="M6.7 4.5V7.1L5.1 8.8V10H10.9V8.8L9.3 7.1V4.5" fill="black" stroke="black" stroke-width="1.2" stroke-linejoin="round"/><path d="M8 10V13" stroke="black" stroke-width="1.2" stroke-linecap="round"/></svg>"#;

/// A check mark, Zed's `check`: a checked checkbox.
pub const CHECK: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none"><path d="M3.5 8.5L6.5 11.5L12.5 4.5" stroke="black" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/></svg>"#;

/// A dash, Zed's `dash`: a checkbox for several rows, some checked.
pub const DASH: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none"><path d="M4 8H12" stroke="black" stroke-width="1.6" stroke-linecap="round"/></svg>"#;

/// A calendar, Zed's `calendar`: the Filter analysis page's button that
/// picks the upload days.
pub const CALENDAR: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none"><rect x="2.6" y="3.4" width="10.8" height="10" rx="1.4" stroke="black" stroke-width="1.2"/><path d="M2.6 6.6H13.4" stroke="black" stroke-width="1.2"/><path d="M5.5 2.2V4.4M10.5 2.2V4.4" stroke="black" stroke-width="1.2" stroke-linecap="round"/></svg>"#;

/// A disclosure chevron, pointing right when closed and down when open.
pub const CHEVRON_RIGHT: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none"><path d="M6.5 4.5L10 8L6.5 11.5" stroke="black" stroke-width="1.2" stroke-linecap="round" stroke-linejoin="round"/></svg>"#;

pub const CHEVRON_DOWN: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none"><path d="M4.5 6.5L8 10L11.5 6.5" stroke="black" stroke-width="1.2" stroke-linecap="round" stroke-linejoin="round"/></svg>"#;

/// A select's chevrons, one up and one down, as on Zed's and macOS's
/// pop-up buttons.
pub const CHEVRON_UP_DOWN: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none"><path d="M5 6L8 3L11 6M5 10L8 13L11 10" stroke="black" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/></svg>"#;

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

/// Three lines: the title bar's button for the app's menus on Linux and
/// Windows, after Zed's `menu`.
pub const MENU: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none"><path d="M3 4.5H13M3 8H13M3 11.5H13" stroke="black" stroke-width="1.2" stroke-linecap="round"/></svg>"#;

/// An eye, Zed's `eye`: an Analysis or transformation box's button that shows the
/// analysis.
pub const EYE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none"><path d="M2.0375 8.2088C1.9875 8.07409 1.9875 7.92592 2.0375 7.79122C2.5245 6.61039 3.35114 5.60076 4.41264 4.89031C5.47414 4.17986 6.72268 3.8006 7.99999 3.8006C9.2773 3.8006 10.5258 4.17986 11.5873 4.89031C12.6488 5.60076 13.4755 6.61039 13.9625 7.79122C14.0125 7.92592 14.0125 8.07409 13.9625 8.2088C13.4755 9.38962 12.6488 10.3993 11.5873 11.1097C10.5258 11.8202 9.2773 12.1994 7.99999 12.1994C6.72268 12.1994 5.47414 11.8202 4.41264 11.1097C3.35114 10.3993 2.5245 9.38962 2.0375 8.2088Z" stroke="black" stroke-width="1.2" stroke-linecap="round" stroke-linejoin="round"/><path d="M8.0001 9.79988C8.99416 9.79988 9.80001 8.99404 9.80001 7.99998C9.80001 7.00592 8.99416 6.20007 8.0001 6.20007C7.00604 6.20007 6.2002 7.00592 6.2002 7.99998C6.2002 8.99404 7.00604 9.79988 8.0001 9.79988Z" stroke="black" stroke-width="1.2" stroke-linecap="round" stroke-linejoin="round"/></svg>"#;

/// A cog wheel, Zed's `settings`: an Analysis or transformation box's button that opens
/// its settings.
pub const SETTINGS: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none"><path d="M8.13418 2H7.86581C7.54229 2 7.23202 2.12643 7.00326 2.35148C6.7745 2.57652 6.64597 2.88174 6.64597 3.2V3.308C6.64576 3.51843 6.58929 3.72512 6.48224 3.9073C6.37518 4.08949 6.22132 4.24078 6.03605 4.346L5.77379 4.496C5.58836 4.60132 5.378 4.65677 5.16387 4.65677C4.94974 4.65677 4.73939 4.60132 4.55395 4.496L4.46246 4.44799C4.18255 4.28915 3.85 4.24606 3.53783 4.32819C3.22565 4.4103 2.95935 4.61092 2.79738 4.886L2.6632 5.11399C2.50174 5.38936 2.45793 5.7165 2.5414 6.02359C2.62488 6.33069 2.82881 6.59266 3.10844 6.75199L3.19993 6.81199C3.38429 6.9167 3.53759 7.06704 3.64459 7.24809C3.75159 7.42914 3.80857 7.63457 3.80985 7.84399V8.14999C3.8107 8.36144 3.75475 8.56937 3.64764 8.7527C3.54054 8.93602 3.38609 9.08826 3.19993 9.19399L3.10844 9.24799C2.82881 9.40732 2.62488 9.66929 2.5414 9.97638C2.45793 10.2835 2.50174 10.6106 2.6632 10.886L2.79738 11.114C2.95935 11.3891 3.22565 11.5897 3.53783 11.6718C3.85 11.7539 4.18255 11.7109 4.46246 11.552L4.55395 11.5039C4.73939 11.3986 4.94974 11.3432 5.16387 11.3432C5.378 11.3432 5.58836 11.3986 5.77379 11.5039L6.03605 11.654C6.22132 11.7592 6.37518 11.9105 6.48224 12.0927C6.58929 12.2749 6.64576 12.4815 6.64597 12.6919V12.7999C6.64597 13.1183 6.7745 13.4235 7.00326 13.6486C7.23202 13.8735 7.54229 14 7.86581 14H8.13418C8.4577 14 8.76797 13.8735 8.99674 13.6486C9.22551 13.4235 9.35402 13.1183 9.35402 12.7999V12.6919C9.35424 12.4815 9.4107 12.2749 9.51776 12.0927C9.62481 11.9105 9.77869 11.7592 9.96397 11.654L10.2262 11.5039C10.4116 11.3986 10.622 11.3432 10.8361 11.3432C11.0503 11.3432 11.2606 11.3986 11.4461 11.5039L11.5376 11.552C11.8174 11.7109 12.15 11.7539 12.4621 11.6718C12.7744 11.5897 13.0406 11.3891 13.2026 11.114L13.3368 10.88C13.4982 10.6047 13.5421 10.2775 13.4586 9.97035C13.3751 9.66329 13.1712 9.40131 12.8916 9.24199L12.8001 9.19399C12.6139 9.08826 12.4595 8.93602 12.3524 8.7527C12.2452 8.56937 12.1893 8.36144 12.1901 8.14999V7.84999C12.1893 7.63854 12.2452 7.43062 12.3524 7.24729C12.4595 7.06396 12.6139 6.91172 12.8001 6.80599L12.8916 6.75199C13.1712 6.59266 13.3751 6.33069 13.4586 6.02359C13.5421 5.7165 13.4982 5.38936 13.3368 5.11399L13.2026 4.886C13.0406 4.61092 12.7744 4.4103 12.4621 4.32819C12.15 4.24606 11.8174 4.28915 11.5376 4.44799L11.4461 4.496C11.2606 4.60132 11.0503 4.65677 10.8361 4.65677C10.622 4.65677 10.4116 4.60132 10.2262 4.496L9.96397 4.346C9.77869 4.24078 9.62481 4.08949 9.51776 3.9073C9.4107 3.72512 9.35424 3.51843 9.35402 3.308V3.2C9.35402 2.88174 9.22551 2.57652 8.99674 2.35148C8.76797 2.12643 8.4577 2 8.13418 2Z" stroke="black" stroke-width="1.2" stroke-linecap="round" stroke-linejoin="round"/><path d="M8 10C9.10457 10 10 9.10457 10 8C10 6.89543 9.10457 6 8 6C6.89543 6 6 6.89543 6 8C6 9.10457 6.89543 10 8 10Z" fill="black"/></svg>"#;

/// Two sliders, Zed's `filter`: the Filter on the Analysis or transformation page.
pub const FILTER: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none"><path d="M2 5H4" stroke="black" stroke-width="1.2" stroke-linecap="round"/><path d="M8 5H14" stroke="black" stroke-width="1.2" stroke-linecap="round"/><path d="M12 11H14" stroke="black" stroke-width="1.2" stroke-linecap="round"/><path d="M2 11H8" stroke="black" stroke-width="1.2" stroke-linecap="round"/><path d="M6 7C7.10457 7 8 6.10457 8 5C8 3.89543 7.10457 3 6 3C4.89543 3 4 3.89543 4 5C4 6.10457 4.89543 7 6 7Z" stroke="black" stroke-width="1.2" stroke-linecap="round"/><path d="M10 13C11.1046 13 12 12.1046 12 11C12 9.89543 11.1046 9 10 9C8.89543 9 8 9.89543 8 11C8 12.1046 8.89543 13 10 13Z" stroke="black" stroke-width="1.2" stroke-linecap="round"/></svg>"#;

/// Two sheets, one over the other, after Zed's `copy`: Deduplicate on the
/// Analysis or transformation page.
pub const COPIES: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none"><rect x="5.6" y="5.6" width="7.4" height="7.4" rx="1.2" stroke="black" stroke-width="1.2"/><path d="M3 10.4V4.2C3 3.537 3.537 3 4.2 3H10.4" stroke="black" stroke-width="1.2" stroke-linecap="round"/></svg>"#;

/// A number sign, after Zed's `hash`: Count records on the Analysis or transformation
/// page.
pub const HASH: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none"><path d="M6.6 3L5.4 13M10.6 3L9.4 13M3.5 6.2H13M3 9.8H12.5" stroke="black" stroke-width="1.2" stroke-linecap="round"/></svg>"#;

/// Two arrows, one each way, after Lucide's `arrow-left-right`: Compare on
/// the Analysis or transformation page.
pub const COMPARE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none"><path d="M3 5.5H12.5M10 3L12.5 5.5L10 8" stroke="black" stroke-width="1.2" stroke-linecap="round" stroke-linejoin="round"/><path d="M13 10.5H3.5M6 8L3.5 10.5L6 13" stroke="black" stroke-width="1.2" stroke-linecap="round" stroke-linejoin="round"/></svg>"#;

/// An identity card, after Lucide's `id-card`: finding duplicates by
/// their identifiers, on Deduplicate's settings page.
pub const ID_CARD: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M16 10h2"/><path d="M16 14h2"/><path d="M6.17 15a3 3 0 0 1 5.66 0"/><circle cx="9" cy="11" r="2"/><rect x="2" y="5" width="20" height="14" rx="2"/></svg>"#;
/// Lines of text, after Lucide's `text`: finding duplicates by title and
/// abstract, on Deduplicate's settings page.
pub const TEXT: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M17 6.1H3"/><path d="M21 12.1H3"/><path d="M15.1 18H3"/></svg>"#;
/// Sparkles, after Lucide's `sparkles`: finding duplicates by an LLM, on
/// Deduplicate's settings page.
pub const SPARKLES: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M9.937 15.5A2 2 0 0 0 8.5 14.063l-6.135-1.582a.5.5 0 0 1 0-.962L8.5 9.936A2 2 0 0 0 9.937 8.5l1.582-6.135a.5.5 0 0 1 .963 0L14.063 8.5A2 2 0 0 0 15.5 9.937l6.135 1.581a.5.5 0 0 1 0 .964L15.5 14.063a2 2 0 0 0-1.437 1.437l-1.582 6.135a.5.5 0 0 1-.963 0z"/><path d="M20 3v4"/><path d="M22 5h-4"/><path d="M4 17v2"/><path d="M5 18H3"/></svg>"#;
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

/// Two people, after Lucide's `users`: a human screening, on the Human
/// classification page.
pub const USERS: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2"/><circle cx="9" cy="7" r="4"/><path d="M22 21v-2a4 4 0 0 0-3-3.87"/><path d="M16 3.13a4 4 0 0 1 0 7.75"/></svg>"#;

/// A pair of scales, after Lucide's `scale`: a conflict resolution, on the
/// Human classification page.
pub const SCALE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="m16 16 3-8 3 8c-.87.65-1.92 1-3 1s-2.13-.35-3-1Z"/><path d="m2 16 3-8 3 8c-.87.65-1.92 1-3 1s-2.13-.35-3-1Z"/><path d="M7 21h10"/><path d="M12 3v18"/><path d="M3 7h2c2 0 5-1 7-2 2 1 5 2 7 2h2"/></svg>"#;
