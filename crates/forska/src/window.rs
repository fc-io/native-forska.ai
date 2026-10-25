//! The app's windows: the untitled one, which a launch opens, and one for
//! each project file open (see [`crate::projects`]). Each is a workspace,
//! its title bar drawn by the app, with the agent panel in its left dock,
//! open, the 🔬 tab pinned first and the active item focused; new tabs are
//! untitled editors.
//!
//! The untitled window's 🔬 tab is the untitled project, which has no file:
//! the journal keeps it as it changes, and it comes back as it was left,
//! its tab showing Zed's unsaved dot. The window brings back the tabs the
//! last launch had open, or on the first launch opens a Markdown file in an
//! editor tab. `FORSKA_WORKSPACE_DEMO=placeholders` opens five placeholder
//! tabs after the 🔬 one, a project kept in memory only, and a placeholder
//! panel, instead, and no session: the layout the shell's end-to-end tests
//! drive.
//!
//! A project window's 🔬 tab is the project in its file, and its title is
//! the project's name, or while it has none, the file's stem. It keeps its
//! panes and tabs in a session of its own, named for the file, which it
//! brings back when the project opens again. File > Rename Project… asks
//! for a new name in the name dialog; only a project window handles it, so
//! it is greyed out in the untitled window. The title follows the name as
//! it changes, there or in the TOML, and the window its file, which
//! follows the name too.
//! Each 🔬 tab's project is kept as an editor's text is (see
//! [`project::file`]): written as the window goes to the back, and looked
//! at for changes made to its file as it comes to the front. File > Save
//! and Save As apply only while the active tab has never been saved to a
//! file: the untitled window's 🔬 tab, which asks for the project's name,
//! or an untitled editor. The untitled window whose project Save gives a
//! file becomes that project's window.
//!
//! The first window a launch opens, once its tabs are back, opens the files
//! the journal holds edits for that they don't and no tab shows, which
//! write themselves, and lets the journal drop what nothing needs.

use std::path::{Path, PathBuf};

use agent::AgentPanel;
use db::Db;
use editor::{Buffer, Editor};
use gpui_kit::*;
use project::{
    file::{
        ProjectKey, ProjectSource, ProjectState, ProjectStateEvent, file_stem, is_project_document,
        open_name_dialog, read_project,
    },
    tree::TreeItem,
};
use workspace::{
    Workspace,
    placeholder::{PlaceholderItem, PlaceholderPanel},
    window_session_key,
    workspace_actions::RenameProject,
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

/// Opens the untitled window (see the module's docs), with `placeholders`
/// the end-to-end tests' layout. With `startup`, it is the first window of
/// a launch.
pub fn open_launch_window(placeholders: bool, startup: bool, cx: &mut App) -> AnyWindowHandle {
    let session = if placeholders {
        None
    } else {
        Workspace::saved_session(cx)
    };
    // The untitled project, as the journal keeps it.
    let source = if placeholders {
        None
    } else {
        read_project(ProjectKey::Untitled, Db::global(cx))
            .inspect_err(|err| eprintln!("forska: couldn't read the untitled project: {err}"))
            .ok()
    };
    let options = window_options(APP_NAME, cx);
    let (window, _) = gpui_kit::open_window(options, cx, |window, cx| {
        cx.new(|cx| {
            let mut workspace = Workspace::new(window, cx);
            let tree = match source {
                Some(source) => cx.new(|cx| TreeItem::for_project(source, cx)),
                None => cx.new(TreeItem::new),
            };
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
                add_tree_and_panel(&mut workspace, tree.clone(), window, cx);
                keep_project(&tree, window, cx);
                let restore = workspace.restore_session(session, window, cx);
                after_restore(restore, false, startup, window, cx);
            }
            show(&mut workspace, window, cx);
            workspace
        })
    })
    .expect("failed to open the workspace window");
    window
}

/// Opens a window on the project `source` read, kept in its file (see the
/// module's docs). With `focus_tree`, the 🔬 tab is active and focused
/// once the window's tabs are back; otherwise the tab its session had
/// active is. With `startup`, it is the first window of a launch.
pub fn open_project_window(
    source: ProjectSource,
    focus_tree: bool,
    startup: bool,
    cx: &mut App,
) -> Result<AnyWindowHandle> {
    let path = source
        .key()
        .path()
        .map(Path::to_path_buf)
        .ok_or_else(|| std::io::Error::other("a project window needs a file"))?;
    let title = file_stem(&path);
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
            workspace.set_session_key(key);
            let tree = cx.new(|cx| TreeItem::for_project(source, cx));
            let title = project_title(&tree, cx).unwrap_or(title);
            window.set_window_title(&title);
            workspace.set_title(Some(title.into()), cx);
            watch_rename(&mut workspace);
            add_tree_and_panel(&mut workspace, tree.clone(), window, cx);
            keep_project(&tree, window, cx);
            let restore = workspace.restore_session(session, window, cx);
            after_restore(restore, focus_tree, startup, window, cx);
            show(&mut workspace, window, cx);
            workspace
        })
    })?;
    Ok(window)
}

