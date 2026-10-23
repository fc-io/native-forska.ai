//! End-to-end tests of the release binary with real input. Each test
//! launches `target/release/forska`, drives it with CoreGraphics
//! mouse and key events, and reads the result back through the macOS
//! accessibility API: tab titles and order per pane, the pane count, the
//! dock's presence and width, an editor's text, the agent panel's buttons
//! and messages, and the size of a page's box as it zooms, and what a
//! launch after the app was killed brings back. The agent panel answers from a script
//! (`FORSKA_AGENT_BACKEND=scripted`), not the Claude Code CLI. Each launch
//! has its own data directory (`FORSKA_DATA_DIR`) under
//! `target/forska-e2e/data/`, and its user folder (`FORSKA_USER_DIR`) in
//! it.
//!
//! ```sh
//! cargo test -p forska --test e2e -- --ignored --test-threads=1
//! ```
//!
//! They are ignored by default, because they take over the mouse and
//! keyboard and need:
//!
//! - an unlocked screen;
//! - the Accessibility permission (System Settings → Privacy & Security →
//!   Accessibility) for the app that runs cargo, such as Terminal. macOS
//!   checks the app responsible for the process, not the test binary;
//! - for screenshots of failures, Screen Recording (Privacy & Security →
//!   Screen Recording) for the same app.
//!
//! The tests build the release binary first; `FORSKA_WORKSPACE_BIN` points
//! them at another. When a test fails, a screenshot of the window and the
//! last accessibility tree go to `target/forska-e2e/`. The app is
//! killed when a test ends, passing or not.

#![cfg(target_os = "macos")]

mod app;
mod input;
mod saving;
mod ui;

use std::{
    fmt::Write as _,
    path::{Path, PathBuf},
    process::{Child, Command},
    ptr::NonNull,
    sync::{Mutex, OnceLock},
    thread::sleep,
    time::{Duration, Instant},
};

use objc2_application_services::{AXError, AXIsProcessTrusted, AXUIElement, AXValue, AXValueType};
use objc2_core_foundation::{
    CFArray, CFBoolean, CFDictionary, CFNumber, CFRetained, CFString, CFType, CGPoint, CGSize,
};
use objc2_core_graphics::{
    CGDisplayIsAsleep, CGMainDisplayID, CGPreflightScreenCaptureAccess,
    CGSessionCopyCurrentDictionary, CGWindowListCopyWindowInfo, CGWindowListOption, kCGWindowLayer,
    kCGWindowNumber, kCGWindowOwnerPID,
};

use app::App;
use ui::{Element, Node, Point, Rect, Ui, point};

/// The 🔬 tab's title in the accessibility tree: its label, which screen
/// readers read rather than the emoji.
const TREE: &str = project::tree::TREE_LABEL;
/// The tabs of the placeholder demo (`FORSKA_WORKSPACE_DEMO=placeholders`),
/// as it opens: the permanent 🔬 tab, then five placeholders, the last
/// active.
const INITIAL_TABS: [&str; 6] = [
    TREE,
    "Untitled 1",
    "Untitled 2",
    "Untitled 3",
    "Untitled 4",
    "Untitled 5",
];
/// The 🔬 page's box for adding a data source, as screen readers read it.
const ADD_DATA_SOURCE: &str = "Add Data Source";
/// The tabs of the default demo: the 🔬 tab, which is active, then a
/// Markdown file.
const EDITOR_TABS: [&str; 2] = [TREE, "Welcome.md"];
/// The dock's width as it opens: Zed's project panel default.
const DOCK_WIDTH: f64 = 240.;
/// How long a step may take to show in the accessibility tree.
const TIMEOUT: Duration = Duration::from_secs(5);

/// One test at a time, even without `--test-threads=1`: they share the
/// mouse and keyboard.
static INPUT: Mutex<()> = Mutex::new(());

