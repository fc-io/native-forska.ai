//! File > Save and Save As: only for what has never been saved to a file,
//! the untitled window's 🔬 project, which they ask the name of, and
//! untitled editors, to which they give a first file. What has a file saves
//! itself, and they are off for it.

use std::path::PathBuf;

use db::Db;
use gpui_kit::component::{WindowExt as _, input::Rope};
use project::{
    app_folders::AppFolders,
    file::{UNPARSED_MESSAGE, UNSAVED_LABEL},
};
use workspace::{
    Item as _, Severity,
    workspace_actions::{NewFile, NewProject, RenameProject, Save, SaveAs},
};

use super::projects::{ProjectWindow, activate, answer, create, dialog_open, temp_dir};
use super::*;

/// The untitled window, as a launch opens it, with the app folders in a
/// temporary directory, whose path comes second.
fn open_untitled(cx: &mut TestAppContext) -> (tempfile::TempDir, PathBuf, Harness, ProjectWindow) {
    let (temp, dir) = temp_dir();
    let db = Db::open(&dir.join("forska.db")).unwrap();
    cx.update(|cx| db.set_global(cx));
    let mut h = Harness::with_tree(cx, &["A"]);
    h.cx.update(|_, cx| AppFolders::new(dir.join("forska.ai")).set_global(cx));
    h.cx.update(|_, cx| forska::reopen_windows(cx));
    h.draw();
    let handle =
        h.cx.read(forska::untitled_window)
            .expect("the untitled window");
    let mut untitled = ProjectWindow::from_handle(&mut h, handle);
    activate(&mut untitled.cx);
    untitled.draw();
    (temp, dir, h, untitled)
}

/// Whether File > Save and Save As are on in the window, as GPUI tells the
/// menu bar: an element on the focused path handles them.
fn can_save(cx: &mut VisualTestContext) -> [bool; 2] {
    cx.update(|window, cx| {
        [
            window.is_action_available(&Save, cx),
            window.is_action_available(&SaveAs, cx),
        ]
    })
}

/// Whether File > Rename Project… is on in the window.
fn rename_on(cx: &mut VisualTestContext) -> bool {
    cx.update(|window, cx| window.is_action_available(&RenameProject, cx))
}

fn keys(window: &mut ProjectWindow, keystrokes: &str) {
    window.cx.simulate_keystrokes(keystrokes);
    window.draw();
}

fn active_label(window: &mut ProjectWindow) -> Option<String> {
    let pane = window
        .workspace
        .read_with(&window.cx, |workspace, _| workspace.active_pane().clone());
    window.cx.read(|cx| {
        let item = pane.read(cx).active_item()?;
        Some(item.tab_content_text(cx).to_string())
    })
}

fn has_dot(window: &mut ProjectWindow, label: &str) -> bool {
    let selector = Box::leak(format!("tab-indicator-{label}").into_boxed_str());
    window.cx.debug_bounds(selector).is_some()
}

#[gpui_kit::test]
fn save_and_save_as_are_off_with_no_window_open(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        forska::init_with_keymap(cx, Keymap::MacOs);
        // As the menu bar asks: the app handles Create New Project… with no
        // window open, but nothing saves.
        assert!(cx.is_action_available(&NewProject));
        assert!(!cx.is_action_available(&Save));
        assert!(!cx.is_action_available(&SaveAs));
    });
}

#[gpui_kit::test]
fn save_and_save_as_are_on_only_for_what_has_never_been_saved(cx: &mut TestAppContext) {
    let (_temp, dir, mut h, mut untitled) = open_untitled(cx);

    // The untitled 🔬 tab, active and focused, has them, as the menu bar
    // finds them in the window in front.
    assert_eq!(can_save(&mut untitled.cx), [true, true]);
    assert!(cx.update(|cx| cx.is_action_available(&Save)));

    // So does an untitled editor.
    untitled.dispatch(Box::new(NewFile));
    untitled.draw();
    assert_eq!(active_label(&mut untitled).as_deref(), Some("untitled"));
    assert_eq!(can_save(&mut untitled.cx), [true, true]);

    // An editor on a file writes it by itself: there is nothing to save.
    let path = dir.join("notes.md");
    std::fs::write(&path, "notes").unwrap();
    let workspace = untitled.workspace.clone();
    untitled.cx.update(|window, cx| {
        workspace
            .update(cx, |workspace, cx| {
                workspace.open_paths(vec![path], window, cx)
            })
            .detach()
    });
    untitled.draw();
    assert_eq!(active_label(&mut untitled).as_deref(), Some("notes.md"));
    assert_eq!(can_save(&mut untitled.cx), [false, false]);
    assert!(!cx.update(|cx| cx.is_action_available(&Save)));

    // Nor has a project window's 🔬 tab, and the keys do nothing.
    let _ = dir;
    let mut kept = create(&mut h, "Kept");
    activate(&mut kept.cx);
    kept.draw();
    assert_eq!(active_label(&mut kept).as_deref(), Some(TREE_TITLE));
    assert_eq!(can_save(&mut kept.cx), [false, false]);
    keys(&mut kept, "cmd-s");
    keys(&mut kept, "cmd-shift-s");
    assert!(!kept.cx.did_prompt_for_new_path());
    assert!(!kept.cx.update(|window, cx| window.has_active_dialog(cx)));
}

