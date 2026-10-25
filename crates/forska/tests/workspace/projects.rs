//! File > Create New Project… and Open Project…: the name dialog and the
//! projects' list, each then a window of its own on a project file, whose
//! 🔬 tab shows the file's layout, and which keeps its tabs in a session of
//! its own.

use std::path::{Path, PathBuf};

use db::Db;
use gpui_kit::component::WindowExt as _;
use gpui_kit::{Action, AnyWindowHandle, Window, base::Root};
use project::{app_folders::AppFolders, file::UNTITLED_PROJECT_NAME};
use workspace::workspace_actions::{CloseWindow, NewFile, NewProject, OpenProject};

use super::*;

/// A project window, as the test drives it.
pub(super) struct ProjectWindow {
    pub(super) cx: VisualTestContext,
    handle: AnyWindowHandle,
    pub(super) workspace: Entity<Workspace>,
}

impl ProjectWindow {
    /// The window open on the project at `path`, drawn.
    pub(super) fn of(h: &mut Harness, path: &Path) -> Self {
        let windows = h.cx.read(forska::project_windows);
        let handle = windows
            .iter()
            .find(|(_, open)| open == path)
            .map(|(window, _)| *window)
            .expect("a window on the project");
        Self::from_handle(h, handle)
    }

    /// The window `handle`, drawn.
    pub(super) fn from_handle(h: &mut Harness, handle: AnyWindowHandle) -> Self {
        let workspace = h.cx.update(|_, cx| {
            handle
                .update(cx, |root, _, cx| {
                    let root = root.downcast::<Root>().expect("gpui-kit's root");
                    root.read(cx).view().clone().downcast::<Workspace>()
                })
                .expect("the window is open")
                .expect("a workspace")
        });
        let mut window = Self {
            cx: VisualTestContext::from_window(handle, &h.cx),
            handle,
            workspace,
        };
        window.draw();
        window
    }

    pub(super) fn draw(&mut self) {
        self.cx.run_until_parked();
        self.cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });
        self.cx.run_until_parked();
    }

    /// The 🔬 tab: the first pane's first tab, and whether it is pinned.
    pub(super) fn tree(&mut self) -> (Entity<TreeItem>, bool) {
        let pane = self
            .workspace
            .read_with(&self.cx, |workspace, _| workspace.panes()[0].clone());
        self.cx.read(|cx| {
            let pane = pane.read(cx);
            let item = pane.items().next().expect("a first tab");
            let tree = item
                .to_any_view()
                .downcast::<TreeItem>()
                .expect("the 🔬 tab");
            (tree, pane.is_tab_pinned(0))
        })
    }

    pub(super) fn layout(&mut self) -> Layout {
        let (tree, _) = self.tree();
        self.cx
            .read(|cx| tree.read(cx).layout().read(cx).layout().clone())
    }

    /// The labels of the panes' tabs, pane by pane.
    pub(super) fn tabs(&mut self) -> Vec<Vec<String>> {
        let panes = self
            .workspace
            .read_with(&self.cx, |workspace, _| workspace.panes().to_vec());
        self.cx.read(|cx| {
            panes
                .iter()
                .map(|pane| {
                    let pane = pane.read(cx);
                    pane.items()
                        .map(|item| item.tab_content_text(cx).to_string())
                        .collect()
                })
                .collect()
        })
    }

    pub(super) fn dispatch(&mut self, action: Box<dyn Action>) {
        self.cx
            .update(|window, cx| window.dispatch_action(action, cx));
        self.cx.run_until_parked();
    }
}

