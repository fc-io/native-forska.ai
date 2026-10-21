//! End-to-end tests of the release binary with real input. Each test
//! launches `target/release/forska-workspace`, drives it with CoreGraphics
//! mouse and key events, and reads the result back through the macOS
//! accessibility API: tab titles and order per pane, the pane count, the
//! dock's presence and width, an editor's text, the agent panel's buttons
//! and messages, and the size of a page's box as it zooms. The agent panel answers from a script
//! (`FORSKA_AGENT_BACKEND=scripted`), not the Claude Code CLI.
//!
//! ```sh
//! cargo test -p forska-workspace --test e2e -- --ignored --test-threads=1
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
//! last accessibility tree go to `target/forska-workspace-e2e/`. The app is
//! killed when a test ends, passing or not.

#![cfg(target_os = "macos")]

use std::{
    fmt::Write as _,
    path::{Path, PathBuf},
    process::{Child, Command},
    ptr::NonNull,
    sync::{Mutex, OnceLock},
    thread::sleep,
    time::{Duration, Instant},
};

use forska_workspace::agent;
use objc2_application_services::{AXError, AXIsProcessTrusted, AXUIElement, AXValue, AXValueType};
use objc2_core_foundation::{
    CFArray, CFBoolean, CFDictionary, CFNumber, CFRetained, CFString, CFType, CGPoint, CGSize,
};
use objc2_core_graphics::{
    CGDisplayIsAsleep, CGMainDisplayID, CGPreflightScreenCaptureAccess,
    CGSessionCopyCurrentDictionary, CGWindowListCopyWindowInfo, CGWindowListOption, kCGWindowLayer,
    kCGWindowNumber, kCGWindowOwnerPID,
};

/// The 🔬 tab's title in the accessibility tree: its label, which screen
/// readers read rather than the emoji.
const TREE: &str = forska_workspace::tree::TREE_LABEL;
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

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Point {
    x: f64,
    y: f64,
}

fn point(x: f64, y: f64) -> Point {
    Point { x, y }
}

/// A frame in global screen coordinates: points, from the top left of the
/// main display. The accessibility API and CGEvent share them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Rect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

impl Rect {
    fn right(&self) -> f64 {
        self.x + self.width
    }

    fn center(&self) -> Point {
        point(self.x + self.width / 2., self.y + self.height / 2.)
    }
}

/// The workspace as the accessibility tree shows it.
#[derive(Debug)]
struct Ui {
    window: Rect,
    /// The "Pane N" groups, in the order cmd-1…cmd-9 focuses them.
    panes: Vec<PaneUi>,
    /// The "Left Dock" group, while the dock is open.
    dock: Option<Rect>,
    dock_handle: Option<Splitter>,
    dividers: Vec<Splitter>,
    /// The editors' text areas, the agent panel's composer among them.
    editors: Vec<EditorUi>,
    /// The "Agent Panel" group, while the dock shows it.
    agent: Option<AgentUi>,
}

/// The agent panel: its toolbar's title, its buttons (the example
/// questions among them), and its thread's messages, each labelled with
/// who said it ("You: …", "Assistant: …", "Error: …").
#[derive(Clone, Debug)]
struct AgentUi {
    title: Option<String>,
    buttons: Vec<ButtonUi>,
    messages: Vec<String>,
}

impl AgentUi {
    fn new(node: &Node) -> Self {
        let mut agent = AgentUi {
            title: None,
            buttons: Vec::new(),
            messages: Vec::new(),
        };
        node.visit(&mut |node| {
            let title = node.title.as_str();
            match node.role.as_str() {
                "AXButton" => agent.buttons.push(ButtonUi {
                    title: title.to_string(),
                    frame: node.frame,
                }),
                "AXGroup"
                    if ["You: ", "Assistant: ", "Error: "]
                        .iter()
                        .any(|who| title.starts_with(who)) =>
                {
                    agent.messages.push(title.to_string())
                }
                "AXToolbar" => {
                    agent.title = node
                        .children
                        .iter()
                        .find(|child| child.role == "AXStaticText")
                        .map(|child| {
                            let text = child.text.clone().unwrap_or_default();
                            if text.is_empty() {
                                child.title.clone()
                            } else {
                                text
                            }
                        })
                }
                _ => {}
            }
        });
        agent
    }

    fn button(&self, title: &str) -> Option<Rect> {
        self.buttons
            .iter()
            .find(|button| button.title == title)
            .map(|button| button.frame)
    }
}

