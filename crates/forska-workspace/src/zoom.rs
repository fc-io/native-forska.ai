//! Zoom, after Zed's buffer and agent font sizes: what Zoom In, Zoom Out,
//! Reset Zoom and Reset All Zoom change (`zed::IncreaseBufferFontSize`,
//! `DecreaseBufferFontSize`, `ResetBufferFontSize` and `ResetAllZoom`, with
//! `persist: false`).
//!
//! As in Zed, the sizes are adjusted for the session only, a pixel a step,
//! and kept between 6 and 100 pixels (Zed's `clamp_font_size`). The buffer
//! font size is global, as Zed's is: every page zooms together. The agent
//! panel has sizes of its own, its UI and buffer font sizes, which zoom
//! together, while it has the focus. Nothing is saved yet, so there is no
//! `persist` to ask for.

use gpui_kit::*;

use crate::theme;

/// The smallest and largest a zoomed font size gets: Zed's
/// `clamp_font_size`.
pub const MIN_FONT_SIZE: Pixels = px(6.);
pub const MAX_FONT_SIZE: Pixels = px(100.);
/// How much a font size changes with each step in or out, as in Zed.
pub const ZOOM_STEP: Pixels = px(1.);
/// Zed's `agent_ui_font_size` default, the UI font size, and its
/// `agent_buffer_font_size` default, which the agent panel's messages and
/// composer use.
pub const AGENT_UI_FONT_SIZE: Pixels = theme::UI_FONT_SIZE;
pub const AGENT_BUFFER_FONT_SIZE: Pixels = px(12.);

/// Keeps a font size between [`MIN_FONT_SIZE`] and [`MAX_FONT_SIZE`].
pub fn clamp_font_size(size: Pixels) -> Pixels {
    size.clamp(MIN_FONT_SIZE, MAX_FONT_SIZE)
}

/// The session's zoom: the font sizes as zoomed, each unset until it is
/// first adjusted, as Zed's `BufferFontSize`, `AgentUiFontSize` and
/// `AgentBufferFontSize` globals are.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Zoom {
    buffer: Option<Pixels>,
    agent_ui: Option<Pixels>,
    agent_buffer: Option<Pixels>,
}

impl Global for Zoom {}

impl Zoom {
    /// The buffer font size the editors use: [`theme::BUFFER_FONT_SIZE`],
    /// as zoomed.
    pub fn buffer_font_size(&self) -> Pixels {
        self.buffer.unwrap_or(theme::BUFFER_FONT_SIZE)
    }

    /// The rem size the pages are drawn at: the UI font size, zoomed as
    /// much as the buffer font size is, so that a page's text keeps to the
    /// editor's.
    pub fn page_rem_size(&self) -> Pixels {
        theme::UI_FONT_SIZE * (self.buffer_font_size() / theme::BUFFER_FONT_SIZE)
    }

    /// The agent panel's UI font size, its rem size, as zoomed.
    pub fn agent_ui_font_size(&self) -> Pixels {
        self.agent_ui.unwrap_or(AGENT_UI_FONT_SIZE)
    }

    /// The agent panel's buffer font size, as zoomed.
    pub fn agent_buffer_font_size(&self) -> Pixels {
        self.agent_buffer.unwrap_or(AGENT_BUFFER_FONT_SIZE)
    }

    /// Sets the buffer font size to what `f` makes of it, clamped: Zed's
    /// `adjust_buffer_font_size`.
    pub fn adjust_buffer_font_size(&mut self, f: impl FnOnce(Pixels) -> Pixels) {
        self.buffer = Some(clamp_font_size(f(self.buffer_font_size())));
    }

    /// Zed's `reset_buffer_font_size`.
    pub fn reset_buffer_font_size(&mut self) {
        self.buffer = None;
    }

    /// Changes both of the agent panel's font sizes by `delta`, each
    /// clamped, as the agent panel's own Zoom In and Zoom Out do in Zed.
    pub fn adjust_agent_font_sizes(&mut self, delta: Pixels) {
        self.agent_ui = Some(clamp_font_size(self.agent_ui_font_size() + delta));
        self.agent_buffer = Some(clamp_font_size(self.agent_buffer_font_size() + delta));
    }

    /// Zed's `reset_agent_ui_font_size` and `reset_agent_buffer_font_size`.
    pub fn reset_agent_font_sizes(&mut self) {
        self.agent_ui = None;
        self.agent_buffer = None;
    }

    /// Reset All Zoom: every font size back to its default.
    pub fn reset_all(&mut self) {
        *self = Self::default();
    }
}

