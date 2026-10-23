//! File > Create New Project… and Open Project…, which the app handles
//! with or without a window open.
//!
//! Create New Project… asks where in the save dialog, suggesting
//! "Untitled Project.json" in the directory of the project opened last, or
//! else Documents, writes a new project's layout there, the one a fresh 🔬
//! tab starts with, and opens it in a window of its own (see
//! [`crate::window`]). Open Project… asks for one file in the open dialog
//! and opens it so, unless its text isn't a layout, when an alert says why
//! and nothing opens. A project already open in a window isn't opened
//! again, or replaced by a new one: its window comes to the front, as
//! Zed's does for a folder.
//!
//! The project windows open are kept in the database as they open and
//! close, and the next launch opens them again: those open at quit, as
//! quitting closes none of them. A file gone or no longer a layout by then
//! is left out.

use std::path::{Path, PathBuf};

use db::Db;
use gpui_kit::*;
use project::{
    file::{UNTITLED_PROJECT_NAME, create_project_file, read_project_file},
    layout::Layout,
};
use serde::{Deserialize, Serialize};
use workspace::{
    normalize_path,
    workspace_actions::{NewProject, OpenProject},
};

use crate::window::{file_name, open_project_window};

/// The key the project windows open are kept under, beside the windows'
/// sessions.
const PROJECTS_KEY: &str = "projects";

/// The project windows open, each with the file it shows, and the project
/// opened last.
#[derive(Default)]
struct ProjectWindows {
    windows: Vec<(AnyWindowHandle, PathBuf)>,
    last: Option<PathBuf>,
}

impl Global for ProjectWindows {}

/// [`ProjectWindows`] as the database keeps it.
#[derive(Default, Serialize, Deserialize)]
struct SavedProjects {
    open: Vec<PathBuf>,
    last: Option<PathBuf>,
}

/// Handles Create New Project… and Open Project…, and keeps track of the
/// project windows.
pub(crate) fn init(cx: &mut App) {
    let saved = saved_projects(cx);
    cx.set_global(ProjectWindows {
        windows: Vec::new(),
        last: saved.last,
    });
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
    let last = cx.global::<ProjectWindows>().last.clone();
    for path in saved_projects(cx).open {
        match read_project_file(&path) {
            Ok(layout) => open(path, layout, false, cx),
            Err(err) => eprintln!("forska: couldn't open {} again: {err}", path.display()),
        }
    }
    cx.global_mut::<ProjectWindows>().last = last;
    save(cx);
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
        last: projects.last.clone(),
    };
    if let Ok(json) = serde_json::to_string(&saved) {
        db.put_session(PROJECTS_KEY, json);
    }
}

/// Where Create New Project… suggests a file: the directory of the
/// project opened last, while it is there, or else Documents.
fn new_project_directory(cx: &App) -> PathBuf {
    cx.try_global::<ProjectWindows>()
        .and_then(|projects| projects.last.as_deref()?.parent().map(Path::to_path_buf))
        .filter(|dir| dir.is_dir())
        .or_else(dirs::document_dir)
        .or_else(dirs::home_dir)
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Create New Project…: see the module's docs.
fn new_project(cx: &mut App) {
    let directory = new_project_directory(cx);
    let picked = cx.prompt_for_new_path(&directory, Some(UNTITLED_PROJECT_NAME));
    cx.spawn(async move |cx| {
        let Some(path) = picked.await.ok().and_then(Result::ok).flatten() else {
            return;
        };
        let path = normalize_path(&path);
        // A project open in a window keeps its file: that window shows.
        if cx.update(|cx| activate(&path, cx)) {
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
    let picked = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: None,
    });
    cx.spawn(async move |cx| {
        let picked = picked.await.ok().and_then(Result::ok).flatten();
        let Some(path) = picked.and_then(|paths| paths.into_iter().next()) else {
            return;
        };
        let path = normalize_path(&path);
        if cx.update(|cx| activate(&path, cx)) {
            return;
        }
        let read = cx
            .background_executor()
            .spawn({
                let path = path.clone();
                async move { read_project_file(&path) }
            })
            .await;
        cx.update(|cx| match read {
            Ok(layout) => {
                if !activate(&path, cx) {
                    open(path, layout, true, cx);
                }
            }
            Err(err) => alert(
                &format!("Couldn't open “{}” as a project", file_name(&path)),
                &err,
                cx,
            ),
        });
    })
    .detach();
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
            projects.windows.push((window, path.clone()));
            projects.last = Some(path);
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