/// An editor's multi-line text area, labelled with its tab's title.
#[derive(Clone, Debug)]
struct EditorUi {
    label: String,
    value: Option<String>,
}

#[derive(Debug)]
struct PaneUi {
    frame: Rect,
    tabs: Vec<TabUi>,
    /// The tab panel showing the active tab.
    content: Option<Rect>,
    /// The buttons on the active tab's page, such as the 🔬 page's add box.
    page_buttons: Vec<ButtonUi>,
}

#[derive(Clone, Debug)]
struct ButtonUi {
    title: String,
    frame: Rect,
}

#[derive(Clone, Debug)]
struct TabUi {
    title: String,
    selected: bool,
    frame: Rect,
    close: Option<Rect>,
    /// The titles of the tab's buttons: its close button, or a pinned
    /// tab's pin.
    buttons: Vec<String>,
}

#[derive(Clone, Copy, Debug)]
struct Splitter {
    frame: Rect,
    value: Option<f64>,
}

impl Ui {
    fn new(window: Rect, tree: &Node) -> Self {
        let mut ui = Ui {
            window,
            panes: Vec::new(),
            dock: None,
            dock_handle: None,
            dividers: Vec::new(),
            editors: Vec::new(),
            agent: None,
        };
        ui.collect(tree);
        tree.visit(&mut |node| {
            if node.role == "AXTextArea" {
                let label = if node.title.is_empty() {
                    node.description.clone()
                } else {
                    node.title.clone()
                };
                ui.editors.push(EditorUi {
                    label,
                    value: node.text.clone(),
                });
            }
        });
        ui
    }

    fn collect(&mut self, node: &Node) {
        let splitter = || Splitter {
            frame: node.frame,
            value: node.value,
        };
        match (node.role.as_str(), node.title.as_str()) {
            ("AXGroup", "Left Dock") => self.dock = Some(node.frame),
            ("AXSplitter", "Resize Left Dock") => self.dock_handle = Some(splitter()),
            ("AXSplitter", "Pane Divider") => self.dividers.push(splitter()),
            ("AXGroup", "Agent Panel") => self.agent = Some(AgentUi::new(node)),
            ("AXGroup", title)
                if title
                    .strip_prefix("Pane ")
                    .is_some_and(|n| n.parse::<usize>().is_ok()) =>
            {
                self.panes.push(PaneUi::new(node));
                return;
            }
            _ => {}
        }
        for child in &node.children {
            self.collect(child);
        }
    }

    fn titles(&self) -> Vec<Vec<&str>> {
        self.panes
            .iter()
            .map(|pane| pane.tabs.iter().map(|tab| tab.title.as_str()).collect())
            .collect()
    }

    fn editor(&self, label: &str) -> EditorUi {
        self.editors
            .iter()
            .find(|editor| editor.label == label)
            .cloned()
            .unwrap_or_else(|| panic!("no editor {label:?} in {:?}", self.editors))
    }

    fn tab(&self, title: &str) -> TabUi {
        self.panes
            .iter()
            .flat_map(|pane| &pane.tabs)
            .find(|tab| tab.title == title)
            .cloned()
            .unwrap_or_else(|| panic!("no tab {title:?} in {:?}", self.titles()))
    }

    /// The selected tab of pane `ix`.
    fn selected(&self, ix: usize) -> Option<&str> {
        self.panes[ix]
            .tabs
            .iter()
            .find(|tab| tab.selected)
            .map(|tab| tab.title.as_str())
    }

    fn summary(&self) -> String {
        format!(
            "panes {:?}, dock {:?}",
            self.titles(),
            self.dock.map(|dock| dock.width)
        )
    }
}

impl PaneUi {
    fn new(node: &Node) -> Self {
        let mut pane = PaneUi {
            frame: node.frame,
            tabs: Vec::new(),
            content: None,
            page_buttons: Vec::new(),
        };
        node.visit(
            &mut |node| match (node.role.as_str(), node.subrole.as_str()) {
                ("AXRadioButton", "AXTabButton") => pane.tabs.push(TabUi {
                    title: node.title.clone(),
                    selected: node.value == Some(1.),
                    frame: node.frame,
                    close: node
                        .children
                        .iter()
                        .find(|child| child.role == "AXButton" && child.title.starts_with("Close "))
                        .map(|child| child.frame),
                    buttons: node
                        .children
                        .iter()
                        .filter(|child| child.role == "AXButton")
                        .map(|child| child.title.clone())
                        .collect(),
                }),
                ("AXGroup", "AXTabPanel") => {
                    pane.content = Some(node.frame);
                    node.visit(&mut |node| {
                        if node.role == "AXButton" {
                            pane.page_buttons.push(ButtonUi {
                                title: node.title.clone(),
                                frame: node.frame,
                            });
                        }
                    });
                }
                _ => {}
            },
        );
        pane
    }