/// The File menu's Create New Project… and Open Project…, first, as the
/// menu bar holds them.
fn project_items(h: &mut Harness) -> (Box<dyn Action>, Box<dyn Action>) {
    let menus = h.cx.update(|_, cx| {
        cx.set_menus(app_menus());
        cx.get_menus().expect("the test platform keeps its menus")
    });
    let file = menus
        .iter()
        .find(|menu| menu.name.as_ref() == "File")
        .expect("a File menu");
    match file.items.as_slice() {
        [
            OwnedMenuItem::Action {
                name: create_name,
                action: create,
                ..
            },
            OwnedMenuItem::Action {
                name: open_name,
                action: open,
                ..
            },
            OwnedMenuItem::Separator,
            ..,
        ] => {
            assert_eq!(
                (create_name.as_str(), open_name.as_str()),
                ("Create New Project…", "Open Project…")
            );
            assert!(create.partial_eq(&NewProject));
            assert!(open.partial_eq(&OpenProject));
            (create.boxed_clone(), open.boxed_clone())
        }
        items => panic!("File starts with {} items", items.len()),
    }
}

/// Picks the File menu item `action` in the launch window, as the menu
/// bar dispatches it to the focused window, which leaves it to the app.
pub(super) fn choose(h: &mut Harness, action: &dyn Action) {
    let action = action.boxed_clone();
    h.cx.update(|window, cx| window.dispatch_action(action, cx));
    h.draw();
}

/// A temporary directory, resolved as the app resolves paths.
pub(super) fn temp_dir() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = std::fs::canonicalize(dir.path()).unwrap();
    (dir, path)
}

fn window_count(h: &mut Harness) -> usize {
    h.cx.read(|cx| cx.windows().len())
}

pub(super) fn active_window(h: &mut Harness) -> Option<AnyWindowHandle> {
    h.cx.read(|cx| cx.active_window())
}

pub(super) fn activate(cx: &mut VisualTestContext) {
    cx.update(|window: &mut Window, _| window.activate_window());
}

/// How long a dialog takes to close, and give the focus back.
const DIALOG_CLOSE: std::time::Duration = std::time::Duration::from_millis(300);

/// The window in front, drawn, as a test drives its dialogs.
pub(super) fn front(h: &mut Harness) -> VisualTestContext {
    let handle = active_window(h).expect("a window in front");
    let mut cx = VisualTestContext::from_window(handle, &h.cx);
    draw(&mut cx);
    cx
}

fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    });
    cx.run_until_parked();
}

/// Whether the window in front shows a dialog.
pub(super) fn dialog_open(h: &mut Harness) -> bool {
    front(h).update(|window, cx| window.has_active_dialog(cx))
}

/// Types `text` over what the dialog in front's field holds selected, if
/// any, then `keystrokes`, and lets a dialog they close close.
pub(super) fn answer(h: &mut Harness, text: &str, keystrokes: &str) {
    let mut front = front(h);
    if !text.is_empty() {
        front.simulate_input(text);
        draw(&mut front);
    }
    if !keystrokes.is_empty() {
        front.simulate_keystrokes(keystrokes);
    }
    // A dialog that closes gives the focus back once it has faded out.
    front.executor().advance_clock(DIALOG_CLOSE);
    draw(&mut front);
    h.draw();
}

/// File > Create New Project… from the launch window, named `name`, or the
/// name offered when `name` is empty. Returns the window it opened in.
pub(super) fn create(h: &mut Harness, name: &str) -> ProjectWindow {
    activate(&mut h.cx);
    choose(h, &NewProject);
    assert!(dialog_open(h));
    answer(h, name, "enter");
    let (handle, _) =
        h.cx.read(forska::project_windows)
            .last()
            .cloned()
            .expect("the new window");
    ProjectWindow::from_handle(h, handle)
}

/// File > Open Project… from the launch window: the projects listed, and
/// how many there are, by the rows drawn.
pub(super) fn picker_rows(h: &mut Harness) -> usize {
    let mut front = front(h);
    (0..)
        .take_while(|ix| {
            let selector = Box::leak(format!("project-picker-row-{ix}").into_boxed_str());
            front.debug_bounds(selector).is_some()
        })
        .count()
}

/// Shows Open Project…'s list over the launch window.
pub(super) fn open_picker(h: &mut Harness) {
    activate(&mut h.cx);
    choose(h, &OpenProject);
    assert!(dialog_open(h));
}

