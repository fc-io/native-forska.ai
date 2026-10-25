//! A project's name, and the file that follows it: File > Rename
//! Project…, `name` typed in the TOML, and the files a launch names and
//! renames.

use std::path::{Path, PathBuf};

use db::Db;
use gpui_kit::component::input::Rope;
use project::app_folders::AppFolders;
use workspace::{
    SerializedMember, SerializedPane, SerializedWorkspace,
    workspace_actions::{NewFile, RenameProject},
};

use super::projects::{
    ProjectWindow, activate, answer, create, dialog_open, temp_dir, write_project,
};
use super::*;

/// A launch window with the database and the user folder in a temporary
/// directory, whose `projects/` comes second.
fn launch(cx: &mut TestAppContext) -> (tempfile::TempDir, PathBuf, Db, Harness) {
    let (temp, dir) = temp_dir();
    let db = Db::open(&dir.join("forska.db")).unwrap();
    cx.update(|cx| db.clone().set_global(cx));
    let mut h = Harness::with_tree(cx, &["A"]);
    h.cx.update(|_, cx| AppFolders::new(dir.join("forska.ai")).set_global(cx));
    (temp, dir.join("forska.ai").join("projects"), db, h)
}

fn title(window: &mut ProjectWindow) -> Option<String> {
    window.workspace.read_with(&window.cx, |workspace, _| {
        workspace.title().map(|title| title.to_string())
    })
}

fn rename_on(cx: &mut VisualTestContext) -> bool {
    cx.update(|window, cx| window.is_action_available(&RenameProject, cx))
}

fn name_in(path: &Path) -> Option<String> {
    Layout::parse(&std::fs::read_to_string(path).unwrap())
        .unwrap()
        .name
}

/// The windows open, as the database keeps them.
fn saved_open(db: &Db) -> serde_json::Value {
    serde_json::from_str(&db.session("projects").expect("the windows open")).unwrap()
}

#[gpui_kit::test]
fn rename_project_renames_the_file_the_window_and_what_is_kept_of_it(cx: &mut TestAppContext) {
    let (_temp, projects, db, mut h) = launch(cx);
    let mut project = create(&mut h, "Trial");
    let from = projects.join("trial.toml");
    assert_eq!(h.cx.read(forska::project_windows)[0].1, from);

    // Only a project window renames its project.
    assert!(!rename_on(&mut h.cx));
    activate(&mut project.cx);
    project.draw();
    assert!(rename_on(&mut project.cx));
    project.dispatch(Box::new(NewFile));
    project.draw();
    let tabs = project.tabs();

    // The name dialog offers the name; Escape keeps it.
    project.dispatch(Box::new(RenameProject));
    assert!(dialog_open(&mut h));
    answer(&mut h, "", "escape");
    assert!(!dialog_open(&mut h));
    assert_eq!(title(&mut project).as_deref(), Some("Trial"));

    // Renamed, the window is titled by the new name at once, and the file
    // follows at its next write.
    project.dispatch(Box::new(RenameProject));
    answer(&mut h, "Vitamin Trial", "enter");
    assert_eq!(title(&mut project).as_deref(), Some("Vitamin Trial"));
    assert!(from.exists());
    project.cx.executor().advance_clock(editor::AUTOSAVE_DELAY);
    project.draw();
    h.draw();
    let to = projects.join("vitamin-trial.toml");
    assert!(!from.exists());
    assert_eq!(name_in(&to).as_deref(), Some("Vitamin Trial"));

    // The window, its session and its place among the windows kept are the
    // new file's.
    assert_eq!(h.cx.read(forska::project_windows)[0].1, to);
    assert_eq!(saved_open(&db)["open"], serde_json::json!([to]));
    let key = project.workspace.read_with(&project.cx, |workspace, _| {
        workspace.session_key().to_string()
    });
    assert_eq!(key, forska::window::project_session_key(&to));
    assert!(db.session(&key).is_some());
    assert!(
        db.session(&forska::window::project_session_key(&from))
            .is_none()
    );
    assert_eq!(project.tabs(), tabs);
    assert!(rename_on(&mut project.cx));
}

#[gpui_kit::test]
fn a_name_typed_in_the_toml_renames_the_file(cx: &mut TestAppContext) {
    let (_temp, projects, _db, mut h) = launch(cx);
    let mut project = create(&mut h, "Trial");
    let (tree, _) = project.tree();
    let buffer = project
        .cx
        .read(|cx| tree.read(cx).layout().read(cx).text().clone());
    let text = project.cx.read(|cx| buffer.read(cx).text().to_string());
    assert!(text.starts_with("name = \"Trial\"\n"), "{text}");

    let typed = text.replacen("\"Trial\"", "\"Screening\"", 1);
    let origin = tree.entity_id();
    project.cx.update(|_, cx| {
        buffer.update(cx, |buffer, cx| {
            buffer.update_from_editor(&Rope::from_str(&typed), origin, cx)
        })
    });
    project.draw();
    assert_eq!(title(&mut project).as_deref(), Some("Screening"));
    project.cx.executor().advance_clock(editor::AUTOSAVE_DELAY);
    project.draw();
    let to = projects.join("screening.toml");
    assert!(!projects.join("trial.toml").exists());
    assert_eq!(std::fs::read_to_string(&to).unwrap(), typed);
    assert_eq!(h.cx.read(forska::project_windows)[0].1, to);
}

#[gpui_kit::test]
fn a_launch_names_the_project_files_and_renames_them_for_their_names(cx: &mut TestAppContext) {
    let (_temp, projects, db, mut h) = launch(cx);
    // From before projects had names, open at quit with its tabs.
    let old = write_project(&projects, "Old Name.toml", None);
    let empty = SerializedWorkspace {
        center: SerializedMember::Pane(SerializedPane::default()),
        active_pane: 0,
    };
    let old_key = forska::window::project_session_key(&old);
    db.put_session(&old_key, serde_json::to_string(&empty).unwrap());
    db.put_session(
        "projects",
        serde_json::json!({ "untitled": false, "open": [old] }).to_string(),
    );
    // Named, but not for its name.
    let trial = write_project(&projects, "trial.toml", Some("Vitamin Trial"));

    h.cx.update(|_, cx| forska::reopen_windows(cx));
    h.draw();

    // The name is the stem, written back, and each file is named for its
    // name; the window kept on the first opens on the file it went to, with
    // its session.
    let renamed = projects.join("old-name.toml");
    assert!(!old.exists() && !trial.exists());
    assert_eq!(name_in(&renamed).as_deref(), Some("Old Name"));
    assert_eq!(
        name_in(&projects.join("vitamin-trial.toml")).as_deref(),
        Some("Vitamin Trial")
    );
    let mut window = ProjectWindow::of(&mut h, &renamed);
    assert_eq!(title(&mut window).as_deref(), Some("Old Name"));
    assert_eq!(saved_open(&db)["open"], serde_json::json!([renamed]));
    assert!(
        db.session(&forska::window::project_session_key(&renamed))
            .is_some()
    );
    assert!(db.session(&old_key).is_none());
}