/// The session's zoom.
pub fn zoom(cx: &App) -> Zoom {
    cx.try_global::<Zoom>().copied().unwrap_or_default()
}

/// Changes the session's zoom with `f` and, if that changed it, draws every
/// window again at the new sizes, as Zed does.
pub fn update_zoom(cx: &mut App, f: impl FnOnce(&mut Zoom)) {
    let old = zoom(cx);
    let mut new = old;
    f(&mut new);
    if new != old {
        cx.set_global(new);
        cx.refresh_windows();
    }
}

#[cfg(test)]
mod tests {
    // `gpui_kit::*` has a `test` attribute of its own.
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn zooming_steps_a_pixel_at_a_time_and_scales_the_pages() {
        let mut zoom = Zoom::default();
        assert_eq!(zoom.buffer_font_size(), theme::BUFFER_FONT_SIZE);
        assert_eq!(zoom.page_rem_size(), theme::UI_FONT_SIZE);
        zoom.adjust_buffer_font_size(|size| size + ZOOM_STEP);
        assert_eq!(zoom.buffer_font_size(), px(16.));
        assert_eq!(zoom.page_rem_size(), theme::UI_FONT_SIZE * (16. / 15.));
        zoom.adjust_buffer_font_size(|size| size - ZOOM_STEP * 2.);
        assert_eq!(zoom.buffer_font_size(), px(14.));
        // The agent panel's sizes are its own.
        assert_eq!(zoom.agent_ui_font_size(), AGENT_UI_FONT_SIZE);
        assert_eq!(zoom.agent_buffer_font_size(), AGENT_BUFFER_FONT_SIZE);
    }

    #[test]
    fn font_sizes_stay_between_6_and_100_pixels() {
        let mut zoom = Zoom::default();
        for _ in 0..200 {
            zoom.adjust_buffer_font_size(|size| size + ZOOM_STEP);
            zoom.adjust_agent_font_sizes(ZOOM_STEP);
        }
        assert_eq!(zoom.buffer_font_size(), MAX_FONT_SIZE);
        assert_eq!(zoom.agent_ui_font_size(), MAX_FONT_SIZE);
        assert_eq!(zoom.agent_buffer_font_size(), MAX_FONT_SIZE);
        for _ in 0..200 {
            zoom.adjust_buffer_font_size(|size| size - ZOOM_STEP);
            zoom.adjust_agent_font_sizes(-ZOOM_STEP);
        }
        assert_eq!(zoom.buffer_font_size(), MIN_FONT_SIZE);
        assert_eq!(zoom.agent_ui_font_size(), MIN_FONT_SIZE);
        assert_eq!(zoom.agent_buffer_font_size(), MIN_FONT_SIZE);
    }

    #[test]
    fn the_agent_font_sizes_zoom_together_until_each_is_clamped() {
        let mut zoom = Zoom::default();
        zoom.adjust_agent_font_sizes(ZOOM_STEP * 2.);
        assert_eq!(zoom.agent_ui_font_size(), px(18.));
        assert_eq!(zoom.agent_buffer_font_size(), px(14.));
        for _ in 0..10 {
            zoom.adjust_agent_font_sizes(-ZOOM_STEP);
        }
        // The buffer size stops at the least; the UI size goes on down.
        assert_eq!(zoom.agent_ui_font_size(), px(8.));
        assert_eq!(zoom.agent_buffer_font_size(), MIN_FONT_SIZE);
        // The pages' size is untouched.
        assert_eq!(zoom.buffer_font_size(), theme::BUFFER_FONT_SIZE);
    }

    #[test]
    fn resets_put_back_the_defaults() {
        let mut zoom = Zoom::default();
        zoom.adjust_buffer_font_size(|size| size + ZOOM_STEP * 3.);
        zoom.adjust_agent_font_sizes(ZOOM_STEP * 3.);
        zoom.reset_buffer_font_size();
        assert_eq!(zoom.buffer_font_size(), theme::BUFFER_FONT_SIZE);
        assert_eq!(zoom.agent_ui_font_size(), px(19.));
        zoom.adjust_buffer_font_size(|size| size + ZOOM_STEP);
        zoom.reset_agent_font_sizes();
        assert_eq!(zoom.agent_ui_font_size(), AGENT_UI_FONT_SIZE);
        assert_eq!(zoom.agent_buffer_font_size(), AGENT_BUFFER_FONT_SIZE);
        assert_eq!(zoom.buffer_font_size(), px(16.));
        zoom.adjust_agent_font_sizes(ZOOM_STEP);
        zoom.reset_all();
        assert_eq!(zoom, Zoom::default());
    }
}
