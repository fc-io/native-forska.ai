//! File > Create New Project… and Open Project…, which the app handles
//! with or without a window open, and the windows a launch opens again.
//!
//! Create New Project… asks where in the save dialog, suggesting
//! "Untitled Project.toml" (or "Untitled Project 2.toml" while that is
//! taken) in the app folders' `projects/`, in the app data directory (see
//! [`project::app_folders`]), or without app folders in Documents, writes a new project's layout
//! there, the one a fresh 🔬 tab starts with, with `.toml` added to a name
//! typed without it (unless a file has that name, when an alert says so),
//! and opens it in a window of its own (see [`crate::window`]); what the
//! journal kept of a project in that file before is forgotten. Open
//! Project… asks for one file in the open dialog, which starts in
//! `projects/` too (on macOS: GPUI's open dialog takes no directory, so the
//! app shows its own there, offering TOML and JSON files, see
//! [`crate::open_panel`]), and opens it so, on its latest state, the
//! journal's where it holds changes the file doesn't (see
//! [`project::file`]), unless there is nothing to open, its text not a
//! layout and the journal holding nothing of it, when an alert says why. A
//! JSON project file, from before they were TOML, opens as the `.toml`
//! beside it, converted from it while there is none
//! ([`project::file::project_path`]). A project already open in a window
//! isn't opened again, or replaced by a new one: its window comes to the
//! front, as Zed's does for a folder.
//!
//! The windows open are kept in the database as they open and close, and
//! the next launch opens them again ([`reopen_windows`]): those open at
//! quit, as quitting closes none of them, each on its project's latest
//! state and with its tabs. The untitled window opens again only if it was
//! open, or if no window was, as on the first launch: closed while project
//! windows stay open, it doesn't come back. A project file gone, with
//! nothing of it in the journal, or no longer a layout, is left out. One
//! that was a JSON file opens as its `.toml`, which the launch converted it
//! to, with the tabs its window had. The untitled window whose project Save
//! gives a file becomes that project's window, its title, its session
//! and its place among the windows kept the file's ([`project_saved`]).
//!
//! The project files of builds that kept them in `~/Documents/forska.ai`
//! move into the app folders as the app launches, and each project moved
//! keeps what the database holds of it, its window among them, under its
//! new file ([`adopt_documents_folder`]).

use std::path::{Path, PathBuf};

use db::Db;
use gpui_kit::*;
use project::{
    app_folders::{self, AppFolders, projects_directory},
    file::{
        ProjectKey, create_project_file, forget_project, project_path, read_project,
        untitled_project_name, with_toml_extension,
    },
};
use serde::{Deserialize, Serialize};
use workspace::{
    SerializedMember, SerializedPane, SerializedWorkspace, Workspace, normalize_path,
    window_session_key,
    workspace_actions::{NewProject, OpenProject},
};

use crate::window::{file_name, open_launch_window, open_project_window, project_session_key};

/// The key the windows open are kept under, beside the windows' sessions.
const PROJECTS_KEY: &str = "projects";

/// The windows open: the untitled one, if it is, and the project windows,
/// each with the file it shows.
#[derive(Default)]
struct ProjectWindows {
    untitled: Option<AnyWindowHandle>,
    windows: Vec<(AnyWindowHandle, PathBuf)>,
}

impl Global for ProjectWindows {}

/// [`ProjectWindows`] as the database keeps it. A record from before the
/// untitled window was kept in it has it open.
#[derive(Serialize, Deserialize)]
struct SavedProjects {
    #[serde(default = "untitled_open")]
    untitled: bool,
    open: Vec<PathBuf>,
}

fn untitled_open() -> bool {
    true
}

impl Default for SavedProjects {
    fn default() -> Self {
        Self {
            untitled: true,
            open: Vec::new(),
        }
    }
}