    fn page_button(&self, title: &str) -> Option<Rect> {
        self.page_buttons
            .iter()
            .find(|button| button.title == title)
            .map(|button| button.frame)
    }
}

/// A copy of an accessibility element and its descendants.
#[derive(Debug, Default)]
struct Node {
    role: String,
    subrole: String,
    title: String,
    description: String,
    /// A numeric value: a tab's selection, a splitter's position.
    value: Option<f64>,
    /// A text value: a text area's text.
    text: Option<String>,
    frame: Rect,
    children: Vec<Node>,
}

impl Node {
    fn read(element: &Element) -> Self {
        Node {
            role: element.string("AXRole").unwrap_or_default(),
            subrole: element.string("AXSubrole").unwrap_or_default(),
            title: element.string("AXTitle").unwrap_or_default(),
            description: element.string("AXDescription").unwrap_or_default(),
            value: element.number("AXValue"),
            text: element.string("AXValue"),
            frame: element.frame().unwrap_or_default(),
            children: element
                .elements("AXChildren")
                .iter()
                .map(Node::read)
                .collect(),
        }
    }

    fn visit(&self, f: &mut impl FnMut(&Node)) {
        f(self);
        for child in &self.children {
            child.visit(f);
        }
    }

    fn dump(&self, depth: usize, out: &mut String) {
        let Rect {
            x,
            y,
            width,
            height,
        } = self.frame;
        let _ = writeln!(
            out,
            "{:indent$}{} {} {:?} value={:?} ({x}, {y}) {width}×{height}",
            "",
            self.role,
            self.subrole,
            self.title,
            self.value,
            indent = depth * 2,
        );
        for child in &self.children {
            child.dump(depth + 1, out);
        }
    }
}

/// An accessibility element of another process.
struct Element(CFRetained<AXUIElement>);

impl Element {
    fn application(pid: i32) -> Self {
        Element(unsafe { AXUIElement::new_application(pid) })
    }

    fn attribute(&self, name: &str) -> Option<CFRetained<CFType>> {
        let name = CFString::from_str(name);
        let mut value: *const CFType = std::ptr::null();
        let error = unsafe {
            self.0
                .copy_attribute_value(&name, NonNull::from(&mut value))
        };
        if error != AXError::Success {
            return None;
        }
        // SAFETY: a copied attribute value is +1 retained.
        NonNull::new(value.cast_mut()).map(|value| unsafe { CFRetained::from_raw(value) })
    }

    fn string(&self, name: &str) -> Option<String> {
        let value = self.attribute(name)?;
        value.downcast_ref::<CFString>().map(ToString::to_string)
    }

    fn number(&self, name: &str) -> Option<f64> {
        let value = self.attribute(name)?;
        if let Some(boolean) = value.downcast_ref::<CFBoolean>() {
            return Some(if boolean.as_bool() { 1. } else { 0. });
        }
        value.downcast_ref::<CFNumber>()?.as_f64()
    }

    fn elements(&self, name: &str) -> Vec<Element> {
        let Some(value) = self.attribute(name) else {
            return Vec::new();
        };
        let Ok(array) = value.downcast::<CFArray>() else {
            return Vec::new();
        };
        // SAFETY: element-valued attributes hold arrays of AXUIElements.
        let array: CFRetained<CFArray<AXUIElement>> = unsafe { CFRetained::cast_unchecked(array) };
        array.iter().map(Element).collect()
    }

    fn ax_value<T: Default>(&self, name: &str, kind: AXValueType) -> Option<T> {
        let value = self.attribute(name)?;
        let value = value.downcast_ref::<AXValue>()?;
        let mut out = T::default();
        unsafe { value.value(kind, NonNull::from(&mut out).cast()) }.then_some(out)
    }

