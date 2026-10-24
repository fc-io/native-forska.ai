//! File > Create New Project… and Open Project…, which the app handles
//! with or without a window open.
//!
//! Create New Project… asks where in the save dialog, suggesting
//! "Untitled Project.toml" (or "Untitled Project 2.toml" while that is
//! taken) in the user folder's `projects/` (see [`project::user_folder`]),
//! or without a user folder in Documents, writes a new project's layout
//! there, the one a fresh 🔬 tab starts with, with `.toml` added to a name
//! typed without it (unless a file has that name, when an alert says so),
//! and opens it in a window of its own (see
//! [`crate::window`]). Open Project… asks for one file in the open dialog,
//! which starts in `projects/` too (on macOS: GPUI's open dialog takes no
//! directory, so the app shows its own there, offering TOML and JSON
//! files, see [`crate::open_panel`]), and opens it so, unless its text
//! isn't a layout, when an alert says why and nothing opens. A JSON project
//! file, from before they were TOML, opens as the `.toml` beside it,
//! converted from it while there is none ([`project::file::project_path`]).
//! A project already open in a window isn't opened again, or replaced by a
//! new one: its window comes to the front, as Zed's does for a folder.
//!
//! The project windows open are kept in the database as they open and
//! close, and the next launch opens them again: those open at quit, as
//! quitting closes none of them. A file gone or no longer a layout by then
//! is left out. One that was a JSON file opens as its `.toml`, which the
//! launch converted it to, with the tabs its window had.

use std::path::{Path, PathBuf};

use db::Db;
use gpui_kit::*;
use project::{
    file::{create_project_file, project_path, read_project_file, untitled_project_name},
    layout::Layout,
    user_folder::UserFolder,
};
use serde::{Deserialize, Serialize};
use workspace::{
    normalize_path,
    workspace_actions::{NewProject, OpenProject},
};

use crate::window::{file_name, open_project_window, project_session_key};

/// The key the project windows open are kept under, beside the windows'
/// sessions.
const PROJECTS_KEY: &str = "projects";

/// The project windows open, each with the file it shows.
#[derive(Default)]
struct ProjectWindows {
    windows: Vec<(AnyWindowHandle, PathBuf)>,
}

impl Global for ProjectWindows {}

/// [`ProjectWindows`] as the database keeps it.
#[derive(Default, Serialize, Deserialize)]
struct SavedProjects {
    open: Vec<PathBuf>,
}

/// Handles Create New Project… and Open Project…, and keeps track of the
/// project windows.
pub(crate) fn init(cx: &mut App) {
    cx.set_global(ProjectWindows::default());
    cx.on_action(|_: &NewProject, cx| new_project(cx));
    cx.on_action(|_: &OpenProject, cx| open_project(cx));
    cx.on_window_closed(|cx, id| {
        let windows = &mut cx.global_mut::<ProjectWindows>().windows;
        let open = windows.len();
        windows.retain(|(window, _)| window.window_id() != id);
        if windows.len() != open {
            save(cx);
        }
    })
    .detach();
}

/// Opens again the project windows open when the app last quit, each as
/// its session left it.
pub fn reopen_project_windows(cx: &mut App) {
    for saved in saved_projects(cx).open {
        let read = project_path(&saved).and_then(|path| Ok((read_project_file(&path)?, path)));
        match read {
            Ok((layout, path)) => {
                carry_session(&saved, &path, cx);
                open(path, layout, false, cx);
            }
            Err(err) => eprintln!("forska: couldn't open {} again: {err}", saved.display()),
        }
    }
    save(cx);
}

/// Gives the project window on `path` the session of the one on `from`,
/// the JSON file it was converted from, unless it has one of its own.
fn carry_session(from: &Path, path: &Path, cx: &App) {
    let Some(db) = Db::global(cx).filter(|_| from != path) else {
        return;
    };
    let key = project_session_key(path);
    if db.session(&key).is_none()
        && let Some(session) = db.session(&project_session_key(from))
    {
        db.put_session(&key, session);
    }
}

/// The project windows open, by the file each shows.
pub fn project_windows(cx: &App) -> Vec<(AnyWindowHandle, PathBuf)> {
    cx.try_global::<ProjectWindows>()
        .map(|projects| projects.windows.clone())
        .unwrap_or_default()
}

fn saved_projects(cx: &App) -> SavedProjects {
    let json = Db::global(cx).and_then(|db| db.session(PROJECTS_KEY));
    json.and_then(|json| serde_json::from_str(&json).ok())
        .unwrap_or_default()
}

/// Keeps the project windows open in the database.
fn save(cx: &App) {
    let (Some(db), Some(projects)) = (Db::global(cx), cx.try_global::<ProjectWindows>()) else {
        return;
    };
    let saved = SavedProjects {
        open: projects
            .windows
            .iter()
            .map(|(_, path)| path.clone())
            .collect(),
    };
    if let Ok(json) = serde_json::to_string(&saved) {
        db.put_session(PROJECTS_KEY, json);
    }
}