/// Once `restore` has brought the window's tabs back: with `focus_tree`,
/// activates and focuses the 🔬 tab; with `startup`, opens the files the
/// journal holds edits for that no tab shows, and lets it drop what nothing
/// needs (see the module's docs).
fn after_restore(
    restore: Task<()>,
    focus_tree: bool,
    startup: bool,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    cx.spawn_in(window, async move |workspace, cx| {
        restore.await;
        if focus_tree {
            workspace
                .update_in(cx, |workspace, window, cx| {
                    focus_tree_tab(workspace, window, cx)
                })
                .ok();
        }
        if !startup {
            return;
        }
        // The projects' texts show in their 🔬 tabs, not as editors.
        let unwritten = workspace.update_in(cx, |workspace, window, cx| {
            editor::open_unwritten(workspace, is_project_document, window, cx)
        });
        if let Ok(unwritten) = unwritten {
            unwritten.await;
        }
        workspace
            .update(cx, |workspace, cx| {
                let projects = crate::projects::kept_documents(cx);
                editor::collect_garbage(workspace, projects, cx)
            })
            .ok();
    })
    .detach();
}

/// Keeps the window's project, its 🔬 tab's: written as the window goes to
/// the back and looked at for changes to its file as it comes to the front.
/// The window follows the project to the file Save gives it, or its name
/// moves it to (see [`crate::projects::project_saved`]), and its title the
/// project's name.
fn keep_project(tree: &Entity<TreeItem>, window: &mut Window, cx: &mut Context<Workspace>) {
    let Some(state) = tree.read(cx).project_state().cloned() else {
        return;
    };
    cx.observe_window_activation(window, {
        let state = state.clone();
        move |_, window, cx| {
            let active = window.is_window_active();
            state.update(cx, |state, cx| state.window_activated(active, cx));
        }
    })
    .detach();
    cx.subscribe_in(
        &state,
        window,
        |workspace, state, event: &ProjectStateEvent, window, cx| match event {
            ProjectStateEvent::Saved { from } => {
                if let Some(to) = state.read(cx).path(cx) {
                    let title = state_title(state, cx).unwrap_or_else(|| file_stem(&to));
                    crate::projects::project_saved(workspace, from, to, title, window, cx);
                }
            }
            ProjectStateEvent::Named => {
                if let Some(title) = state_title(state, cx)
                    && state.read(cx).path(cx).is_some()
                {
                    window.set_window_title(&title);
                    workspace.set_title(Some(title.into()), cx);
                }
            }
        },
    )
    .detach();
}

/// Makes `workspace`'s window handle Rename Project…, as a project window
/// does (see the module's docs).
pub(crate) fn watch_rename(workspace: &mut Workspace) {
    workspace.register_action(|workspace, _: &RenameProject, window, cx| {
        let Some(state) = project_state(workspace, cx) else {
            return;
        };
        let name = state_title(&state, cx).unwrap_or_default();
        let rename = move |name: String, _: &mut Window, cx: &mut App| {
            state.update(cx, |state, cx| state.rename(name, cx));
        };
        open_name_dialog("Rename Project", "Rename", &name, rename, window, cx);
    });
}

/// The project of `workspace`'s window: its 🔬 tab's.
fn project_state(workspace: &Workspace, cx: &App) -> Option<Entity<ProjectState>> {
    workspace.panes().iter().find_map(|pane| {
        pane.read(cx).items().find_map(|item| {
            let tree = item.to_any_view().downcast::<TreeItem>().ok()?;
            tree.read(cx).project_state().cloned()
        })
    })
}

/// What a project window is titled: the project's name, or while it has
/// none, its file's stem.
fn state_title(state: &Entity<ProjectState>, cx: &App) -> Option<String> {
    let state = state.read(cx);
    state
        .name(cx)
        .or_else(|| state.path(cx).map(|path| file_stem(&path)))
}

/// [`state_title`] of the 🔬 tab `tree`'s project.
fn project_title(tree: &Entity<TreeItem>, cx: &App) -> Option<String> {
    state_title(tree.read(cx).project_state()?, cx)
}

/// The key a project window keeps its session under: named for its file.
pub fn project_session_key(path: &Path) -> String {
    window_session_key(Some(&format!("project:{}", path.display())))
}

/// The name of the file at `path`, as alerts say it.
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
