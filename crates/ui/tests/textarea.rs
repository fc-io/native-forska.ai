//! A textarea that grows with its text, drawn only as the platform would
//! draw it: GPUI's tests draw a window as soon as it is invalidated, and
//! these run the frames views ask for, and nothing else.

// `gpui_kit::*` has a `test` attribute of its own.
use core::prelude::v1::test;

use gpui_kit::component::input::{Textarea, TextareaState};
use gpui_kit::*;
use ui::textarea;

/// A window 300 pixels wide holding a textarea of a text that wraps to
/// many rows, through [`textarea::auto_grow`] or not.
struct Page {
    text: Entity<TextareaState>,
    auto_grow: bool,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let textarea = if self.auto_grow {
            textarea::auto_grow(&self.text, |textarea| textarea).into_any_element()
        } else {
            Textarea::new(&self.text).into_any_element()
        };
        div()
            .w(px(300.))
            .child(div().debug_selector(|| "text".into()).child(textarea))
    }
}

/// The textarea's height once the window has opened and drawn the frames
/// asked for, and its line height.
fn opened(cx: &mut TestAppContext, auto_grow: bool) -> (Pixels, Pixels) {
    cx.update(gpui_kit::init);
    let window = cx.add_window(|window, cx| Page {
        text: cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(1, usize::MAX)
                .default_value("A word or two. ".repeat(100))
        }),
        auto_grow,
    });
    let page = window.root(cx).unwrap();
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    for _ in 0..8 {
        cx.run_until_parked();
        if cx.update(|window, cx| window.simulate_next_frame(cx)) == 0 {
            let height = cx.debug_bounds("text").expect("the textarea").size.height;
            let line_height = cx.read(|cx| page.read(cx).text.read(cx).line_height());
            return (height, line_height.expect("the textarea is laid out"));
        }
    }
    panic!("frames are asked for without end");
}

#[gpui_kit::test]
fn a_textarea_shows_its_whole_text_as_it_opens(cx: &mut TestAppContext) {
    let (height, line_height) = opened(cx, true);
    assert!(height > line_height * 20., "{height:?}");
}

/// What [`textarea::auto_grow`] is for: when this fails, gpui-kit draws a
/// textarea again once it has counted its rows, and it can go.
#[gpui_kit::test]
fn gpui_kits_textarea_shows_its_first_row_until_drawn_again(cx: &mut TestAppContext) {
    let (height, line_height) = opened(cx, false);
    assert!(height < line_height * 2., "{height:?}");
}
