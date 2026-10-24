//! File > Create New Project… and Open Project…: each opens a window of its
//! own on a project file, whose 🔬 tab shows the file's layout, and keeps
//! its tabs in a session of its own.

use std::path::{Path, PathBuf};

use db::Db;
use gpui_kit::{Action, AnyWindowHandle, Window, base::Root};
use project::{
    file::{UNSAVED_LABEL, UNTITLED_PROJECT_NAME},
    user_folder::UserFolder,
};
use workspace::{
    Item as _, Severity,
    workspace_actions::{CloseWindow, MoveTo, NewProject, OpenProject},
};

use super::*;

/// A project window, as the test drives it.
struct ProjectWindow {
    cx: VisualTestContext,
    handle: AnyWindowHandle,
    workspace: Entity<Workspace>,
}

impl ProjectWindow {
    /// The window open on the project at `path`, drawn.
    fn of(h: &mut Harness, path: &Path) -> Self {
        let windows = h.cx.read(forska::project_windows);
        let handle = windows
            .iter()
            .find(|(_, open)| open == path)
            .map(|(window, _)| *window)
            .expect("a window on the project");
        Self::from_handle(h, handle)
    }

    /// The window `handle`, drawn.
    fn from_handle(h: &mut Harness, handle: AnyWindowHandle) -> Self {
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

    fn draw(&mut self) {
        self.cx.run_until_parked();
        self.cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });
        self.cx.run_until_parked();
    }

    /// The 🔬 tab: the first pane's first tab, and whether it is pinned.
    fn tree(&mut self) -> (Entity<TreeItem>, bool) {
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

    fn layout(&mut self) -> Layout {
        let (tree, _) = self.tree();
        self.cx
            .read(|cx| tree.read(cx).layout().read(cx).layout().clone())
    }

    /// The labels of the panes' tabs, pane by pane.
    fn tabs(&mut self) -> Vec<Vec<String>> {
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

    fn dispatch(&mut self, action: Box<dyn Action>) {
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
fn choose(h: &mut Harness, action: &dyn Action) {
    let action = action.boxed_clone();
    h.cx.update(|window, cx| window.dispatch_action(action, cx));
    h.draw();
}

/// A temporary directory, resolved as the app resolves paths.
fn temp_dir() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = std::fs::canonicalize(dir.path()).unwrap();
    (dir, path)
}

fn window_count(h: &mut Harness) -> usize {
    h.cx.read(|cx| cx.windows().len())
}

fn active_window(h: &mut Harness) -> Option<AnyWindowHandle> {
    h.cx.read(|cx| cx.active_window())
}

fn activate(cx: &mut VisualTestContext) {
    cx.update(|window: &mut Window, _| window.activate_window());
}

/// cmd-n and cmd-o, Zed's New File and Open… keys, ask for a project, not
/// a file: Create New Project…'s save dialog and Open Project…'s open one.
#[gpui_kit::test]
fn cmd_n_and_cmd_o_create_and_open_projects(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let (_dir, dir) = temp_dir();
    h.cx.update(|_, cx| UserFolder::new(dir.join("forska.ai")).set_global(cx));
    let pane = h.active_pane();
    let tabs = h.labels(&pane);

    h.keys("cmd-n");
    assert!(h.cx.did_prompt_for_new_path());
    h.cx.simulate_new_path_selection(|_| None);
    h.draw();
    h.keys("cmd-o");
    assert!(h.cx.did_prompt_for_paths());
    h.cx.simulate_path_prompt_response(|_| None);
    h.draw();
    assert_eq!(h.labels(&pane), tabs, "no new file");
    assert_eq!(window_count(&mut h), 1);
}

/// The tab bar's "+" menu, Create New Project…, and a double-click after
/// the tabs or on an empty pane, which make a new file in Zed, create a
/// project: the save dialog, then a window on it, and no new tab.
#[gpui_kit::test]
fn the_tab_bar_creates_new_projects(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx, &["A"]);
    let (_dir, dir) = temp_dir();
    h.cx.update(|_, cx| UserFolder::new(dir.join("forska.ai")).set_global(cx));
    let pane = h.active_pane();
    let id = pane.entity_id();
    let create = |h: &mut Harness, gesture: &str, name: &str| {
        assert!(h.cx.did_prompt_for_new_path(), "{gesture}: no save dialog");
        let path = dir.join(name);
        h.cx.simulate_new_path_selection(|_| Some(path.clone()));
        h.draw();
        assert!(path.is_file(), "{gesture}: no project file");
        let project = ProjectWindow::of(h, &path);
        activate(&mut h.cx);
        h.draw();
        project.handle
    };

    let button = h.bounds(format!("pane-{id}-new-button")).center();
    h.click(button, MouseButton::Left);
    h.keys("down enter");
    let first = create(&mut h, "the \"+\" menu", "Plus.toml");
    assert_eq!(h.labels(&pane), strings(&["A"]));

    let end = h.bounds(format!("pane-{id}-tab-bar-drop-target")).center();
    h.double_click(end);
    let second = create(&mut h, "the tab bar", "Tab Bar.toml");
    assert_eq!(h.labels(&pane), strings(&["A"]));

    h.keys("cmd-k w");
    assert!(h.labels(&pane).is_empty());
    let content = h.content(&pane).center();
    h.double_click(content);
    let third = create(&mut h, "the empty pane", "Empty Pane.toml");
    assert!(h.labels(&pane).is_empty());

    assert_eq!(window_count(&mut h), 4);
    assert!(first != second && second != third && first != third);
}

#[gpui_kit::test]
fn create_new_project_writes_a_fresh_project_and_opens_it_in_a_window(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let (create, _) = project_items(&mut h);
    let (_dir, dir) = temp_dir();
    let path = dir.join("Trial.toml");
    let projects = dir.join("forska.ai").join("projects");
    h.cx.update(|_, cx| UserFolder::new(dir.join("forska.ai")).set_global(cx));

    // The save dialog, suggesting "Untitled Project.toml", in the user
    // folder's projects/, made for it.
    choose(&mut h, &*create);
    assert!(h.cx.did_prompt_for_new_path());
    assert!(projects.is_dir());
    h.cx.simulate_new_path_selection(|directory| {
        assert_eq!(directory, projects.as_path());
        Some(path.clone())
    });
    h.draw();
    assert_eq!(UNTITLED_PROJECT_NAME, "Untitled Project.toml");

    // The file holds a fresh 🔬 tab's layout: its three rows, nothing on
    // them.
    let text = std::fs::read_to_string(&path).expect("the project file");
    let layout = Layout::parse(&text).expect("a layout");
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
    // the file's name for a title.
    assert_eq!(window_count(&mut h), 2);
    let mut project = ProjectWindow::of(&mut h, &path);
    assert_eq!(project.tabs(), [[TREE_TITLE]]);
    let (tree, pinned) = project.tree();
    assert!(pinned);
    assert!(
        project
            .cx
            .read(|cx| tree.read(cx).project_state().is_some())
    );
    assert_eq!(project.layout(), layout);
    activate(&mut project.cx);
    let focused = project
        .cx
        .update(|window, cx| tree.read(cx).focus_handle(cx).contains_focused(window, cx));
    assert!(focused);
    let (dock_open, title) = project.workspace.read_with(&project.cx, |workspace, cx| {
        let dock = workspace.left_dock().read(cx);
        (dock.is_open(), workspace.title().cloned())
    });
    assert!(dock_open);
    assert_eq!(title.as_deref(), Some("Trial.toml"));
    assert!(project.cx.debug_bounds("title-bar-title").is_some());
    let panel = project.cx.debug_bounds("left-dock").expect("the dock");
    assert!(panel.size.width > px(0.));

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

    // A second project is suggested in projects/ too, wherever the first
    // went.
    choose(&mut h, &*create);
    let second = projects.join(UNTITLED_PROJECT_NAME);
    h.cx.simulate_new_path_selection(|directory| {
        assert_eq!(directory, projects.as_path());
        Some(second.clone())
    });
    h.draw();
    assert_eq!(window_count(&mut h), 3);
    assert!(second.exists());
}

#[gpui_kit::test]
fn open_project_opens_a_file_in_a_window_once_and_refuses_what_isnt_a_layout(
    cx: &mut TestAppContext,
) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let (_, open) = project_items(&mut h);
    let (_dir, dir) = temp_dir();

    // A project with its rows named, a data source on and a prompt
    // included.
    let route = project::data_sources::SAMPLE_IMPORT_ROUTES[0].1;
    let prompt = "4530d7df-19f1-42ad-8d60-7d2e6498c29a";
    let text = format!(
        r#"rows = [
    {{ id = 1, name = "Sources", kind = "data_sources", data_sources = ["{route}"] }},
    {{ id = 2, name = "Screen", kind = "ai_classifier", prompts = ["{prompt}"] }},
    {{ id = 5, name = "Filter", kind = "ai_analysis", analysis = "ai_filter" }},
]
"#
    );
    let path = dir.join("Review.toml");
    std::fs::write(&path, &text).unwrap();
    let layout = Layout::parse(&text).unwrap();
    h.cx.update(|_, cx| UserFolder::new(dir.join("forska.ai")).set_global(cx));

    // The open dialog, for one file, then a window on it. On macOS the app
    // shows its own, in the user folder's projects/, made for it; tests
    // answer GPUI's, which takes no directory.
    choose(&mut h, &*open);
    assert!(h.cx.did_prompt_for_paths());
    assert!(dir.join("forska.ai").join("projects").is_dir());
    h.cx.simulate_path_prompt_response(|options| {
        assert!(options.files && !options.directories && !options.multiple);
        Some(vec![path.clone()])
    });
    h.draw();
    assert_eq!(window_count(&mut h), 2);
    let mut project = ProjectWindow::of(&mut h, &path);
    assert_eq!(project.layout(), layout);
    let shown = {
        let (tree, _) = project.tree();
        project.cx.read(|cx| {
            let levels = tree.read(cx).levels(cx);
            levels
                .iter()
                .map(|level| level.name.to_string())
                .collect::<Vec<_>>()
        })
    };
    assert_eq!(shown, ["Sources", "Screen", "Filter"]);
    // Opening it changes nothing, so writes nothing.
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text);

    // Opened again from the launch window, it opens no other window: its
    // own comes to the front.
    activate(&mut h.cx);
    assert_ne!(active_window(&mut h), Some(project.handle));
    choose(&mut h, &*open);
    h.cx.simulate_path_prompt_response(|_| Some(vec![path.clone()]));
    h.draw();
    assert_eq!(window_count(&mut h), 2);
    assert_eq!(active_window(&mut h), Some(project.handle));

    // A file that isn't a layout opens nothing, and an alert says why.
    let broken = dir.join("Broken.toml");
    std::fs::write(
        &broken,
        r#"rows = [{ id = 1, kind = "ai_classifier" }, { id = 2 }]"#,
    )
    .unwrap();
    activate(&mut h.cx);
    choose(&mut h, &*open);
    h.cx.simulate_path_prompt_response(|_| Some(vec![broken.clone()]));
    h.draw();
    assert!(h.cx.has_pending_prompt());
    h.cx.simulate_prompt_answer("OK");
    h.draw();
    assert_eq!(window_count(&mut h), 2);
    assert_eq!(h.cx.read(forska::project_windows).len(), 1);
    // The file stays as it was.
    assert!(
        std::fs::read_to_string(&broken)
            .unwrap()
            .contains("ai_classifier")
    );

    // Closing the project window writes what changed at once, and it is
    // no longer open.
    let (tree, _) = project.tree();
    let levels = project.cx.read(|cx| tree.read(cx).setup().levels.clone());
    project
        .cx
        .update(|_, cx| levels.update(cx, |levels, cx| levels.rename(5, "Kept".into(), cx)));
    project.dispatch(Box::new(CloseWindow));
    h.draw();
    assert!(
        std::fs::read_to_string(&path)
            .unwrap()
            .contains("name = \"Kept\"")
    );
    assert_eq!(window_count(&mut h), 1);
    assert!(h.cx.read(forska::project_windows).is_empty());
}

