//! The app's menus, zooming and the settings pages.

use std::sync::{Arc, Mutex};

use gpui_kit::component::input as text;
use gpui_kit::{Action, KeyContext, OwnedMenu, base::test_support};
use project::app_folders::{AppFolders, FileManager};
use project::file::NAME_FIELD_LABEL;
use workspace::app_actions::{Minimize, OpenSettingsFolder, Zoom};
use workspace::workspace_actions::NewProject;

use super::projects::{answer, choose, dialog_open, temp_dir};
use super::*;

#[gpui_kit::test]
fn the_view_menu_toggles_the_left_dock(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx, &["A"]);
    let menus = h.cx.update(|_, cx| {
        cx.set_menus(app_menus());
        cx.get_menus().expect("the test platform keeps its menus")
    });
    let names: Vec<_> = menus.iter().map(|menu| menu.name.to_string()).collect();
    assert_eq!(names, ["forska.ai", "File", "Edit", "View", "Window"]);
    assert_eq!(APP_NAME, "forska.ai");

    // Zed's zoom items first, then a separator and Zed's label, and nothing
    // else in View for now.
    let action = match menus[3].items.as_slice() {
        [
            zoom @ ..,
            OwnedMenuItem::Separator,
            OwnedMenuItem::Action { name, action, .. },
        ] => {
            let zoom: Vec<_> = zoom
                .iter()
                .map(|item| match item {
                    OwnedMenuItem::Action { name, action, .. } => (name.clone(), action),
                    _ => panic!("View's zoom items are actions"),
                })
                .collect();
            let names: Vec<_> = zoom.iter().map(|(name, _)| name.as_str()).collect();
            assert_eq!(
                names,
                ["Zoom In", "Zoom Out", "Reset Zoom", "Reset All Zoom"]
            );
            assert!(zoom[0].1.partial_eq(&IncreaseBufferFontSize));
            assert!(zoom[1].1.partial_eq(&DecreaseBufferFontSize));
            assert!(zoom[2].1.partial_eq(&ResetBufferFontSize));
            assert!(zoom[3].1.partial_eq(&ResetAllZoom));
            assert_eq!(name, "Toggle Left Dock");
            assert!(action.partial_eq(&ToggleLeftDock));
            action.boxed_clone()
        }
        items => panic!("View holds {} items", items.len()),
    };
    // macOS shows the earliest binding for the item's action: cmd-b. The
    // platform modifier prints as "super" off macOS, so compare its parts.
    let shortcut = h.cx.update(|_, cx| {
        cx.key_bindings()
            .borrow()
            .bindings_for_action(&ToggleLeftDock)
            .next()
            .map(|binding| {
                binding
                    .keystrokes()
                    .iter()
                    .map(|k| (k.inner().modifiers, k.inner().key.clone()))
                    .collect::<Vec<_>>()
            })
    });
    assert_eq!(
        shortcut,
        Some(vec![(Modifiers::command(), "b".to_string())])
    );

    // Choosing it dispatches to the focused window, as the menu bar does.
    assert!(!h.dock_open());
    h.cx.update(|window, cx| window.dispatch_action(action.boxed_clone(), cx));
    h.draw();
    assert!(h.dock_open());
    h.cx.update(|window, cx| window.dispatch_action(action.boxed_clone(), cx));
    h.draw();
    assert!(!h.dock_open());
}

#[gpui_kit::test]
fn the_zoom_keys_and_menu_items_adjust_the_sessions_font_size(cx: &mut TestAppContext) {
    zoom_keys_adjust_the_font_size(cx, Keymap::MacOs, ["cmd-=", "cmd-+", "cmd--", "cmd-0"]);
}

#[gpui_kit::test]
fn the_linux_zoom_keys_adjust_the_font_size(cx: &mut TestAppContext) {
    zoom_keys_adjust_the_font_size(cx, Keymap::Linux, ["ctrl-=", "ctrl-+", "ctrl--", "ctrl-0"]);
}

#[gpui_kit::test]
fn the_windows_zoom_keys_adjust_the_font_size(cx: &mut TestAppContext) {
    let keys = ["ctrl-=", "ctrl-shift-=", "ctrl--", "ctrl-0"];
    zoom_keys_adjust_the_font_size(cx, Keymap::Windows, keys);
}

