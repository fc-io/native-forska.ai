//! Opens a workspace with the agent panel, the 🔬 tab, and the tabs the
//! last launch had open, or on the first launch a Markdown file in an
//! editor tab. Files whose journal holds edits they don't open too, and
//! write themselves. The database is in the app data directory
//! (`FORSKA_DATA_DIR` overrides it). `FORSKA_WORKSPACE_DEMO=placeholders`
//! opens five placeholder tabs after the 🔬 one, and a placeholder panel,
//! instead, and no session: the layout the shell's end-to-end tests drive.
//! The agent panel asks the Claude Code CLI; `FORSKA_AGENT_BACKEND=scripted`
//! makes it answer from a script instead.

// Release builds on Windows are GUI apps without a console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(feature = "screenshot")]
mod screenshot;

use std::path::PathBuf;

use agent::{AgentPanel, ScriptedBackend, backend::demo_reply, set_backend};
use db::Db;
use editor::{Buffer, Editor};
use gpui_kit::*;
use project::tree::TreeItem;
use workspace::{
    Workspace,
    app_actions::Quit,
    placeholder::{PlaceholderItem, PlaceholderPanel},
};

/// The Markdown file the demo opens.
const WELCOME: &str = include_str!("../assets/demo/Welcome.md");

fn main() {
    gpui_kit::application().run(|cx| {
        gpui_kit::init(cx);
        open_database(cx);
        forska::init(cx);
        cx.on_action(|_: &Quit, cx| workspace::quit(cx));
        // A quit the app didn't start, as from the Dock, still commits
        // what the database has queued, within GPUI's shutdown time.
        cx.on_app_quit(|cx| {
            let db = Db::global(cx);
            async move {
                if let Some(db) = db {
                    db.flush(std::time::Duration::from_millis(150));
                }
            }
        })
        .detach();
        cx.set_menus(forska::app_menus());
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
                title: Some(forska::APP_NAME.into()),
                appears_transparent: true,
                traffic_light_position: Some(point(px(9.), px(9.))),
            }),
            app_owns_titlebar_drag: true,
            window_decorations: Some(window_decorations()),
            // Linux desktops match the window to the packaged
            // forska.desktop by it (WM_CLASS, Wayland app id).
            app_id: Some(env!("CARGO_BIN_NAME").into()),
            ..Default::default()
        };
        let placeholders = std::env::var("FORSKA_WORKSPACE_DEMO").as_deref() == Ok("placeholders");
        let session = if placeholders {
            None
        } else {
            Workspace::saved_session(cx)
        };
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
                    // The first launch opens the welcome file; later ones
                    // bring back the tabs the last one had open.
                    if session.is_none() {
                        let (text, path) = welcome_file();
                        let welcome = cx.new(|cx| Buffer::new(&text, Some(path), cx));
                        let editor = cx.new(|cx| Editor::new(welcome, window, cx));
                        workspace.add_item_to_active_pane(Box::new(editor), false, window, cx);
                    }
                    workspace.add_item_to_active_pane(tree(cx), false, window, cx);
                    let weak = workspace.weak_handle();
                    let panel = cx.new(|cx| AgentPanel::new(weak, window, cx));
                    workspace.add_panel(panel, window, cx);
                    let restore = workspace.restore_session(session, window, cx);
                    cx.spawn_in(window, async move |workspace, cx| {
                        restore.await;
                        let unwritten = workspace.update_in(cx, |workspace, window, cx| {
                            editor::open_unwritten(workspace, window, cx)
                        });
                        if let Ok(unwritten) = unwritten {
                            unwritten.await;
                        }
                        workspace
                            .update(cx, |workspace, cx| editor::collect_garbage(workspace, cx))
                            .ok();
                    })
                    .detach();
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

/// Opens the app's database and makes it the global one. Without it the
/// app still runs, writing files but keeping no journal or session.
fn open_database(cx: &mut App) {
    let Some(dir) = db::data_dir() else {
        eprintln!("forska: no app data directory, so no journal");
        return;
    };
    match Db::open(&dir.join(db::FILE_NAME)) {
        Ok(db) => db.set_global(cx),
        Err(err) => eprintln!(
            "forska: couldn't open the database in {}: {err}",
            dir.display()
        ),
    }
}

/// `Welcome.md` in a directory of its own under the temporary directory, or
/// under `FORSKA_DATA_DIR` when that is set, and its text: whatever was
/// written there, or else the sample. The sample is written there the first
/// time, and again when a build brings a new one, unless the file was
/// edited since: `.sample` beside it records the sample it was written from.
fn welcome_file() -> (String, PathBuf) {
    let dir = match std::env::var_os("FORSKA_DATA_DIR").filter(|dir| !dir.is_empty()) {
        Some(dir) => PathBuf::from(dir).join("demo"),
        None => std::env::temp_dir().join("forska-demo"),
    };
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