#[gpui_kit::test]
fn open_project_opens_a_json_project_as_the_toml_beside_it(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let (_, open) = project_items(&mut h);
    let (_dir, dir) = temp_dir();
    // A project file from before they were TOML.
    let json = dir.join("Old.json");
    let text = r#"{"rows": [
        {"id": 1, "name": "Sources", "kind": "data_sources", "data_sources": []},
        {"id": 2, "name": "New", "kind": null},
        {"id": 3, "name": "Analysis", "kind": "ai_analysis", "analysis": null}
    ]}"#;
    std::fs::write(&json, text).unwrap();
    let toml = dir.join("Old.toml");

    // It is converted to the .toml beside it, which opens; the JSON file
    // stays as it was.
    let open_json = |h: &mut Harness| {
        activate(&mut h.cx);
        choose(h, &*open);
        h.cx.simulate_path_prompt_response(|_| Some(vec![json.clone()]));
        h.draw();
    };
    open_json(&mut h);
    assert_eq!(window_count(&mut h), 2);
    let mut project = ProjectWindow::of(&mut h, &toml);
    assert_eq!(project.layout(), Layout::parse_json(text).unwrap());
    assert_eq!(
        Layout::parse(&std::fs::read_to_string(&toml).unwrap()),
        Ok(project.layout())
    );
    assert_eq!(std::fs::read_to_string(&json).unwrap(), text);
    let title = project
        .workspace
        .read_with(&project.cx, |workspace, _| workspace.title().cloned());
    assert_eq!(title.as_deref(), Some("Old.toml"));

    // Opened again, its window comes to the front, and the TOML is
    // kept as it is.
    open_json(&mut h);
    assert_eq!(window_count(&mut h), 2);
    assert_eq!(active_window(&mut h), Some(project.handle));
    assert_eq!(h.cx.read(forska::project_windows).len(), 1);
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
    let (_, open) = project_items(&mut h);
    let path = dir.join("Session.toml");
    project::file::create_project_file(&path).unwrap();
    let key = forska::window::project_session_key(&path);

    let open_project = |h: &mut Harness| {
        choose(h, &*open);
        h.cx.simulate_path_prompt_response(|_| Some(vec![path.clone()]));
        h.draw();
        ProjectWindow::of(h, &path)
    };
    let saved_open = |db: &Db| -> serde_json::Value {
        serde_json::from_str(&db.session("projects").expect("the projects open")).unwrap()
    };

    // A new tab in the project window goes in the project's session, not
    // the launch window's.
    let mut project = open_project(&mut h);
    activate(&mut project.cx);
    project
        .workspace
        .update_in(&mut project.cx, |workspace, window, cx| {
            let editor = cx.new(|cx| editor::Editor::untitled(window, cx));
            workspace.add_item_to_active_pane(Box::new(editor), true, window, cx);
        });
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