/// Handles Create New Project… and Open Project…, and keeps track of the
/// windows.
pub(crate) fn init(cx: &mut App) {
    cx.set_global(ProjectWindows::default());
    cx.on_action(|_: &NewProject, cx| new_project(cx));
    cx.on_action(|_: &OpenProject, cx| open_project(cx));
    cx.on_window_closed(|cx, id| {
        let projects = cx.global_mut::<ProjectWindows>();
        let open = projects.windows.len();
        projects
            .windows
            .retain(|(window, _)| window.window_id() != id);
        let mut changed = projects.windows.len() != open;
        if projects
            .untitled
            .is_some_and(|window| window.window_id() == id)
        {
            projects.untitled = None;
            changed = true;
        }
        if changed {
            save(cx);
        }
    })
    .detach();
}

/// Opens the windows open when the app last quit, each on its project's
/// latest state and as its session left it (see the module's docs), and
/// returns the first. That one, once its tabs are back, opens the files the
/// journal holds edits for that no tab shows.
pub fn reopen_windows(cx: &mut App) -> AnyWindowHandle {
    let saved = saved_projects(cx);
    let mut first = None;
    if saved.untitled || saved.open.is_empty() {
        first = Some(open_untitled(true, cx));
    }
    for saved in saved.open {
        let db = Db::global(cx);
        let read = project_path(&saved).and_then(|path| {
            read_project(ProjectKey::file(&path), db).map(|source| (source, path))
        });
        match read {
            Ok((source, path)) => {
                carry_session(&saved, &path, cx);
                let window = open(path, source, false, first.is_none(), cx);
                first = first.or(window);
            }
            Err(err) => eprintln!("forska: couldn't open {} again: {err}", saved.display()),
        }
    }
    let first = first.unwrap_or_else(|| open_untitled(true, cx));
    save(cx);
    first
}

