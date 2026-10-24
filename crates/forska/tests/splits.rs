//! Splits with real content: the demo's editor tabs and the 🔬 canvas,
//! driven through pointer and key events in a headless window, as
//! `workspace/` drives placeholders, and checked against Zed's behaviour.

use std::{cell::RefCell, rc::Rc};

use editor::{Buffer, Editor};
use gpui_kit::{
    AppContext, Axis, Bounds, Entity, Focusable, InputEvent, Modifiers, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, Subscription, TestAppContext,
    VisualTestContext, WindowBounds, WindowOptions, point, px, size,
};
use project::tree::{TREE_TITLE, TreeEvent, TreeItem};
use workspace::{Keymap, Member, Pane, Workspace, placeholder::PlaceholderPanel};

const WELCOME: &str = "Welcome.md";
const NOTES: &str = "Notes";

/// Enough lines that the editors fill their panes.
fn welcome_text() -> String {
    let mut text = String::from("# Welcome\n\n");
    for ix in 0..80 {
        text.push_str(&format!("Line {ix} of the welcome file.\n"));
    }
    text
}

struct Harness {
    cx: VisualTestContext,
    workspace: Entity<Workspace>,
}

impl Harness {
    /// The demo as `main.rs` opens it, plus a second editor tab to move
    /// between panes: Welcome.md and an untitled Notes buffer, then the 🔬
    /// tab, which goes first and is active and focused. The dock is closed
    /// so panes start at the left.
    fn demo(cx: &mut TestAppContext) -> Self {
        cx.update(|cx| {
            gpui_kit::init(cx);
            forska::init_with_keymap(cx, Keymap::MacOs);
        });
        let (window, workspace) = cx.update(|cx| {
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(Bounds {
                        origin: Point::default(),
                        size: size(px(1200.), px(800.)),
                    })),
                    ..Default::default()
                },
                cx,
                |window, cx| {
                    cx.new(|cx| {
                        let mut workspace = Workspace::new(window, cx);
                        workspace.set_new_item(|window, cx| {
                            Box::new(cx.new(|cx| Editor::untitled(window, cx)))
                        });
                        let path = std::env::temp_dir()
                            .join("forska-splits-test")
                            .join(WELCOME);
                        let welcome = cx.new(|cx| Buffer::new(&welcome_text(), Some(path), cx));
                        let notes = cx.new(|cx| Buffer::new("Notes\n\nSome notes.\n", None, cx));
                        for buffer in [welcome, notes] {
                            let editor = cx.new(|cx| Editor::new(buffer, window, cx));
                            workspace.add_item_to_active_pane(Box::new(editor), false, window, cx);
                        }
                        let tree = cx.new(TreeItem::new);
                        workspace.add_item_to_active_pane(Box::new(tree), false, window, cx);
                        workspace.add_panel(cx.new(PlaceholderPanel::new), window, cx);
                        workspace.focus_active_pane(window, cx);
                        workspace
                    })
                },
            )
            .expect("open the workspace window")
        });
        cx.update_window(window, |_, window, _| window.activate_window())
            .unwrap();
        let mut harness = Self {
            cx: VisualTestContext::from_window(window, cx),
            workspace,
        };
        harness.draw();
        harness
    }

    fn draw(&mut self) {
        self.cx.run_until_parked();
        self.cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });
        self.cx.run_until_parked();
    }

    fn event(&mut self, event: impl InputEvent) {
        self.cx.update(|window, cx| {
            window.dispatch_event(event.to_platform_input(), cx);
        });
        self.draw();
    }

    fn bounds(&mut self, selector: String) -> Bounds<Pixels> {
        let selector: &'static str = Box::leak(selector.into_boxed_str());
        self.cx
            .debug_bounds(selector)
            .unwrap_or_else(|| panic!("nothing drawn for {selector:?}"))
    }

    /// The tab labelled `label`, which must be in `pane`: the tests only
    /// look up labels no other pane shows.
    fn tab(&mut self, pane: &Entity<Pane>, label: &str) -> Bounds<Pixels> {
        let content = self.content(pane);
        let bounds = self.bounds(format!("tab-{label}"));
        assert!(
            bounds.left() >= content.left() && bounds.right() <= content.right() + px(1.),
            "tab {label:?} at {bounds:?} is not in the pane at {content:?}"
        );
        bounds
    }

    fn content(&mut self, pane: &Entity<Pane>) -> Bounds<Pixels> {
        self.bounds(format!("pane-{}-content", pane.entity_id()))
    }

    fn move_to(&mut self, position: Point<Pixels>, pressed_button: Option<MouseButton>) {
        self.event(MouseMoveEvent {
            position,
            pressed_button,
            modifiers: Modifiers::default(),
        });
    }

    fn press(&mut self, position: Point<Pixels>, click_count: usize) {
        self.event(MouseDownEvent {
            button: MouseButton::Left,
            position,
            modifiers: Modifiers::default(),
            click_count,
            first_mouse: false,
        });
    }

    fn release(&mut self, position: Point<Pixels>, click_count: usize) {
        self.event(MouseUpEvent {
            button: MouseButton::Left,
            position,
            modifiers: Modifiers::default(),
            click_count,
        });
    }

    fn click(&mut self, position: Point<Pixels>) {
        self.move_to(position, None);
        self.press(position, 1);
        self.release(position, 1);
    }

    fn double_click(&mut self, position: Point<Pixels>) {
        self.click(position);
        self.press(position, 2);
        self.release(position, 2);
    }

    /// Presses at `from`, moves to `to` in steps and releases there.
    fn drag(&mut self, from: Point<Pixels>, to: Point<Pixels>) {
        self.move_to(from, None);
        self.press(from, 1);
        for step in 1..=8 {
            let t = step as f32 / 8.;
            let at = point(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t);
            self.move_to(at, Some(MouseButton::Left));
        }
        self.release(to, 1);
    }

    fn keys(&mut self, keystrokes: &str) {
        self.cx.simulate_keystrokes(keystrokes);
        self.draw();
    }

    fn type_text(&mut self, text: &str) {
        self.cx.simulate_input(text);
        self.draw();
    }

    fn panes(&mut self) -> Vec<Entity<Pane>> {
        self.workspace
            .read_with(&self.cx, |workspace, _| workspace.panes().to_vec())
    }

    fn active_pane(&mut self) -> Entity<Pane> {
        self.workspace
            .read_with(&self.cx, |workspace, _| workspace.active_pane().clone())
    }

    fn labels(&mut self, pane: &Entity<Pane>) -> Vec<String> {
        self.cx.read(|cx| {
            pane.read(cx)
                .items()
                .map(|item| item.tab_content_text(cx).to_string())
                .collect()
        })
    }

    /// The pane tree: `H(…)` or `V(…)` for an axis, `[…]` for a pane with
    /// its active tab starred.
    fn layout(&mut self) -> String {
        let root = self
            .workspace
            .read_with(&self.cx, |workspace, _| workspace.center().root.clone());
        self.cx.read(|cx| describe(&root, cx))
    }

    /// Each axis's flexes, depth first.
    fn flexes(&mut self) -> Vec<Vec<f32>> {
        let root = self
            .workspace
            .read_with(&self.cx, |workspace, _| workspace.center().root.clone());
        let mut flexes = Vec::new();
        collect_flexes(&root, &mut flexes);
        flexes
    }

    fn pane_focused(&mut self, pane: &Entity<Pane>) -> bool {
        let pane = pane.clone();
        self.cx
            .update(|window, cx| pane.read(cx).has_focus(window, cx))
    }

    /// The active pane's active editor, which must also hold focus.
    fn focused_editor(&mut self) -> Entity<Editor> {
        let pane = self.active_pane();
        let editor = self.cx.read(|cx| {
            pane.read(cx)
                .active_item()
                .expect("an active tab")
                .to_any_view()
                .downcast::<Editor>()
                .expect("an editor tab")
        });
        let focused = self.cx.update(|window, cx| {
            editor
                .read(cx)
                .focus_handle(cx)
                .contains_focused(window, cx)
        });
        assert!(focused, "the active editor has focus");
        editor
    }

    fn text(&mut self, editor: &Entity<Editor>) -> String {
        self.cx.read(|cx| editor.read(cx).text(cx))
    }

    fn same_buffer(&mut self, a: &Entity<Editor>, b: &Entity<Editor>) -> bool {
        self.cx
            .read(|cx| a.read(cx).buffer() == b.read(cx).buffer())
    }

    /// Types into the focused editor and checks the text landed there.
    fn type_into_focused_editor(&mut self) -> Entity<Editor> {
        let editor = self.focused_editor();
        let before = self.text(&editor);
        self.type_text("Z");
        let after = self.text(&editor);
        assert_eq!(after.len(), before.len() + 1, "typing lands in the editor");
        editor
    }

    fn split_button(&mut self, pane: &Entity<Pane>) -> Point<Pixels> {
        self.bounds(format!("pane-{}-split-button", pane.entity_id()))
            .center()
    }

    /// Records the events the 🔬 item, the first pane's first tab, emits
    /// while the subscription lives.
    fn tree_events(&mut self) -> (Rc<RefCell<Vec<TreeEvent>>>, Subscription) {
        let pane = self.panes()[0].clone();
        let tree = self.cx.read(|cx| {
            let item = pane.read(cx).items().next().expect("a first tab");
            item.to_any_view()
                .downcast::<TreeItem>()
                .expect("the 🔬 tab")
        });
        let events = Rc::new(RefCell::new(Vec::new()));
        let subscription = self.cx.update(|_, cx| {
            let events = events.clone();
            cx.subscribe(&tree, move |_, event: &TreeEvent, _| {
                events.borrow_mut().push(*event)
            })
        });
        (events, subscription)
    }
}