    fn frame(&self) -> Option<Rect> {
        let origin: CGPoint = self.ax_value("AXPosition", AXValueType::CGPoint)?;
        let size: CGSize = self.ax_value("AXSize", AXValueType::CGSize)?;
        Some(Rect {
            x: origin.x,
            y: origin.y,
            width: size.width,
            height: size.height,
        })
    }

    fn set_bool(&self, name: &str, value: bool) {
        let name = CFString::from_str(name);
        let _ = unsafe { self.0.set_attribute_value(&name, CFBoolean::new(value)) };
    }

    fn perform(&self, action: &str) {
        let _ = unsafe { self.0.perform_action(&CFString::from_str(action)) };
    }
}

/// The app under test. Dropping it kills the app, after saving a screenshot
/// and the accessibility tree if the test is failing.
struct App {
    name: &'static str,
    child: Child,
    app: Element,
    window: Option<Element>,
    last_tree: String,
    _input: std::sync::MutexGuard<'static, ()>,
}

impl App {
    /// Launches the placeholder demo, five tabs and the dock.
    fn launch(name: &'static str) -> Self {
        Self::start(name, Some("placeholders"), |ui| {
            ui.titles() == [INITIAL_TABS] && ui.dock.is_some() && ui.dock_handle.is_some()
        })
    }

    /// Launches the default demo: the 🔬 tab, an editor tab and the dock.
    fn launch_editors(name: &'static str) -> Self {
        Self::start(name, None, |ui| {
            ui.titles() == [EDITOR_TABS] && ui.dock.is_some() && ui.selected(0) == Some(TREE)
        })
    }

    fn start(name: &'static str, demo: Option<&str>, ready: impl Fn(&Ui) -> bool) -> Self {
        let input = INPUT
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        preflight();
        let binary = release_binary();
        let mut command = Command::new(binary);
        match demo {
            Some(demo) => command.env("FORSKA_WORKSPACE_DEMO", demo),
            None => command.env_remove("FORSKA_WORKSPACE_DEMO"),
        };
        command.env("FORSKA_AGENT_BACKEND", "scripted");
        let child = command
            .spawn()
            .unwrap_or_else(|err| panic!("launch {}: {err}", binary.display()));
        let mut app = App {
            name,
            app: Element::application(child.id() as i32),
            child,
            window: None,
            last_tree: String::new(),
            _input: input,
        };

        let deadline = Instant::now() + Duration::from_secs(20);
        while app.window.is_none() {
            assert!(
                Instant::now() < deadline,
                "{} opened no window",
                binary.display()
            );
            sleep(Duration::from_millis(100));
            app.window = app.app.elements("AXWindows").into_iter().next();
        }
        app.activate();
        // AccessKit starts on the first query and fills the tree in on the
        // next frame.
        app.wait("the initial layout", ready);
        app
    }

    fn window(&self) -> &Element {
        self.window.as_ref().expect("the window is open")
    }

    /// Brings the app to the front, where the events go.
    fn activate(&self) {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            self.app.set_bool("AXFrontmost", true);
            self.window().set_bool("AXMain", true);
            self.window().perform("AXRaise");
            if self.app.number("AXFrontmost") == Some(1.) {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "the app did not come to the front"
            );
            sleep(Duration::from_millis(100));
        }
        sleep(Duration::from_millis(300));
    }

    fn ui(&mut self) -> Ui {
        let window = self.window();
        let tree = Node::read(window);
        let frame = window.frame().unwrap_or_default();
        self.last_tree.clear();
        tree.dump(0, &mut self.last_tree);
        Ui::new(frame, &tree)
    }

    /// Waits for the tree to satisfy `done`.
    fn wait(&mut self, what: &str, done: impl Fn(&Ui) -> bool) -> Ui {
        let deadline = Instant::now() + TIMEOUT;
        loop {
            let ui = self.ui();
            if done(&ui) {
                return ui;
            }
            if Instant::now() > deadline {
                panic!(
                    "timed out waiting for {what}; the window shows {}",
                    ui.summary()
                );
            }
            sleep(Duration::from_millis(100));
        }
    }

    fn save_failure(&self) {
        let dir = target_dir().join("forska-workspace-e2e");
        let _ = std::fs::create_dir_all(&dir);
        let tree = dir.join(format!("{}.ax.txt", self.name));
        if !self.last_tree.is_empty() && std::fs::write(&tree, &self.last_tree).is_ok() {
            eprintln!("accessibility tree: {}", tree.display());
        }
        let Some(window_id) = window_id(self.child.id() as i32) else {
            eprintln!("no on-screen window to capture");
            return;
        };
        let png = dir.join(format!("{}.png", self.name));
        let captured = Command::new("screencapture")
            .args(["-x", "-o", "-l", &window_id.to_string()])
            .arg(&png)
            .status()
            .is_ok_and(|status| status.success());
        if captured {
            eprintln!("screenshot: {}", png.display());
            if !CGPreflightScreenCaptureAccess() {
                eprintln!(
                    "  without Screen Recording permission it shows only the desktop; grant it \
                     in System Settings → Privacy & Security → Screen Recording"
                );
            }
        } else {
            eprintln!("screencapture failed for window {window_id}");
        }
    }
}