/// A project file named `name` in `dir`, holding a fresh layout named
/// `name`, or none.
pub(super) fn write_project(dir: &Path, file: &str, name: Option<&str>) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    let path = dir.join(file);
    let layout = Layout {
        name: name.map(String::from),
        ..project::file::new_project_layout()
    };
    std::fs::write(&path, layout.to_toml()).unwrap();
    path
}

fn title(window: &mut ProjectWindow) -> Option<String> {
    window.workspace.read_with(&window.cx, |workspace, _| {
        workspace.title().map(|title| title.to_string())
    })
}

/// cmd-n and cmd-o, Zed's New File and Open… keys, ask for a project, not
/// a file: Create New Project…'s name and Open Project…'s pick, in dialogs
/// that Escape closes, asking where in no file dialog.
#[gpui_kit::test]
fn cmd_n_and_cmd_o_create_and_open_projects(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let (_dir, dir) = temp_dir();
    h.cx.update(|_, cx| AppFolders::new(dir.join("forska.ai")).set_global(cx));
    let pane = h.active_pane();
    let tabs = h.labels(&pane);

    h.keys("cmd-n");
    assert!(dialog_open(&mut h));
    answer(&mut h, "", "escape");
    assert!(!dialog_open(&mut h));
    h.keys("cmd-o");
    assert!(dialog_open(&mut h));
    answer(&mut h, "", "escape");
    assert!(!dialog_open(&mut h));
    assert!(!h.cx.did_prompt_for_new_path() && !h.cx.did_prompt_for_paths());
    assert_eq!(h.labels(&pane), tabs, "no new file");
    assert_eq!(window_count(&mut h), 1);
    let projects = dir.join("forska.ai").join("projects");
    assert_eq!(
        std::fs::read_dir(&projects).map_or(0, |files| files.count()),
        0
    );
}

#[gpui_kit::test]
fn create_new_project_names_a_fresh_project_and_opens_it_in_a_window(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let (create_item, _) = project_items(&mut h);
    let (_dir, dir) = temp_dir();
    let projects = dir.join("forska.ai").join("projects");
    h.cx.update(|_, cx| AppFolders::new(dir.join("forska.ai")).set_global(cx));

    // The name dialog; a blank name creates nothing, and Escape closes it.
    choose(&mut h, &*create_item);
    assert!(dialog_open(&mut h));
    answer(&mut h, "", "cmd-a backspace enter");
    assert!(dialog_open(&mut h), "a blank name can't be created");
    answer(&mut h, "", "escape");
    assert!(!dialog_open(&mut h));
    assert_eq!(window_count(&mut h), 1);
    assert_eq!(
        std::fs::read_dir(&projects).map_or(0, |files| files.count()),
        0
    );

    // The name typed over the one offered names the project, and its file,
    // in the user folder's projects/.
    let mut project = create(&mut h, "Åsa's Ögon-studie");
    let path = projects.join("asas-ogon-studie.toml");
    let text = std::fs::read_to_string(&path).expect("the project file");
    let layout = Layout::parse(&text).expect("a layout");
    assert_eq!(layout.name.as_deref(), Some("Åsa's Ögon-studie"));
    // It holds a fresh 🔬 tab's layout: its three rows, nothing on them.
    let kinds: Vec<_> = layout.rows().iter().map(|row| row.kind).collect();
    assert_eq!(
        kinds,
        [
            Some(LevelKind::DataSources),
            Some(LevelKind::AiClassifiers),
            Some(LevelKind::AiAnalysis),
        ]
    );

    // A second window shows it: the 🔬 tab, pinned, permanent, active and
    // focused, on the file's layout, the agent panel in the open dock, and
    // the project's name for a title.
    assert_eq!(window_count(&mut h), 2);
    assert_eq!(h.cx.read(forska::project_windows)[0].1, path);
    assert_eq!(project.tabs(), [[TREE_TITLE]]);
    let (tree, pinned) = project.tree();
    assert!(pinned);
    assert_eq!(project.layout(), layout);
    activate(&mut project.cx);
    let focused = project
        .cx
        .update(|window, cx| tree.read(cx).focus_handle(cx).contains_focused(window, cx));
    assert!(focused);
    let dock_open = project.workspace.read_with(&project.cx, |workspace, cx| {
        workspace.left_dock().read(cx).is_open()
    });
    assert!(dock_open);
    assert_eq!(title(&mut project).as_deref(), Some("Åsa's Ögon-studie"));
    assert!(project.cx.debug_bounds("title-bar-title").is_some());

    // The launch window keeps its own 🔬 tab, and no title.
    let pane = h.active_pane();
    assert_eq!(h.labels(&pane), [TREE_TITLE, "A"]);
    assert!(h.workspace.read_with(&h.cx, |w, _| w.title().is_none()));

    // A change to the project's rows writes the file again.
    let levels = project.cx.read(|cx| tree.read(cx).setup().levels.clone());
    let first = layout.rows()[0].id;
    project
        .cx
        .update(|_, cx| levels.update(cx, |levels, cx| levels.rename(first, "Sources".into(), cx)));
    project.cx.executor().advance_clock(editor::AUTOSAVE_DELAY);
    project.draw();
    let text = std::fs::read_to_string(&path).unwrap();
    assert_eq!(Layout::parse(&text), Ok(project.layout()));
    assert!(text.contains("name = \"Sources\""));

    // The name offered is "Untitled Project", then "Untitled Project 2"
    // while a project has that name.
    create(&mut h, "");
    let untitled = projects.join("untitled-project.toml");
    let named = |path: &Path| {
        Layout::parse(&std::fs::read_to_string(path).unwrap())
            .unwrap()
            .name
    };
    assert_eq!(named(&untitled).as_deref(), Some(UNTITLED_PROJECT_NAME));
    create(&mut h, "");
    let second = projects.join("untitled-project-2.toml");
    assert_eq!(named(&second).as_deref(), Some("Untitled Project 2"));
    assert_eq!(window_count(&mut h), 4);
}