fn describe(member: &Member, cx: &gpui_kit::App) -> String {
    match member {
        Member::Pane(pane) => {
            let pane = pane.read(cx);
            let active = pane.active_item().map(|item| item.item_id());
            let labels: Vec<String> = pane
                .items()
                .map(|item| {
                    let label = item.tab_content_text(cx).to_string();
                    if Some(item.item_id()) == active {
                        format!("{label}*")
                    } else {
                        label
                    }
                })
                .collect();
            format!("[{}]", labels.join(" "))
        }
        Member::Axis(axis) => {
            let members: Vec<String> = axis.members.iter().map(|m| describe(m, cx)).collect();
            let name = match axis.axis {
                Axis::Horizontal => "H",
                Axis::Vertical => "V",
            };
            format!("{name}({})", members.join(" "))
        }
    }
}

fn collect_flexes(member: &Member, flexes: &mut Vec<Vec<f32>>) {
    if let Member::Axis(axis) = member {
        flexes.push(axis.flexes());
        for member in &axis.members {
            collect_flexes(member, flexes);
        }
    }
}

/// A point `inset` inside `content`'s edge in the direction `edge`.
fn near_edge(content: Bounds<Pixels>, edge: &str) -> Point<Pixels> {
    let inset = px(10.);
    let center = content.center();
    match edge {
        "left" => point(content.left() + inset, center.y),
        "right" => point(content.right() - inset, center.y),
        "up" => point(center.x, content.top() + inset),
        "down" => point(center.x, content.bottom() - inset),
        _ => center,
    }
}