/// Zed's zoom keys in `keymap`: both of its zoom-in keys, zoom out and
/// reset, then Reset All Zoom from the View menu.
fn zoom_keys_adjust_the_font_size(cx: &mut TestAppContext, keymap: Keymap, keys: [&str; 4]) {
    let mut h = Harness::with_keymap(cx, &["A"], keymap);
    let size = |h: &mut Harness| h.cx.read(|cx| zoom::zoom(cx).buffer_font_size());
    let [zoom_in, zoom_in_too, zoom_out, reset] = keys;
    assert_eq!(size(&mut h), BUFFER_FONT_SIZE);
    // A pixel a step.
    h.keys(zoom_in);
    h.keys(zoom_in_too);
    assert_eq!(size(&mut h), BUFFER_FONT_SIZE + px(2.));
    h.keys(zoom_out);
    assert_eq!(size(&mut h), BUFFER_FONT_SIZE + px(1.));
    h.keys(reset);
    assert_eq!(size(&mut h), BUFFER_FONT_SIZE);
    // Never smaller than Zed's 6px.
    for _ in 0..20 {
        h.keys(zoom_out);
    }
    assert_eq!(size(&mut h), px(6.));
    // Reset All Zoom, which has no key, from the View menu.
    h.cx.update(|window, cx| window.dispatch_action(Box::new(ResetAllZoom), cx));
    assert_eq!(size(&mut h), BUFFER_FONT_SIZE);
}

/// Whether `actual` is `expected` laid out on whole device pixels.
fn assert_laid_out(actual: Pixels, expected: Pixels, what: &str) {
    assert!(
        (actual - expected).abs() <= px(0.5),
        "{what}: {actual:?}, expected about {expected:?}"
    );
}

#[gpui_kit::test]
fn zooming_scales_the_pages_but_not_the_tab_bar(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let tree_tab = h.tab(TREE_TITLE);
    let content = h.content(&pane);
    let add = h.bounds("tree-level-0-add".into());
    assert_eq!(add.size, size(unzoomed(NODE_WIDTH), unzoomed(NODE_HEIGHT)));
    assert!(h.drawn("tree-level-0-description".into()));

    // Two steps in: the buffer font size 17px, and the page drawn at a rem
    // size zoomed as much, 16 × 17 / 15.
    h.keys("cmd-=");
    h.keys("cmd-+");
    let rem = h.cx.read(|cx| zoom::zoom(cx).page_rem_size());
    assert_eq!(rem, UI_FONT_SIZE * (17. / 15.));
    let zoomed = h.bounds("tree-level-0-add".into());
    assert_laid_out(zoomed.size.width, NODE_WIDTH.to_pixels(rem), "box width");
    assert_laid_out(zoomed.size.height, NODE_HEIGHT.to_pixels(rem), "box height");
    // From the page's top, the first row is as much further down.
    assert_laid_out(
        zoomed.top() - content.top(),
        LEVELS_TOP.to_pixels(rem),
        "the first row's top",
    );
    // The tab bar and the pane stay as they were.
    assert_eq!(h.tab(TREE_TITLE), tree_tab);
    assert_eq!(h.content(&pane), content);

    // Every page zooms together: the Data Source page, opened now, has its
    // header at the same zoom.
    h.click(zoomed.center(), MouseButton::Left);
    assert_eq!(h.active_label(&pane).as_deref(), Some("Data Source"));
    let header = h.bounds("data-sources-header".into());
    assert_laid_out(header.size.height, rems(2.5).to_pixels(rem), "header");
    // Back on the 🔬 page, zoomed far in, the description no longer fits
    // beside the box, as on a narrower page.
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    for _ in 0..18 {
        h.keys("cmd-=");
    }
    assert!(!h.drawn("tree-level-0-description".into()));

    // cmd-0 puts the page back as it was.
    h.keys("cmd-0");
    assert_eq!(h.bounds("tree-level-0-add".into()), add);
    assert!(h.drawn("tree-level-0-description".into()));
    assert_eq!(h.tab(TREE_TITLE), tree_tab);
}