#[test]
#[ignore = "drives the real app: needs Accessibility permission and the mouse"]
fn drag_a_tab_to_reorder() {
    let mut app = App::launch("drag_a_tab_to_reorder");
    let ui = app.ui();
    let from = ui.tab("Untitled 1").frame.center();
    let to = ui.tab("Untitled 4").frame.center();
    input::drag(from, to);

    // Dragging right drops after the target, as in Zed.
    let ui = app.wait("Untitled 1 after Untitled 4", |ui| {
        ui.titles()
            == [[
                TREE,
                "Untitled 2",
                "Untitled 3",
                "Untitled 4",
                "Untitled 1",
                "Untitled 5",
            ]]
    });
    assert_eq!(ui.panes.len(), 1);
    assert_eq!(ui.selected(0), Some("Untitled 1"));
}

#[test]
#[ignore = "drives the real app: needs Accessibility permission and the mouse"]
fn drag_a_tab_onto_the_right_edge_to_split() {
    let mut app = App::launch("drag_a_tab_onto_the_right_edge_to_split");
    let ui = app.ui();
    let content = ui.panes[0].content.expect("the pane shows its active tab");
    let from = ui.tab("Untitled 2").frame.center();
    input::drag(from, point(content.right() - 10., content.center().y));

    let ui = app.wait("a second pane", |ui| ui.panes.len() == 2);
    assert_eq!(
        ui.titles(),
        [
            vec![TREE, "Untitled 1", "Untitled 3", "Untitled 4", "Untitled 5"],
            vec!["Untitled 2"],
        ]
    );
    assert!(
        ui.panes[1].frame.x > ui.panes[0].frame.x,
        "the new pane is on the right: {:?}",
        ui.panes
    );
    assert_eq!(ui.dividers.len(), 1);
    assert_eq!(ui.selected(1), Some("Untitled 2"));
    assert!(ui.dock.is_some(), "the dock stays open");
}

#[test]
#[ignore = "drives the real app: needs Accessibility permission and the mouse"]
fn close_tabs_with_the_button_a_middle_click_and_cmd_w() {
    let mut app = App::launch("close_tabs_with_the_button_a_middle_click_and_cmd_w");

    // The close button shows while the tab is hovered.
    let ui = app.ui();
    let tab = ui.tab("Untitled 2");
    input::move_to(tab.frame.center());
    sleep(Duration::from_millis(200));
    let close = tab.close.expect("the tab has a close button");
    input::click(close.center());
    let ui = app.wait("Untitled 2 closed", |ui| {
        ui.titles() == [[TREE, "Untitled 1", "Untitled 3", "Untitled 4", "Untitled 5"]]
    });
    assert_eq!(
        ui.selected(0),
        Some("Untitled 5"),
        "closing an inactive tab keeps the active one"
    );

    input::middle_click(ui.tab("Untitled 3").frame.center());
    app.wait("Untitled 3 closed", |ui| {
        ui.titles() == [[TREE, "Untitled 1", "Untitled 4", "Untitled 5"]]
    });

    input::key(input::KEY_W, input::COMMAND);
    let ui = app.wait("Untitled 5 closed", |ui| {
        ui.titles() == [[TREE, "Untitled 1", "Untitled 4"]]
    });
    assert_eq!(
        ui.selected(0),
        Some("Untitled 4"),
        "the previously active tab"
    );
}

#[test]
#[ignore = "drives the real app: needs Accessibility permission and the mouse"]
fn cmd_b_twice_hides_and_shows_the_dock() {
    let mut app = App::launch("cmd_b_twice_hides_and_shows_the_dock");
    let ui = app.ui();
    let dock = ui.dock.expect("the dock starts open");
    assert_near(dock.width, DOCK_WIDTH, "dock width");

    input::key(input::KEY_B, input::COMMAND);
    let ui = app.wait("the dock closes", |ui| ui.dock.is_none());
    assert!(ui.dock_handle.is_none());
    assert_near(ui.panes[0].frame.x, ui.window.x, "the centre's left edge");

    input::key(input::KEY_B, input::COMMAND);
    let ui = app.wait("the dock opens", |ui| ui.dock.is_some());
    assert_near(ui.dock.unwrap().width, DOCK_WIDTH, "dock width");
    assert_near(
        ui.panes[0].frame.x,
        ui.window.x + DOCK_WIDTH,
        "the centre's left edge",
    );
    assert_eq!(ui.titles(), [INITIAL_TABS]);
}