#[gpui_kit::test]
fn open_project_lists_the_projects_by_name_and_opens_the_one_picked(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let (_, open) = project_items(&mut h);
    let (_dir, dir) = temp_dir();
    let projects = dir.join("forska.ai").join("projects");
    h.cx.update(|_, cx| AppFolders::new(dir.join("forska.ai")).set_global(cx));

    // With none, the list says so.
    choose(&mut h, &*open);
    assert!(dialog_open(&mut h));
    assert_eq!(picker_rows(&mut h), 0);
    assert!(front(&mut h).debug_bounds("project-picker-empty").is_some());
    answer(&mut h, "", "escape");

    // Three projects, the newest first, and a file that isn't one.
    let old = write_project(&projects, "first.toml", Some("Vitamin Trial"));
    std::thread::sleep(std::time::Duration::from_millis(20));
    let stem = write_project(&projects, "Stem Only.toml", None);
    std::thread::sleep(std::time::Duration::from_millis(20));
    let broken = projects.join("broken.toml");
    std::fs::write(&broken, "rows = [").unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));
    let newest = write_project(&projects, "newest.toml", Some("Screening"));
    open_picker(&mut h);
    assert_eq!(picker_rows(&mut h), 4);

    // The newest is picked first, and Enter opens it.
    answer(&mut h, "", "enter");

    assert!(!dialog_open(&mut h));
    assert_eq!(window_count(&mut h), 2);
    let mut project = ProjectWindow::of(&mut h, &newest);
    assert_eq!(title(&mut project).as_deref(), Some("Screening"));
    // Opening it changes nothing, so writes nothing.
    assert!(
        std::fs::read_to_string(&newest)
            .unwrap()
            .starts_with("name = \"Screening\"")
    );

    // Typed in, the list keeps the names that match: by name, not file.
    open_picker(&mut h);
    answer(&mut h, "vit", "");
    assert_eq!(picker_rows(&mut h), 1);
    answer(&mut h, "", "enter");
    assert_eq!(window_count(&mut h), 3);
    let mut trial = ProjectWindow::of(&mut h, &old);
    assert_eq!(title(&mut trial).as_deref(), Some("Vitamin Trial"));

    // Down picks the next, newest first: the file that isn't a project,
    // listed but not opening, then one without a name, by its stem.
    open_picker(&mut h);
    answer(&mut h, "", "down enter");
    assert!(dialog_open(&mut h), "the broken file doesn't open");
    assert_eq!(window_count(&mut h), 3);
    answer(&mut h, "", "down enter");
    assert!(!dialog_open(&mut h));
    let mut by_stem = ProjectWindow::of(&mut h, &stem);
    assert_eq!(title(&mut by_stem).as_deref(), Some("Stem Only"));
    assert_eq!(window_count(&mut h), 4);
    assert_eq!(std::fs::read_to_string(&broken).unwrap(), "rows = [");

    // A project open already opens no other window: its own comes to the
    // front.
    open_picker(&mut h);
    answer(&mut h, "screening", "enter");
    assert_eq!(window_count(&mut h), 4);
    assert_eq!(active_window(&mut h), Some(project.handle));

    // Closing the project window writes what changed at once, and it is
    // no longer open.
    let (tree, _) = project.tree();
    let levels = project.cx.read(|cx| tree.read(cx).setup().levels.clone());
    let last = project.layout().rows()[2].id;
    project
        .cx
        .update(|_, cx| levels.update(cx, |levels, cx| levels.rename(last, "Kept".into(), cx)));
    project.dispatch(Box::new(CloseWindow));
    h.draw();
    assert!(
        std::fs::read_to_string(&newest)
            .unwrap()
            .contains("name = \"Kept\"")
    );
    assert_eq!(window_count(&mut h), 3);
    assert_eq!(h.cx.read(forska::project_windows).len(), 2);
}