#[gpui_kit::test]
fn the_demo_opens_on_the_tree_tab(cx: &mut TestAppContext) {
    let mut h = Harness::demo(cx);
    assert_eq!(h.layout(), format!("[{TREE_TITLE}* {WELCOME} {NOTES}]"));
    let pane = h.active_pane();
    assert!(h.pane_focused(&pane));
}

#[gpui_kit::test]
fn drags_an_editor_tab_onto_each_edge_of_an_editor(cx: &mut TestAppContext) {
    // The pane left behind activates the tab active before Notes, the 🔬
    // one, as Zed's default `activate_on_close: history` does.
    for (edge, expected) in [
        ("left", format!("H([{NOTES}*] [{TREE_TITLE}* {WELCOME}])")),
        ("right", format!("H([{TREE_TITLE}* {WELCOME}] [{NOTES}*])")),
        ("up", format!("V([{NOTES}*] [{TREE_TITLE}* {WELCOME}])")),
        ("down", format!("V([{TREE_TITLE}* {WELCOME}] [{NOTES}*])")),
    ] {
        let mut h = Harness::demo(cx);
        let pane = h.active_pane();
        // Show Notes' editor, then drag its tab over the editor's text.
        let notes = h.tab(&pane, NOTES).center();
        h.click(notes);
        let content = h.content(&pane);
        let target = near_edge(content, edge);
        h.move_to(notes, None);
        h.press(notes, 1);
        h.move_to(content.center(), Some(MouseButton::Left));
        h.move_to(target, Some(MouseButton::Left));
        let shown = h.cx.read(|cx| pane.read(cx).drag_split_direction());
        assert!(shown.is_some(), "{edge}: the overlay shows over the editor");
        h.release(target, 1);
        assert_eq!(h.layout(), expected, "{edge}");
        assert_eq!(h.flexes(), vec![vec![1., 1.]], "{edge}");
        let active = h.active_pane();
        assert_ne!(active, pane, "{edge}");
        assert!(h.pane_focused(&active), "{edge}");
        let editor = h.type_into_focused_editor();
        assert!(h.text(&editor).contains('Z'), "{edge}");
    }
}