#[test]
#[ignore = "drives the real app: needs Accessibility permission and the mouse"]
fn drag_the_dock_edge_to_resize_it() {
    let mut app = App::launch("drag_the_dock_edge_to_resize_it");
    let ui = app.ui();
    let handle = ui.dock_handle.expect("the dock has a resize handle");
    assert_eq!(handle.value, Some(DOCK_WIDTH));

    let from = handle.frame.center();
    input::drag(from, point(from.x + 120., from.y));
    let ui = app.wait("the dock 120px wider", |ui| {
        ui.dock
            .is_some_and(|dock| (dock.width - (DOCK_WIDTH + 120.)).abs() <= 1.)
    });
    assert_eq!(ui.dock_handle.unwrap().value, Some(DOCK_WIDTH + 120.));
    assert_near(
        ui.panes[0].frame.x,
        ui.window.x + DOCK_WIDTH + 120.,
        "the centre's left edge",
    );

    // A double-click on the handle restores the default width.
    input::double_click(ui.dock_handle.unwrap().frame.center());
    app.wait("the dock back to its default width", |ui| {
        ui.dock
            .is_some_and(|dock| (dock.width - DOCK_WIDTH).abs() <= 1.)
    });
}

#[test]
#[ignore = "drives the real app: needs Accessibility permission and the keyboard"]
fn type_into_the_editor() {
    let mut app = App::launch_editors("type_into_the_editor");
    // The demo opens on the 🔬 tab; a click on the Markdown file's tab
    // shows and focuses it.
    input::click(app.ui().tab("Welcome.md").frame.center());
    let ui = app.wait("the Markdown file", |ui| {
        ui.editors.iter().any(|editor| editor.label == "Welcome.md")
    });
    let before = ui
        .editor("Welcome.md")
        .value
        .expect("the editor exposes its text");

    // Go to its end and type.
    input::key(input::KEY_DOWN, input::COMMAND);
    for code in [
        input::KEY_H,
        input::KEY_E,
        input::KEY_L,
        input::KEY_L,
        input::KEY_O,
    ] {
        input::key(code, input::NO_FLAGS);
    }
    let ui = app.wait("the typed text in the editor", |ui| {
        ui.editors.iter().any(|editor| {
            editor.label == "Welcome.md"
                && editor.value.as_deref() == Some(&format!("{before}hello"))
        })
    });
    assert_eq!(
        ui.titles(),
        [EDITOR_TABS],
        "the title is still the file name"
    );
}

#[test]
#[ignore = "drives the real app: needs Accessibility permission and the mouse"]
fn the_tree_tab_has_no_close_button() {
    let mut app = App::launch("the_tree_tab_has_no_close_button");
    input::click(app.ui().tab(TREE).frame.center());
    app.wait("the 🔬 tab selected", |ui| ui.selected(0) == Some(TREE));

    // Selected and hovered, it has no button: neither a close button nor
    // a pin.
    sleep(Duration::from_millis(200));
    let tree = app.ui().tab(TREE);
    assert!(tree.close.is_none(), "a close button at {:?}", tree.close);
    assert!(tree.buttons.is_empty(), "buttons {:?}", tree.buttons);

    // cmd-w leaves it open.
    input::key(input::KEY_W, input::COMMAND);
    sleep(Duration::from_millis(300));
    let ui = app.ui();
    assert_eq!(ui.titles(), [INITIAL_TABS]);
    assert_eq!(ui.selected(0), Some(TREE));
}

#[test]
#[ignore = "drives the real app: needs Accessibility permission and the mouse"]
fn the_tree_page_has_an_add_data_source_button() {
    let mut app = App::launch("the_tree_page_has_an_add_data_source_button");
    input::click(app.ui().tab(TREE).frame.center());
    let ui = app.wait("the Add Data Source button", |ui| {
        ui.selected(0) == Some(TREE) && ui.panes[0].page_button(ADD_DATA_SOURCE).is_some()
    });

    // A click on it opens the Data Source page after the 🔬 tab.
    let button = ui.panes[0].page_button(ADD_DATA_SOURCE).unwrap();
    input::click(button.center());
    sleep(Duration::from_millis(300));
    let ui = app.ui();
    let mut tabs = INITIAL_TABS.to_vec();
    tabs.insert(1, "Data Source");
    assert_eq!(ui.titles(), [tabs]);
    assert_eq!(ui.selected(0), Some("Data Source"));
}