#[gpui_kit::test]
fn the_app_menu_opens_the_settings_pages(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx, &["A", "B"]);
    let pane = h.active_pane();
    let menus = h.cx.update(|_, cx| {
        cx.set_menus(app_menus());
        cx.get_menus().expect("the test platform keeps its menus")
    });

    // As Zed's: a Settings submenu, then Quit, named for the app. Settings
    // ends with Open Settings Folder, after a separator.
    let (settings, project) = match menus[0].items.as_slice() {
        [
            OwnedMenuItem::Submenu(submenu),
            OwnedMenuItem::Separator,
            OwnedMenuItem::Action { name, action, .. },
        ] => {
            assert_eq!(submenu.name.as_ref(), "Settings");
            assert_eq!(name, "Quit forska.ai");
            assert!(action.partial_eq(&Quit));
            match submenu.items.as_slice() {
                [
                    OwnedMenuItem::Action {
                        name: open,
                        action: settings,
                        ..
                    },
                    OwnedMenuItem::Action {
                        name: open_project,
                        action: project,
                        ..
                    },
                    OwnedMenuItem::Separator,
                    OwnedMenuItem::Action {
                        name: open_folder,
                        action: folder,
                        ..
                    },
                ] => {
                    assert_eq!(
                        (open.as_str(), open_project.as_str(), open_folder.as_str()),
                        (
                            "Open Settings",
                            "Open Project Settings",
                            "Open Settings Folder"
                        )
                    );
                    assert!(settings.partial_eq(&OpenSettings));
                    assert!(project.partial_eq(&OpenProjectSettings));
                    assert!(folder.partial_eq(&OpenSettingsFolder));
                    (settings.boxed_clone(), project.boxed_clone())
                }
                items => panic!("Settings holds {} items", items.len()),
            }
        }
        items => panic!("the app menu holds {} items", items.len()),
    };

    // Open Settings opens a Settings tab after the active one, active and
    // focused, as the menu bar dispatches it to the focused window.
    h.cx.update(|window, cx| window.dispatch_action(settings.boxed_clone(), cx));
    h.draw();
    assert_eq!(h.labels(&pane), strings(&["A", "B", "Settings"]));
    assert_eq!(h.active_label(&pane).as_deref(), Some("Settings"));
    assert!(h.pane_focused(&pane));

    // Open Project Settings opens its own.
    h.cx.update(|window, cx| window.dispatch_action(project.boxed_clone(), cx));
    h.draw();
    assert_eq!(
        h.labels(&pane),
        strings(&["A", "B", "Settings", "Project Settings"])
    );
    assert_eq!(h.active_label(&pane).as_deref(), Some("Project Settings"));

    // Each shows its open page rather than opening another; cmd-, opens
    // Settings, as in Zed.
    let a = h.tab("A").center();
    h.click(a, MouseButton::Left);
    h.keys("cmd-,");
    assert_eq!(h.active_label(&pane).as_deref(), Some("Settings"));
    h.cx.update(|window, cx| window.dispatch_action(project.boxed_clone(), cx));
    h.draw();
    assert_eq!(h.active_label(&pane).as_deref(), Some("Project Settings"));
    assert_eq!(h.labels(&pane).len(), 4);
}

#[gpui_kit::test]
fn open_settings_folder_shows_the_project_files_in_the_file_manager(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx, &["A"]);
    let pane = h.active_pane();
    let (_temp, dir) = projects::temp_dir();
    let opened = Arc::new(Mutex::new(Vec::new()));
    h.cx.update(|_, cx| {
        AppFolders::new(dir.clone()).set_global(cx);
        let opened = opened.clone();
        FileManager::new(move |path| opened.lock().unwrap().push(path.to_path_buf()))
            .set_global(cx);
    });
    let projects = dir.join("projects");
    assert!(!projects.exists());

    // The folder of the project files, made for it, and the window keeps
    // its tabs. The app handles it, as it would with no window open.
    h.cx.update(|window, cx| window.dispatch_action(Box::new(OpenSettingsFolder), cx));
    h.draw();
    assert_eq!(*opened.lock().unwrap(), std::slice::from_ref(&projects));
    assert!(projects.is_dir());
    assert_eq!(h.labels(&pane), strings(&["A"]));
    assert!(h.cx.update(|_, cx| cx.is_action_available(&OpenSettingsFolder)));
}

