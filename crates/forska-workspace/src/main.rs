//! Opens a workspace with five placeholder tabs and a placeholder panel.

// Release builds on Windows are GUI apps without a console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(feature = "screenshot")]
mod screenshot;

use forska_workspace::{
    Workspace,
    placeholder::{PlaceholderItem, PlaceholderPanel},
};
use gpui_kit::*;

actions!(forska_workspace_app, [Quit]);

fn main() {
    gpui_kit::application().run(|cx| {
        gpui_kit::init(cx);
        forska_workspace::init(cx);
        cx.bind_keys([KeyBinding::new("cmd-q", Quit, None)]);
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
            window_bounds: Some(WindowBounds::centered(size(px(1280.), px(800.)), cx)),
            titlebar: Some(TitlebarOptions {
                title: Some("Forska".into()),
                appears_transparent: true,
                traffic_light_position: Some(point(px(9.), px(9.))),
            }),
            app_owns_titlebar_drag: true,
            ..Default::default()
        };
        let (_window, _) = gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| {
                let mut workspace = Workspace::new(window, cx);
                workspace.set_new_item(|_, cx| Box::new(cx.new(PlaceholderItem::untitled)));
                for _ in 0..5 {
                    let item = cx.new(PlaceholderItem::untitled);
                    workspace.add_item_to_active_pane(Box::new(item), false, window, cx);
                }
                workspace.add_panel(cx.new(PlaceholderPanel::new), window, cx);
                // Zed opens with the panel showing and the editor focused.
                workspace.set_left_dock_open(true, window, cx);
                workspace.focus_active_pane(window, cx);
                workspace
            })
        })
        .expect("failed to open the workspace window");
        #[cfg(feature = "screenshot")]
        screenshot::run_script(_window, cx);
        cx.activate(true);
    });
}