impl Drop for App {
    fn drop(&mut self) {
        if std::thread::panicking() {
            self.save_failure();
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The app's main window number, for `screencapture -l`.
fn window_id(pid: i32) -> Option<u32> {
    let windows = CGWindowListCopyWindowInfo(
        CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements,
        0,
    )?;
    // SAFETY: the window list is an array of dictionaries keyed by strings.
    let windows: CFRetained<CFArray<CFDictionary<CFString, CFType>>> =
        unsafe { CFRetained::cast_unchecked(windows) };
    windows.iter().find_map(|info| {
        let number = |key: &CFString| {
            info.get(key)?
                .downcast_ref::<CFNumber>()
                .and_then(CFNumber::as_i64)
        };
        let (owner, layer, id) = unsafe { (kCGWindowOwnerPID, kCGWindowLayer, kCGWindowNumber) };
        (number(owner) == Some(pid.into()) && number(layer) == Some(0))
            .then(|| number(id))
            .flatten()
            .map(|id| id as u32)
    })
}

/// Fails with what to do when the tests cannot drive the app.
fn preflight() {
    let mut problems = Vec::new();
    if !unsafe { AXIsProcessTrusted() } {
        problems.push(format!(
            "Accessibility permission is missing, so the test can neither read the app's \
             accessibility tree nor send it input. Grant it in System Settings → Privacy & \
             Security → Accessibility to the app that runs cargo (macOS checks the \
             responsible app, not this test binary), then rerun. Screenshots of failures \
             also need Screen Recording, under Privacy & Security → Screen Recording. This \
             test runs under:\n{}",
            process_ancestry()
        ));
    }
    if screen_locked() {
        problems.push(
            "The screen is locked or the display asleep, so the app cannot receive input. \
             Unlock the Mac and rerun."
                .into(),
        );
    }
    if !problems.is_empty() {
        panic!("cannot drive the app:\n\n{}", problems.join("\n"));
    }
}

fn screen_locked() -> bool {
    if CGDisplayIsAsleep(CGMainDisplayID()) {
        return true;
    }
    let Some(session) = CGSessionCopyCurrentDictionary() else {
        // No window server session at all, as over plain SSH.
        return true;
    };
    // SAFETY: the session dictionary is keyed by strings.
    let session: CFRetained<CFDictionary<CFString, CFType>> =
        unsafe { CFRetained::cast_unchecked(session) };
    session
        .get(&CFString::from_str("CGSSessionScreenIsLocked"))
        .and_then(|locked| locked.downcast_ref::<CFBoolean>().map(CFBoolean::as_bool))
        .unwrap_or(false)
}

/// This process and its ancestors, one per line, to find the app that needs
/// the permission.
fn process_ancestry() -> String {
    let mut lines = String::new();
    let mut pid = std::process::id();
    for _ in 0..12 {
        let Ok(output) = Command::new("ps")
            .args(["-o", "ppid=,comm=", "-p", &pid.to_string()])
            .output()
        else {
            break;
        };
        let line = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let Some((ppid, command)) = line.split_once(' ') else {
            break;
        };
        let _ = writeln!(lines, "  {pid:>6} {}", command.trim());
        match ppid.trim().parse() {
            Ok(ppid) if ppid > 1 => pid = ppid,
            _ => break,
        }
    }
    lines
}

fn workspace_root() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    root.canonicalize().unwrap_or(root)
}

fn target_dir() -> PathBuf {
    std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| workspace_root().join("target"))
}

/// Builds the release binary once per run, unless `FORSKA_WORKSPACE_BIN`
/// names one.
fn release_binary() -> &'static Path {
    static BINARY: OnceLock<PathBuf> = OnceLock::new();
    BINARY.get_or_init(|| {
        if let Some(binary) = std::env::var_os("FORSKA_WORKSPACE_BIN") {
            return PathBuf::from(binary);
        }
        eprintln!("building the release binary");
        let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
        let status = Command::new(cargo)
            .args([
                "build",
                "--release",
                "--quiet",
                "-p",
                "forska-workspace",
                "--bin",
            ])
            .arg("forska-workspace")
            .current_dir(workspace_root())
            .status()
            .expect("run cargo build");
        assert!(status.success(), "cargo build --release failed");
        target_dir().join("release/forska-workspace")
    })
}