#[gpui_kit::test]
fn drags_a_panes_only_tab_onto_its_own_edge(cx: &mut TestAppContext) {
    let mut h = Harness::demo(cx);
    let first = h.active_pane();
    let notes = h.tab(&first, NOTES).center();
    let content = h.content(&first);
    h.drag(notes, near_edge(content, "right"));
    let second = h.active_pane();

    // As in Zed, the tab moves to a new pane below its own, which closes
    // once it is empty.
    let content = h.content(&second);
    let notes = h.tab(&second, NOTES).center();
    h.drag(notes, near_edge(content, "down"));
    assert_eq!(h.layout(), "H([🔬* Welcome.md] [Notes*])");
    assert_eq!(h.panes().len(), 2);
    assert!(!h.panes().contains(&second));
    let active = h.active_pane();
    assert!(h.pane_focused(&active));
    h.type_into_focused_editor();
}

#[gpui_kit::test]
fn a_click_in_a_panes_content_makes_it_the_one_that_splits(cx: &mut TestAppContext) {
    let mut h = Harness::demo(cx);
    let first = h.active_pane();
    let welcome = h.tab(&first, WELCOME).center();
    h.click(welcome);
    h.keys("cmd-k right");
    let second = h.active_pane();

    // A click on the 🔬 canvas focuses the left pane, so cmd-k down splits
    // it, cloning the 🔬 tab.
    let tree = h.tab(&first, TREE_TITLE).center();
    h.click(tree);
    h.keys("cmd-k cmd-right");
    assert!(h.pane_focused(&second));
    let canvas = h.content(&first).center();
    h.click(canvas);
    assert!(h.pane_focused(&first));
    assert_eq!(h.active_pane(), first);
    h.keys("cmd-k down");
    assert_eq!(
        h.layout(),
        "H(V([🔬* Welcome.md Notes] [🔬*]) [Welcome.md*])"
    );

    // A click in the right editor's text focuses it, so cmd-k down clones
    // it.
    let text = h.content(&second).center();
    h.click(text);
    assert!(h.pane_focused(&second));
    h.keys("cmd-k down");
    assert_eq!(
        h.layout(),
        "H(V([🔬* Welcome.md Notes] [🔬*]) V([Welcome.md*] [Welcome.md*]))"
    );
    h.type_into_focused_editor();
}

#[gpui_kit::test]
fn cmd_backslash_splits_editors_only(cx: &mut TestAppContext) {
    // Zed binds it in the editor: on the 🔬 tab it does nothing.
    let mut h = Harness::demo(cx);
    let first = h.active_pane();
    h.keys("cmd-\\");
    assert_eq!(h.panes().len(), 1);
    assert!(h.pane_focused(&first));
    let welcome = h.tab(&first, WELCOME).center();
    h.click(welcome);
    h.keys("cmd-\\");
    assert_eq!(h.layout(), "H([🔬 Welcome.md* Notes] [Welcome.md*])");
}