#[gpui_kit::test]
fn project_windows_keep_sessions_of_their_own_and_open_again_on_launch(cx: &mut TestAppContext) {
    let (_dir, dir) = temp_dir();
    let db = Db::open(&dir.join("forska.db")).unwrap();
    cx.update(|cx| db.clone().set_global(cx));
    let mut h = Harness::with_tree(cx, &["A"]);
    // The launch window keeps its session under its own key.
    h.workspace
        .update_in(&mut h.cx, |workspace, window, cx| {
            workspace.restore_session(None, window, cx)
        })
        .detach();
    h.draw();
    h.cx.update(|_, cx| AppFolders::new(dir.join("forska.ai")).set_global(cx));
    let path = write_project(
        &dir.join("forska.ai").join("projects"),
        "session.toml",
        Some("Session"),
    );
    let key = forska::window::project_session_key(&path);

    let open_project = |h: &mut Harness| {
        open_picker(h);
        answer(h, "", "enter");
        ProjectWindow::of(h, &path)
    };
    let saved_open = |db: &Db| -> serde_json::Value {
        serde_json::from_str(&db.session("projects").expect("the projects open")).unwrap()
    };

    // A new tab in the project window goes in the project's session, not
    // the launch window's.
    let mut project = open_project(&mut h);
    activate(&mut project.cx);
    project.cx.dispatch_action(NewFile);
    project.draw();
    assert_eq!(project.tabs(), [[TREE_TITLE, "untitled"]]);
    let session = |db: &Db, key: &str| -> Vec<serde_json::Value> {
        let session: serde_json::Value =
            serde_json::from_str(&db.session(key).expect("a session")).unwrap();
        session["center"]["items"].as_array().unwrap().clone()
    };
    assert_eq!(session(&db, &key).len(), 1);
    assert!(session(&db, "workspace").is_empty());
    assert_eq!(
        saved_open(&db)["open"],
        serde_json::json!([path.to_string_lossy()])
    );

    // Closed, the window leaves the projects open, and its session stays.
    project.dispatch(Box::new(CloseWindow));
    h.draw();
    assert_eq!(saved_open(&db)["open"], serde_json::json!([]));
    assert_eq!(session(&db, &key).len(), 1);

    // Opened again, it brings its tabs back.
    let mut project = open_project(&mut h);
    project.draw();
    assert_eq!(project.tabs(), [[TREE_TITLE, "untitled"]]);
    assert!(session(&db, "workspace").is_empty());

    // A quit closes no window, so the next launch opens the project
    // windows open then, each as it was.
    project.dispatch(Box::new(CloseWindow));
    h.draw();
    db.put_session(
        "projects",
        serde_json::json!({ "untitled": false, "open": [path], "last": null }).to_string(),
    );
    h.cx.update(|_, cx| forska::reopen_windows(cx));
    h.draw();
    assert_eq!(window_count(&mut h), 2);
    let mut project = ProjectWindow::of(&mut h, &path);
    assert_eq!(project.tabs(), [[TREE_TITLE, "untitled"]]);
    assert_eq!(
        saved_open(&db)["open"],
        serde_json::json!([path.to_string_lossy()])
    );

    // One open on a JSON project file, from before they were TOML, opens
    // on the .toml the launch converted it to, with the tabs it had.
    project.dispatch(Box::new(CloseWindow));
    h.draw();
    let (old, converted) = (dir.join("Old.json"), dir.join("Old.toml"));
    project::file::create_project_file(&converted).unwrap();
    let old_key = forska::window::project_session_key(&old);
    db.put_session(&old_key, db.session(&key).unwrap());
    db.put_session(
        "projects",
        serde_json::json!({ "untitled": false, "open": [old] }).to_string(),
    );
    h.cx.update(|_, cx| forska::reopen_windows(cx));
    h.draw();
    let mut project = ProjectWindow::of(&mut h, &converted);
    assert_eq!(project.tabs(), [[TREE_TITLE, "untitled"]]);
    assert_eq!(
        saved_open(&db)["open"],
        serde_json::json!([converted.to_string_lossy()])
    );
}