/// Where Create New Project… suggests a file and Open Project… starts: the
/// user folder's `projects/`, made if need be, or without a user folder,
/// Documents.
pub fn projects_directory(cx: &App) -> PathBuf {
    if let Some(folder) = UserFolder::global(cx) {
        match folder.ensure_projects() {
            Ok(dir) => return dir,
            Err(err) => eprintln!(
                "forska: couldn't make {}: {err}",
                folder.projects().display()
            ),
        }
    }
    dirs::document_dir()
        .or_else(dirs::home_dir)
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Create New Project…: see the module's docs.
fn new_project(cx: &mut App) {
    let directory = projects_directory(cx);
    let name = untitled_project_name(&directory);
    let picked = cx.prompt_for_new_path(&directory, Some(&name));
    cx.spawn(async move |cx| {
        let Some(path) = picked.await.ok().and_then(Result::ok).flatten() else {
            return;
        };
        let typed = normalize_path(&path);
        let path = with_toml_extension(typed.clone());
        // A project open in a window keeps its file: that window shows.
        if cx.update(|cx| activate(&path, cx)) {
            return;
        }
        // The dialog asked to replace the name typed, not this one.
        if path != typed && path.exists() {
            let message = format!("“{}” already exists", file_name(&path));
            cx.update(|cx| alert(&message, "Choose another name for the project.", cx));
            return;
        }
        let created = cx
            .background_executor()
            .spawn({
                let path = path.clone();
                async move { create_project_file(&path) }
            })
            .await;
        cx.update(|cx| match created {
            Ok(layout) => open(path, layout, true, cx),
            Err(err) => alert(
                &format!("Couldn't create “{}”", file_name(&path)),
                &err.to_string(),
                cx,
            ),
        });
    })
    .detach();
}

/// Open Project…: see the module's docs.
fn open_project(cx: &mut App) {
    let picked = crate::open_panel::prompt_for_file_in(projects_directory(cx), cx);
    cx.spawn(async move |cx| {
        let Some(path) = picked.await else {
            return;
        };
        let picked = normalize_path(&path);
        if cx.update(|cx| activate(&picked, cx)) {
            return;
        }
        let read = cx
            .background_executor()
            .spawn({
                let picked = picked.clone();
                async move {
                    let path = project_path(&picked)?;
                    Ok::<_, String>((read_project_file(&path)?, path))
                }
            })
            .await;
        cx.update(|cx| match read {
            Ok((layout, path)) => {
                if !activate(&path, cx) {
                    open(path, layout, true, cx);
                }
            }
            Err(err) => alert(
                &format!("Couldn't open “{}” as a project", file_name(&picked)),
                &err,
                cx,
            ),
        });
    })
    .detach();
}

/// `path`, with `.toml` added unless it ends in it, as a project file's
/// name does.
fn with_toml_extension(path: PathBuf) -> PathBuf {
    let is_toml = path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("toml"));
    if is_toml {
        return path;
    }
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".toml");
    path.with_file_name(name)
}

/// Brings the window the project at `path` is open in to the front, if it
/// is open. Returns whether it was.
fn activate(path: &Path, cx: &mut App) -> bool {
    let open = project_windows(cx)
        .into_iter()
        .find(|(_, open)| open == path)
        .map(|(window, _)| window);
    let Some(window) = open else {
        return false;
    };
    window
        .update(cx, |_, window, _| window.activate_window())
        .is_ok()
}

/// Opens the project at `path`, whose layout is `layout`, in a window of
/// its own, and keeps track of it.
fn open(path: PathBuf, layout: Layout, focus_tree: bool, cx: &mut App) {
    match open_project_window(path.clone(), layout, focus_tree, cx) {
        Ok(window) => {
            let projects = cx.global_mut::<ProjectWindows>();
            projects.windows.push((window, path));
            save(cx);
        }
        Err(err) => eprintln!(
            "forska: couldn't open a window for {}: {err}",
            path.display()
        ),
    }
}

/// Shows `message` and `detail` in an alert over the window in front, or
/// any window: the app quits once it has none.
fn alert(message: &str, detail: &str, cx: &mut App) {
    let window = cx
        .active_window()
        .or_else(|| cx.windows().into_iter().next());
    let Some(window) = window else {
        eprintln!("forska: {message}: {detail}");
        return;
    };
    window
        .update(cx, |_, window, cx| {
            let answer = window.prompt(PromptLevel::Critical, message, Some(detail), &["OK"], cx);
            cx.background_executor()
                .spawn(async move { answer.await.ok() })
                .detach();
        })
        .ok();
}