#[gpui_kit::test]
fn drags_an_editor_tab_onto_each_edge_of_the_tree_canvas(cx: &mut TestAppContext) {
    for (edge, axis, tree_first) in [
        ("left", "H", false),
        ("right", "H", true),
        ("up", "V", false),
        ("down", "V", true),
    ] {
        let mut h = Harness::demo(cx);
        let first = h.active_pane();
        // Move Notes into a pane of its own on the right, then show 🔬 in
        // the first pane and drag Notes back onto the canvas's edge.
        let notes = h.tab(&first, NOTES).center();
        let content = h.content(&first);
        h.drag(notes, near_edge(content, "right"));
        let second = h.active_pane();
        assert_eq!(h.labels(&second), vec![NOTES.to_string()]);
        let tree = h.tab(&first, TREE_TITLE).center();
        h.click(tree);
        assert!(h.pane_focused(&first));

        let content = h.content(&first);
        let notes = h.tab(&second, NOTES).center();
        h.drag(notes, near_edge(content, edge));
        let left = format!("[{TREE_TITLE}* {WELCOME}]");
        let right = format!("[{NOTES}*]");
        let expected = if tree_first {
            format!("{axis}({left} {right})")
        } else {
            format!("{axis}({right} {left})")
        };
        assert_eq!(h.layout(), expected, "{edge}");
        let active = h.active_pane();
        assert!(h.pane_focused(&active), "{edge}");
        assert_eq!(h.labels(&active), vec![NOTES.to_string()], "{edge}");
        h.type_into_focused_editor();
    }
}

#[gpui_kit::test]
fn a_tab_dropped_on_the_add_box_splits_or_moves_as_on_the_canvas(cx: &mut TestAppContext) {
    let mut h = Harness::demo(cx);
    let first = h.active_pane();
    let (events, _subscription) = h.tree_events();

    // The add box, hovered first, is within the top fifth of the canvas:
    // Welcome.md dropped on it splits the pane up.
    let add = h.bounds("tree-level-0-add".into()).center();
    h.move_to(add, None);
    let welcome = h.tab(&first, WELCOME).center();
    h.drag(welcome, add);
    assert_eq!(
        h.layout(),
        format!("V([{WELCOME}*] [{TREE_TITLE}* {NOTES}])")
    );
    let second = h.active_pane();
    assert!(h.pane_focused(&second));

    // In the half-height pane below, the add box is in the canvas's
    // middle: Welcome.md dropped on it moves back, after the active 🔬
    // tab, and its pane closes.
    let add = h.bounds("tree-level-0-add".into()).center();
    let welcome = h.tab(&second, WELCOME).center();
    h.drag(welcome, add);
    assert_eq!(h.layout(), format!("[{TREE_TITLE} {WELCOME}* {NOTES}]"));
    assert_eq!(h.panes(), vec![first.clone()]);
    assert!(h.pane_focused(&first));

    // Neither drop clicked the box.
    assert!(events.borrow().is_empty());
}

#[gpui_kit::test]
fn the_tree_tab_does_not_drag(cx: &mut TestAppContext) {
    let mut h = Harness::demo(cx);
    let pane = h.active_pane();
    let tree = h.tab(&pane, TREE_TITLE).center();
    let content = h.content(&pane);
    h.drag(tree, near_edge(content, "right"));
    assert_eq!(h.panes().len(), 1);
    assert_eq!(h.layout(), format!("[{TREE_TITLE}* {WELCOME} {NOTES}]"));
}

#[gpui_kit::test]
fn keyboard_splits_clone_the_focused_editor(cx: &mut TestAppContext) {
    for (keys, expected) in [
        ("cmd-k right", "H([🔬 Welcome.md* Notes] [Welcome.md*])"),
        ("cmd-\\", "H([🔬 Welcome.md* Notes] [Welcome.md*])"),
        ("cmd-k left", "H([Welcome.md*] [🔬 Welcome.md* Notes])"),
        ("cmd-k up", "V([Welcome.md*] [🔬 Welcome.md* Notes])"),
        ("cmd-k down", "V([🔬 Welcome.md* Notes] [Welcome.md*])"),
    ] {
        let mut h = Harness::demo(cx);
        let first = h.active_pane();
        let welcome = h.tab(&first, WELCOME).center();
        h.click(welcome);
        let original = h.focused_editor();
        h.keys(keys);
        assert_eq!(h.layout(), expected, "{keys}");
        let active = h.active_pane();
        assert_ne!(active, first, "{keys}");
        let clone = h.type_into_focused_editor();
        assert_ne!(clone, original, "{keys}: a second view");
        assert!(
            h.same_buffer(&clone, &original),
            "{keys}: on the same buffer"
        );
        assert_eq!(h.text(&clone), h.text(&original), "{keys}");
    }
}