#[gpui_kit::test]
fn the_windows_open_at_quit_open_again(cx: &mut TestAppContext) {
    let (_dir, dir) = temp_dir();
    let db = Db::open(&dir.join("forska.db")).unwrap();
    cx.update(|cx| db.clone().set_global(cx));
    let mut h = Harness::with_tree(cx, &["A"]);
    let path = dir.join("Kept.toml");
    project::file::create_project_file(&path).unwrap();
    let saved = |db: &Db| -> serde_json::Value {
        serde_json::from_str(&db.session("projects").expect("the windows open")).unwrap()
    };
    let reopen = |h: &mut Harness| {
        h.cx.update(|_, cx| forska::reopen_windows(cx));
        h.draw();
        let untitled = h.cx.read(forska::untitled_window);
        let projects = h.cx.read(forska::project_windows);
        (untitled, projects)
    };
    let close = |h: &mut Harness, handle: AnyWindowHandle| {
        ProjectWindow::from_handle(h, handle).dispatch(Box::new(CloseWindow));
        h.draw();
    };

    // With none recorded, as on the first launch, the untitled window
    // opens, and is kept as open.
    let (untitled, projects) = reopen(&mut h);
    let untitled = untitled.expect("the untitled window");
    assert!(projects.is_empty());
    assert_eq!(
        saved(&db),
        serde_json::json!({ "untitled": true, "open": [] })
    );

    // Closed, the untitled window is kept as closed.
    close(&mut h, untitled);
    assert_eq!(
        saved(&db),
        serde_json::json!({ "untitled": false, "open": [] })
    );

    // Both open at quit, both open again.
    let both = serde_json::json!({ "untitled": true, "open": [path] });
    db.put_session("projects", both.to_string());
    let (untitled, projects) = reopen(&mut h);
    let untitled = untitled.expect("the untitled window");
    assert_eq!(projects.len(), 1);
    assert_eq!(projects[0].1, path);
    assert_eq!(saved(&db), both);

    // The untitled window closed while a project window stays open
    // doesn't come back.
    close(&mut h, untitled);
    let without = serde_json::json!({ "untitled": false, "open": [path] });
    assert_eq!(saved(&db), without);
    close(&mut h, projects[0].0);
    db.put_session("projects", without.to_string());
    let (untitled, projects) = reopen(&mut h);
    assert_eq!(untitled, None);
    assert_eq!(projects.len(), 1);
    assert_eq!(saved(&db), without);
}
