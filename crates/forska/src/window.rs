//! The app's windows: the one a launch opens, and one for each project file
//! open (see [`crate::projects`]). Each is a workspace, its title bar drawn
//! by the app, with the agent panel in its left dock, open, the 🔬 tab
//! pinned first and the active item focused; new tabs are untitled
//! editors.
//!
//! The launch window's 🔬 tab is a project of its own, kept in memory
//! only. The window brings back the tabs the last launch had open, or on
//! the first launch opens a Markdown file in an editor tab. Files whose
//! journal holds edits they don't open too, and write themselves.
//! `FORSKA_WORKSPACE_DEMO=placeholders` opens five placeholder tabs after
//! the 🔬 one, and a placeholder panel, instead, and no session: the layout
//! the shell's end-to-end tests drive.
//!
//! A project window's 🔬 tab is the project in its file, which every change
//! writes again, and its title is the file's name. It keeps its panes and
//! tabs in a session of its own, named for the file, which it brings back
//! when the project opens again.

use std::path::{Path, PathBuf};

use agent::AgentPanel;
use editor::{Buffer, Editor};
use gpui_kit::*;
use project::{layout::Layout, tree::TreeItem};
use workspace::{
    Workspace,
    placeholder::{PlaceholderItem, PlaceholderPanel},
    window_session_key,
};

use crate::APP_NAME;

/// The Markdown file the launch window opens on the first launch.
const WELCOME: &str = include_str!("../assets/demo/Welcome.md");
/// How far down and right of the last a project window opens, in pixels.
const CASCADE_STEP: f32 = 28.;

/// A window's options: 1280×800, centred, titled `title`, its title bar
/// drawn by the app.
pub fn window_options(title: &str, cx: &mut App) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::centered(size(px(1280.), px(800.)), cx)),
        titlebar: Some(TitlebarOptions {
            title: Some(title.to_string().into()),
            appears_transparent: true,
            traffic_light_position: Some(point(px(9.), px(9.))),
        }),
        app_owns_titlebar_drag: true,
        window_decorations: Some(window_decorations()),
        // Linux desktops match the window to the packaged forska.desktop by
        // it (WM_CLASS, Wayland app id): the binary's name, the package's.
        app_id: Some(env!("CARGO_PKG_NAME").into()),
        ..Default::default()
    }
}

/// Opens the window a launch opens (see the module's docs), with
/// `placeholders` the end-to-end tests' layout.
pub fn open_launch_window(placeholders: bool, cx: &mut App) -> AnyWindowHandle {
    let session = if placeholders {
        None
    } else {
        Workspace::saved_session(cx)
    };
    let options = window_options(APP_NAME, cx);
    let (window, _) = gpui_kit::open_window(options, cx, |window, cx| {
        cx.new(|cx| {
            let mut workspace = Workspace::new(window, cx);
            let tree = cx.new(TreeItem::new);
            if placeholders {
                // The 🔬 tab is permanent, so it goes first whenever it is
                // added: before the placeholders, which the end-to-end
                // tests expect to open on the last of.
                workspace.add_item_to_active_pane(Box::new(tree), false, window, cx);
                workspace.set_new_item(|_, cx| Box::new(cx.new(PlaceholderItem::untitled)));
                for _ in 0..5 {
                    let item = cx.new(PlaceholderItem::untitled);
                    workspace.add_item_to_active_pane(Box::new(item), false, window, cx);
                }
                // The end-to-end tests' dock is the placeholder's width,
                // Zed's project panel's.
                workspace.add_panel(cx.new(PlaceholderPanel::new), window, cx);
            } else {
                // The first launch opens the welcome file; later ones bring
                // back the tabs the last one had open. The 🔬 tab goes
                // after it, so the window opens on the 🔬 tab.
                if session.is_none() {
                    let (text, path) = welcome_file();
                    let welcome = cx.new(|cx| Buffer::new(&text, Some(path), cx));
                    let editor = cx.new(|cx| Editor::new(welcome, window, cx));
                    workspace.add_item_to_active_pane(Box::new(editor), false, window, cx);
                }
                add_tree_and_panel(&mut workspace, tree, window, cx);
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
            show(&mut workspace, window, cx);
            workspace
        })
    })
    .expect("failed to open the workspace window");
    window
}

/// Opens a window on the project kept in the file at `path`, whose layout
/// is `layout` (see the module's docs). With `focus_tree`, the 🔬 tab is
/// active and focused once the window's tabs are back; otherwise the tab
/// its session had active is.
pub fn open_project_window(
    path: PathBuf,
    layout: Layout,
    focus_tree: bool,
    cx: &mut App,
) -> Result<AnyWindowHandle> {
    let title = file_name(&path);
    let key = project_session_key(&path);
    let session = Workspace::saved_session_for(&key, cx);
    let mut options = window_options(&title, cx);
    // A step down and right for each window open, as macOS cascades
    // document windows, so that it doesn't hide them.
    let step = px(CASCADE_STEP) * (cx.windows().len() % 8) as f32;
    if let Some(WindowBounds::Windowed(bounds)) = &mut options.window_bounds {
        bounds.origin += point(step, step);
    }
    let (window, _) = gpui_kit::open_window(options, cx, |window, cx| {
        cx.new(|cx| {
            let mut workspace = Workspace::new(window, cx);
            workspace.set_title(Some(title.into()), cx);
            workspace.set_session_key(key);
            let tree = cx.new(|cx| TreeItem::for_project(path, layout, cx));
            add_tree_and_panel(&mut workspace, tree, window, cx);
            let restore = workspace.restore_session(session, window, cx);
            cx.spawn_in(window, async move |workspace, cx| {
                restore.await;
                if focus_tree {
                    workspace
                        .update_in(cx, |workspace, window, cx| {
                            focus_tree_tab(workspace, window, cx)
                        })
                        .ok();
                }
            })
            .detach();
            show(&mut workspace, window, cx);
            workspace
        })
    })?;
    Ok(window)
}

/// The key a project window keeps its session under: named for its file.
pub fn project_session_key(path: &Path) -> String {
    window_session_key(Some(&format!("project:{}", path.display())))
}

/// The name a project window is titled by: its file's.
pub fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

/// Adds the 🔬 tab, pinned first, and the agent panel; new tabs are
/// untitled editors.
fn add_tree_and_panel(
    workspace: &mut Workspace,
    tree: Entity<TreeItem>,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    workspace.set_new_item(|window, cx| Box::new(cx.new(|cx| Editor::untitled(window, cx))));
    workspace.add_item_to_active_pane(Box::new(tree), false, window, cx);
    let weak = workspace.weak_handle();
    let panel = cx.new(|cx| AgentPanel::new(weak, window, cx));
    workspace.add_panel(panel, window, cx);
}

/// Zed opens with the panel showing and the active item focused.
fn show(workspace: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
    workspace.set_left_dock_open(true, window, cx);
    workspace.focus_active_pane(window, cx);
}

/// Activates and focuses the 🔬 tab, the permanent one.
fn focus_tree_tab(workspace: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
    let tree = workspace.panes().iter().find_map(|pane| {
        let ix = pane
            .read(cx)
            .items()
            .position(|item| item.is_permanent(cx))?;
        Some((pane.clone(), ix))
    });
    if let Some((pane, ix)) = tree {
        pane.update(cx, |pane, cx| {
            pane.activate_item(ix, true, true, window, cx)
        });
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