#[gpui_kit::test]
fn the_settings_pages_hold_the_providers_and_the_project_models(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx, &["A"]);
    let pane = h.active_pane();
    let page = |h: &mut Harness| {
        h.cx.read(|cx| {
            pane.read(cx)
                .active_item()
                .and_then(|item| item.to_any_view().downcast::<SettingsPage>().ok())
                .expect("a settings page")
        })
    };

    // Settings lists the providers as the web app's /providers page does,
    // each with its kind and its details, under a Providers heading with
    // the "Add Provider" button on its right.
    h.keys("cmd-,");
    assert_eq!(h.active_label(&pane).as_deref(), Some("Settings"));
    let settings = page(&mut h);
    let providers = h.cx.read(|cx| settings.read(cx).providers().clone());
    let (count, first, sglang) = h.cx.read(|cx| {
        let providers = providers.read(cx).providers();
        let sglang = providers
            .iter()
            .find(|provider| provider.kind == "SGLang")
            .cloned()
            .expect("an SGLang provider");
        (providers.len(), providers[0].clone(), sglang)
    });
    assert_eq!(count, 7);
    assert_eq!(
        (first.label.as_ref(), first.kind.as_ref()),
        ("Anthropic", "Anthropic")
    );
    assert!(first.enabled);
    let keys: Vec<_> = first.details.iter().map(|(key, _)| *key).collect();
    assert_eq!(
        keys,
        [
            "Base URL",
            "Auth",
            "Prompts in progress limit",
            "Secret",
            "Worker URLs",
            "Last check"
        ]
    );
    assert_eq!(first.details[3].1, "Key stored");
    assert_eq!(first.details[5].1, "2026-04-24 19:32 UTC");
    // Only SGLang and vLLM say how they find their workers.
    assert_eq!(
        sglang
            .details
            .last()
            .map(|(key, value)| (*key, value.as_ref())),
        Some(("Worker mode", "Runtime-only"))
    );
    let content = h.content(&pane);
    let section = h.bounds("providers".into());
    let button = h.bounds("add-provider-button".into());
    let row = h.bounds("provider-0".into());
    assert!(section.contains(&row.center()) && button.bottom() < row.top());
    assert!(
        (section.right() - button.right()).abs() <= px(0.5),
        "{button:?}"
    );
    assert!(content.contains(&section.origin));

    // Its switch turns a provider off and on again.
    let off = h.bounds("provider-0-thumb".into());
    let switch = h.bounds("provider-0-enabled".into()).center();
    h.click(switch, MouseButton::Left);
    assert!(!h.cx.read(|cx| providers.read(cx).providers()[0].enabled));
    assert!(h.bounds("provider-0-thumb".into()).left() < off.left());
    h.click(switch, MouseButton::Left);
    assert!(h.cx.read(|cx| providers.read(cx).providers()[0].enabled));

    // Above the providers, a Projects section's switch turns "Continue
    // playing on open" off and on again; it starts on.
    let user = h.cx.read(|cx| settings.read(cx).user().clone());
    let continue_playing = |h: &mut Harness| h.cx.read(|cx| user.read(cx).continue_playing);
    assert!(continue_playing(&mut h));
    let projects = h.bounds("projects-settings".into());
    let row = h.bounds("continue-playing".into());
    assert!(projects.contains(&row.center()) && projects.bottom() < section.top());
    let on = h.bounds("continue-playing-thumb".into());
    let switch = h.bounds("continue-playing-enabled".into());
    assert!(
        (row.right() - switch.right()).abs() <= px(12.5),
        "{switch:?}"
    );
    h.click(switch.center(), MouseButton::Left);
    assert!(!continue_playing(&mut h));
    assert!(h.bounds("continue-playing-thumb".into()).left() < on.left());
    h.click(switch.center(), MouseButton::Left);
    assert!(continue_playing(&mut h));

    // Project Settings has an AI suggestions section and, under it, a
    // Default AI Classifier model section and a Default Analysis or transformation
    // model section, each "Using model:" and a select of the models in the
    // web app's order, all but Codex's by name and then Codex's, the first
    // picked.
    h.cx.update(|window, cx| window.dispatch_action(Box::new(OpenProjectSettings), cx));
    h.draw();
    assert_eq!(h.active_label(&pane).as_deref(), Some("Project Settings"));
    let settings = page(&mut h);
    let project = h.cx.read(|cx| settings.read(cx).project().clone());
    let (labels, picked) = h.cx.read(|cx| {
        let project = project.read(cx);
        let labels: Vec<String> = project
            .models()
            .iter()
            .map(|model| model.label.to_string())
            .collect();
        let picked = ModelRole::ALL.map(|role| project.model(role).cloned());
        (labels, picked)
    });
    assert_eq!(
        ModelRole::ALL.map(ModelRole::title),
        [
            "AI suggestions",
            "Default AI Classifier model",
            "Default Analysis or transformation model"
        ]
    );
    assert_eq!(labels.len(), 16);
    assert_eq!(labels[0], "Claude Opus 4.7 (thinking: max)");
    let codex = labels.iter().position(|label| label.starts_with("Codex:"));
    assert_eq!(codex, Some(8));
    assert!(labels[8..].iter().all(|label| label.starts_with("Codex:")));
    let first_id = h.cx.read(|cx| project.read(cx).models()[0].id.clone());
    assert_eq!(picked, ModelRole::ALL.map(|_| Some(first_id.clone())));
    let label = h.bounds("ai-suggestions-label".into());
    let select = h.bounds("ai-suggestions-model".into());
    assert!(label.right() < select.left());
    assert!((label.center().y - select.center().y).abs() <= px(1.));
    let suggestions = h.bounds("ai-suggestions".into());
    let classifier = h.bounds("default-ai-classifier".into());
    let classifier_select = h.bounds("default-ai-classifier-model".into());
    let analysis = h.bounds("default-ai-analysis".into());
    let analysis_select = h.bounds("default-ai-analysis-model".into());
    assert!(suggestions.bottom() < classifier.top());
    assert!(classifier.bottom() < analysis.top());
    for other in [classifier_select, analysis_select] {
        assert_eq!(
            (other.left(), other.right()),
            (select.left(), select.right())
        );
    }

    // Picking another model in a select sets it for that section only, and
    // it outlives the page.
    h.click(classifier_select.center(), MouseButton::Left);
    h.keys("down");
    h.keys("down");
    h.keys("enter");
    h.click(select.center(), MouseButton::Left);
    h.keys("down");
    h.keys("enter");
    h.click(analysis_select.center(), MouseButton::Left);
    h.keys("down");
    h.keys("down");
    h.keys("down");
    h.keys("enter");
    let model =
        |ix: usize, h: &mut Harness| h.cx.read(|cx| project.read(cx).models()[ix].id.clone());
    let expected = [1, 2, 3].map(|ix| Some(model(ix, &mut h)));
    let picked = |h: &mut Harness| {
        h.cx.read(|cx| ModelRole::ALL.map(|role| project.read(cx).model(role).cloned()))
    };
    assert_eq!(picked(&mut h), expected);
    h.keys("cmd-w");
    h.cx.update(|window, cx| window.dispatch_action(Box::new(OpenProjectSettings), cx));
    h.draw();
    assert_eq!(h.active_label(&pane).as_deref(), Some("Project Settings"));
    assert_eq!(picked(&mut h), expected);
}

