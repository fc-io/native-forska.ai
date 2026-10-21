//! Opens a workspace with the agent panel, the 🔬 tab, and a Markdown file
//! in an editor tab. `FORSKA_WORKSPACE_DEMO=placeholders` opens five
//! placeholder tabs after the 🔬 one, and a placeholder panel, instead: the
//! layout the shell's end-to-end tests drive. The agent panel asks the
//! Claude Code CLI; `FORSKA_AGENT_BACKEND=scripted` makes it answer from a
//! script instead.

// Release builds on Windows are GUI apps without a console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(feature = "screenshot")]
mod screenshot;

use std::path::PathBuf;

use forska_workspace::{
    Workspace,
    agent::{AgentPanel, ScriptedBackend, backend::demo_reply, set_backend},
    app_actions::Quit,
    editor::{Buffer, Editor},
    placeholder::{PlaceholderItem, PlaceholderPanel},
    tree::TreeItem,
};
use gpui_kit::*;

/// The Markdown file the demo opens.
const WELCOME: &str = include_str!("../assets/demo/Welcome.md");

fn main() {
    gpui_kit::application().run(|cx| {
        gpui_kit::init(cx);
        forska_workspace::init(cx);
        cx.on_action(|_: &Quit, cx| forska_workspace::quit(cx));
        cx.set_menus(forska_workspace::app_menus());
        if std::env::var("FORSKA_AGENT_BACKEND").as_deref() == Ok("scripted") {
            set_backend(ScriptedBackend::new(demo_reply), cx);
        }
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();

        let options = WindowOptions {
            window_bounds: Some(WindowBounds::centered(size(px(1280.), px(800.)), cx)),
            titlebar: Some(TitlebarOptions {
                title: Some(forska_workspace::APP_NAME.into()),
                appears_transparent: true,
                traffic_light_position: Some(point(px(9.), px(9.))),
            }),
            app_owns_titlebar_drag: true,
            window_decorations: Some(window_decorations()),
            // Linux desktops match the window to the packaged
            // forska-workspace.desktop by it (WM_CLASS, Wayland app id).
            app_id: Some(env!("CARGO_BIN_NAME").into()),
            ..Default::default()
        };
        let placeholders = std::env::var("FORSKA_WORKSPACE_DEMO").as_deref() == Ok("placeholders");
        let (_window, _) = gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| {
                let mut workspace = Workspace::new(window, cx);
                // The 🔬 tab is permanent, so it goes first whenever it is
                // added: before the placeholders, which the end-to-end tests
                // expect to open on the last of; after the editor, so the
                // demo opens on it.
                let tree = |cx: &mut Context<Workspace>| Box::new(cx.new(TreeItem::new));
                if placeholders {
                    workspace.add_item_to_active_pane(tree(cx), false, window, cx);
                    workspace.set_new_item(|_, cx| Box::new(cx.new(PlaceholderItem::untitled)));
                    for _ in 0..5 {
                        let item = cx.new(PlaceholderItem::untitled);
                        workspace.add_item_to_active_pane(Box::new(item), false, window, cx);
                    }
                    // The end-to-end tests' dock is the placeholder's
                    // width, Zed's project panel's.
                    workspace.add_panel(cx.new(PlaceholderPanel::new), window, cx);
                } else {
                    workspace.set_new_item(|window, cx| {
                        Box::new(cx.new(|cx| Editor::untitled(window, cx)))
                    });
                    let (text, path) = welcome_file();
                    let welcome = cx.new(|cx| Buffer::new(&text, Some(path), cx));
                    let editor = cx.new(|cx| Editor::new(welcome, window, cx));
                    workspace.add_item_to_active_pane(Box::new(editor), false, window, cx);
                    workspace.add_item_to_active_pane(tree(cx), false, window, cx);
                    let weak = workspace.weak_handle();
                    let panel = cx.new(|cx| AgentPanel::new(weak, window, cx));
                    workspace.add_panel(panel, window, cx);
                }
                // Zed opens with the panel showing and the active item focused.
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

/// `Welcome.md` in a directory of its own under the temporary directory, and
/// its text: whatever was saved, or else the sample. The sample is written
/// there the first time, and again when a build brings a new one, unless the
/// file was saved over since: `.sample` beside it records the sample it was
/// written from.
fn welcome_file() -> (String, PathBuf) {
    let dir = std::env::temp_dir().join("forska-demo");
    let path = dir.join("Welcome.md");
    let sample = dir.join(".sample");
    let read = |path: &PathBuf| std::fs::read_to_string(path).ok();
    match read(&path) {
        Some(text) if text != WELCOME && read(&sample).as_ref() != Some(&text) => (text, path),
        _ => {
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::fs::write(&path, WELCOME);
            let _ = std::fs::write(&sample, WELCOME);
            (WELCOME.to_string(), path)
        }
    }
}

/// Like Zed, ask Linux for client-side decorations: the title bar draws the
/// window controls and gpui-component the frame. Where the compositor can't
/// (X11 without one) or won't, the window manager decorates and the title
/// bar leaves its controls out. `FORSKA_WINDOW_DECORATIONS=server` asks for
/// the window manager's, like `ZED_WINDOW_DECORATIONS`. Other platforms
/// ignore it.
fn window_decorations() -> WindowDecorations {
    match std::env::var("FORSKA_WINDOW_DECORATIONS").as_deref() {
        Ok("server") => WindowDecorations::Server,
        _ => WindowDecorations::Client,
    }
}