#[gpui_kit::test]
fn cmd_s_on_the_untitled_tab_saves_its_project_and_makes_the_window_the_projects(
    cx: &mut TestAppContext,
) {
    let (_temp, dir, mut h, mut untitled) = open_untitled(cx);
    let projects = dir.join("forska.ai").join("projects");
    let handle = untitled.cx.update(|window, _| window.window_handle());
    let (tree, _) = untitled.tree();
    let dot = |window: &mut ProjectWindow| window.cx.read(|cx| tree.read(cx).tab_indicator(cx));

    // Kept in the journal alone, the untitled project's tab shows Zed's
    // unsaved dot, said to screen readers too.
    let unsaved = dot(&mut untitled).expect("the unsaved dot");
    assert_eq!(unsaved.severity, Severity::Unsaved);
    assert!(unsaved.tooltip.starts_with(UNSAVED_LABEL));
    assert!(has_dot(&mut untitled, TREE_TITLE));

    // Rename Project… is off in the untitled window.
    assert!(!rename_on(&mut untitled.cx));

    // ⌘S asks for the project's name, in no file dialog, offering
    // "Untitled Project"; Escape saves nothing.
    keys(&mut untitled, "cmd-s");
    assert!(!untitled.cx.did_prompt_for_new_path());
    assert!(dialog_open(&mut h));
    answer(&mut h, "", "escape");
    assert!(!projects.exists() || std::fs::read_dir(&projects).unwrap().count() == 0);
    keys(&mut untitled, "cmd-s");
    answer(&mut h, "Saved Review", "enter");
    untitled.draw();

    // The window is now the project's: its file, named for the name,
    // holds the layout and the name, it is titled by the name, keeps its
    // session under the file and opens again as it, and renames it.
    let path = projects.join("saved-review.toml");
    let text = std::fs::read_to_string(&path).expect("the project file");
    assert_eq!(Layout::parse(&text), Ok(untitled.layout()));
    assert_eq!(untitled.layout().name.as_deref(), Some("Saved Review"));
    assert_eq!(h.cx.read(forska::untitled_window), None);
    assert_eq!(h.cx.read(forska::project_windows), [(handle, path.clone())]);
    let (title, key) = untitled.workspace.read_with(&untitled.cx, |workspace, _| {
        (
            workspace.title().cloned(),
            workspace.session_key().to_string(),
        )
    });
    assert_eq!(title.as_deref(), Some("Saved Review"));
    assert_eq!(key, forska::window::project_session_key(&path));
    let db = h.cx.read(|cx| Db::global(cx).expect("the database"));
    assert!(db.session(&key).is_some());
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&db.session("projects").unwrap()).unwrap(),
        serde_json::json!({ "untitled": false, "open": [path] })
    );
    assert!(rename_on(&mut untitled.cx));

    // It saves itself from now on: no dot, and nothing to save.
    assert_eq!(dot(&mut untitled), None);
    assert_eq!(can_save(&mut untitled.cx), [false, false]);
    keys(&mut untitled, "cmd-s");
    assert!(!untitled.cx.did_prompt_for_new_path());
}