#[gpui_kit::test]
fn move_to_on_the_untitled_tab_makes_its_window_the_projects(cx: &mut TestAppContext) {
    let (_dir, dir) = temp_dir();
    let db = Db::open(&dir.join("forska.db")).unwrap();
    cx.update(|cx| db.clone().set_global(cx));
    let mut h = Harness::with_tree(cx, &["A"]);
    let projects = dir.join("forska.ai").join("projects");
    h.cx.update(|_, cx| UserFolder::new(dir.join("forska.ai")).set_global(cx));
    h.cx.update(|_, cx| forska::reopen_windows(cx));
    h.draw();
    let handle =
        h.cx.read(forska::untitled_window)
            .expect("the untitled window");
    let mut untitled = ProjectWindow::from_handle(&mut h, handle);
    let (tree, _) = untitled.tree();
    let dot = |window: &mut ProjectWindow| window.cx.read(|cx| tree.read(cx).tab_indicator(cx));

    // Kept in the journal alone, the untitled project's tab shows Zed's
    // unsaved dot, said to screen readers too.
    let unsaved = dot(&mut untitled).expect("the unsaved dot");
    assert_eq!(unsaved.severity, Severity::Unsaved);
    assert!(unsaved.tooltip.starts_with(UNSAVED_LABEL));
    assert!(
        untitled
            .cx
            .debug_bounds(Box::leak(
                format!("tab-indicator-{TREE_TITLE}").into_boxed_str()
            ))
            .is_some()
    );

    // Move To… asks where in the user folder's projects/, suggesting
    // "Untitled Project.toml", and adds .toml to the name typed.
    activate(&mut untitled.cx);
    untitled.dispatch(Box::new(MoveTo));
    assert!(untitled.cx.did_prompt_for_new_path());
    untitled.cx.simulate_new_path_selection(|directory| {
        assert_eq!(directory, projects.as_path());
        Some(projects.join("Moved"))
    });
    untitled.draw();
    h.draw();

    // The window is now the project's: its file holds the layout, it is
    // titled by it, keeps its session under it and opens again as it.
    let path = projects.join("Moved.toml");
    let text = std::fs::read_to_string(&path).expect("the project file");
    assert_eq!(Layout::parse(&text), Ok(untitled.layout()));
    assert_eq!(h.cx.read(forska::untitled_window), None);
    assert_eq!(h.cx.read(forska::project_windows), [(handle, path.clone())]);
    let (title, key) = untitled.workspace.read_with(&untitled.cx, |workspace, _| {
        (
            workspace.title().cloned(),
            workspace.session_key().to_string(),
        )
    });
    assert_eq!(title.as_deref(), Some("Moved.toml"));
    assert_eq!(key, forska::window::project_session_key(&path));
    assert!(db.session(&key).is_some());
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&db.session("projects").unwrap()).unwrap(),
        serde_json::json!({ "untitled": false, "open": [path] })
    );
    assert_eq!(dot(&mut untitled), None);
}
