//! The project files of builds that kept them in `~/Documents/forska.ai`
//! move into the app folders at launch, and each project moved opens again
//! on its new file: its window, its tabs, and what it hadn't written yet.

use db::Db;
use gpui_kit::component::input::Rope;
use project::{
    app_folders::{self, AppFolders},
    file::ProjectKey,
};
use workspace::workspace_actions::{CloseWindow, NewFile};

use super::projects::{ProjectWindow, activate, answer, open_picker, temp_dir};
use super::*;

#[gpui_kit::test]
fn a_project_moved_out_of_documents_opens_again_on_its_new_file(cx: &mut TestAppContext) {
    let (_temp, dir) = temp_dir();
    let db = Db::open(&dir.join("forska.db")).unwrap();
    cx.update(|cx| db.clone().set_global(cx));
    let mut h = Harness::with_tree(cx, &["A"]);
    let (old, new) = (dir.join("Documents/forska.ai"), dir.join("data"));
    let (from, to) = (
        old.join("projects/Moved.toml"),
        new.join("projects/Moved.toml"),
    );
    std::fs::create_dir_all(from.parent().unwrap()).unwrap();
    project::file::create_project_file(&from).unwrap();
    let file = std::fs::read_to_string(&from).unwrap();

    // Open in Documents, where the app folders were, with a tab of its own
    // and, in its TOML, text that doesn't parse, which the journal keeps and
    // the file doesn't.
    h.cx.update(|_, cx| AppFolders::new(old.clone()).set_global(cx));
    open_picker(&mut h);
    answer(&mut h, "", "enter");
    let mut project = ProjectWindow::of(&mut h, &from);
    activate(&mut project.cx);
    project.cx.dispatch_action(NewFile);
    project.draw();
    let typed = format!("{file}\n[[rows]\n");
    let (tree, _) = project.tree();
    let buffer = project
        .cx
        .read(|cx| tree.read(cx).layout().read(cx).text().clone());
    project.cx.update(|_, cx| {
        buffer.update(cx, |buffer, cx| {
            buffer.update_from_editor(&Rope::from_str(&typed), tree.entity_id(), cx)
        })
    });
    project.draw();
    // Quit: the window stays among those open.
    project.dispatch(Box::new(CloseWindow));
    h.draw();
    db.put_session(
        "projects",
        serde_json::json!({ "untitled": false, "open": [from] }).to_string(),
    );
    assert_eq!(std::fs::read_to_string(&from).unwrap(), file);

    // The next launch moves it, and the database's records follow it.
    let moved = app_folders::move_folders(&old, &new);
    assert_eq!(moved, [(from.clone(), to.clone())]);
    forska::projects::projects_moved(&moved, &db);
    assert!(!old.exists());
    let saved: serde_json::Value = serde_json::from_str(&db.session("projects").unwrap()).unwrap();
    assert_eq!(saved["open"], serde_json::json!([to.to_string_lossy()]));
    let (old_key, new_key) = (ProjectKey::File(from.clone()), ProjectKey::file(&to));
    assert!(db.document(&old_key.document_id()).is_none());
    assert_eq!(
        db.document(&new_key.document_id())
            .and_then(|document| document.path),
        Some(to.clone())
    );
    assert!(
        db.session(&forska::window::project_session_key(&from))
            .is_none()
    );

    // It opens on its new file, with its tab, and the text as typed.
    h.cx.update(|_, cx| forska::reopen_windows(cx));
    h.draw();
    let mut project = ProjectWindow::of(&mut h, &to);
    assert_eq!(project.tabs(), [[TREE_TITLE, "untitled"]]);
    let (tree, _) = project.tree();
    let text = project.cx.read(|cx| {
        let buffer = tree.read(cx).layout().read(cx).text().clone();
        buffer.read(cx).text().to_string()
    });
    assert_eq!(text, typed);
    assert_eq!(std::fs::read_to_string(&to).unwrap(), file);
}