/// Real input through the HID event tap, as if from the mouse and keyboard.
mod input {
    use std::{thread::sleep, time::Duration};

    use objc2_core_foundation::CGPoint;
    use objc2_core_graphics::{
        CGEvent, CGEventField, CGEventFlags, CGEventTapLocation, CGEventType, CGMouseButton,
    };

    use super::{Point, point};

    // Virtual key codes of the ANSI layout (`kVK_ANSI_*`, `kVK_DownArrow`).
    pub const KEY_0: u16 = 0x1d;
    pub const KEY_B: u16 = 0x0b;
    pub const KEY_E: u16 = 0x0e;
    pub const KEY_H: u16 = 0x04;
    pub const KEY_L: u16 = 0x25;
    pub const KEY_O: u16 = 0x1f;
    pub const KEY_W: u16 = 0x0d;
    pub const KEY_EQUAL: u16 = 0x18;
    pub const KEY_MINUS: u16 = 0x1b;
    pub const KEY_DOWN: u16 = 0x7d;
    pub const COMMAND: CGEventFlags = CGEventFlags::MaskCommand;
    pub const SHIFT: CGEventFlags = CGEventFlags::MaskShift;
    pub const NO_FLAGS: CGEventFlags = CGEventFlags::empty();

    fn mouse(kind: CGEventType, at: Point, button: CGMouseButton, click_state: i64) {
        let event = CGEvent::new_mouse_event(None, kind, CGPoint { x: at.x, y: at.y }, button)
            .expect("create a mouse event");
        if click_state > 0 {
            CGEvent::set_integer_value_field(
                Some(&event),
                CGEventField::MouseEventClickState,
                click_state,
            );
        }
        CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&event));
        sleep(Duration::from_millis(16));
    }

    pub fn move_to(at: Point) {
        mouse(CGEventType::MouseMoved, at, CGMouseButton::Left, 0);
    }

    fn press(at: Point, click_state: i64) {
        mouse(
            CGEventType::LeftMouseDown,
            at,
            CGMouseButton::Left,
            click_state,
        );
        mouse(
            CGEventType::LeftMouseUp,
            at,
            CGMouseButton::Left,
            click_state,
        );
    }

    pub fn click(at: Point) {
        move_to(at);
        sleep(Duration::from_millis(50));
        press(at, 1);
    }

    pub fn double_click(at: Point) {
        move_to(at);
        sleep(Duration::from_millis(50));
        press(at, 1);
        press(at, 2);
    }

    pub fn middle_click(at: Point) {
        move_to(at);
        sleep(Duration::from_millis(50));
        mouse(CGEventType::OtherMouseDown, at, CGMouseButton::Center, 1);
        mouse(CGEventType::OtherMouseUp, at, CGMouseButton::Center, 1);
    }

    /// Presses at `from`, moves to `to` in steps and releases there.
    pub fn drag(from: Point, to: Point) {
        move_to(from);
        sleep(Duration::from_millis(80));
        mouse(CGEventType::LeftMouseDown, from, CGMouseButton::Left, 1);
        sleep(Duration::from_millis(80));
        let steps = 20;
        for step in 1..=steps {
            let t = f64::from(step) / f64::from(steps);
            let at = point(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t);
            mouse(CGEventType::LeftMouseDragged, at, CGMouseButton::Left, 1);
        }
        sleep(Duration::from_millis(150));
        mouse(CGEventType::LeftMouseUp, to, CGMouseButton::Left, 1);
    }

    /// Presses and releases a key with `flags` held, such as cmd-w.
    pub fn key(code: u16, flags: CGEventFlags) {
        for down in [true, false] {
            let event = CGEvent::new_keyboard_event(None, code, down).expect("create a key event");
            CGEvent::set_flags(Some(&event), flags);
            CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&event));
            sleep(Duration::from_millis(20));
        }
    }
}