#[gpui_kit::test]
fn keyboard_splits_from_the_tree_clone_it_pinned(cx: &mut TestAppContext) {
    let mut h = Harness::demo(cx);
    let first = h.active_pane();
    h.keys("cmd-k down");
    assert_eq!(h.layout(), "V([🔬* Welcome.md Notes] [🔬*])");
    let second = h.active_pane();
    assert_ne!(second, first);
    assert!(h.pane_focused(&second));
    assert_eq!(h.cx.read(|cx| second.read(cx).pinned_count()), 1);
    // A new file there, from the "+" menu, opens after the pinned clone.
    h.cx.dispatch_action(workspace::workspace_actions::NewFile);
    h.draw();
    assert_eq!(h.labels(&second).len(), 2);
    assert_eq!(h.labels(&second)[0], TREE_TITLE);
    h.type_into_focused_editor();
}

#[gpui_kit::test]
fn the_split_menu_splits_an_editor_and_the_tree(cx: &mut TestAppContext) {
    let mut h = Harness::demo(cx);
    let first = h.active_pane();
    let welcome = h.tab(&first, WELCOME).center();
    h.click(welcome);
    let original = h.focused_editor();

    // Split Right, the first entry, clones the editor.
    let button = h.split_button(&first);
    h.click(button);
    h.keys("down enter");
    assert_eq!(h.layout(), "H([🔬 Welcome.md* Notes] [Welcome.md*])");
    let clone = h.type_into_focused_editor();
    assert!(h.same_buffer(&clone, &original));

    // Split Down from the 🔬 tab clones it below the first.
    let tree = h.tab(&first, TREE_TITLE).center();
    h.click(tree);
    let button = h.split_button(&first);
    h.click(button);
    h.keys("down down down down enter");
    assert_eq!(
        h.layout(),
        "H(V([🔬* Welcome.md Notes] [🔬*]) [Welcome.md*])"
    );
    let active = h.active_pane();
    assert_eq!(h.labels(&active), vec![TREE_TITLE.to_string()]);
    assert!(h.pane_focused(&active));
}

#[gpui_kit::test]
fn dividers_drag_and_reset_over_editors(cx: &mut TestAppContext) {
    let mut h = Harness::demo(cx);
    let first = h.active_pane();
    let welcome = h.tab(&first, WELCOME).center();
    h.click(welcome);
    h.keys("cmd-k right");
    let right_editor = h.focused_editor();
    let selection = h.cx.read(|cx| right_editor.read(cx).selected_range(cx));
    // The left pane has focus; the divider must not take it.
    h.keys("cmd-k cmd-left");
    let left = h.content(&first);

    // Grab the divider on either side of its line: both halves lie over
    // editor text.
    for offset in [px(-1.), px(1.)] {
        let left = h.content(&first);
        let divider = point(left.right() + offset, left.center().y);
        h.drag(divider, point(divider.x - px(100.), divider.y));
    }
    let after = h.content(&first);
    assert!(
        (after.size.width - (left.size.width - px(200.))).abs() <= px(2.),
        "left pane {left:?} -> {after:?}"
    );
    let flexes = h.flexes();
    assert!((flexes[0][0] + flexes[0][1] - 2.).abs() < 0.001);
    assert!(flexes[0][0] < 1.);
    // The editors beside it saw none of it.
    assert!(h.pane_focused(&first));
    let after = h.cx.read(|cx| right_editor.read(cx).selected_range(cx));
    assert_eq!(after, selection);

    // A double-click on the divider restores equal shares.
    let left = h.content(&first);
    h.double_click(point(left.right(), left.center().y));
    assert_eq!(h.flexes(), vec![vec![1., 1.]]);
    // The second click of the double-click on the right half too.
    let left = h.content(&first);
    h.drag(
        point(left.right(), left.center().y),
        point(left.right() - px(150.), left.center().y),
    );
    let left = h.content(&first);
    h.double_click(point(left.right() + px(1.), left.center().y));
    assert_eq!(h.flexes(), vec![vec![1., 1.]]);
}