/// The app's menu named `name`, as the platform keeps it.
fn menu(h: &mut Harness, name: &str) -> OwnedMenu {
    h.cx.update(|_, cx| {
        cx.set_menus(app_menus());
        cx.get_menus().expect("the test platform keeps its menus")
    })
    .into_iter()
    .find(|menu| menu.name.as_ref() == name)
    .unwrap_or_else(|| panic!("a {name} menu"))
}

/// Each row of `menu`: its name and action, and `None` for a separator.
fn rows(menu: &OwnedMenu) -> Vec<Option<(String, Box<dyn Action>)>> {
    menu.items
        .iter()
        .map(|item| match item {
            OwnedMenuItem::Action { name, action, .. } => {
                Some((name.to_string(), action.boxed_clone()))
            }
            OwnedMenuItem::Separator => None,
            _ => panic!("{} holds actions and separators", menu.name),
        })
        .collect()
}

/// Edit's actions, top to bottom: gpui-component's text input's.
fn edit_actions() -> [Box<dyn Action>; 7] {
    [
        Box::new(text::Undo),
        Box::new(text::Redo),
        Box::new(text::Cut),
        Box::new(text::Copy),
        Box::new(text::Paste),
        Box::new(text::SelectAll),
        Box::new(text::Search),
    ]
}

/// Which of Edit's items are on in the window, top to bottom, as GPUI
/// tells the macOS menu bar: an element on the focused path handles it.
fn edit_on(h: &mut Harness) -> [bool; 7] {
    h.cx.update(|window, cx| edit_actions().map(|action| window.is_action_available(&*action, cx)))
}