#[gpui_kit::test]
fn saving_with_a_projects_name_numbers_the_file_on(cx: &mut TestAppContext) {
    let (_temp, dir, mut h, mut untitled) = open_untitled(cx);
    let projects = dir.join("forska.ai").join("projects");
    let mut open = create(&mut h, "Open");
    let path = projects.join("open.toml");
    let text = std::fs::read_to_string(&path).unwrap();

    // Save As on the untitled 🔬 tab, named as the open project is, gives
    // it a file of its own, numbered on; the open project's stays as it was.
    activate(&mut untitled.cx);
    untitled.draw();
    keys(&mut untitled, "cmd-shift-s");
    answer(&mut h, "open", "enter");
    untitled.draw();
    let second = projects.join("open-2.toml");
    assert!(second.exists());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
    let open_handle = open.cx.update(|window, _| window.window_handle());
    let handle = untitled.cx.update(|window, _| window.window_handle());
    assert_eq!(
        h.cx.read(forska::project_windows),
        [(open_handle, path), (handle, second)]
    );
}

#[gpui_kit::test]
fn a_project_whose_toml_isnt_a_layout_cant_be_saved(cx: &mut TestAppContext) {
    let (_temp, dir, mut h, mut untitled) = open_untitled(cx);
    let projects = dir.join("forska.ai").join("projects");
    let (tree, _) = untitled.tree();
    let buffer = untitled
        .cx
        .read(|cx| tree.read(cx).layout().read(cx).text().clone());
    let layout = untitled.cx.read(|cx| buffer.read(cx).text().to_string());
    let type_over = |window: &mut ProjectWindow, text: &str| {
        let origin = tree.entity_id();
        window.cx.update(|_, cx| {
            buffer.update(cx, |buffer, cx| {
                buffer.update_from_editor(&Rope::from_str(text), origin, cx)
            })
        });
        window.draw();
    };
    type_over(&mut untitled, &format!("{layout}\n[[rows]\n"));
    let error = untitled
        .cx
        .read(|cx| tree.read(cx).layout().read(cx).error().cloned())
        .expect("the TOML view's error");

    // Save says why, as the TOML view does, and asks for no file.
    keys(&mut untitled, "cmd-s");
    assert!(!untitled.cx.did_prompt_for_new_path());
    assert_eq!(
        untitled.cx.pending_prompt(),
        Some((UNPARSED_MESSAGE.to_string(), error.to_string()))
    );
    untitled.cx.simulate_prompt_answer("OK");
    untitled.draw();
    let written = std::fs::read_dir(&projects).map_or(0, |files| files.count());
    assert_eq!(written, 0);
    assert!(h.cx.read(forska::untitled_window).is_some());

    // Once it is a layout again, Save As saves it, named.
    type_over(&mut untitled, &layout);
    keys(&mut untitled, "cmd-shift-s");
    answer(&mut h, "Fixed", "enter");
    untitled.draw();
    let text = std::fs::read_to_string(projects.join("fixed.toml")).expect("the project file");
    assert_eq!(text, format!("name = \"Fixed\"\n\n{layout}"));
    assert_eq!(h.cx.read(forska::untitled_window), None);
}

#[gpui_kit::test]
fn save_on_an_untitled_editor_starts_in_documents(cx: &mut TestAppContext) {
    let (_temp, dir, mut h, mut untitled) = open_untitled(cx);
    // The app has it start in Documents, not in the app folders.
    let folder = dir.join("Documents");
    std::fs::create_dir_all(&folder).unwrap();
    h.cx.update(|_, cx| editor::set_save_directory(folder.clone(), cx));
    untitled.dispatch(Box::new(NewFile));
    untitled.cx.simulate_input("Notes");
    untitled.draw();

    // An untitled editor shows the unsaved dot, as the untitled 🔬 tab does.
    assert_eq!(active_label(&mut untitled).as_deref(), Some("Notes"));
    assert!(has_dot(&mut untitled, "Notes"));

    // ⌘S asks where, in Documents, and the tab is the file's.
    keys(&mut untitled, "cmd-s");
    untitled.cx.simulate_new_path_selection(|directory| {
        assert_eq!(directory, folder.as_path());
        Some(folder.join("Notes.md"))
    });
    untitled.draw();
    h.draw();
    assert_eq!(
        std::fs::read_to_string(folder.join("Notes.md")).unwrap(),
        "Notes"
    );
    assert_eq!(active_label(&mut untitled).as_deref(), Some("Notes.md"));
    assert!(!has_dot(&mut untitled, "Notes.md"));
    assert_eq!(can_save(&mut untitled.cx), [false, false]);

    // The window stays the untitled one: only its 🔬 tab is its project.
    assert!(h.cx.read(forska::untitled_window).is_some());
}
