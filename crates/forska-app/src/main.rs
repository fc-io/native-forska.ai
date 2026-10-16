// Release builds on Windows are GUI apps without a console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod articles_table;
mod detail;
mod format;
mod review_screen;
mod richtext;
#[cfg(feature = "screenshot")]
mod screenshot;

use std::time::Instant;

use gpui_kit::*;

use crate::review_screen::ReviewScreen;

actions!(
    forska,
    [
        Quit,
        NextArticle,
        PrevArticle,
        ToggleArticleTab,
        NextJudgment,
        PrevJudgment,
        NextQuote,
        FocusSearch,
        ReloadList
    ]
);

fn main() {
    let started = Instant::now();
    gpui_kit::application().run(move |cx| {
        gpui_kit::init(cx);
        cx.bind_keys([
            // `secondary` is cmd on macOS and ctrl elsewhere.
            KeyBinding::new("secondary-q", Quit, None),
            KeyBinding::new("secondary-f", FocusSearch, Some("ReviewScreen")),
            KeyBinding::new("secondary-r", ReloadList, Some("ReviewScreen")),
            // Plain letters only inside the list and detail panels, so they
            // still type into the search box.
            KeyBinding::new("j", NextArticle, Some("ArticleList")),
            KeyBinding::new("k", PrevArticle, Some("ArticleList")),
            KeyBinding::new("t", ToggleArticleTab, Some("ArticleList")),
            KeyBinding::new("]", NextJudgment, Some("ArticleList")),
            KeyBinding::new("[", PrevJudgment, Some("ArticleList")),
            KeyBinding::new("q", NextQuote, Some("ArticleList")),
            KeyBinding::new("/", FocusSearch, Some("ArticleList")),
        ]);
        cx.on_action(|_: &Quit, cx| cx.quit());
        cx.set_menus(vec![Menu {
            name: "Forska".into(),
            items: vec![MenuItem::action("Quit Forska", Quit)],
            disabled: false,
        }]);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();

        let options = WindowOptions {
            window_bounds: Some(WindowBounds::centered(size(px(1480.), px(920.)), cx)),
            titlebar: Some(TitlebarOptions {
                title: Some("Forska — Project Review".into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        let (_window, _) = gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| ReviewScreen::new(started, window, cx))
        })
        .expect("failed to open the review window");
        #[cfg(feature = "screenshot")]
        screenshot::run_script(_window, cx);
        cx.activate(true);
    });
}