#[test]
#[ignore = "drives the real app: needs Accessibility permission and the keyboard"]
fn cmd_plus_zooms_the_page_and_cmd_0_puts_it_back() {
    let mut app = App::launch("cmd_plus_zooms_the_page_and_cmd_0_puts_it_back");
    input::click(app.ui().tab(TREE).frame.center());
    let ui = app.wait("the Add Data Source box", |ui| {
        ui.selected(0) == Some(TREE) && ui.panes[0].page_button(ADD_DATA_SOURCE).is_some()
    });
    let add = ui.panes[0].page_button(ADD_DATA_SOURCE).unwrap();
    let tab = ui.tab(TREE).frame;
    let width = |ui: &Ui| {
        ui.panes[0]
            .page_button(ADD_DATA_SOURCE)
            .map(|add| add.width)
    };

    // cmd-= and cmd-+, shift-= on the US layout, each zoom in a step, the
    // buffer font from 15px to 17px, and the page as much.
    input::key(input::KEY_EQUAL, input::COMMAND);
    input::key(input::KEY_EQUAL, input::COMMAND | input::SHIFT);
    let zoomed = add.width * 17. / 15.;
    let ui = app.wait("the box two steps larger", |ui| {
        width(ui).is_some_and(|width| (width - zoomed).abs() <= 1.)
    });
    // The tab bar doesn't zoom.
    assert_eq!(ui.tab(TREE).frame, tab);

    // cmd-- zooms out a step, and cmd-0 puts the page back.
    input::key(input::KEY_MINUS, input::COMMAND);
    let out = add.width * 16. / 15.;
    app.wait("the box a step smaller", |ui| {
        width(ui).is_some_and(|width| (width - out).abs() <= 1.)
    });
    input::key(input::KEY_0, input::COMMAND);
    app.wait("the box as it was", |ui| {
        ui.panes[0].page_button(ADD_DATA_SOURCE) == Some(add)
    });
}

#[test]
#[ignore = "drives the real app: needs Accessibility permission and the mouse"]
fn ask_the_agent_panel_then_start_a_new_thread() {
    let mut app = App::launch_editors("ask_the_agent_panel_then_start_a_new_thread");
    let question = agent::EXAMPLE_QUESTIONS[0];
    let ui = app.wait("the agent panel's example questions", |ui| {
        ui.agent
            .as_ref()
            .is_some_and(|agent| agent.button(question).is_some())
    });
    assert_near(
        ui.dock.expect("the dock is open").width,
        f64::from(agent::AGENT_PANEL_DEFAULT_WIDTH),
        "dock width",
    );
    let panel = ui.agent.unwrap();
    assert_eq!(panel.title.as_deref(), Some(agent::NEW_THREAD_TITLE));
    assert!(panel.button("New Thread").is_some());
    assert!(panel.button(agent::SEND_LABEL).is_some());
    assert!(
        panel
            .buttons
            .iter()
            .any(|button| button.title.starts_with("Model: Claude Sonnet 5.5")),
        "the model picker: {:?}",
        panel.buttons
    );
    assert!(
        ui.editors
            .iter()
            .any(|editor| editor.label == agent::COMPOSER_LABEL),
        "the composer: {:?}",
        ui.editors
    );

    // A click on an example question asks it; the scripted answer streams
    // in, and the stop button turns back into the send button.
    input::click(panel.button(question).unwrap().center());
    let ui = app.wait("the scripted answer", |ui| {
        ui.agent.as_ref().is_some_and(|agent| {
            agent.button(agent::SEND_LABEL).is_some()
                && agent.messages.iter().any(|message| {
                    message.starts_with("Assistant: This is the **scripted** assistant")
                        && message.ends_with("characters long.")
                })
        })
    });
    let panel = ui.agent.unwrap();
    assert_eq!(panel.messages[0], format!("You: {question}"));
    assert_eq!(panel.title.as_deref(), Some(question));

    // New Thread empties it.
    input::click(panel.button("New Thread").unwrap().center());
    app.wait("an empty thread", |ui| {
        ui.agent
            .as_ref()
            .is_some_and(|agent| agent.messages.is_empty() && agent.button(question).is_some())
    });
}

