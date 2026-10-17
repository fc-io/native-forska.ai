//! The few icons the shell draws, as 16px SVGs in the style of Zed's.

pub const CLOSE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none"><path d="M4.5 4.5L11.5 11.5M11.5 4.5L4.5 11.5" stroke="black" stroke-width="1.2" stroke-linecap="round"/></svg>"#;

pub const PLUS: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none"><path d="M8 3.5V12.5M3.5 8H12.5" stroke="black" stroke-width="1.2" stroke-linecap="round"/></svg>"#;

/// A push pin: a pinned tab's button, in place of its close button.
pub const PIN: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none"><rect x="5.6" y="3" width="4.8" height="1.8" rx="0.9" fill="black"/><path d="M6.7 4.5V7.1L5.1 8.8V10H10.9V8.8L9.3 7.1V4.5" fill="black" stroke="black" stroke-width="1.2" stroke-linejoin="round"/><path d="M8 10V13" stroke="black" stroke-width="1.2" stroke-linecap="round"/></svg>"#;

/// A disclosure chevron, pointing right when closed and down when open.
pub const CHEVRON_RIGHT: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none"><path d="M6.5 4.5L10 8L6.5 11.5" stroke="black" stroke-width="1.2" stroke-linecap="round" stroke-linejoin="round"/></svg>"#;

pub const CHEVRON_DOWN: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none"><path d="M4.5 6.5L8 10L11.5 6.5" stroke="black" stroke-width="1.2" stroke-linecap="round" stroke-linejoin="round"/></svg>"#;

pub const SPLIT: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none"><rect x="2.6" y="3.1" width="10.8" height="9.8" rx="1.4" stroke="black" stroke-width="1.2"/><path d="M8 3.1V12.9" stroke="black" stroke-width="1.2"/></svg>"#;

// The Linux window controls, after Zed's `generic_*` icons.

#[cfg(target_os = "linux")]
pub const MINIMIZE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none"><path d="M4 8H12" stroke="black" stroke-width="1.2"/></svg>"#;

#[cfg(target_os = "linux")]
pub const MAXIMIZE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none"><path d="M11.5 4.5H4.5V11.5H11.5V4.5Z" stroke="black" stroke-width="1.2"/></svg>"#;

#[cfg(target_os = "linux")]
pub const RESTORE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none"><path d="M9.5 6.5H3.5V12.5H9.5V6.5Z" stroke="black" stroke-width="1.2"/><path d="M10 8.5H12.5V3.5H7.5V6" stroke="black" stroke-width="1.2"/></svg>"#;

#[cfg(target_os = "linux")]
pub const WINDOW_CLOSE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none"><path d="M11.5 4.5L4.5 11.5M4.5 4.5L11.5 11.5" stroke="black" stroke-width="1.2" stroke-linecap="square"/></svg>"#;