#[gpui_kit::test]
fn a_divider_pushes_on_past_a_pane_at_its_minimum(cx: &mut TestAppContext) {
    let mut h = Harness::demo(cx);
    let first = h.active_pane();
    let welcome = h.tab(&first, WELCOME).center();
    h.click(welcome);
    h.keys("cmd-k right");
    let second = h.active_pane();
    h.keys("cmd-k right");
    let third = h.active_pane();
    let width = |h: &mut Harness, pane: &Entity<Pane>| h.content(pane).size.width;
    let total = width(&mut h, &first) + width(&mut h, &second) + width(&mut h, &third);

    // Dragging the first divider right shrinks the middle pane to 80px,
    // then the last, as in Zed.
    let left = h.content(&first);
    let y = left.center().y;
    h.drag(point(left.right(), y), point(total - px(100.), y));
    let near = |a: Pixels, b: Pixels| (a - b).abs() <= px(2.);
    let widths = [&first, &second, &third].map(|pane| width(&mut h, pane));
    assert!(near(widths[1], px(80.)), "{widths:?}");
    assert!(near(widths[2], px(80.)), "{widths:?}");
    assert!(near(widths[0], total - px(160.)), "{widths:?}");

    // Dragging the second back left pushes the first the other way.
    let middle = h.content(&second);
    h.drag(point(middle.right(), y), point(px(200.), y));
    let widths = [&first, &second, &third].map(|pane| width(&mut h, pane));
    assert!(near(widths[0], px(120.)), "{widths:?}");
    assert!(near(widths[1], px(80.)), "{widths:?}");
    let flexes = h.flexes();
    assert!(
        (flexes[0].iter().sum::<f32>() - 3.).abs() < 0.001,
        "{flexes:?}"
    );
}

#[gpui_kit::test]
fn a_tab_dropped_on_a_divider_stays_put(cx: &mut TestAppContext) {
    // As in Zed, the divider is on top of the panes on both sides of its
    // line, so neither takes the drop.
    let mut h = Harness::demo(cx);
    let first = h.active_pane();
    let notes = h.tab(&first, NOTES).center();
    let content = h.content(&first);
    h.drag(notes, near_edge(content, "right"));
    let left = h.content(&first);
    let welcome = h.tab(&first, WELCOME).center();
    for offset in [px(-1.), px(1.)] {
        h.drag(welcome, point(left.right() + offset, left.center().y));
        assert_eq!(h.layout(), "H([🔬* Welcome.md] [Notes*])", "{offset:?}");
    }
}

#[gpui_kit::test]
fn three_way_and_nested_splits_close_back_down(cx: &mut TestAppContext) {
    let mut h = Harness::demo(cx);
    let first = h.active_pane();
    let welcome = h.tab(&first, WELCOME).center();
    h.click(welcome);

    // Two splits right make three equal columns.
    h.keys("cmd-k right");
    let second = h.active_pane();
    h.keys("cmd-k right");
    let third = h.active_pane();
    assert_eq!(
        h.layout(),
        "H([🔬 Welcome.md* Notes] [Welcome.md*] [Welcome.md*])"
    );
    assert_eq!(h.flexes(), vec![vec![1., 1., 1.]]);
    let widths: Vec<Pixels> = [&first, &second, &third]
        .into_iter()
        .map(|pane| h.content(pane).size.width)
        .collect();
    assert!(
        widths.iter().all(|w| (*w - widths[0]).abs() <= px(2.)),
        "{widths:?}"
    );

    // A split down nests a column.
    h.keys("cmd-k down");
    let fourth = h.active_pane();
    assert_eq!(
        h.layout(),
        "H([🔬 Welcome.md* Notes] [Welcome.md*] V([Welcome.md*] [Welcome.md*]))"
    );
    assert_eq!(h.flexes(), vec![vec![1., 1., 1.], vec![1., 1.]]);
    h.type_into_focused_editor();

    // Closing the clones collapses the tree again, focusing a neighbour.
    h.keys("cmd-w");
    assert!(!h.cx.has_pending_prompt(), "closing never asks");
    assert!(!h.panes().contains(&fourth));
    assert_eq!(
        h.layout(),
        "H([🔬 Welcome.md* Notes] [Welcome.md*] [Welcome.md*])"
    );
    let active = h.active_pane();
    assert!(h.pane_focused(&active));
    h.keys("cmd-w");
    h.keys("cmd-w");
    assert_eq!(h.layout(), "[🔬 Welcome.md* Notes]");
    assert!(h.pane_focused(&first));
    h.type_into_focused_editor();
}