/// The parsing of the tree, on the tree the app shows with its dock open
/// and two panes. Needs no permission, so it is not ignored.
#[test]
fn reads_panes_tabs_and_the_dock_from_the_tree() {
    fn node(role: &str, subrole: &str, title: &str, x: f64, children: Vec<Node>) -> Node {
        Node {
            role: role.into(),
            subrole: subrole.into(),
            title: title.into(),
            description: String::new(),
            value: None,
            text: None,
            frame: Rect {
                x,
                y: 0.,
                width: 100.,
                height: 30.,
            },
            children,
        }
    }
    fn tab(title: &str, selected: bool, x: f64) -> Node {
        let close = node("AXButton", "", &format!("Close {title}"), x + 80., vec![]);
        Node {
            value: Some(if selected { 1. } else { 0. }),
            ..node("AXRadioButton", "AXTabButton", title, x, vec![close])
        }
    }
    let splitter = |title: &str, x: f64, value: f64| Node {
        value: Some(value),
        ..node("AXSplitter", "", title, x, vec![])
    };
    let tree = node(
        "AXWindow",
        "AXStandardWindow",
        "forska.ai",
        0.,
        vec![
            node("AXButton", "AXCloseButton", "", 0., vec![]),
            node(
                "AXGroup",
                "",
                "",
                0.,
                vec![
                    node("AXGroup", "AXApplicationGroup", "Left Dock", 0., vec![]),
                    node(
                        "AXGroup",
                        "AXApplicationGroup",
                        "Split Panes",
                        240.,
                        vec![
                            node(
                                "AXGroup",
                                "AXApplicationGroup",
                                "Pane 1",
                                240.,
                                vec![
                                    node(
                                        "AXTabGroup",
                                        "",
                                        "Tabs",
                                        240.,
                                        vec![tab("A", false, 240.), tab("B", true, 340.)],
                                    ),
                                    node(
                                        "AXGroup",
                                        "AXTabPanel",
                                        "B",
                                        240.,
                                        vec![node(
                                            "AXGroup",
                                            "",
                                            "Data sources",
                                            240.,
                                            vec![node(
                                                "AXButton",
                                                "",
                                                ADD_DATA_SOURCE,
                                                400.,
                                                vec![],
                                            )],
                                        )],
                                    ),
                                ],
                            ),
                            node(
                                "AXGroup",
                                "AXApplicationGroup",
                                "Pane 2",
                                760.,
                                vec![
                                    node(
                                        "AXTabGroup",
                                        "",
                                        "Tabs",
                                        760.,
                                        vec![tab("C", true, 760.)],
                                    ),
                                    node("AXButton", "", "New…", 1200., vec![]),
                                    node("AXButton", "", "Split Pane", 1230., vec![]),
                                    node("AXGroup", "AXTabPanel", "C", 760., vec![]),
                                ],
                            ),
                            splitter("Pane Divider", 758., 50.),
                        ],
                    ),
                    splitter("Resize Left Dock", 237., 240.),
                ],
            ),
        ],
    );

    let ui = Ui::new(Rect::default(), &tree);
    assert_eq!(ui.titles(), [vec!["A", "B"], vec!["C"]]);
    assert_eq!((ui.selected(0), ui.selected(1)), (Some("B"), Some("C")));
    assert_eq!(ui.panes[1].frame.x, 760.);
    assert_eq!(ui.panes[0].content.map(|content| content.x), Some(240.));
    assert_eq!(ui.tab("A").close.map(|close| close.x), Some(320.));
    assert_eq!(ui.tab("A").buttons, ["Close A"]);
    assert_eq!(
        ui.panes[0]
            .page_button(ADD_DATA_SOURCE)
            .map(|button| button.x),
        Some(400.)
    );
    assert!(ui.panes[1].page_buttons.is_empty());
    assert_eq!(ui.dock.map(|dock| dock.x), Some(0.));
    assert_eq!(ui.dock_handle.and_then(|handle| handle.value), Some(240.));
    assert_eq!(ui.dividers.len(), 1);
    assert_eq!(ui.dividers[0].value, Some(50.));
}

fn assert_near(actual: f64, expected: f64, what: &str) {
    assert!(
        (actual - expected).abs() <= 1.,
        "{what}: {actual}, expected {expected}"
    );
}