/// Whether Window's Minimize and Zoom are on in the window.
fn window_on(h: &mut Harness) -> [bool; 2] {
    h.cx.update(|window, cx| {
        [
            window.is_action_available(&Minimize, cx),
            window.is_action_available(&Zoom, cx),
        ]
    })
}

#[gpui_kit::test]
fn the_edit_and_window_menus_hold_zeds_items_with_its_keys(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx, &["A"]);

    // Zed's Edit, less what has no counterpart here, with Select All from
    // its Selection menu.
    let edit = rows(&menu(&mut h, "Edit"));
    let names: Vec<_> = edit
        .iter()
        .map(|row| row.as_ref().map(|(name, _)| name.as_str()))
        .collect();
    assert_eq!(
        names,
        [
            Some("Undo"),
            Some("Redo"),
            None,
            Some("Cut"),
            Some("Copy"),
            Some("Paste"),
            None,
            Some("Select All"),
            Some("Find"),
        ]
    );
    let actions: Vec<_> = edit.iter().flatten().map(|(_, action)| action).collect();
    for (action, expected) in actions.iter().zip(edit_actions()) {
        assert!(action.partial_eq(&*expected), "{}", action.name());
    }

    // Zed's Window: Minimize and Zoom, then a separator for the windows
    // macOS lists.
    let window = rows(&menu(&mut h, "Window"));
    match window.as_slice() {
        [Some((minimize, a)), Some((zoom, b)), None] => {
            assert_eq!((minimize.as_str(), zoom.as_str()), ("Minimize", "Zoom"));
            assert!(a.partial_eq(&Minimize) && b.partial_eq(&Zoom));
        }
        rows => panic!("Window holds {} rows", rows.len()),
    }

    // The keys the macOS menu bar shows, with gpui-component's bindings,
    // bound first, in the keymap: the first an action has that applies
    // with no context or in a workspace's editor, else its first.
    // gpui-component binds its own platform's keys, so only on macOS.
    if cfg!(target_os = "macos") {
        let mut editor = KeyContext::new_with_defaults();
        for name in ["Workspace", "Pane", "Editor"] {
            editor.add(name);
        }
        let contexts = [editor];
        let shown: Vec<_> = edit
            .iter()
            .chain(&window)
            .flatten()
            .map(|(name, action)| {
                let key = h.cx.update(|_, cx| {
                    let keymap = cx.key_bindings();
                    let keymap = keymap.borrow();
                    let bindings: Vec<_> = keymap.bindings_for_action(&**action).collect();
                    bindings
                        .iter()
                        .find(|binding| {
                            binding
                                .predicate()
                                .is_none_or(|predicate| predicate.eval(&contexts))
                        })
                        .or(bindings.first())
                        .map(|binding| workspace::binding_label(binding))
                });
                (name.as_str(), key)
            })
            .collect();
        let key = |key: &str| Some(key.to_string());
        assert_eq!(
            shown,
            [
                ("Undo", key("⌘Z")),
                ("Redo", key("⇧⌘Z")),
                ("Cut", key("⌘X")),
                ("Copy", key("⌘C")),
                ("Paste", key("⌘V")),
                ("Select All", key("⌘A")),
                ("Find", key("⌘F")),
                ("Minimize", key("⌘M")),
                ("Zoom", None),
            ]
        );
    }
}

