//! What the tests read from the accessibility tree: the panes and their tabs, the dock, the editor and the agent panel.

use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Point {
    pub(super) x: f64,
    pub(super) y: f64,
}

pub(super) fn point(x: f64, y: f64) -> Point {
    Point { x, y }
}

/// A frame in global screen coordinates: points, from the top left of the
/// main display. The accessibility API and CGEvent share them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Rect {
    pub(super) x: f64,
    pub(super) y: f64,
    pub(super) width: f64,
    pub(super) height: f64,
}

impl Rect {
    pub(super) fn right(&self) -> f64 {
        self.x + self.width
    }

    pub(super) fn center(&self) -> Point {
        point(self.x + self.width / 2., self.y + self.height / 2.)
    }
}

/// The workspace as the accessibility tree shows it.
#[derive(Debug)]
pub(super) struct Ui {
    pub(super) window: Rect,
    /// The "Pane N" groups, in the order cmd-1…cmd-9 focuses them.
    pub(super) panes: Vec<PaneUi>,
    /// The "Left Dock" group, while the dock is open.
    pub(super) dock: Option<Rect>,
    pub(super) dock_handle: Option<Splitter>,
    pub(super) dividers: Vec<Splitter>,
    /// The editors' text areas, the agent panel's composer among them.
    pub(super) editors: Vec<EditorUi>,
    /// The "Agent Panel" group, while the dock shows it.
    pub(super) agent: Option<AgentUi>,
}

/// The agent panel: its toolbar's title, its buttons (the example
/// questions among them), and its thread's messages, each labelled with
/// who said it ("You: …", "Assistant: …", "Error: …").
#[derive(Clone, Debug)]
pub(super) struct AgentUi {
    pub(super) title: Option<String>,
    pub(super) buttons: Vec<ButtonUi>,
    pub(super) messages: Vec<String>,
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

    pub(super) fn button(&self, title: &str) -> Option<Rect> {
        self.buttons
            .iter()
            .find(|button| button.title == title)
            .map(|button| button.frame)
    }
}

/// An editor's multi-line text area, labelled with its tab's title.
#[derive(Clone, Debug)]
pub(super) struct EditorUi {
    pub(super) label: String,
    pub(super) value: Option<String>,
}

#[derive(Debug)]
pub(super) struct PaneUi {
    pub(super) frame: Rect,
    pub(super) tabs: Vec<TabUi>,
    /// The tab panel showing the active tab.
    pub(super) content: Option<Rect>,
    /// The buttons on the active tab's page, such as the 🔬 page's add box.
    pub(super) page_buttons: Vec<ButtonUi>,
}

#[derive(Clone, Debug)]
pub(super) struct ButtonUi {
    pub(super) title: String,
    pub(super) frame: Rect,
}

#[derive(Clone, Debug)]
pub(super) struct TabUi {
    pub(super) title: String,
    pub(super) selected: bool,
    pub(super) frame: Rect,
    pub(super) close: Option<Rect>,
    /// The titles of the tab's buttons: its close button, or a pinned
    /// tab's pin.
    pub(super) buttons: Vec<String>,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Splitter {
    pub(super) frame: Rect,
    pub(super) value: Option<f64>,
}

impl Ui {
    pub(super) fn new(window: Rect, tree: &Node) -> Self {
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

    pub(super) fn titles(&self) -> Vec<Vec<&str>> {
        self.panes
            .iter()
            .map(|pane| pane.tabs.iter().map(|tab| tab.title.as_str()).collect())
            .collect()
    }

    pub(super) fn editor(&self, label: &str) -> EditorUi {
        self.editors
            .iter()
            .find(|editor| editor.label == label)
            .cloned()
            .unwrap_or_else(|| panic!("no editor {label:?} in {:?}", self.editors))
    }

    pub(super) fn tab(&self, title: &str) -> TabUi {
        self.panes
            .iter()
            .flat_map(|pane| &pane.tabs)
            .find(|tab| tab.title == title)
            .cloned()
            .unwrap_or_else(|| panic!("no tab {title:?} in {:?}", self.titles()))
    }

    /// The selected tab of pane `ix`.
    pub(super) fn selected(&self, ix: usize) -> Option<&str> {
        self.panes[ix]
            .tabs
            .iter()
            .find(|tab| tab.selected)
            .map(|tab| tab.title.as_str())
    }

    pub(super) fn summary(&self) -> String {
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

    pub(super) fn page_button(&self, title: &str) -> Option<Rect> {
        self.page_buttons
            .iter()
            .find(|button| button.title == title)
            .map(|button| button.frame)
    }
}

/// A copy of an accessibility element and its descendants.
#[derive(Debug, Default)]
pub(super) struct Node {
    pub(super) role: String,
    pub(super) subrole: String,
    pub(super) title: String,
    pub(super) description: String,
    /// A numeric value: a tab's selection, a splitter's position.
    pub(super) value: Option<f64>,
    /// A text value: a text area's text.
    pub(super) text: Option<String>,
    pub(super) frame: Rect,
    pub(super) children: Vec<Node>,
}

impl Node {
    pub(super) fn read(element: &Element) -> Self {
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

    pub(super) fn dump(&self, depth: usize, out: &mut String) {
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
pub(super) struct Element(pub(super) CFRetained<AXUIElement>);

impl Element {
    pub(super) fn application(pid: i32) -> Self {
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

    pub(super) fn number(&self, name: &str) -> Option<f64> {
        let value = self.attribute(name)?;
        if let Some(boolean) = value.downcast_ref::<CFBoolean>() {
            return Some(if boolean.as_bool() { 1. } else { 0. });
        }
        value.downcast_ref::<CFNumber>()?.as_f64()
    }

    pub(super) fn elements(&self, name: &str) -> Vec<Element> {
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

    pub(super) fn frame(&self) -> Option<Rect> {
        let origin: CGPoint = self.ax_value("AXPosition", AXValueType::CGPoint)?;
        let size: CGSize = self.ax_value("AXSize", AXValueType::CGSize)?;
        Some(Rect {
            x: origin.x,
            y: origin.y,
            width: size.width,
            height: size.height,
        })
    }

    pub(super) fn set_bool(&self, name: &str, value: bool) {
        let name = CFString::from_str(name);
        let _ = unsafe { self.0.set_attribute_value(&name, CFBoolean::new(value)) };
    }

    pub(super) fn perform(&self, action: &str) {
        let _ = unsafe { self.0.perform_action(&CFString::from_str(action)) };
    }
}