/// Opens the untitled window and keeps track of it.
fn open_untitled(startup: bool, cx: &mut App) -> AnyWindowHandle {
    let window = open_launch_window(false, startup, cx);
    cx.global_mut::<ProjectWindows>().untitled = Some(window);
    window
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

/// Moves the project files and the AI Classifier prompts of builds that
/// kept them in `~/Documents/forska.ai` into the app folders
/// ([`app_folders::adopt_documents_folder`]), as the app launches, before
/// they load, and keeps each project moved under its new file
/// ([`projects_moved`]), so its window and what it hadn't written yet come
/// back.
pub fn adopt_documents_folder(cx: &App) {
    let Some(folders) = AppFolders::resolve() else {
        return;
    };
    let moved = app_folders::adopt_documents_folder(folders.root());
    if let Some(db) = Db::global(cx) {
        projects_moved(&moved, &db);
    }
}

/// Keeps what `db` holds of each project `moved` from one file to another
/// under its new file: its text, layout and revision in the journal, its
/// window's session, and its place among the windows open.
pub fn projects_moved(moved: &[(PathBuf, PathBuf)], db: &Db) {
    if moved.is_empty() {
        return;
    }
    for (from, to) in moved {
        project::file::move_project(from, to, db);
        let (from, to) = (project_session_key(from), project_session_key(to));
        match db.session(&from) {
            Some(session) => {
                db.put_session(&to, session);
                db.delete_session(&from);
            }
            None => db.delete_session(&to),
        }
    }
    let Some(mut saved) = db
        .session(PROJECTS_KEY)
        .and_then(|json| serde_json::from_str::<SavedProjects>(&json).ok())
    else {
        return;
    };
    let mut changed = false;
    for open in &mut saved.open {
        if let Some((_, to)) = moved.iter().find(|(from, _)| from == open) {
            *open = to.clone();
            changed = true;
        }
    }
    if changed && let Ok(json) = serde_json::to_string(&saved) {
        db.put_session(PROJECTS_KEY, json);
    }
}

/// The project windows open, by the file each shows.
pub fn project_windows(cx: &App) -> Vec<(AnyWindowHandle, PathBuf)> {
    cx.try_global::<ProjectWindows>()
        .map(|projects| projects.windows.clone())
        .unwrap_or_default()
}

/// The untitled window, while it is open.
pub fn untitled_window(cx: &App) -> Option<AnyWindowHandle> {
    cx.try_global::<ProjectWindows>()?.untitled
}

/// The ids of the projects' texts the journal keeps whatever their age:
/// the untitled project's and those of the projects open.
pub(crate) fn kept_documents(cx: &App) -> Vec<String> {
    let open = project_windows(cx)
        .into_iter()
        .map(|(_, path)| ProjectKey::File(path));
    std::iter::once(ProjectKey::Untitled)
        .chain(open)
        .map(|key| key.document_id().to_string())
        .collect()
}

fn saved_projects(cx: &App) -> SavedProjects {
    let json = Db::global(cx).and_then(|db| db.session(PROJECTS_KEY));
    json.and_then(|json| serde_json::from_str(&json).ok())
        .unwrap_or_default()
}

/// Keeps the windows open in the database.
fn save(cx: &App) {
    let (Some(db), Some(projects)) = (Db::global(cx), cx.try_global::<ProjectWindows>()) else {
        return;
    };
    let saved = SavedProjects {
        untitled: projects.untitled.is_some(),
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

/// Takes in that the project of `workspace`'s window, once `from`, is now
/// kept in the file at `to`, after Save or Save As: the window is that project's,
/// titled by the file's name, its session kept under the file's key and
/// its place among the windows kept the file's. The untitled window's tabs
/// start anew, as does the untitled project.
pub(crate) fn project_saved(
    workspace: &mut Workspace,
    from: &ProjectKey,
    to: PathBuf,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let title = file_name(&to);
    window.set_window_title(&title);
    workspace.set_title(Some(title.into()), cx);
    workspace.move_session(project_session_key(&to), cx);
    if let Some(db) = Db::global(cx) {
        match from {
            ProjectKey::Untitled => {
                let empty = SerializedWorkspace {
                    center: SerializedMember::Pane(SerializedPane::default()),
                    active_pane: 0,
                };
                if let Ok(json) = serde_json::to_string(&empty) {
                    db.put_session(&window_session_key(None), json);
                }
            }
            ProjectKey::File(path) => db.delete_session(&project_session_key(path)),
        }
    }
    let handle = window.window_handle();
    let projects = cx.global_mut::<ProjectWindows>();
    if projects.untitled == Some(handle) {
        projects.untitled = None;
    }
    projects.windows.retain(|(window, _)| *window != handle);
    projects.windows.push((handle, to));
    save(cx);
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
        let db = cx.update(|cx| Db::global(cx));
        let created = cx
            .background_executor()
            .spawn({
                let path = path.clone();
                async move {
                    create_project_file(&path).map_err(|err| err.to_string())?;
                    // A new project, whatever was kept of one there before.
                    let key = ProjectKey::file(&path);
                    if let Some(db) = &db {
                        forget_project(&key, db);
                    }
                    read_project(key, db)
                }
            })
            .await;
        cx.update(|cx| match created {
            Ok(source) => {
                open(path, source, true, false, cx);
            }
            Err(err) => alert(&format!("Couldn't create “{}”", file_name(&path)), &err, cx),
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
        let db = cx.update(|cx| Db::global(cx));
        let read = cx
            .background_executor()
            .spawn({
                let picked = picked.clone();
                async move {
                    let path = project_path(&picked)?;
                    Ok::<_, String>((read_project(ProjectKey::file(&path), db)?, path))
                }
            })
            .await;
        cx.update(|cx| match read {
            Ok((source, path)) => {
                if !activate(&path, cx) {
                    open(path, source, true, false, cx);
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

/// Brings the window the project at `path` is open in to the front, if it
/// is open. Returns whether it was.
pub(crate) fn activate(path: &Path, cx: &mut App) -> bool {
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

/// Opens the project `source` read, kept in the file at `path`, in a window
/// of its own, and keeps track of it.
fn open(
    path: PathBuf,
    source: project::file::ProjectSource,
    focus_tree: bool,
    startup: bool,
    cx: &mut App,
) -> Option<AnyWindowHandle> {
    match open_project_window(source, focus_tree, startup, cx) {
        Ok(window) => {
            let projects = cx.global_mut::<ProjectWindows>();
            projects.windows.push((window, path));
            save(cx);
            Some(window)
        }
        Err(err) => {
            eprintln!(
                "forska: couldn't open a window for {}: {err}",
                path.display()
            );
            None
        }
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