#[gpui_kit::test]
fn the_edit_menu_edits_the_focused_editor(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);

    // A placeholder tab, focused, has no text field: Edit is greyed out
    // but for Copy, which gpui-component's root takes for text selected on
    // a page, and Window isn't.
    let copy_only = [false, false, false, true, false, false, false];
    assert_eq!(edit_on(&mut h), copy_only);
    assert_eq!(window_on(&mut h), [true; 2]);

    // The 🔬 page's TOML view, a code editor, focused, takes them all.
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    h.toggle_toml();
    let view = h.toml_views()[0].clone();
    let state = h.cx.read(|cx| view.read(cx).state().clone());
    assert!(h.cx.update(|window, cx| view.focus_handle(cx).is_focused(window)));
    assert_eq!(edit_on(&mut h), [true; 7]);
    assert_eq!(window_on(&mut h), [true; 2]);
    let toml = h.toml_text(&view);

    // Undo takes back what was typed, and Redo types it again.
    h.cx.simulate_input("# ");
    h.draw();
    let typed = format!("# {toml}");
    assert_eq!(h.toml_text(&view), typed);
    choose(&mut h, &text::Undo);
    assert_eq!(h.toml_text(&view), toml);
    choose(&mut h, &text::Redo);
    assert_eq!(h.toml_text(&view), typed);

    // Select All selects the text, Copy puts it on the clipboard, Cut
    // takes it out too, and Paste puts it back.
    choose(&mut h, &text::SelectAll);
    let selected = h.cx.read(|cx| state.read(cx).selected_text().to_string());
    assert_eq!(selected, typed);
    let clipboard = |h: &mut Harness| {
        h.cx.read_from_clipboard()
            .and_then(|item| item.text())
            .unwrap_or_default()
    };
    h.cx.write_to_clipboard(ClipboardItem::new_string("before".into()));
    choose(&mut h, &text::Copy);
    assert_eq!(clipboard(&mut h), typed);
    assert_eq!(h.toml_text(&view), typed);
    h.cx.write_to_clipboard(ClipboardItem::new_string("before".into()));
    choose(&mut h, &text::Cut);
    assert_eq!(clipboard(&mut h), typed);
    assert_eq!(h.toml_text(&view), "");
    choose(&mut h, &text::Paste);
    assert_eq!(h.toml_text(&view), typed);
    choose(&mut h, &text::Undo);
    assert_eq!(h.toml_text(&view), "");

    // With nothing focused, nothing handles Edit's items.
    h.cx.update(|window, cx| window.blur(cx));
    h.draw();
    assert_eq!(edit_on(&mut h), [false; 7]);
}

#[gpui_kit::test]
fn the_edit_menu_edits_a_text_field(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let (_dir, dir) = temp_dir();
    h.cx.update(|_, cx| AppFolders::new(dir.join("forska.ai")).set_global(cx));

    // Create New Project…'s name dialog, a single-line field holding the
    // name offered, selected, focused.
    choose(&mut h, &NewProject);
    assert!(dialog_open(&mut h));
    let field = |h: &mut Harness| {
        h.cx.update(|window, _| {
            test_support::snapshots(window)
                .into_iter()
                .find(|item| item.label() == Some(NAME_FIELD_LABEL))
                .and_then(|item| item.value().map(str::to_string))
                .expect("the name field's value")
        })
    };
    let offered = field(&mut h);
    assert!(!offered.is_empty());
    // Find has no find bar to open here, but the field takes the rest.
    assert_eq!(edit_on(&mut h)[..6], [true; 6]);

    // Copy, then typing over it, then Undo and Redo.
    choose(&mut h, &text::Copy);
    let clipboard = |h: &mut Harness| h.cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(clipboard(&mut h), Some(offered.clone()));
    // gpui-component's input undoes the key that replaced the selection
    // apart from the typing after it.
    h.cx.simulate_input("Trial");
    h.draw();
    assert_eq!(field(&mut h), "Trial");
    choose(&mut h, &text::Undo);
    assert_eq!(field(&mut h), "T");
    choose(&mut h, &text::Undo);
    assert_eq!(field(&mut h), offered);
    choose(&mut h, &text::Redo);
    choose(&mut h, &text::Redo);
    assert_eq!(field(&mut h), "Trial");

    // Select All and Cut empty it; Paste puts back what was cut.
    choose(&mut h, &text::SelectAll);
    choose(&mut h, &text::Cut);
    assert_eq!(field(&mut h), "");
    assert_eq!(clipboard(&mut h).as_deref(), Some("Trial"));
    choose(&mut h, &text::Paste);
    choose(&mut h, &text::Paste);
    assert_eq!(field(&mut h), "TrialTrial");
    answer(&mut h, "", "escape");
    assert!(!dialog_open(&mut h));
}

#[gpui_kit::test]
fn the_edit_and_window_menus_are_off_with_no_window_open(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        forska::init_with_keymap(cx, Keymap::MacOs);
        // As the menu bar asks: no window, so nothing handles them.
        for action in edit_actions() {
            assert!(!cx.is_action_available(&*action), "{}", action.name());
        }
        assert!(!cx.is_action_available(&Minimize));
        assert!(!cx.is_action_available(&Zoom));
    });
}
