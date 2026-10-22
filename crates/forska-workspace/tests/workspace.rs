//! Drives the shell the way a user would, through real pointer and key
//! events in a headless window, and checks the result against Zed's
//! behaviour.

use std::{cell::RefCell, rc::Rc};

use forska_workspace::{
    APP_NAME, DEFAULT_PANEL_WIDTH, Keymap, Member, Pane, SplitDirection, Workspace,
    ai_classifiers::{PREVIEW_LINES, PromptGroup, Prompts, USUAL_ANSWER_TYPE},
    analyses::{Analysis, AnalysisPage, Missing},
    app_actions::{
        DecreaseBufferFontSize, IncreaseBufferFontSize, OpenProjectSettings, OpenSettings, Quit,
        ResetAllZoom, ResetBufferFontSize,
    },
    app_menus,
    classifications::{ClassificationKind, Classifications},
    data_sources::{
        ADD_MENU_CLOSE_DELAY, ADD_MENU_LOCK_SIZE, DataSource, DataSources, DataSourcesPageEvent,
        EUROPE_PMC_DATE_RANGE, ImportGroup, LockedSource, NewDataSource, Subtitle,
    },
    group_settings::{
        GROUP_NAME_FIELD_LABEL, GROUP_SETTINGS_TITLE, GroupSettingsPage, REMOVE_GROUP_LABEL,
    },
    groups::{GroupSet, Item},
    pane_actions::{SplitAndMoveRight, UnpinAllTabs},
    placeholder::{PlaceholderItem, PlaceholderPanel},
    prompt_page::{PromptPage, prompt_page_prefix},
    reviews::ReviewsView,
    row_names,
    row_settings::{ROW_NAME_FIELD_LABEL, ROW_SETTINGS_TITLE, ROW_TYPES, RowSettingsPage},
    settings::{ModelRole, SettingsPage},
    theme::{BUFFER_FONT_SIZE, UI_FONT_SIZE},
    tree::{
        ADD_BUTTON_SIZE, CHOSEN_GAP, DESCRIPTION_GAP, DESCRIPTION_WIDTH, EDGE_DASH,
        EDIT_ROWS_BUTTON_SIZE, GROUP_BORDER, GROUP_FROM_HERE_DOWN_LABEL, GROUP_INSET,
        GROUP_NEST_INSET, GROUP_PADDING, GROUP_ROW_LABEL, GROUP_TAB_CLOSE_SIZE, GROUP_TAB_GAP,
        GROUP_TAB_HEIGHT, GROUP_TAB_INSET, INSERTED_ROW_MARGIN, LEVEL_GAP, LEVELS_TOP, Level,
        LevelKind, LevelPage, NEW_ROW_FADE, NODE_BUTTON_GAP, NODE_BUTTON_SIZE, NODE_GAP,
        NODE_HEIGHT, NODE_NAME_LINES, NODE_WIDTH, REMOVE_BUTTON_SIZE, REVISION_GAP,
        ROW_CONTROL_GAP, ROW_CONTROL_SIZE, ROW_CONTROLS_INSET, ROW_HANDLES_INSET, ROW_NAME_GAP,
        ROW_NAME_MIN_WIDTH, RecordCounts, RowContent, STACK_INSET, STACK_OFFSET,
        TOP_BAR_BUTTON_GAP, TOP_BAR_HEIGHT, TREE_TITLE, TreeEvent, TreeItem, boxes_shown,
        description_fits, flowing_dashes, format_count, record_counts, row_name_width,
    },
    tree_json::{JsonView, Layout, LayoutRow, TreeLayout},
    workspace_actions::ToggleLeftDock,
    zoom,
};
use gpui_kit::{
    AppContext, Axis, Bounds, ClipboardItem, Entity, Focusable, InputEvent, KeyUpEvent, Keystroke,
    Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, OwnedMenuItem, Pixels,
    Point, Rems, ScrollDelta, ScrollWheelEvent, Subscription, TestAppContext, TouchPhase,
    VisualTestContext, WindowBounds, WindowOptions, point, px, rems, size,
};

/// A page's length, in rems, in pixels at the rem size pages are drawn at
/// unless zoomed.
fn unzoomed(length: Rems) -> Pixels {
    length.to_pixels(UI_FONT_SIZE)
}

struct Harness {
    cx: VisualTestContext,
    workspace: Entity<Workspace>,
}

impl Harness {
    /// A 1200×800 window with one pane holding `labels`, the last active
    /// and focused, and a panel in a closed left dock. Keys are Zed's macOS
    /// ones on every platform.
    fn new(cx: &mut TestAppContext, labels: &[&'static str]) -> Self {
        Self::with_keymap(cx, labels, Keymap::MacOs)
    }

    fn with_keymap(cx: &mut TestAppContext, labels: &[&'static str], keymap: Keymap) -> Self {
        Self::build(cx, labels, keymap, false)
    }

    /// [`Harness::new`] with the permanent 🔬 tab first, as the demo opens.
    fn with_tree(cx: &mut TestAppContext, labels: &[&'static str]) -> Self {
        Self::build(cx, labels, Keymap::MacOs, true)
    }

    fn build(cx: &mut TestAppContext, labels: &[&'static str], keymap: Keymap, tree: bool) -> Self {
        cx.update(|cx| {
            gpui_kit::init(cx);
            forska_workspace::init_with_keymap(cx, keymap);
        });
        let labels = labels.to_vec();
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
                        workspace.set_new_item(|_, cx| {
                            Box::new(cx.new(|cx| PlaceholderItem::new("New", cx)))
                        });
                        if tree {
                            let item = cx.new(TreeItem::new);
                            workspace.add_item_to_active_pane(Box::new(item), false, window, cx);
                        }
                        for label in labels {
                            let item = cx.new(|cx| PlaceholderItem::new(label, cx));
                            workspace.add_item_to_active_pane(Box::new(item), false, window, cx);
                        }
                        workspace.add_panel(cx.new(PlaceholderPanel::new), window, cx);
                        workspace.focus_active_pane(window, cx);
                        workspace
                    })
                },
            )
            .expect("open the workspace window")
        });
        // Focus events only fire in the active window.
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

    fn tab(&mut self, label: &str) -> Bounds<Pixels> {
        self.bounds(format!("tab-{label}"))
    }

    fn scroll(&mut self, position: Point<Pixels>, delta: Point<Pixels>) {
        self.move_to(position, None);
        self.event(ScrollWheelEvent {
            position,
            delta: ScrollDelta::Pixels(delta),
            modifiers: Modifiers::default(),
            touch_phase: TouchPhase::Moved,
        });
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

    fn press(&mut self, position: Point<Pixels>, button: MouseButton, click_count: usize) {
        self.event(MouseDownEvent {
            button,
            position,
            modifiers: Modifiers::default(),
            click_count,
            first_mouse: false,
        });
    }

    fn release(&mut self, position: Point<Pixels>, button: MouseButton, click_count: usize) {
        self.event(MouseUpEvent {
            button,
            position,
            modifiers: Modifiers::default(),
            click_count,
        });
    }

    fn click(&mut self, position: Point<Pixels>, button: MouseButton) {
        self.move_to(position, None);
        self.press(position, button, 1);
        self.release(position, button, 1);
    }

    fn double_click(&mut self, position: Point<Pixels>) {
        self.move_to(position, None);
        self.press(position, MouseButton::Left, 1);
        self.release(position, MouseButton::Left, 1);
        self.press(position, MouseButton::Left, 2);
        self.release(position, MouseButton::Left, 2);
    }

    /// Presses at `from`, moves to `to` in steps and releases there.
    fn drag(&mut self, from: Point<Pixels>, to: Point<Pixels>) {
        self.move_to(from, None);
        self.press(from, MouseButton::Left, 1);
        for step in 1..=8 {
            let t = step as f32 / 8.;
            let at = point(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t);
            self.move_to(at, Some(MouseButton::Left));
        }
        self.release(to, MouseButton::Left, 1);
    }

    fn keys(&mut self, keystrokes: &str) {
        self.cx.simulate_keystrokes(keystrokes);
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

    fn active_label(&mut self, pane: &Entity<Pane>) -> Option<String> {
        self.cx.read(|cx| {
            pane.read(cx)
                .active_item()
                .map(|item| item.tab_content_text(cx).to_string())
        })
    }

    /// The root split's axis and the labels of its panes, in order.
    fn root_split(&mut self) -> Option<(Axis, Vec<Vec<String>>)> {
        let root = self
            .workspace
            .read_with(&self.cx, |workspace, _| workspace.center().root.clone());
        match root {
            Member::Pane(_) => None,
            Member::Axis(axis) => {
                let mut panes = Vec::new();
                for member in &axis.members {
                    match member {
                        Member::Pane(pane) => panes.push(self.labels(pane)),
                        Member::Axis(_) => panes.push(vec!["<axis>".into()]),
                    }
                }
                Some((axis.axis, panes))
            }
        }
    }

    fn root_flexes(&mut self) -> Vec<f32> {
        self.workspace
            .read_with(&self.cx, |workspace, _| match &workspace.center().root {
                Member::Axis(axis) => axis.flexes(),
                Member::Pane(_) => Vec::new(),
            })
    }

    fn dock_width(&mut self) -> Option<Pixels> {
        let dock = self
            .workspace
            .read_with(&self.cx, |workspace, _| workspace.left_dock().clone());
        self.cx
            .update(|window, cx| dock.read(cx).active_panel_size(window, cx))
    }

    fn dock_open(&mut self) -> bool {
        let dock = self
            .workspace
            .read_with(&self.cx, |workspace, _| workspace.left_dock().clone());
        self.cx.read(|cx| dock.read(cx).is_open())
    }

    fn pane_focused(&mut self, pane: &Entity<Pane>) -> bool {
        let pane = pane.clone();
        self.cx
            .update(|window, cx| pane.read(cx).has_focus(window, cx))
    }

    fn pinned(&mut self, pane: &Entity<Pane>) -> usize {
        self.cx.read(|cx| pane.read(cx).pinned_count())
    }

    /// Whether the last frame drew anything for `selector`.
    fn drawn(&mut self, selector: String) -> bool {
        let selector: &'static str = Box::leak(selector.into_boxed_str());
        self.cx.debug_bounds(selector).is_some()
    }

    /// Right-clicks `label`'s tab and picks the entry `downs` presses of the
    /// down key into its menu. The keys skip disabled entries.
    fn menu(&mut self, label: &str, downs: usize) {
        let tab = self.tab(label).center();
        self.click(tab, MouseButton::Right);
        let downs = vec!["down"; downs].join(" ");
        self.keys(&format!("{downs} enter"));
    }

    fn dragging(&mut self) -> bool {
        self.cx.update(|_, cx| cx.has_active_drag())
    }

    fn panel_focused(&mut self) -> bool {
        let dock = self
            .workspace
            .read_with(&self.cx, |workspace, _| workspace.left_dock().clone());
        self.cx.update(|window, cx| {
            dock.read(cx)
                .active_panel()
                .is_some_and(|panel| panel.panel_focus_handle(cx).contains_focused(window, cx))
        })
    }

    /// The 🔬 item: the first pane's first tab.
    fn tree(&mut self) -> Entity<TreeItem> {
        let pane = self.panes()[0].clone();
        self.cx.read(|cx| {
            let item = pane.read(cx).items().next().expect("a first tab");
            item.to_any_view()
                .downcast::<TreeItem>()
                .expect("the 🔬 tab")
        })
    }

    /// The data sources the 🔬 tab shares with the Data Source page.
    fn data_sources(&mut self) -> Entity<DataSources> {
        let tree = self.tree();
        self.cx.read(|cx| tree.read(cx).data_sources().clone())
    }

    /// The prompts the 🔬 tab shares with the AI Classifier page.
    fn ai_classifiers(&mut self) -> Entity<Prompts> {
        let tree = self.tree();
        self.cx.read(|cx| tree.read(cx).ai_classifiers().clone())
    }

    /// Includes the prompts at `indices` in the list, as the AI Classifier
    /// page's switches do.
    fn include_prompts(&mut self, indices: &[usize]) {
        let (classifiers, row) = (self.ai_classifiers(), self.classifiers_row());
        self.cx.update(|_, cx| {
            classifiers.update(cx, |classifiers, cx| {
                for &ix in indices {
                    let id = classifiers.prompts()[ix].id.clone();
                    classifiers.toggle(row, &id, cx);
                }
            })
        });
        self.draw();
    }

    /// The id of the AI Classifiers row the tree starts with, whose prompts
    /// [`Self::include_prompts`] includes.
    fn classifiers_row(&mut self) -> usize {
        let tree = self.tree();
        self.cx.read(|cx| {
            let levels = tree.read(cx).levels(cx);
            levels
                .iter()
                .find(|level| level.kind == Some(LevelKind::AiClassifiers))
                .expect("an AI Classifiers row")
                .id
        })
    }

    /// Switches on the data sources at `indices` in the list, as the Data
    /// Source page's switches do.
    fn switch_on(&mut self, indices: &[usize]) {
        let (sources, row) = (self.data_sources(), self.sources_row());
        self.cx.update(|_, cx| {
            sources.update(cx, |sources, cx| {
                for &ix in indices {
                    let route = sources.sources()[ix].route.clone();
                    sources.toggle(row, &route, cx);
                }
            })
        });
        self.draw();
    }

    /// The id of the data sources row the 🔬 page shows first.
    fn sources_row(&mut self) -> usize {
        let tree = self.tree();
        self.cx.read(|cx| tree.read(cx).levels(cx)[0].id)
    }

    /// The names of the data sources that are on for the data sources row
    /// the 🔬 page shows first.
    fn sources_on(&mut self) -> Vec<String> {
        let (sources, row) = (self.data_sources(), self.sources_row());
        self.cx.read(|cx| {
            sources
                .read(cx)
                .enabled_sources(row)
                .map(|source| source.display_name().to_string())
                .collect()
        })
    }

    /// Records the events the 🔬 item emits while the subscription lives.
    fn tree_events(&mut self) -> (Rc<RefCell<Vec<TreeEvent>>>, Subscription) {
        let tree = self.tree();
        let events = Rc::new(RefCell::new(Vec::new()));
        let subscription = self.cx.update(|_, cx| {
            let events = events.clone();
            cx.subscribe(&tree, move |_, event: &TreeEvent, _| {
                events.borrow_mut().push(*event)
            })
        });
        (events, subscription)
    }

    /// The project's layout, which the JSON shows.
    fn tree_layout(&mut self) -> Entity<TreeLayout> {
        let tree = self.tree();
        self.cx.read(|cx| tree.read(cx).layout().clone())
    }

    /// What the rows hold now.
    fn layout(&mut self) -> Layout {
        let layout = self.tree_layout();
        self.cx.read(|cx| layout.read(cx).layout().clone())
    }

    /// The JSON of the 🔬 pages that show it, pane by pane.
    fn json_views(&mut self) -> Vec<Entity<JsonView>> {
        let panes = self.panes();
        self.cx.read(|cx| {
            panes
                .iter()
                .flat_map(|pane| {
                    pane.read(cx)
                        .items()
                        .filter_map(|item| item.to_any_view().downcast::<TreeItem>().ok())
                        .filter_map(|tree| tree.read(cx).json_view().cloned())
                        .collect::<Vec<_>>()
                })
                .collect()
        })
    }

    fn json_text(&mut self, view: &Entity<JsonView>) -> String {
        self.cx.read(|cx| view.read(cx).text(cx))
    }

    /// Clicks the 🔬 page's `{}` button.
    fn toggle_json(&mut self) {
        let button = self.bounds("tree-show-json".into()).center();
        self.click(button, MouseButton::Left);
    }

    /// Splits the 🔬 page right, and shows the layout as JSON on the page
    /// on the right, focused, whose JSON it returns: the rows on the left,
    /// the JSON on the right.
    fn json_beside_tree(&mut self) -> Entity<JsonView> {
        let tab = self.tab(TREE_TITLE).center();
        self.click(tab, MouseButton::Left);
        self.keys("cmd-k right");
        let panes = self.panes();
        assert_eq!(panes.len(), 2);
        let right = self.cx.read(|cx| {
            panes[1]
                .read(cx)
                .active_item()
                .and_then(|item| item.to_any_view().downcast::<TreeItem>().ok())
                .expect("the 🔬 page's clone")
        });
        right.update_in(&mut self.cx, |tree, window, cx| {
            tree.toggle_json(window, cx)
        });
        self.draw();
        let views = self.json_views();
        assert_eq!(views.len(), 1);
        views[0].clone()
    }

    /// Replaces the focused JSON's text with `text`, pasted over all
    /// of it: one edit.
    fn replace_json(&mut self, text: &str) {
        let item = ClipboardItem::new_string(text.to_string());
        self.cx.update(|_, cx| cx.write_to_clipboard(item));
        self.keys("cmd-a cmd-v");
    }

    /// Whether the tree runs.
    fn running(&mut self) -> bool {
        let tree = self.tree();
        self.cx.read(|cx| tree.read(cx).run().read(cx).is_running())
    }

    /// Clicks the play or pause button.
    fn play(&mut self) {
        let play = self.bounds("tree-run".into()).center();
        self.click(play, MouseButton::Left);
    }

    /// The indices in the list of the prompts in the "Prompts" group.
    fn existing_prompts(&mut self) -> Vec<usize> {
        let classifiers = self.ai_classifiers();
        self.cx.read(|cx| {
            classifiers.read(cx).groups()[0]
                .1
                .iter()
                .map(|(ix, _)| *ix)
                .collect()
        })
    }

    /// Presses and releases `key`. A focused element takes enter and space
    /// as a click on their release, which `keys` doesn't send.
    fn tap(&mut self, key: &str) {
        self.cx.simulate_keystrokes(key);
        self.event(KeyUpEvent {
            keystroke: Keystroke::parse(key).unwrap(),
        });
    }
}

/// Edits the rows of `layout`, which has no sets of groups, from the top.
fn edit_rows(layout: &mut Layout, edit: impl FnOnce(&mut Vec<LayoutRow>)) {
    let items = &mut layout.tree.top.groups[0].items;
    let mut rows: Vec<LayoutRow> = items
        .drain(..)
        .map(|item| match item {
            Item::Row(row) => row,
            Item::Set(_) => panic!("a set of groups among the rows"),
        })
        .collect();
    edit(&mut rows);
    *items = rows.into_iter().map(Item::Row).collect();
}

fn strings(labels: &[&str]) -> Vec<String> {
    labels.iter().map(|label| label.to_string()).collect()
}

#[gpui_kit::test]
fn drags_a_tab_to_reorder(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx, &["A", "B", "C", "D", "E"]);
    let pane = h.active_pane();

    // Dragging right drops after the target, as in Zed.
    let (a, d) = (h.tab("A").center(), h.tab("D").center());
    h.drag(a, d);
    assert_eq!(h.labels(&pane), strings(&["B", "C", "D", "A", "E"]));
    assert_eq!(h.active_label(&pane).as_deref(), Some("A"));

    // Dragging left drops before the target.
    let (e, b) = (h.tab("E").center(), h.tab("B").center());
    h.drag(e, b);
    assert_eq!(h.labels(&pane), strings(&["E", "B", "C", "D", "A"]));

    // Dropping on the empty part of the tab bar moves the tab to the end.
    let target = h.bounds(format!("pane-{}-tab-bar-drop-target", pane.entity_id()));
    let from = h.tab("B").center();
    h.drag(from, target.center());
    assert_eq!(h.labels(&pane), strings(&["E", "C", "D", "A", "B"]));
    assert_eq!(h.panes().len(), 1);
}

#[gpui_kit::test]
fn drags_a_tab_onto_each_edge_to_split(cx: &mut TestAppContext) {
    for (direction, axis, new_pane_first) in [
        (SplitDirection::Left, Axis::Horizontal, true),
        (SplitDirection::Right, Axis::Horizontal, false),
        (SplitDirection::Up, Axis::Vertical, true),
        (SplitDirection::Down, Axis::Vertical, false),
    ] {
        let mut h = Harness::new(cx, &["A", "B", "C"]);
        let pane = h.active_pane();
        let content = h.content(&pane);
        let inset = px(10.);
        let target = match direction {
            SplitDirection::Left => point(content.left() + inset, content.center().y),
            SplitDirection::Right => point(content.right() - inset, content.center().y),
            SplitDirection::Up => point(content.center().x, content.top() + inset),
            SplitDirection::Down => point(content.center().x, content.bottom() - inset),
        };

        // While hovering, the pane shows where the tab would go.
        let from = h.tab("B").center();
        h.move_to(from, None);
        h.press(from, MouseButton::Left, 1);
        h.move_to(content.center(), Some(MouseButton::Left));
        h.move_to(target, Some(MouseButton::Left));
        let shown = h.cx.read(|cx| pane.read(cx).drag_split_direction());
        assert_eq!(
            shown,
            Some(direction),
            "overlay while dragging {direction:?}"
        );
        h.release(target, MouseButton::Left, 1);

        let (split_axis, panes) = h.root_split().expect("the drop splits the pane");
        assert_eq!(split_axis, axis, "{direction:?}");
        let expected = if new_pane_first {
            vec![strings(&["B"]), strings(&["A", "C"])]
        } else {
            vec![strings(&["A", "C"]), strings(&["B"])]
        };
        assert_eq!(panes, expected, "{direction:?}");

        // The moved tab's new pane is active and focused.
        let active = h.active_pane();
        assert_eq!(h.labels(&active), strings(&["B"]));
        assert!(h.pane_focused(&active));
    }
}

#[gpui_kit::test]
fn drops_into_another_pane_and_nests_splits(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx, &["A", "B", "C", "D"]);
    let first = h.active_pane();

    // D to the right half.
    let content = h.content(&first);
    let from = h.tab("D").center();
    h.drag(from, point(content.right() - px(10.), content.center().y));
    let right = h.active_pane();
    assert_ne!(right, first);

    // C onto the centre of the right pane moves it in, without a split,
    // at the active item's index.
    let right_content = h.content(&right);
    let from = h.tab("C").center();
    h.drag(from, right_content.center());
    assert_eq!(h.panes().len(), 2);
    assert_eq!(h.labels(&right), strings(&["C", "D"]));
    assert_eq!(h.labels(&first), strings(&["A", "B"]));

    // B onto the bottom of the right pane nests a vertical split in it.
    let right_content = h.content(&right);
    let from = h.tab("B").center();
    h.drag(
        from,
        point(right_content.center().x, right_content.bottom() - px(10.)),
    );
    let (axis, panes) = h.root_split().unwrap();
    assert_eq!(axis, Axis::Horizontal);
    assert_eq!(panes, vec![strings(&["A"]), strings(&["<axis>"])]);
    assert_eq!(h.panes().len(), 3);

    // A tab dropped on another pane's tab bar joins it at that position.
    let a = h.tab("A").center();
    let d = h.tab("D").center();
    h.drag(a, d);
    assert_eq!(h.labels(&right), strings(&["C", "A", "D"]));
    // The left pane lost its last item, so it is gone; the vertical split
    // is now the root.
    assert_eq!(h.panes().len(), 2);
    let (axis, panes) = h.root_split().unwrap();
    assert_eq!(axis, Axis::Vertical);
    assert_eq!(panes, vec![strings(&["C", "A", "D"]), strings(&["B"])]);
}

#[gpui_kit::test]
fn closes_with_button_middle_click_and_cmd_w(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx, &["A", "B", "C", "D"]);
    let pane = h.active_pane();

    // The close button on a hovered, inactive tab.
    let tab = h.tab("B").center();
    h.move_to(tab, None);
    let close = h.bounds("tab-close-B".into()).center();
    h.click(close, MouseButton::Left);
    assert_eq!(h.labels(&pane), strings(&["A", "C", "D"]));
    assert_eq!(
        h.active_label(&pane).as_deref(),
        Some("D"),
        "closing an inactive tab keeps the active one"
    );

    // A middle click.
    let tab = h.tab("C").center();
    h.click(tab, MouseButton::Middle);
    assert_eq!(h.labels(&pane), strings(&["A", "D"]));

    // cmd-w closes the active item.
    h.keys("cmd-w");
    assert_eq!(h.labels(&pane), strings(&["A"]));
    assert!(h.pane_focused(&pane));

    // Closing the last item leaves the only pane, empty and focused.
    h.keys("cmd-w");
    assert_eq!(h.labels(&pane), Vec::<String>::new());
    assert_eq!(h.panes().len(), 1);
    assert!(h.pane_focused(&pane));

    // cmd-shift-t brings items back, most recent first.
    h.keys("cmd-shift-t");
    assert_eq!(h.labels(&pane), strings(&["A"]));
    h.keys("cmd-shift-t");
    assert_eq!(h.labels(&pane), strings(&["A", "D"]));
}

#[gpui_kit::test]
fn activates_the_previous_tab_on_close(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx, &["A", "B", "C", "D", "E"]);
    let pane = h.active_pane();

    let b = h.tab("B").center();
    h.click(b, MouseButton::Left);
    let d = h.tab("D").center();
    h.click(d, MouseButton::Left);
    assert_eq!(h.active_label(&pane).as_deref(), Some("D"));

    // History, not a neighbour: B was active before D.
    h.keys("cmd-w");
    assert_eq!(h.active_label(&pane).as_deref(), Some("B"));
    // Then E, the one before B.
    h.keys("cmd-w");
    assert_eq!(h.active_label(&pane).as_deref(), Some("E"));
    assert_eq!(h.labels(&pane), strings(&["A", "C", "E"]));
}

#[gpui_kit::test]
fn right_click_menu_closes_relative_to_the_clicked_tab(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx, &["A", "B", "C", "D", "E"]);
    let pane = h.active_pane();

    // "Close Others" on C, which is not the active tab.
    let c = h.tab("C").center();
    h.click(c, MouseButton::Right);
    h.keys("down down enter");
    assert_eq!(h.labels(&pane), strings(&["C"]));
    assert!(h.pane_focused(&pane));

    // "Close" on an inactive tab keeps the active one.
    h.keys("cmd-n cmd-n");
    assert_eq!(h.labels(&pane), strings(&["C", "New", "New"]));
    let c = h.tab("C").center();
    h.click(c, MouseButton::Right);
    h.keys("down enter");
    assert_eq!(h.labels(&pane).len(), 2);
    assert_eq!(h.active_label(&pane).as_deref(), Some("New"));

    // "Split Right" clones the clicked item into a new pane.
    let tab = h.tab("New").center();
    h.click(tab, MouseButton::Right);
    // Close, Close Others, Close Left, Close All, Pin Tab, Split Right:
    // Close Right is disabled on the last tab.
    h.keys("down down down down down down enter");
    assert_eq!(h.panes().len(), 2);
    assert_eq!(h.root_split().unwrap().0, Axis::Horizontal);
}

#[gpui_kit::test]
fn context_menu_and_keyboard_close_actions(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx, &["A", "B", "C", "D", "E"]);
    let pane = h.active_pane();
    let c = h.tab("C").center();
    h.click(c, MouseButton::Left);

    h.keys("cmd-k e");
    assert_eq!(h.labels(&pane), strings(&["C", "D", "E"]));
    h.keys("cmd-k t");
    assert_eq!(h.labels(&pane), strings(&["C"]));
    h.keys("cmd-n cmd-n");
    assert_eq!(h.labels(&pane).len(), 3);
    h.keys("alt-cmd-t");
    assert_eq!(h.labels(&pane), strings(&["New"]));
    h.keys("cmd-n");
    h.keys("cmd-k w");
    assert!(h.labels(&pane).is_empty());
}

#[gpui_kit::test]
fn keyboard_moves_between_tabs_and_panes(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx, &["A", "B", "C"]);
    let first = h.active_pane();

    h.keys("ctrl-1");
    assert_eq!(h.active_label(&first).as_deref(), Some("A"));
    h.keys("cmd-{");
    assert_eq!(h.active_label(&first).as_deref(), Some("C"), "wraps around");
    h.keys("cmd-}");
    assert_eq!(h.active_label(&first).as_deref(), Some("A"));
    h.keys("ctrl-0");
    assert_eq!(h.active_label(&first).as_deref(), Some("C"));

    // cmd-k right clones the active item into a pane on the right.
    h.keys("cmd-k right");
    assert_eq!(h.panes().len(), 2);
    let second = h.active_pane();
    assert_ne!(second, first);
    assert_eq!(h.labels(&second), strings(&["C"]));
    assert!(h.pane_focused(&second));

    h.keys("cmd-k cmd-left");
    assert_eq!(h.active_pane(), first);
    assert!(h.pane_focused(&first));
    h.keys("cmd-2");
    assert_eq!(h.active_pane(), second);

    // Clicking a tab in the other pane focuses that pane.
    let a = h.tab("A").center();
    h.click(a, MouseButton::Left);
    assert_eq!(h.active_pane(), first);
    assert!(h.pane_focused(&first));
    assert!(!h.pane_focused(&second));
}

#[gpui_kit::test]
fn removes_a_split_pane_when_its_last_item_closes(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx, &["A", "B", "C"]);
    let first = h.active_pane();
    let content = h.content(&first);
    let from = h.tab("C").center();
    h.drag(from, point(content.right() - px(10.), content.center().y));
    assert_eq!(h.panes().len(), 2);
    let second = h.active_pane();

    h.keys("cmd-w");
    assert_eq!(h.panes(), vec![first.clone()]);
    assert!(h.root_split().is_none());
    assert_eq!(h.active_pane(), first);
    assert!(
        h.pane_focused(&first),
        "focus falls back to the remaining pane"
    );
    assert!(!h.panes().contains(&second));
}

#[gpui_kit::test]
fn cmd_b_toggles_the_dock_and_keeps_its_width(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx, &["A", "B"]);
    let pane = h.active_pane();
    assert!(!h.dock_open());

    // Opening focuses the panel.
    h.keys("cmd-b");
    assert!(h.dock_open());
    assert!(h.panel_focused());
    assert_eq!(h.dock_width(), Some(DEFAULT_PANEL_WIDTH));
    assert_eq!(h.bounds("left-dock".into()).size.width, DEFAULT_PANEL_WIDTH);

    // Drag the handle on its right edge.
    let handle = h.bounds("dock-resize-handle".into()).center();
    h.drag(handle, point(px(360.), handle.y));
    assert_eq!(h.dock_width(), Some(px(360.)));
    assert_eq!(h.bounds("left-dock".into()).size.width, px(360.));

    // Closing with the panel focused returns focus to the active pane.
    h.keys("cmd-b");
    assert!(!h.dock_open());
    assert!(h.pane_focused(&pane));

    // The width survives the toggle.
    h.keys("cmd-b");
    assert_eq!(h.bounds("left-dock".into()).size.width, px(360.));

    // Closing while the centre has focus leaves focus there.
    let a = h.tab("A").center();
    h.click(a, MouseButton::Left);
    assert!(h.pane_focused(&pane));
    h.keys("cmd-b");
    assert!(!h.dock_open());
    assert!(h.pane_focused(&pane));

    // A double-click on the handle restores the default width.
    h.keys("cmd-b");
    let handle = h.bounds("dock-resize-handle".into()).center();
    h.double_click(handle);
    assert_eq!(h.dock_width(), Some(DEFAULT_PANEL_WIDTH));
    assert_eq!(h.bounds("left-dock".into()).size.width, DEFAULT_PANEL_WIDTH);

    // Dragging far left stops at the handle's width, Zed's floor.
    let handle = h.bounds("dock-resize-handle".into()).center();
    h.drag(handle, point(px(1.), handle.y));
    assert_eq!(h.dock_width(), Some(forska_workspace::RESIZE_HANDLE_SIZE));

    // cmd-w with the panel focused closes the centre's active item.
    h.keys("cmd-b cmd-b");
    assert!(h.panel_focused());
    h.keys("cmd-w");
    assert_eq!(h.labels(&pane), strings(&["B"]));
    assert!(h.panel_focused());
}

#[gpui_kit::test]
fn cmd_shift_t_reopens_closed_tabs_most_recent_first(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx, &["A", "B", "C", "D", "E"]);
    let pane = h.active_pane();

    // Nothing has closed yet.
    h.keys("cmd-shift-t");
    assert_eq!(h.labels(&pane), strings(&["A", "B", "C", "D", "E"]));

    // B with its close button, D with a middle click and E, the active
    // tab, with cmd-w. Focus moves to C, the most recently active left.
    let b = h.tab("B").center();
    h.move_to(b, None);
    let close = h.bounds("tab-close-B".into()).center();
    h.click(close, MouseButton::Left);
    let d = h.tab("D").center();
    h.click(d, MouseButton::Middle);
    h.keys("cmd-w");
    assert_eq!(h.labels(&pane), strings(&["A", "C"]));
    assert_eq!(h.active_label(&pane).as_deref(), Some("C"));

    // Each reopens after the active tab, becomes active and has focus.
    for (label, labels) in [
        ("E", &["A", "C", "E"][..]),
        ("D", &["A", "C", "E", "D"]),
        ("B", &["A", "C", "E", "D", "B"]),
    ] {
        h.keys("cmd-shift-t");
        assert_eq!(h.labels(&pane), strings(labels));
        assert_eq!(h.active_label(&pane).as_deref(), Some(label));
        assert!(h.pane_focused(&pane), "{label} has focus");
    }

    // A reopened tab leaves the history: there is nothing more to reopen.
    h.keys("cmd-shift-t");
    assert_eq!(h.labels(&pane), strings(&["A", "C", "E", "D", "B"]));
}

#[gpui_kit::test]
fn each_pane_reopens_only_its_own_closed_tabs(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx, &["A", "B"]);
    let first = h.active_pane();
    // Split right: the new pane gets a copy of B and becomes active.
    h.keys("cmd-k right");
    let second = h.active_pane();
    assert_ne!(first, second);

    // Close B in the first pane.
    h.keys("cmd-k cmd-left");
    assert_eq!(h.active_pane(), first);
    h.keys("cmd-w");
    assert_eq!(h.labels(&first), strings(&["A"]));

    // The second pane has closed nothing, so there is nothing to reopen.
    h.keys("cmd-k cmd-right");
    assert_eq!(h.active_pane(), second);
    h.keys("cmd-shift-t");
    assert_eq!(h.labels(&second), strings(&["B"]));
    assert_eq!(h.labels(&first), strings(&["A"]));

    // The first pane gets B back.
    h.keys("cmd-k cmd-left");
    h.keys("cmd-shift-t");
    assert_eq!(h.labels(&first), strings(&["A", "B"]));
    assert_eq!(h.labels(&second), strings(&["B"]));

    // A pane's history goes with it: closing the second pane's last tab
    // removes the pane, and its closed tab can't be reopened elsewhere.
    h.keys("cmd-k cmd-right cmd-w");
    assert_eq!(h.panes(), vec![first.clone()]);
    h.keys("cmd-shift-t");
    assert_eq!(h.labels(&first), strings(&["A", "B"]));
}

#[gpui_kit::test]
fn double_click_on_the_dock_handle_resets_its_width(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx, &["A"]);
    h.keys("cmd-b");
    let handle = h.bounds("dock-resize-handle".into()).center();
    h.drag(handle, point(px(420.), handle.y));
    assert_eq!(h.dock_width(), Some(px(420.)));

    // A single click is not a reset.
    let handle = h.bounds("dock-resize-handle".into()).center();
    h.click(handle, MouseButton::Left);
    assert_eq!(h.dock_width(), Some(px(420.)));

    h.double_click(handle);
    assert_eq!(h.dock_width(), Some(DEFAULT_PANEL_WIDTH));
    assert_eq!(h.bounds("left-dock".into()).size.width, DEFAULT_PANEL_WIDTH);
    // The handle follows the edge back.
    let handle = h.bounds("dock-resize-handle".into());
    assert!(
        (handle.center().x - DEFAULT_PANEL_WIDTH).abs() <= px(1.),
        "{handle:?}"
    );

    // The default sticks across a close and reopen.
    h.keys("cmd-b cmd-b");
    assert_eq!(h.bounds("left-dock".into()).size.width, DEFAULT_PANEL_WIDTH);
}

#[gpui_kit::test]
fn cmd_b_moves_focus_like_zeds_toggle_left_dock(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx, &["A", "B"]);
    let first = h.active_pane();
    // Split, so the active pane is not the first one.
    h.keys("cmd-k right");
    let second = h.active_pane();
    assert_ne!(first, second);
    assert!(h.pane_focused(&second));

    // Opening focuses the panel.
    h.keys("cmd-b");
    assert!(h.dock_open());
    assert!(h.panel_focused());
    assert!(!h.pane_focused(&first) && !h.pane_focused(&second));

    // Closing with the panel focused focuses the active pane, not the first.
    h.keys("cmd-b");
    assert!(!h.dock_open());
    assert!(h.pane_focused(&second));
    assert!(!h.panel_focused());

    // Opening focuses the panel even when a pane had focus. Clicking into
    // the centre takes focus back, and closing then leaves it there.
    h.keys("cmd-b");
    assert!(h.panel_focused());
    let a = h.tab("A").center();
    h.click(a, MouseButton::Left);
    assert!(h.pane_focused(&first));
    h.keys("cmd-b");
    assert!(!h.dock_open());
    assert!(h.pane_focused(&first));
    assert_eq!(h.active_pane(), first);

    // From the open panel, cmd-k cmd-right returns to the last active pane.
    h.keys("cmd-b");
    assert!(h.panel_focused());
    h.keys("cmd-k cmd-right");
    assert!(h.dock_open(), "moving focus does not close the dock");
    assert!(h.pane_focused(&first));

    // ctrl-alt-w closes the dock only while it has focus, and returns focus
    // to the active pane.
    h.keys("ctrl-alt-w");
    assert!(h.dock_open());
    h.keys("cmd-k cmd-left");
    assert!(h.panel_focused());
    h.keys("ctrl-alt-w");
    assert!(!h.dock_open());
    assert!(h.pane_focused(&first));
}

#[gpui_kit::test]
fn drags_a_divider_to_resize_panes(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx, &["A", "B"]);
    let first = h.active_pane();
    let content = h.content(&first);
    let from = h.tab("B").center();
    h.drag(from, point(content.right() - px(10.), content.center().y));
    assert_eq!(h.root_flexes(), vec![1., 1.]);

    let left = h.content(&first);
    let divider = point(left.right(), left.center().y);
    h.drag(divider, point(divider.x - px(200.), divider.y));
    let flexes = h.root_flexes();
    let left_after = h.content(&first);
    assert!(
        (left_after.size.width - (left.size.width - px(200.))).abs() <= px(2.),
        "left pane {left:?} -> {left_after:?}"
    );
    assert!((flexes[0] + flexes[1] - 2.).abs() < 0.001 && flexes[0] < 1.);

    // Panes keep at least 80px.
    let divider = point(left_after.right(), left_after.center().y);
    h.drag(divider, point(px(0.), divider.y));
    assert_eq!(h.content(&first).size.width, px(80.));

    // A double-click restores equal shares.
    let left = h.content(&first);
    h.double_click(point(left.right(), left.center().y));
    assert_eq!(h.root_flexes(), vec![1., 1.]);
}

#[gpui_kit::test]
fn the_tab_bar_scrolls_the_active_tab_into_view(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx, &["A", "B", "C", "Untitled 4", "Untitled 5"]);
    let pane = h.active_pane();
    h.keys("cmd-b");
    let tab = h.tab("Untitled 5").center();
    h.click(tab, MouseButton::Left);
    for _ in 0..12 {
        h.keys("cmd-n");
        let buttons = h.bounds(format!("pane-{}-tab-bar-buttons", pane.entity_id()));
        let active = h.tab("New");
        assert!(
            active.right() <= buttons.left(),
            "{active:?} is under the buttons {buttons:?}"
        );
    }

    // Activating the first tab scrolls back.
    h.keys("ctrl-1");
    let first = h.tab("A");
    let content = h.content(&pane);
    assert!(first.left() >= content.left(), "{first:?} vs {content:?}");
}

#[gpui_kit::test]
fn the_split_button_menu_splits_the_pane(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx, &["A", "B"]);
    let pane = h.active_pane();
    // The menu takes focus from the pane before it is drawn; the button,
    // and the menu anchored to it, must stay.
    let button = h
        .bounds(format!("pane-{}-split-button", pane.entity_id()))
        .center();
    h.click(button, MouseButton::Left);
    h.keys("down enter");
    assert_eq!(h.panes().len(), 2);
    let (axis, panes) = h.root_split().unwrap();
    assert_eq!(axis, Axis::Horizontal);
    assert_eq!(panes, vec![strings(&["A", "B"]), strings(&["B"])]);
    let active = h.active_pane();
    assert!(h.pane_focused(&active));
}

#[gpui_kit::test]
fn linux_keymap_drives_the_same_actions(cx: &mut TestAppContext) {
    ctrl_and_alt_drive_the_same_actions(cx, Keymap::Linux);
}

#[gpui_kit::test]
fn windows_keymap_drives_the_same_actions(cx: &mut TestAppContext) {
    ctrl_and_alt_drive_the_same_actions(cx, Keymap::Windows);
}

/// Zed's Linux and Windows keymaps use ctrl and alt where macOS uses cmd.
fn ctrl_and_alt_drive_the_same_actions(cx: &mut TestAppContext, keymap: Keymap) {
    let mut h = Harness::with_keymap(cx, &["A", "B", "C"], keymap);
    let first = h.active_pane();

    // Inside a pane, alt-N picks a tab: "Pane" is deeper than "Workspace".
    h.keys("alt-2");
    assert_eq!(h.active_label(&first).as_deref(), Some("B"));
    h.keys("ctrl-pagedown");
    assert_eq!(h.active_label(&first).as_deref(), Some("C"));
    h.keys("ctrl-pagedown");
    assert_eq!(h.active_label(&first).as_deref(), Some("A"), "wraps around");
    h.keys("ctrl-pageup");
    assert_eq!(h.active_label(&first).as_deref(), Some("C"));
    h.keys("ctrl-tab");
    assert_eq!(h.active_label(&first).as_deref(), Some("A"));
    h.keys("alt-0");
    assert_eq!(h.active_label(&first).as_deref(), Some("C"));

    h.keys("ctrl-w");
    assert_eq!(h.labels(&first), strings(&["A", "B"]));
    // Closing C activated A, the tab active before it, and C reopens next to it.
    h.keys("ctrl-shift-t");
    assert_eq!(h.labels(&first), strings(&["A", "C", "B"]));
    assert_eq!(h.active_label(&first).as_deref(), Some("C"));

    h.keys("ctrl-k right");
    assert_eq!(h.panes().len(), 2);
    let second = h.active_pane();
    assert_eq!(h.labels(&second), strings(&["C"]));
    assert!(h.pane_focused(&second));
    h.keys("ctrl-k ctrl-left");
    assert_eq!(h.active_pane(), first);

    // From the dock, alt-N picks a pane.
    h.keys("ctrl-b");
    assert!(h.dock_open());
    assert!(h.panel_focused());
    h.keys("alt-2");
    assert_eq!(h.active_pane(), second);
    assert!(h.pane_focused(&second));
    h.keys("ctrl-b");
    assert!(!h.dock_open());
}

#[gpui_kit::test]
fn pins_and_unpins_from_the_menu_and_the_keyboard(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx, &["A", "B", "C", "D"]);
    let pane = h.active_pane();

    // "Pin Tab" on an inactive tab moves it to the front, and the active tab
    // stays active. Close, Close Others, Close Left, Close Right, Close All,
    // Pin Tab.
    h.menu("C", 6);
    assert_eq!(h.labels(&pane), strings(&["C", "A", "B", "D"]));
    assert_eq!(h.pinned(&pane), 1);
    assert_eq!(h.active_label(&pane).as_deref(), Some("D"));

    // A pinned tab shows a pin where the close button would be.
    let c = h.tab("C").center();
    h.move_to(c, None);
    assert!(h.drawn("tab-unpin-C".into()));
    assert!(!h.drawn("tab-close-C".into()));

    // cmd-k shift-enter pins the active tab after the pinned ones.
    h.keys("cmd-k shift-enter");
    assert_eq!(h.labels(&pane), strings(&["C", "D", "A", "B"]));
    assert_eq!(h.pinned(&pane), 2);
    assert_eq!(h.active_label(&pane).as_deref(), Some("D"));

    // The pin unpins: the tab moves to the start of the unpinned ones.
    let unpin = h.bounds("tab-unpin-C".into()).center();
    h.click(unpin, MouseButton::Left);
    assert_eq!(h.labels(&pane), strings(&["D", "C", "A", "B"]));
    assert_eq!(h.pinned(&pane), 1);
    assert_eq!(h.active_label(&pane).as_deref(), Some("D"));
    assert!(h.drawn("tab-close-C".into()));

    // So do the toggle and "Unpin Tab", fifth in the first tab's menu, as
    // Close Left is disabled there.
    h.keys("cmd-k shift-enter");
    assert_eq!(h.pinned(&pane), 0);
    h.keys("cmd-k shift-enter");
    assert_eq!(h.pinned(&pane), 1);
    h.menu("D", 5);
    assert_eq!(h.pinned(&pane), 0);
    assert_eq!(h.labels(&pane), strings(&["D", "C", "A", "B"]));

    // UnpinAllTabs, which Zed doesn't bind, keeps the order.
    h.menu("A", 6);
    h.menu("B", 5);
    assert_eq!(h.labels(&pane), strings(&["A", "B", "D", "C"]));
    assert_eq!(h.pinned(&pane), 2);
    h.cx.dispatch_action(UnpinAllTabs);
    h.draw();
    assert_eq!(h.labels(&pane), strings(&["A", "B", "D", "C"]));
    assert_eq!(h.pinned(&pane), 0);
}

#[gpui_kit::test]
fn closing_leaves_pinned_tabs_open(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx, &["A", "B", "C", "D", "E"]);
    let pane = h.active_pane();
    h.keys("ctrl-1 cmd-k shift-enter ctrl-2 cmd-k shift-enter");
    assert_eq!(h.pinned(&pane), 2);

    // Zed's `close_pinned: false`: a middle click, Close Left, Close Right,
    // Close Others and Close All leave pinned tabs open.
    let a = h.tab("A").center();
    h.click(a, MouseButton::Middle);
    assert_eq!(h.labels(&pane).len(), 5);
    let d = h.tab("D").center();
    h.click(d, MouseButton::Left);
    h.keys("cmd-k e");
    assert_eq!(h.labels(&pane), strings(&["A", "B", "D", "E"]));
    h.keys("ctrl-1 cmd-k t");
    assert_eq!(h.labels(&pane), strings(&["A", "B"]));
    h.keys("cmd-n cmd-n alt-cmd-t");
    assert_eq!(h.labels(&pane), strings(&["A", "B", "New"]));
    h.keys("cmd-n cmd-k w");
    assert_eq!(h.labels(&pane), strings(&["A", "B"]));

    // cmd-w on a pinned tab activates the first unpinned one instead, which
    // the next cmd-w closes.
    h.keys("cmd-n cmd-n ctrl-1 cmd-w");
    assert_eq!(h.labels(&pane), strings(&["A", "B", "New", "New"]));
    assert_eq!(h.cx.read(|cx| pane.read(cx).active_item_index()), 2);
    assert!(h.pane_focused(&pane));
    h.keys("cmd-w");
    assert_eq!(h.labels(&pane), strings(&["A", "B", "New"]));

    // The tab's own "Close" closes it, pinned or not, as in Zed.
    h.menu("B", 1);
    assert_eq!(h.labels(&pane), strings(&["A", "New"]));
    assert_eq!(h.pinned(&pane), 1);

    // Closing every item and pane keeps pinned tabs, and so their pane.
    h.keys("cmd-k cmd-w");
    assert_eq!(h.labels(&pane), strings(&["A"]));
    assert_eq!(h.panes(), vec![pane.clone()]);
}

#[gpui_kit::test]
fn cmd_w_on_a_pinned_tab_goes_to_an_unpinned_tab_in_another_pane(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx, &["A", "B"]);
    let first = h.active_pane();
    let content = h.content(&first);
    let from = h.tab("B").center();
    h.drag(from, point(content.right() - px(10.), content.center().y));
    let second = h.active_pane();
    assert_ne!(second, first);

    let a = h.tab("A").center();
    h.click(a, MouseButton::Left);
    h.keys("cmd-k shift-enter cmd-w");
    assert_eq!(h.labels(&first), strings(&["A"]));
    assert_eq!(h.active_pane(), second);
    assert!(h.pane_focused(&second));
}

#[gpui_kit::test]
fn drags_into_the_pinned_tabs_pin_and_out_unpin(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx, &["A", "B", "C", "D"]);
    let pane = h.active_pane();
    h.keys("ctrl-1 cmd-k shift-enter ctrl-2 cmd-k shift-enter");
    assert_eq!(h.pinned(&pane), 2);

    // Onto a pinned tab: pinned, in front of it.
    let (d, a) = (h.tab("D").center(), h.tab("A").center());
    h.drag(d, a);
    assert_eq!(h.labels(&pane), strings(&["D", "A", "B", "C"]));
    assert_eq!(h.pinned(&pane), 3);

    // A pinned tab onto an unpinned one: unpinned, after it.
    let (a, c) = (h.tab("A").center(), h.tab("C").center());
    h.drag(a, c);
    assert_eq!(h.labels(&pane), strings(&["D", "B", "C", "A"]));
    assert_eq!(h.pinned(&pane), 2);

    // Among the pinned tabs, a pinned tab stays pinned.
    let (d, b) = (h.tab("D").center(), h.tab("B").center());
    h.drag(d, b);
    assert_eq!(h.labels(&pane), strings(&["B", "D", "C", "A"]));
    assert_eq!(h.pinned(&pane), 2);

    // Onto the empty part of the tab bar: last, unpinned.
    let target = h.bounds(format!("pane-{}-tab-bar-drop-target", pane.entity_id()));
    let b = h.tab("B").center();
    h.drag(b, target.center());
    assert_eq!(h.labels(&pane), strings(&["D", "C", "A", "B"]));
    assert_eq!(h.pinned(&pane), 1);
}

#[gpui_kit::test]
fn pinned_tabs_move_between_panes_like_zeds(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx, &["A", "B", "C", "D"]);
    let first = h.active_pane();
    let content = h.content(&first);
    let from = h.tab("D").center();
    h.drag(from, point(content.right() - px(10.), content.center().y));
    let second = h.active_pane();
    let a = h.tab("A").center();
    h.click(a, MouseButton::Left);
    h.keys("cmd-k shift-enter ctrl-2 cmd-k shift-enter");
    assert_eq!(h.labels(&first), strings(&["A", "B", "C"]));
    assert_eq!(h.pinned(&first), 2);

    // A pinned tab dropped first in another pane stays pinned.
    let (a, d) = (h.tab("A").center(), h.tab("D").center());
    h.drag(a, d);
    assert_eq!(h.labels(&second), strings(&["A", "D"]));
    assert_eq!(h.pinned(&second), 1);
    assert_eq!(h.labels(&first), strings(&["B", "C"]));
    assert_eq!(h.pinned(&first), 1);

    // An unpinned tab dropped on a pinned tab there is pinned.
    let (c, a) = (h.tab("C").center(), h.tab("A").center());
    h.drag(c, a);
    assert_eq!(h.labels(&second), strings(&["C", "A", "D"]));
    assert_eq!(h.pinned(&second), 2);

    // A pinned tab dropped after another pane's pinned tabs is not.
    let target = h.bounds(format!("pane-{}-tab-bar-drop-target", second.entity_id()));
    let b = h.tab("B").center();
    h.drag(b, target.center());
    assert_eq!(h.panes(), vec![second.clone()]);
    assert_eq!(h.labels(&second), strings(&["C", "A", "D", "B"]));
    assert_eq!(h.pinned(&second), 2);

    // Dropped on an edge, a pinned tab is pinned in the new pane.
    let content = h.content(&second);
    let c = h.tab("C").center();
    h.drag(c, point(content.left() + px(10.), content.center().y));
    let third = h.active_pane();
    assert_eq!(h.labels(&third), strings(&["C"]));
    assert_eq!(h.pinned(&third), 1);
    assert_eq!(h.pinned(&second), 1);
}

#[gpui_kit::test]
fn the_tree_tab_never_closes(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A", "B", "C"]);
    let pane = h.active_pane();
    assert_eq!(h.labels(&pane), strings(&[TREE_TITLE, "A", "B", "C"]));
    assert_eq!(h.pinned(&pane), 1);
    assert_eq!(h.active_label(&pane).as_deref(), Some("C"));

    // Neither a close button nor a pin, hovered and active.
    let tree = h.tab(TREE_TITLE).center();
    h.click(tree, MouseButton::Left);
    assert_eq!(h.active_label(&pane).as_deref(), Some(TREE_TITLE));
    assert!(!h.drawn(format!("tab-close-{TREE_TITLE}")));
    assert!(!h.drawn(format!("tab-unpin-{TREE_TITLE}")));

    // cmd-w and a middle click do nothing.
    h.keys("cmd-w");
    h.click(tree, MouseButton::Middle);
    assert_eq!(h.labels(&pane), strings(&[TREE_TITLE, "A", "B", "C"]));
    assert_eq!(h.active_label(&pane).as_deref(), Some(TREE_TITLE));
    assert!(h.pane_focused(&pane));

    // Its menu's "Close", where the first down key lands, is disabled, and
    // the next is "Close Others".
    h.menu(TREE_TITLE, 1);
    assert_eq!(h.labels(&pane), strings(&[TREE_TITLE, "A", "B", "C"]));
    h.cx.simulate_keystrokes("escape");
    h.menu(TREE_TITLE, 2);
    assert_eq!(h.labels(&pane), strings(&[TREE_TITLE]));

    // Close All leaves it, and so does closing every item and pane.
    h.keys("cmd-n cmd-n cmd-k w");
    assert_eq!(h.labels(&pane), strings(&[TREE_TITLE]));
    h.keys("cmd-n cmd-k cmd-w");
    assert_eq!(h.labels(&pane), strings(&[TREE_TITLE]));
    assert_eq!(h.panes(), vec![pane.clone()]);

    // It can't be unpinned.
    h.keys("ctrl-1 cmd-k shift-enter");
    h.cx.dispatch_action(UnpinAllTabs);
    h.draw();
    assert_eq!(h.pinned(&pane), 1);
}

#[gpui_kit::test]
fn the_tree_tab_stays_first(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A", "B", "C"]);
    let pane = h.active_pane();

    // Pinned tabs go after it, and neither swaps with it.
    h.keys("cmd-k shift-enter");
    assert_eq!(h.labels(&pane), strings(&[TREE_TITLE, "C", "A", "B"]));
    assert_eq!(h.pinned(&pane), 2);
    h.keys("ctrl-shift-pageup");
    h.keys("ctrl-1 ctrl-shift-pagedown");
    assert_eq!(h.labels(&pane), strings(&[TREE_TITLE, "C", "A", "B"]));

    // It doesn't drag.
    let (tree, b) = (h.tab(TREE_TITLE).center(), h.tab("B").center());
    h.move_to(tree, None);
    h.press(tree, MouseButton::Left, 1);
    h.move_to(point(tree.x + px(40.), tree.y), Some(MouseButton::Left));
    h.move_to(b, Some(MouseButton::Left));
    assert!(!h.dragging());
    h.release(b, MouseButton::Left, 1);
    assert_eq!(h.labels(&pane), strings(&[TREE_TITLE, "C", "A", "B"]));

    // A tab dropped in front of it lands after it, pinned, as it was
    // dropped on a pinned tab.
    let (b, tree) = (h.tab("B").center(), h.tab(TREE_TITLE).center());
    h.drag(b, tree);
    assert_eq!(h.labels(&pane), strings(&[TREE_TITLE, "B", "C", "A"]));
    assert_eq!(h.pinned(&pane), 3);

    // So does one from another pane.
    let content = h.content(&pane);
    let a = h.tab("A").center();
    h.drag(a, point(content.right() - px(10.), content.center().y));
    assert_eq!(h.panes().len(), 2);
    let (a, tree) = (h.tab("A").center(), h.tab(TREE_TITLE).center());
    h.drag(a, tree);
    assert_eq!(h.panes(), vec![pane.clone()]);
    assert_eq!(h.labels(&pane), strings(&[TREE_TITLE, "A", "B", "C"]));
    assert_eq!(h.pinned(&pane), 4);
}

#[gpui_kit::test]
fn a_split_from_the_tree_tab_clones_it_pinned(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let first = h.active_pane();
    let tree = h.tab(TREE_TITLE).center();
    h.click(tree, MouseButton::Left);
    let original = h.tree();

    // cmd-k right clones it, as Zed clones the active item: the new pane
    // shows a pinned 🔬 tab, with its tab bar, on the same setup, focused.
    h.keys("cmd-k right");
    let (axis, panes) = h.root_split().expect("a split");
    assert_eq!(axis, Axis::Horizontal);
    assert_eq!(
        panes,
        vec![strings(&[TREE_TITLE, "A"]), strings(&[TREE_TITLE])]
    );
    let second = h.active_pane();
    assert_ne!(second, first);
    assert!(h.pane_focused(&second));
    assert_eq!(h.pinned(&second), 1);
    let clone = h.cx.read(|cx| {
        let item = second.read(cx).active_item().expect("the clone");
        assert!(!item.is_permanent(cx), "only the first 🔬 tab is permanent");
        item.to_any_view().downcast::<TreeItem>().expect("a 🔬 tab")
    });
    assert_ne!(clone, original);
    h.cx.read(|cx| {
        let (clone, original) = (clone.read(cx), original.read(cx));
        assert_eq!(clone.data_sources(), original.data_sources());
        assert_eq!(clone.ai_classifiers(), original.ai_classifiers());
    });
    // The rows are the project's: a row inserted on one page shows on both.
    original.update_in(&mut h.cx, |tree, _, cx| tree.insert_level_below(0, cx));
    h.cx.read(|cx| {
        assert_eq!(clone.read(cx).levels(cx).len(), 4);
        assert_eq!(clone.read(cx).levels(cx), original.read(cx).levels(cx));
    });
    original.update_in(&mut h.cx, |tree, _, cx| {
        let id = tree.levels(cx)[1].id;
        tree.remove_level(id, cx)
    });
    assert!(h.drawn(format!("pane-{}-split-button", second.entity_id())));

    // So does the split button's menu.
    h.click(tree, MouseButton::Left);
    let button = h
        .bounds(format!("pane-{}-split-button", first.entity_id()))
        .center();
    h.click(button, MouseButton::Left);
    h.keys("down enter");
    assert_eq!(h.panes().len(), 3);
    assert_eq!(h.labels(&first), strings(&[TREE_TITLE, "A"]));
    let third = h.active_pane();
    assert_eq!(h.labels(&third), strings(&[TREE_TITLE]));
    assert_eq!(h.pinned(&third), 1);
    assert!(h.pane_focused(&third));

    // Unlike the original, the clone unpins and closes, and its pane with
    // it.
    h.keys("cmd-k shift-enter");
    assert_eq!(h.pinned(&third), 0);
    h.keys("cmd-w");
    assert_eq!(h.panes().len(), 2);
    assert!(!h.panes().contains(&third));

    // Splitting to move it leaves it where it is and clones it too.
    h.click(tree, MouseButton::Left);
    h.cx.dispatch_action(SplitAndMoveRight);
    h.draw();
    assert_eq!(h.panes().len(), 3);
    assert_eq!(h.labels(&first), strings(&[TREE_TITLE, "A"]));
    let fourth = h.active_pane();
    assert_eq!(h.labels(&fourth), strings(&[TREE_TITLE]));
    assert_eq!(h.pinned(&fourth), 1);
}

#[gpui_kit::test]
fn the_tree_page_shows_an_add_box_on_each_level(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);

    // Three empty levels: data sources, AI Classifiers, AI analysis.
    let tree = h.tree();
    let levels: Vec<_> = h.cx.read(|cx| {
        let levels = tree.read(cx).levels(cx);
        levels
            .iter()
            .map(|level| (level.kind, level.inserted))
            .collect()
    });
    let kinds = [
        LevelKind::DataSources,
        LevelKind::AiClassifiers,
        LevelKind::AiAnalysis,
    ];
    assert_eq!(levels, kinds.map(|kind| (Some(kind), false)));
    assert_eq!(
        kinds.map(LevelKind::add_label),
        ["Add Data Source", "Add AI Classifier", "Add AI analysis"]
    );
    // Once a level has boxes, the plus-minus button right of them both
    // adds and takes away.
    assert_eq!(
        kinds.map(LevelKind::edit_label),
        [
            "Add or remove data sources",
            "Add or remove AI Classifiers",
            "Add or remove AI analyses"
        ]
    );

    // Its row holds the add box and, to its right, the level's description
    // in a narrow wrapping column. The two are centred together across the
    // page, a gap below the tab bar.
    let content = h.content(&pane);
    let row = h.bounds("tree-level-0".into());
    let add = h.bounds("tree-level-0-add".into());
    assert!(!h.drawn("tree-level-3".into()));
    assert_eq!(add.size, size(unzoomed(NODE_WIDTH), unzoomed(NODE_HEIGHT)));
    assert_eq!(row.top(), content.top() + unzoomed(LEVELS_TOP));

    // In it, the plus above the label, both centred.
    let icon = h.bounds("tree-level-0-add-icon".into());
    let label = h.bounds("tree-level-0-add-label".into());
    assert!(icon.bottom() <= label.top());
    assert!(add.top() < icon.top() && label.bottom() < add.bottom());
    for part in [icon, label] {
        assert!((part.center().x - add.center().x).abs() <= px(0.5));
    }
    assert!(icon.size.width >= px(28.), "a big plus: {icon:?}");

    // On every level: the description starts a gap right of the box and
    // wraps onto several lines; box and description are centred on each
    // other vertically, and together across the page. The rows are a level
    // gap apart, and their boxes line up.
    let mut above: Option<Bounds<Pixels>> = None;
    for ix in 0..3 {
        let row = h.bounds(format!("tree-level-{ix}"));
        let group = h.bounds(format!("tree-level-{ix}-content"));
        let next = h.bounds(format!("tree-level-{ix}-add"));
        let description = h.bounds(format!("tree-level-{ix}-description"));
        assert_eq!(next.size, add.size);
        assert_eq!(next.left(), add.left());
        assert_eq!(description.left(), next.right() + unzoomed(DESCRIPTION_GAP));
        assert_eq!(description.size.width, unzoomed(DESCRIPTION_WIDTH));
        if ix == 0 {
            // The data-sources text is long enough to wrap.
            assert!(
                description.size.height >= px(28.),
                "wrapped: {description:?}"
            );
        }
        assert!((description.center().y - next.center().y).abs() <= px(0.5));
        assert_eq!(
            (group.left(), group.right()),
            (next.left(), description.right())
        );
        assert!((group.center().x - content.center().x).abs() <= px(0.5));
        if let Some(above) = above {
            assert_eq!(row.top() - above.bottom(), unzoomed(LEVEL_GAP));
        }
        above = Some(row);
    }
}

#[gpui_kit::test]
fn a_description_that_doesnt_fit_beside_its_add_box_is_hidden(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let window = px(1200.);
    let chrome = window - h.bounds("tree-level-0".into()).size.width;
    // The narrowest page the add box, the gap and the description fit on,
    // clear of the column of controls at either end.
    let controls =
        unzoomed(ROW_CONTROLS_INSET) + unzoomed(ROW_CONTROL_SIZE) + unzoomed(ROW_CONTROL_GAP);
    let fits = unzoomed(NODE_WIDTH)
        + unzoomed(DESCRIPTION_GAP)
        + unzoomed(DESCRIPTION_WIDTH)
        + controls * 2.;
    assert!(description_fits(fits, UI_FONT_SIZE));
    assert!(!description_fits(fits - px(1.), UI_FONT_SIZE));
    let resize = |h: &mut Harness, page: Pixels| {
        h.cx.simulate_resize(size(page + chrome, px(800.)));
        h.draw();
        assert_eq!(h.bounds("tree-level-0".into()).size.width, page);
    };

    // Just wide enough: each description shows, ending a control gap short
    // of its row's "…" button.
    resize(&mut h, fits);
    for ix in 0..3 {
        let description = h.bounds(format!("tree-level-{ix}-description"));
        let actions = h.bounds(format!("tree-level-{ix}-actions"));
        assert!(
            (actions.left() - description.right() - unzoomed(ROW_CONTROL_GAP)).abs() <= px(0.5),
            "{description:?} {actions:?}"
        );
    }

    // A pixel narrower, none does, and each add box is centred alone on
    // its row, which keeps a box's height.
    resize(&mut h, fits - px(1.));
    for ix in 0..3 {
        assert!(!h.drawn(format!("tree-level-{ix}-description")));
        let row = h.bounds(format!("tree-level-{ix}"));
        let add = h.bounds(format!("tree-level-{ix}-add"));
        assert!((add.center().x - row.center().x).abs() <= px(0.5));
        assert_eq!(row.size.height, unzoomed(NODE_HEIGHT));
    }

    // Nor while editing rows, where its place would otherwise be kept.
    let button = h.bounds("tree-edit-rows".into()).center();
    h.click(button, MouseButton::Left);
    let row = h.bounds("tree-level-0".into());
    let add = h.bounds("tree-level-0-add".into());
    assert!((add.center().x - row.center().x).abs() <= px(0.5));
    h.click(button, MouseButton::Left);

    // Wider again, they are back.
    resize(&mut h, fits + px(100.));
    for ix in 0..3 {
        assert!(h.drawn(format!("tree-level-{ix}-description")));
    }
}

#[gpui_kit::test]
fn each_add_box_emits_its_level_event(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let (events, _subscription) = h.tree_events();
    for ix in [2, 0, 1] {
        // Each click opens a page, so go back to the 🔬 tab first.
        h.click(tab, MouseButton::Left);
        let add = h.bounds(format!("tree-level-{ix}-add")).center();
        h.click(add, MouseButton::Left);
    }
    assert_eq!(
        *events.borrow(),
        [
            TreeEvent::AddAiAnalysis,
            TreeEvent::AddDataSource,
            TreeEvent::AddAiClassifier,
        ]
    );
}

#[gpui_kit::test]
fn each_add_box_opens_its_page_or_shows_the_open_one(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A", "B"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let (events, _subscription) = h.tree_events();

    // A click emits the level's event and opens its page, titled as the
    // box without "Add", after the active tab. The page is active and
    // focused; it has no content.
    let add = h.bounds("tree-level-0-add".into()).center();
    h.click(add, MouseButton::Left);
    assert_eq!(*events.borrow(), [TreeEvent::AddDataSource]);
    assert_eq!(
        h.labels(&pane),
        strings(&[TREE_TITLE, "Data Source", "A", "B"])
    );
    assert_eq!(h.active_label(&pane).as_deref(), Some("Data Source"));
    assert_eq!(h.panes(), vec![pane.clone()]);
    assert!(h.pane_focused(&pane));

    // Each box opens its own page.
    for (ix, title) in [(1, "AI Classifier"), (2, "AI analysis")] {
        h.click(tab, MouseButton::Left);
        let add = h.bounds(format!("tree-level-{ix}-add")).center();
        h.click(add, MouseButton::Left);
        assert_eq!(h.active_label(&pane).as_deref(), Some(title));
    }
    assert_eq!(
        h.labels(&pane),
        strings(&[
            TREE_TITLE,
            "AI analysis",
            "AI Classifier",
            "Data Source",
            "A",
            "B"
        ])
    );

    // A box whose page is open shows it rather than opening another.
    h.click(tab, MouseButton::Left);
    h.click(add, MouseButton::Left);
    assert_eq!(h.labels(&pane).len(), 6);
    assert_eq!(h.active_label(&pane).as_deref(), Some("Data Source"));
    assert!(h.pane_focused(&pane));

    // Focused, the box takes enter and space too. A press on it focuses it
    // without a click when the mouse comes up elsewhere.
    h.keys("cmd-w");
    h.click(tab, MouseButton::Left);
    let content = h.content(&pane);
    let elsewhere = point(content.center().x, content.bottom() - px(40.));
    h.press(add, MouseButton::Left, 1);
    h.release(elsewhere, MouseButton::Left, 1);
    assert_eq!(h.active_label(&pane).as_deref(), Some(TREE_TITLE));
    h.tap("enter");
    assert_eq!(h.active_label(&pane).as_deref(), Some("Data Source"));
    assert_eq!(h.labels(&pane).len(), 6);
    assert_eq!(events.borrow().len(), 5);
}

#[gpui_kit::test]
fn an_add_box_shows_its_page_in_the_pane_that_has_it(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let first = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let add = h.bounds("tree-level-1-add".into()).center();
    h.click(add, MouseButton::Left);
    assert_eq!(h.active_label(&first).as_deref(), Some("AI Classifier"));

    // Move the page to a pane of its own, then go back to the 🔬 tab.
    h.cx.dispatch_action(SplitAndMoveRight);
    h.draw();
    let second = h.active_pane();
    assert_ne!(second, first);
    assert_eq!(h.labels(&second), strings(&["AI Classifier"]));
    h.click(tab, MouseButton::Left);
    assert!(h.pane_focused(&first));

    // The box shows the page there, focusing that pane, and opens no other.
    let add = h.bounds("tree-level-1-add".into()).center();
    h.click(add, MouseButton::Left);
    assert_eq!(h.labels(&first), strings(&[TREE_TITLE, "A"]));
    assert_eq!(h.active_pane(), second);
    assert!(h.pane_focused(&second));
}

#[gpui_kit::test]
fn pinned_tabs_stay_put_while_the_others_scroll(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A", "B", "C", "Untitled 4", "Untitled 5"]);
    let pane = h.active_pane();
    h.keys("ctrl-2 cmd-k shift-enter ctrl-0");
    assert_eq!(h.pinned(&pane), 2);
    let content = h.content(&pane);
    for _ in 0..12 {
        h.keys("cmd-n");
    }
    let buttons = h.bounds(format!("pane-{}-tab-bar-buttons", pane.entity_id()));
    let active = h.tab("New");
    assert!(
        active.right() <= buttons.left(),
        "{active:?} vs {buttons:?}"
    );
    let (tree, a, b) = (h.tab(TREE_TITLE), h.tab("A"), h.tab("B"));
    assert_eq!(tree.left(), content.left());
    assert_eq!(a.left(), tree.right());
    assert!(b.right() <= a.right(), "B scrolled under the pinned tabs");
}

#[gpui_kit::test]
fn the_view_menu_toggles_the_left_dock(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx, &["A"]);
    let menus = h.cx.update(|_, cx| {
        cx.set_menus(app_menus());
        cx.get_menus().expect("the test platform keeps its menus")
    });
    let names: Vec<_> = menus.iter().map(|menu| menu.name.to_string()).collect();
    assert_eq!(names, ["forska.ai", "File", "View"]);
    assert_eq!(APP_NAME, "forska.ai");

    // Zed's zoom items first, then a separator and Zed's label, and nothing
    // else in View for now.
    let action = match menus[2].items.as_slice() {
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

    // As Zed's: a Settings submenu, then Quit, named for the app.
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
                ] => {
                    assert_eq!(
                        (open.as_str(), open_project.as_str()),
                        ("Open Settings", "Open Project Settings")
                    );
                    assert!(settings.partial_eq(&OpenSettings));
                    assert!(project.partial_eq(&OpenProjectSettings));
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

    // Project Settings has an AI suggestions section and, under it, a
    // Default AI Classifier model section and a Default AI analysis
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
            "Default AI analysis model"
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

#[gpui_kit::test]
fn the_sources_that_are_on_fill_the_data_sources_level(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let empty = h.bounds("tree-level-0".into());

    // Two sources on, the later listed first: a box each, in the list's
    // order, in place of the add box and the description.
    h.switch_on(&[3, 0]);
    assert_eq!(
        h.sources_on(),
        ["Europe PMC preprints", "cov | GPT 5.5 xhigh | 3"]
    );
    assert!(!h.drawn("tree-level-0-add".into()));
    assert!(!h.drawn("tree-level-0-description".into()));
    assert!(!h.drawn("tree-level-0-node-2".into()));
    let row = h.bounds("tree-level-0".into());
    let group = h.bounds("tree-level-0-content".into());
    let plus = h.bounds("tree-level-0-add-button".into());
    let first = h.bounds("tree-level-0-node-0".into());
    let second = h.bounds("tree-level-0-node-1".into());
    assert_eq!(row.top(), empty.top());

    // The boxes are the add box's size, a gap apart, left of a small plus
    // button; all three centred on each other vertically, and together
    // across the page.
    assert_eq!(
        plus.size,
        size(unzoomed(ADD_BUTTON_SIZE), unzoomed(ADD_BUTTON_SIZE))
    );
    for node in [first, second] {
        assert_eq!(node.size, size(unzoomed(NODE_WIDTH), unzoomed(NODE_HEIGHT)));
        assert!((node.center().y - plus.center().y).abs() <= px(0.5));
    }
    assert_eq!(second.left(), first.right() + unzoomed(CHOSEN_GAP));
    assert_eq!(plus.left(), second.right() + unzoomed(CHOSEN_GAP));
    assert_eq!((group.left(), group.right()), (first.left(), plus.right()));
    let content = h.content(&pane);
    assert!((group.center().x - content.center().x).abs() <= px(0.5));

    // They span what the next level's add box and description do, so the
    // first box lines up with the add box below, and the plus ends where
    // the description does.
    let add = h.bounds("tree-level-1-add".into());
    let description = h.bounds("tree-level-1-description".into());
    assert_eq!(first.left(), add.left());
    assert_eq!(plus.right(), description.right());

    // A box's name sits inside it; its remove button is centred on its top
    // right corner.
    let label = h.bounds("tree-level-0-node-0-label".into());
    assert!(first.left() < label.left() && label.right() < first.right());
    assert!((label.center().y - first.center().y).abs() <= px(0.5));
    let remove = h.bounds("tree-level-0-node-0-remove".into());
    assert_eq!(
        remove.size,
        size(unzoomed(REMOVE_BUTTON_SIZE), unzoomed(REMOVE_BUTTON_SIZE))
    );
    assert_eq!(remove.center(), point(first.right(), first.top()));

    // The other levels keep their add boxes, a level gap below.
    let next = h.bounds("tree-level-1".into());
    assert_eq!(next.top(), row.bottom() + unzoomed(LEVEL_GAP));
    assert!(h.drawn("tree-level-1-add".into()));
    assert!(h.drawn("tree-level-1-description".into()));
}

#[gpui_kit::test]
fn boxes_that_dont_fit_stack_under_the_last_that_does(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let sources = h.data_sources();
    let total = h.cx.read(|cx| sources.read(cx).sources().len());
    let all: Vec<usize> = (0..total).collect();

    // All on: the boxes stay on one line with the plus, inside the row's
    // padding, as many as fit before the plus; one more wouldn't.
    h.switch_on(&all);
    let row = h.bounds("tree-level-0".into());
    let line = row.size.width - unzoomed(NODE_GAP) * 2.;
    let shown = boxes_shown(total, line, UI_FONT_SIZE);
    assert!(1 < shown && shown < total, "{shown} of {total} shown");
    let boxes: Vec<_> = (0..shown)
        .map(|n| h.bounds(format!("tree-level-0-node-{n}")))
        .collect();
    assert!(!h.drawn(format!("tree-level-0-node-{shown}")));
    let plus = h.bounds("tree-level-0-add-button".into());
    let last = boxes[shown - 1];
    for node in &boxes {
        assert_eq!(node.top(), boxes[0].top());
    }
    assert!((plus.center().y - last.center().y).abs() <= px(0.5));
    assert_eq!(plus.left(), last.right() + unzoomed(CHOSEN_GAP));
    assert!(row.left() + unzoomed(NODE_GAP) <= boxes[0].left());
    assert!(plus.right() <= row.right() - unzoomed(NODE_GAP));
    assert!(plus.right() - boxes[0].left() + unzoomed(NODE_WIDTH) + unzoomed(CHOSEN_GAP) > line);

    // The rest stack under the last box: one outline, a little narrower,
    // showing below it. Under its name it says how many more there are.
    let stack = h.bounds(format!("tree-level-0-node-{}-stack", shown - 1));
    assert_eq!(
        (stack.left(), stack.right()),
        (
            last.left() + unzoomed(STACK_INSET),
            last.right() - unzoomed(STACK_INSET)
        )
    );
    assert_eq!(
        (stack.top(), stack.bottom()),
        (
            last.top() + unzoomed(STACK_OFFSET),
            last.bottom() + unzoomed(STACK_OFFSET)
        )
    );
    let label = h.bounds(format!("tree-level-0-node-{}-label", shown - 1));
    let more = h.bounds(format!("tree-level-0-node-{}-more", shown - 1));
    assert!(label.bottom() <= more.top() && more.bottom() < last.bottom());
    assert!(last.left() < more.left() && more.right() < last.right());
    for n in 0..shown - 1 {
        assert!(!h.drawn(format!("tree-level-0-node-{n}-stack")));
        assert!(!h.drawn(format!("tree-level-0-node-{n}-more")));
    }
    assert_eq!(
        LevelKind::DataSources.more_label(2),
        "…and 2 additional data sources"
    );
    assert_eq!(
        LevelKind::AiClassifiers.more_label(1),
        "…and 1 additional classifier"
    );
    assert_eq!(
        LevelKind::AiClassifiers.more_label(3),
        "…and 3 additional classifiers"
    );

    // The row keeps a box's height, the stack showing into the gap below.
    assert_eq!(row.size.height, unzoomed(NODE_HEIGHT));
    assert_eq!(
        h.bounds("tree-level-1".into()).top(),
        row.bottom() + unzoomed(LEVEL_GAP)
    );

    // With all but one more off, the last box stands for that one; with
    // that one off too, they all fit and nothing stacks.
    h.switch_on(&all[shown + 1..]);
    assert_eq!(h.sources_on().len(), shown + 1);
    assert!(h.drawn(format!("tree-level-0-node-{}-stack", shown - 1)));
    assert!(!h.drawn(format!("tree-level-0-node-{shown}")));
    h.switch_on(&all[shown..shown + 1]);
    assert!(h.drawn(format!("tree-level-0-node-{}", shown - 1)));
    assert!(!h.drawn(format!("tree-level-0-node-{}-stack", shown - 1)));
    assert!(!h.drawn(format!("tree-level-0-node-{}-more", shown - 1)));

    // A narrower window shows fewer, down to one box and the plus, which
    // never wraps under it.
    h.switch_on(&all[shown..]);
    for width in [px(900.), px(560.)] {
        h.cx.simulate_resize(size(width, px(800.)));
        h.draw();
        let row = h.bounds("tree-level-0".into());
        let fewer = boxes_shown(
            total,
            row.size.width - unzoomed(NODE_GAP) * 2.,
            UI_FONT_SIZE,
        );
        assert!(fewer < shown, "{fewer} of {total} at {width:?}");
        assert!(h.drawn(format!("tree-level-0-node-{}-stack", fewer - 1)));
        assert!(!h.drawn(format!("tree-level-0-node-{fewer}")));
        let last = h.bounds(format!("tree-level-0-node-{}", fewer - 1));
        let plus = h.bounds("tree-level-0-add-button".into());
        assert_eq!(plus.left(), last.right() + unzoomed(CHOSEN_GAP));
        assert!((plus.center().y - last.center().y).abs() <= px(0.5));
    }
    assert_eq!(boxes_shown(total, px(100.), UI_FONT_SIZE), 1);
}

#[gpui_kit::test]
fn a_long_source_name_wraps_onto_at_most_three_lines(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);

    // A short name, "cov 6", beside one far too long for its box.
    let sources = h.data_sources();
    let long = DataSource {
        name: Some(
            "Long-term outcomes after paediatric cardiac surgery: a systematic review of \
             cohort studies, randomised trials and registry data from 1990 to today"
                .into(),
        ),
        route: "covidence:long-term-outcomes".into(),
        date_range: None,
    };
    h.cx.update(|_, cx| sources.update(cx, |sources, cx| sources.add(long, cx)));
    let total = h.cx.read(|cx| sources.read(cx).sources().len());
    h.switch_on(&[7, total - 1]);
    assert_eq!(h.sources_on()[0], "cov 6");
    let line = h.bounds("tree-level-0-node-0-label".into()).size.height;

    // The long one stops at three lines, inside its box, and stays centred.
    let node = h.bounds("tree-level-0-node-1".into());
    let label = h.bounds("tree-level-0-node-1-label".into());
    assert_eq!(label.size.height, line * NODE_NAME_LINES as f32);
    assert!(node.top() < label.top() && label.bottom() < node.bottom());
    assert!(node.left() < label.left() && label.right() < node.right());
    assert!((label.center().y - node.center().y).abs() <= px(0.5));
}

#[gpui_kit::test]
fn a_source_box_remove_button_switches_the_source_off(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);

    // Switch the two Europe PMC sources on on the Data Source page, and go
    // back to the 🔬 tab.
    let add = h.bounds("tree-level-0-add".into()).center();
    h.click(add, MouseButton::Left);
    for ix in [0, 1] {
        let row = h.bounds(format!("data-source-{ix}")).center();
        h.click(row, MouseButton::Left);
    }
    h.click(tab, MouseButton::Left);
    assert_eq!(h.active_label(&pane).as_deref(), Some(TREE_TITLE));
    assert!(h.drawn("tree-level-0-node-1".into()));

    // The first box's remove button switches its source off: the box goes,
    // and the second takes its place.
    let first = h.bounds("tree-level-0-node-0".into());
    h.move_to(first.center(), None);
    let remove = h.bounds("tree-level-0-node-0-remove".into()).center();
    h.click(remove, MouseButton::Left);
    assert_eq!(h.sources_on(), ["Europe PMC PubMed Mirror"]);
    assert!(!h.drawn("tree-level-0-node-1".into()));
    assert_eq!(h.bounds("tree-level-0-node-0".into()).size, first.size);

    // The plus button shows the Data Source page, where the source is off.
    let (events, _subscription) = h.tree_events();
    let plus = h.bounds("tree-level-0-add-button".into()).center();
    h.click(plus, MouseButton::Left);
    assert_eq!(*events.borrow(), [TreeEvent::AddDataSource]);
    assert_eq!(h.active_label(&pane).as_deref(), Some("Data Source"));
    assert_eq!(h.labels(&pane), strings(&[TREE_TITLE, "Data Source", "A"]));
    let off = h.bounds("data-source-0-thumb".into());
    let on = h.bounds("data-source-1-thumb".into());
    assert!(off.left() < on.left(), "off, then on: {off:?}, {on:?}");

    // Removing the last box brings back the add box and the description.
    h.click(tab, MouseButton::Left);
    let remove = h.bounds("tree-level-0-node-0-remove".into()).center();
    h.click(remove, MouseButton::Left);
    assert!(h.sources_on().is_empty());
    assert!(h.drawn("tree-level-0-add".into()));
    assert!(h.drawn("tree-level-0-description".into()));
    assert!(!h.drawn("tree-level-0-add-button".into()));
    assert!(!h.drawn("tree-level-0-node-0".into()));
}

#[gpui_kit::test]
fn the_included_prompts_fill_the_ai_classifiers_level(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let classifier_row = h.classifiers_row();
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let empty = h.bounds("tree-level-1".into());

    // Two prompts included, a prompt for systematic reviews first: a box each,
    // in the page's order, existing prompts first, in place of the add box
    // and the description. A box is named by the prompt's heading, or
    // without one by its text's first line.
    let classifiers = h.ai_classifiers();
    let (existing, covidence, untitled) = h.cx.read(|cx| {
        let classifiers = classifiers.read(cx);
        let groups = classifiers.groups();
        let untitled = classifiers
            .prompts()
            .iter()
            .find(|prompt| prompt.heading.is_none())
            .map(|prompt| prompt.title().to_string());
        (groups[0].1[0].0, groups[1].1[0].0, untitled)
    });
    assert_eq!(untitled.as_deref(), Some("Screen for relevance"));
    h.include_prompts(&[covidence, existing]);
    let names = h.cx.read(|cx| {
        let classifiers = classifiers.read(cx);
        let prompts = classifiers.prompts();
        let names: Vec<_> = classifiers
            .included_prompts(classifier_row)
            .map(|prompt| prompt.title().to_string())
            .collect();
        assert_eq!(
            names,
            [prompts[existing].title(), prompts[covidence].title()]
        );
        names
    });
    assert_eq!(names[0], "Study Design Criteria");
    assert!(!h.drawn("tree-level-1-add".into()));
    assert!(!h.drawn("tree-level-1-description".into()));
    assert!(!h.drawn("tree-level-1-node-2".into()));
    assert_eq!(h.bounds("tree-level-1".into()).top(), empty.top());

    // Laid out as the data sources' boxes are: the add box's size, and with
    // two, the first lines up with the add box below and the plus ends
    // where its description does. The data-sources level keeps its add box.
    let first = h.bounds("tree-level-1-node-0".into());
    let second = h.bounds("tree-level-1-node-1".into());
    let plus = h.bounds("tree-level-1-add-button".into());
    assert_eq!(
        first.size,
        size(unzoomed(NODE_WIDTH), unzoomed(NODE_HEIGHT))
    );
    assert_eq!(second.left(), first.right() + unzoomed(CHOSEN_GAP));
    assert_eq!(plus.left(), second.right() + unzoomed(CHOSEN_GAP));
    let add = h.bounds("tree-level-2-add".into());
    let description = h.bounds("tree-level-2-description".into());
    assert_eq!(first.left(), add.left());
    assert_eq!(plus.right(), description.right());
    assert!(h.drawn("tree-level-0-add".into()));

    // The plus button shows the AI Classifier page.
    let plus = plus.center();
    h.click(plus, MouseButton::Left);
    assert_eq!(h.active_label(&pane).as_deref(), Some("AI Classifier"));
    assert_eq!(
        h.labels(&pane),
        strings(&[TREE_TITLE, "AI Classifier", "A"])
    );

    // A box's remove button leaves its prompt out on the page too; the last
    // one's brings back the add box and the description.
    h.click(tab, MouseButton::Left);
    h.move_to(first.center(), None);
    let remove = h.bounds("tree-level-1-node-0-remove".into()).center();
    h.click(remove, MouseButton::Left);
    let id = |ix: usize, h: &mut Harness| {
        h.cx.read(|cx| classifiers.read(cx).prompts()[ix].id.clone())
    };
    let (existing_id, covidence_id) = (id(existing, &mut h), id(covidence, &mut h));
    assert!(!h.cx.read(|cx| {
        classifiers
            .read(cx)
            .is_included(classifier_row, &existing_id)
    }));
    assert!(h.cx.read(|cx| {
        classifiers
            .read(cx)
            .is_included(classifier_row, &covidence_id)
    }));
    assert!(!h.drawn("tree-level-1-node-1".into()));
    let remove = h.bounds("tree-level-1-node-0-remove".into()).center();
    h.click(remove, MouseButton::Left);
    assert_eq!(
        h.cx.read(|cx| classifiers.read(cx).included_count(classifier_row)),
        0
    );
    assert!(h.drawn("tree-level-1-add".into()));
    assert!(h.drawn("tree-level-1-description".into()));
    assert!(!h.drawn("tree-level-1-add-button".into()));
}

#[gpui_kit::test]
fn arrows_run_from_each_source_to_each_filter(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let edges = |h: &mut Harness| {
        let tree = h.tree();
        h.cx.read(|cx| tree.read(cx).edges())
    };
    // Each arrow runs from the middle of its source box's bottom, or of its
    // stack's, to the middle of its classifier box's top.
    let check = |h: &mut Harness, pairs: &[(usize, usize)]| {
        let edges = edges(h);
        let drawn: Vec<_> = edges
            .iter()
            .map(|edge| (edge.from_box, edge.to_box))
            .collect();
        assert_eq!(drawn, pairs);
        for edge in edges {
            assert_eq!(edge.row, 0);
            let source = h.bounds(format!("tree-level-0-node-{}", edge.from_box));
            let classifier = h.bounds(format!("tree-level-1-node-{}", edge.to_box));
            let bottom = if h.drawn(format!("tree-level-0-node-{}-stack", edge.from_box)) {
                source.bottom() + unzoomed(STACK_OFFSET)
            } else {
                source.bottom()
            };
            assert_eq!(edge.from, point(source.center().x, bottom));
            assert_eq!(edge.to, point(classifier.center().x, classifier.top()));
        }
    };

    // Sources with no classifier have nowhere to go.
    h.switch_on(&[0, 2, 3]);
    check(&mut h, &[]);

    // Three sources and two classifiers: each source to both classifiers, by
    // source, then by classifier.
    let classifiers = h.ai_classifiers();
    let existing: Vec<usize> = h.cx.read(|cx| {
        let classifiers = classifiers.read(cx);
        classifiers.groups()[0]
            .1
            .iter()
            .map(|(ix, _)| *ix)
            .collect()
    });
    h.include_prompts(&existing[..2]);
    check(&mut h, &[(0, 0), (0, 1), (1, 0), (1, 1), (2, 0), (2, 1)]);

    // One classifier: each source to it.
    h.include_prompts(&existing[1..2]);
    check(&mut h, &[(0, 0), (1, 0), (2, 0)]);

    // One source and three classifiers: it goes to all three.
    h.include_prompts(&existing[1..3]);
    h.switch_on(&[2, 3]);
    check(&mut h, &[(0, 0), (0, 1), (0, 2)]);

    // No classifiers left, no arrows.
    h.include_prompts(&existing[..3]);
    check(&mut h, &[]);

    // All sources on and one classifier: an arrow from each box shown, the last
    // leaving from the bottom of the stack it stands for.
    h.include_prompts(&existing[..1]);
    let sources = h.data_sources();
    let total = h.cx.read(|cx| sources.read(cx).sources().len());
    let off: Vec<usize> = (1..total).collect();
    h.switch_on(&off);
    assert_eq!(h.sources_on().len(), total);
    let shown = boxes_shown(
        total,
        h.bounds("tree-level-0".into()).size.width - unzoomed(NODE_GAP) * 2.,
        UI_FONT_SIZE,
    );
    assert!(shown < total);
    assert!(h.drawn(format!("tree-level-0-node-{}-stack", shown - 1)));
    let pairs: Vec<_> = (0..shown).map(|source| (source, 0)).collect();
    check(&mut h, &pairs);

    // Arrows run from one row to the next only: none across a row inserted
    // between the sources and the classifiers, back once it is removed.
    let actions = h.bounds("tree-level-0-actions".into()).center();
    h.click(actions, MouseButton::Left);
    h.keys("down down enter");
    check(&mut h, &[]);
    let edit = h.bounds("tree-edit-rows".into()).center();
    h.click(edit, MouseButton::Left);
    let remove = h.bounds("tree-level-1-remove-row".into()).center();
    h.click(remove, MouseButton::Left);
    h.click(edit, MouseButton::Left);
    check(&mut h, &pairs);
}

#[gpui_kit::test]
fn arrows_run_from_each_row_with_boxes_to_the_next(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let tree = h.tree();
    let classifiers = h.ai_classifiers();
    let existing: Vec<usize> = h.cx.read(|cx| {
        let classifiers = classifiers.read(cx);
        classifiers.groups()[0]
            .1
            .iter()
            .map(|(ix, _)| *ix)
            .collect()
    });
    // Each arrow runs from the middle of a box's bottom to the middle of the
    // top of a box on the row under it.
    let check = |h: &mut Harness, arrows: &[(usize, usize, usize)]| {
        let edges = h.cx.read(|cx| tree.read(cx).edges());
        let drawn: Vec<_> = edges
            .iter()
            .map(|edge| (edge.row, edge.from_box, edge.to_box))
            .collect();
        assert_eq!(drawn, arrows);
        for edge in edges {
            let row = edge.row;
            let from = h.bounds(format!("tree-level-{row}-node-{}", edge.from_box));
            let to = h.bounds(format!("tree-level-{}-node-{}", row + 1, edge.to_box));
            assert_eq!(edge.from, point(from.center().x, from.bottom()));
            assert_eq!(edge.to, point(to.center().x, to.top()));
        }
    };
    // A row inserted at `ix`, made an AI Classifier that includes the prompt at
    // `prompt`.
    let classifier_row = |h: &mut Harness, ix: usize, prompt: usize| {
        tree.update_in(&mut h.cx, |tree, _, cx| {
            tree.insert_level_below(ix - 1, cx);
            let id = tree.levels(cx)[ix].id;
            tree.set_level_kind(id, LevelKind::AiClassifiers, cx);
            id
        });
        let id = h.cx.read(|cx| tree.read(cx).levels(cx)[ix].id);
        h.cx.update(|_, cx| {
            classifiers.update(cx, |classifiers, cx| {
                let prompt = classifiers.prompts()[prompt].id.clone();
                classifiers.include(id, &prompt, cx)
            })
        });
        h.draw();
        id
    };

    // Two sources and two classifiers: each source to both classifiers.
    h.switch_on(&[0, 2]);
    h.include_prompts(&existing[..2]);
    check(&mut h, &[(0, 0, 0), (0, 0, 1), (0, 1, 0), (0, 1, 1)]);

    // A second AI Classifier row under the first, with one prompt: each of the
    // first row's classifiers to it too.
    let second = classifier_row(&mut h, 2, existing[2]);
    check(
        &mut h,
        &[
            (0, 0, 0),
            (0, 0, 1),
            (0, 1, 0),
            (0, 1, 1),
            (1, 0, 0),
            (1, 1, 0),
        ],
    );

    // A third, with one prompt, between the sources and the first: the
    // sources run to it, and it to the first.
    classifier_row(&mut h, 1, existing[3]);
    check(
        &mut h,
        &[
            (0, 0, 0),
            (0, 1, 0),
            (1, 0, 0),
            (1, 0, 1),
            (2, 0, 0),
            (2, 1, 0),
        ],
    );

    // A row with no boxes between two leaves no arrow across it.
    tree.update_in(&mut h.cx, |tree, _, cx| tree.insert_level_below(2, cx));
    h.draw();
    check(&mut h, &[(0, 0, 0), (0, 1, 0), (1, 0, 0), (1, 0, 1)]);

    // Nor does one whose boxes are all taken out: the second classifier row's
    // only prompt left out, the arrows into it go.
    tree.update_in(&mut h.cx, |tree, _, cx| {
        let id = tree.levels(cx)[3].id;
        tree.remove_level(id, cx)
    });
    h.cx.update(|_, cx| {
        classifiers.update(cx, |classifiers, cx| {
            let prompt = classifiers.prompts()[existing[2]].id.clone();
            classifiers.exclude(second, &prompt, cx)
        })
    });
    h.draw();
    check(&mut h, &[(0, 0, 0), (0, 1, 0), (1, 0, 0), (1, 0, 1)]);
}

#[gpui_kit::test]
fn the_edit_rows_button_swaps_the_arrows_and_plus_buttons_for_row_controls(
    cx: &mut TestAppContext,
) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    h.switch_on(&[0, 2, 3]);
    let classifiers = h.ai_classifiers();
    let existing: Vec<usize> = h.cx.read(|cx| {
        let classifiers = classifiers.read(cx);
        classifiers.groups()[0]
            .1
            .iter()
            .map(|(ix, _)| *ix)
            .collect()
    });
    h.include_prompts(&existing[..2]);
    let tree = h.tree();
    let editing = |h: &mut Harness| h.cx.read(|cx| tree.read(cx).is_editing_rows());
    let edges = |h: &mut Harness| h.cx.read(|cx| tree.read(cx).edges().len());
    let boxes = [
        "tree-level-0-node-0",
        "tree-level-0-node-2",
        "tree-level-1-node-1",
        "tree-level-2-add",
    ];
    let before: Vec<_> = boxes.iter().map(|b| h.bounds(b.to_string())).collect();
    assert!(!editing(&mut h));
    assert_eq!(edges(&mut h), 6);
    for selector in [
        "tree-level-0-drag-handle",
        "tree-level-1-drag-handle",
        "tree-level-0-insert-below",
    ] {
        assert!(!h.drawn(selector.into()), "{selector}");
    }

    // The button sits in the page's top right corner, over the column of
    // remove buttons, in the space above the first row.
    let rows: Vec<_> = (0..3)
        .map(|ix| h.bounds(format!("tree-level-{ix}")))
        .collect();
    let page_top = rows[0].top() - unzoomed(LEVELS_TOP);
    let (column, edge) = control_columns(rows[0].right());
    let button = h.bounds("tree-edit-rows".into());
    assert_eq!(
        button.size,
        size(
            unzoomed(EDIT_ROWS_BUTTON_SIZE),
            unzoomed(EDIT_ROWS_BUTTON_SIZE)
        )
    );
    assert_eq!(
        button.center(),
        point(edge, page_top + unzoomed(TOP_BAR_HEIGHT) / 2.)
    );

    h.click(button.center(), MouseButton::Left);
    assert!(editing(&mut h));
    // No arrows, plus buttons or descriptions, and the boxes stay put.
    assert_eq!(edges(&mut h), 0);
    for selector in [
        "tree-level-0-add-button",
        "tree-level-1-add-button",
        "tree-level-2-description",
    ] {
        assert!(!h.drawn(selector.into()), "{selector}");
    }
    let after: Vec<_> = boxes.iter().map(|b| h.bounds(b.to_string())).collect();
    assert_eq!(after, before);
    // No handles: the first and last rows stay put, and the AI Classifiers row
    // has no other row between them to trade places with.
    for ix in 0..3 {
        assert!(!h.drawn(format!("tree-level-{ix}-drag-handle")));
    }
    // An insert button in each gap between rows, centred in it.
    assert!(!h.drawn("tree-level-2-insert-below".into()));
    for ix in 0..2 {
        let insert = h.bounds(format!("tree-level-{ix}-insert-below"));
        assert_eq!(
            insert.size,
            size(unzoomed(ROW_CONTROL_SIZE), unzoomed(ROW_CONTROL_SIZE))
        );
        let gap = (rows[ix].bottom() + rows[ix + 1].top()) / 2.;
        assert_eq!(insert.center(), point(column, gap));
        assert_eq!(rows[ix + 1].top() - rows[ix].bottom(), unzoomed(LEVEL_GAP));
    }

    // Clicked again, the page is back as it was.
    h.click(button.center(), MouseButton::Left);
    assert!(!editing(&mut h));
    assert_eq!(edges(&mut h), 6);
    for selector in [
        "tree-level-0-add-button",
        "tree-level-1-add-button",
        "tree-level-2-description",
    ] {
        assert!(h.drawn(selector.into()), "{selector}");
    }
    for selector in [
        "tree-level-1-drag-handle",
        "tree-level-0-insert-below",
        "tree-level-1-insert-below",
    ] {
        assert!(!h.drawn(selector.into()), "{selector}");
    }
}

/// The x of the middle of the column of handles and insert buttons, and of
/// the column of remove buttons at the edge of a page whose right is
/// `right`.
fn control_columns(right: Pixels) -> (Pixels, Pixels) {
    let half = unzoomed(ROW_CONTROL_SIZE) / 2.;
    (
        right - unzoomed(ROW_HANDLES_INSET) - half,
        right - unzoomed(ROW_CONTROLS_INSET) - half,
    )
}

#[gpui_kit::test]
fn an_insert_button_opens_a_row_offering_an_ai_classifier_or_ai_analysis(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    h.switch_on(&[0, 2, 3]);
    let classifiers = h.ai_classifiers();
    let existing: Vec<usize> = h.cx.read(|cx| {
        let classifiers = classifiers.read(cx);
        classifiers.groups()[0]
            .1
            .iter()
            .map(|(ix, _)| *ix)
            .collect()
    });
    h.include_prompts(&existing[..2]);
    let tree = h.tree();
    let levels = |h: &mut Harness| {
        h.cx.read(|cx| {
            let levels = tree.read(cx).levels(cx);
            levels
                .iter()
                .map(|level| (level.kind, level.inserted))
                .collect::<Vec<_>>()
        })
    };
    let started = [
        (Some(LevelKind::DataSources), false),
        (Some(LevelKind::AiClassifiers), false),
        (Some(LevelKind::AiAnalysis), false),
    ];
    let button = h.bounds("tree-edit-rows".into()).center();
    h.click(button, MouseButton::Left);
    let classifier_boxes = h.bounds("tree-level-1-node-0".into());
    // Every row but the data sources' has a remove button, at the page's
    // edge, the rows the tree started with too.
    assert!(!h.drawn("tree-level-0-remove-row".into()));
    for ix in 1..3 {
        let row = h.bounds(format!("tree-level-{ix}"));
        let remove = h.bounds(format!("tree-level-{ix}-remove-row"));
        assert_eq!(
            remove.center(),
            point(control_columns(row.right()).1, row.center().y)
        );
    }

    // The insert button in the gap under the data sources inserts a row
    // there, with no kind yet.
    let insert = h.bounds("tree-level-0-insert-below".into()).center();
    h.click(insert, MouseButton::Left);
    assert_eq!(
        levels(&mut h),
        [started[0], (None, true), started[1], started[2]]
    );
    // The page keeps the focus as the button goes.
    let pane = h.active_pane();
    assert!(h.pane_focused(&pane));
    let rows: Vec<_> = (0..4)
        .map(|ix| h.bounds(format!("tree-level-{ix}")))
        .collect();
    let (column, edge) = control_columns(rows[0].right());
    // Its band spans the page, half a gap from the rows next to it, with
    // as much band above and below its boxes.
    assert_eq!(rows[1].left(), rows[0].left());
    assert_eq!(rows[1].right(), rows[0].right());
    assert_eq!(
        rows[1].top() - rows[0].bottom(),
        unzoomed(INSERTED_ROW_MARGIN)
    );
    assert_eq!(
        rows[2].top() - rows[1].bottom(),
        unzoomed(INSERTED_ROW_MARGIN)
    );
    assert_eq!(rows[3].top() - rows[2].bottom(), unzoomed(LEVEL_GAP));
    let classifier = h.bounds("tree-level-1-add-ai-classifier".into());
    let analysis = h.bounds("tree-level-1-add-ai-analysis".into());
    for add in [classifier, analysis] {
        assert_eq!(add.size, size(unzoomed(NODE_WIDTH), unzoomed(NODE_HEIGHT)));
        assert_eq!(add.top() - rows[1].top(), unzoomed(INSERTED_ROW_MARGIN));
        assert_eq!(
            rows[1].bottom() - add.bottom(),
            unzoomed(INSERTED_ROW_MARGIN)
        );
    }
    // Its two add boxes stand where the AI Classifiers' boxes do below it.
    assert_eq!(
        classifier.left(),
        h.bounds("tree-level-2-node-0".into()).left()
    );
    assert_eq!(
        analysis.left(),
        h.bounds("tree-level-2-node-1".into()).left()
    );
    // Its handle stands where the insert button was, in the column of
    // handles, and its remove button right of it, at the page's edge.
    let handle = h.bounds("tree-level-1-drag-handle".into());
    assert_eq!(
        handle.size,
        size(unzoomed(ROW_CONTROL_SIZE), unzoomed(ROW_CONTROL_SIZE))
    );
    assert_eq!(handle.center(), point(column, rows[1].center().y));
    let remove = h.bounds("tree-level-1-remove-row".into());
    assert_eq!(
        remove.size,
        size(unzoomed(ROW_CONTROL_SIZE), unzoomed(ROW_CONTROL_SIZE))
    );
    assert_eq!(remove.center(), point(edge, rows[1].center().y));
    assert_eq!(remove.left() - handle.right(), unzoomed(ROW_CONTROL_GAP));
    // Insert buttons stand in the half gaps above and below it, centred
    // in them, overlapping its band.
    for ix in 0..2 {
        let insert = h.bounds(format!("tree-level-{ix}-insert-below"));
        let gap = (rows[ix].bottom() + rows[ix + 1].top()) / 2.;
        assert_eq!(insert.center(), point(column, gap));
    }

    // One of them inserts another row next to it, half a gap from it, with
    // an insert button between the two.
    let above = h.bounds("tree-level-0-insert-below".into()).center();
    h.click(above, MouseButton::Left);
    assert_eq!(
        levels(&mut h),
        [
            started[0],
            (None, true),
            (None, true),
            started[1],
            started[2]
        ]
    );
    let (first, second) = (
        h.bounds("tree-level-1".into()),
        h.bounds("tree-level-2".into()),
    );
    assert_eq!(second.top() - first.bottom(), unzoomed(INSERTED_ROW_MARGIN));
    let between = h.bounds("tree-level-1-insert-below".into());
    assert_eq!(
        between.center(),
        point(column, (first.bottom() + second.top()) / 2.)
    );
    let remove_first = h.bounds("tree-level-1-remove-row".into()).center();
    h.click(remove_first, MouseButton::Left);
    assert_eq!(
        levels(&mut h),
        [started[0], (None, true), started[1], started[2]]
    );
    assert_eq!(h.bounds("tree-level-1".into()), rows[1]);
    // The AI Classifiers row, now with a row to trade places with, has a
    // handle in the same column, and its remove button in the same column
    // as the inserted row's.
    let classifiers_handle = h.bounds("tree-level-2-drag-handle".into());
    assert_eq!(classifiers_handle.center().x, column);
    let classifiers_remove = h.bounds("tree-level-2-remove-row".into());
    assert_eq!(classifiers_remove.center().x, remove.center().x);
    let below = h.bounds("tree-level-2-insert-below".into());
    assert_eq!(below.center().x, column);

    // Removed, the page is as it was.
    h.click(remove.center(), MouseButton::Left);
    assert_eq!(levels(&mut h), started);
    assert!(h.pane_focused(&pane));
    assert_eq!(h.bounds("tree-level-1-node-0".into()), classifier_boxes);
    assert!(h.drawn("tree-level-0-insert-below".into()));
    assert!(!h.drawn("tree-level-3".into()));
    assert!(!h.drawn("tree-level-1-drag-handle".into()));
}

#[gpui_kit::test]
fn the_play_button_runs_and_pauses_and_stays_as_a_stop_sign_once_shown(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let tree = h.tree();
    let run = h.cx.read(|cx| tree.read(cx).run().clone());
    let running = |h: &mut Harness| h.cx.read(|cx| run.read(cx).is_running());
    let classifiers = h.ai_classifiers();
    let existing: Vec<usize> = h.cx.read(|cx| {
        let classifiers = classifiers.read(cx);
        classifiers.groups()[0]
            .1
            .iter()
            .map(|(ix, _)| *ix)
            .collect()
    });

    // Nothing to run without both a data source and an AI Classifier.
    assert!(!h.drawn("tree-run".into()));
    h.switch_on(&[0]);
    assert!(!h.drawn("tree-run".into()));
    h.switch_on(&[0]);
    h.include_prompts(&existing[..1]);
    assert!(!h.drawn("tree-run".into()));

    // With both, the play button shows in the page's top left corner, the
    // size of the button that edits the rows and as far in from its edge.
    h.switch_on(&[0]);
    let row = h.bounds("tree-level-0".into());
    let play = h.bounds("tree-run".into());
    let edit = h.bounds("tree-edit-rows".into());
    assert_eq!(play.size, edit.size);
    assert_eq!(play.top(), edit.top());
    assert_eq!(play.left() - row.left(), row.right() - edit.right());
    assert!(!running(&mut h));

    // Clicked, it runs, and the pause button in its place pauses.
    h.click(play.center(), MouseButton::Left);
    assert!(running(&mut h));
    assert_eq!(h.bounds("tree-run".into()), play);
    h.click(play.center(), MouseButton::Left);
    assert!(!running(&mut h));

    // A run stops when the last classifier is left out, but the button stays,
    // a stop sign in its place that does nothing, until there is something
    // to run again.
    h.click(play.center(), MouseButton::Left);
    assert!(running(&mut h));
    h.include_prompts(&existing[..1]);
    assert!(!running(&mut h));
    assert!(!h.drawn("tree-run".into()));
    assert_eq!(h.bounds("tree-run-stopped".into()), play);
    h.click(play.center(), MouseButton::Left);
    assert!(!running(&mut h));
    h.include_prompts(&existing[..1]);
    assert!(h.drawn("tree-run".into()));
    assert!(!h.drawn("tree-run-stopped".into()));
    assert!(!running(&mut h));

    // The classifiers run only connected to the sources, on the row just under
    // them: a row inserted between leaves nothing to run.
    tree.update_in(&mut h.cx, |tree, _, cx| tree.insert_level_below(0, cx));
    h.draw();
    assert!(h.drawn("tree-run-stopped".into()));
    h.cx.read(|cx| assert!(!run.read(cx).can_run(cx)));
    tree.update_in(&mut h.cx, |tree, _, cx| {
        let id = tree.levels(cx)[1].id;
        tree.remove_level(id, cx)
    });
    h.draw();
    assert!(h.drawn("tree-run".into()));

    // Nor do they with the last source switched off.
    h.switch_on(&[0]);
    assert!(h.drawn("tree-run-stopped".into()));
}

#[test]
fn flowing_dashes_shift_along_the_arrow() {
    let five = unzoomed(EDGE_DASH);
    // Unshifted: a dash, a gap, and so on, past the arrow's end.
    assert_eq!(
        flowing_dashes(px(0.), px(18.), five),
        [five, five, five, five]
    );
    // Shifted by less than a dash: the gap left before the first dash.
    assert_eq!(
        flowing_dashes(px(2.), px(12.), five),
        [px(0.), px(2.), five, five]
    );
    // By more: what is left of the dash, then a gap.
    assert_eq!(
        flowing_dashes(px(8.), px(12.), five),
        [px(3.), five, five, five]
    );
}

#[gpui_kit::test]
fn the_arrows_dashes_flow_while_the_tree_runs(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    h.switch_on(&[0, 2]);
    let classifiers = h.ai_classifiers();
    let first: Vec<usize> = h.cx.read(|cx| {
        let classifiers = classifiers.read(cx);
        classifiers.groups()[0]
            .1
            .iter()
            .map(|(ix, _)| *ix)
            .take(1)
            .collect()
    });
    h.include_prompts(&first);
    let tree = h.tree();
    let flow = |h: &mut Harness| h.cx.read(|cx| tree.read(cx).edge_flow());
    let edges = |h: &mut Harness| h.cx.read(|cx| tree.read(cx).edges());
    let still = edges(&mut h);
    assert_eq!(still.len(), 2);
    assert_eq!(flow(&mut h), None);

    // Played, the arrows are dashed, the dashes at the start of their
    // flow, and flow towards the heads at 20px a second, a dash and a gap
    // each half second, the arrows where they were.
    let play = h.bounds("tree-run".into()).center();
    h.click(play, MouseButton::Left);
    assert_eq!(flow(&mut h), Some(px(0.)));
    let wait = |h: &mut Harness, ms: u64| {
        h.cx.executor()
            .advance_clock(std::time::Duration::from_millis(ms));
        h.draw();
    };
    wait(&mut h, 100);
    assert_eq!(flow(&mut h), Some(px(2.)));
    wait(&mut h, 250);
    assert_eq!(flow(&mut h), Some(px(7.)));
    wait(&mut h, 200);
    assert_eq!(flow(&mut h), Some(px(1.)));
    assert_eq!(edges(&mut h), still);

    // Paused, they are whole again; played again, they start over.
    h.click(play, MouseButton::Left);
    assert_eq!(flow(&mut h), None);
    h.click(play, MouseButton::Left);
    assert_eq!(flow(&mut h), Some(px(0.)));

    // While the rows are edited there are no arrows to flow.
    let edit = h.bounds("tree-edit-rows".into()).center();
    h.click(edit, MouseButton::Left);
    assert_eq!(flow(&mut h), None);
}

#[gpui_kit::test]
fn every_row_has_an_actions_button_at_its_right_end(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    // Centred on the row, in the column of remove buttons at the page's
    // edge, under the button that edits the rows.
    let assert_actions = |h: &mut Harness, rows: usize| {
        let edit = h.bounds("tree-edit-rows".into());
        for ix in 0..rows {
            let row = h.bounds(format!("tree-level-{ix}"));
            let (_, edge) = control_columns(row.right());
            let actions = h.bounds(format!("tree-level-{ix}-actions"));
            assert_eq!(
                actions.size,
                size(unzoomed(ROW_CONTROL_SIZE), unzoomed(ROW_CONTROL_SIZE))
            );
            assert_eq!(actions.center(), point(edge, row.center().y));
            assert_eq!(actions.center().x, edit.center().x);
        }
    };
    assert_actions(&mut h, 3);
    // With boxes and plus buttons on the rows too.
    h.switch_on(&[0]);
    let classifiers = h.ai_classifiers();
    let first: Vec<usize> = h.cx.read(|cx| {
        let classifiers = classifiers.read(cx);
        classifiers.groups()[0]
            .1
            .iter()
            .map(|(ix, _)| *ix)
            .take(1)
            .collect()
    });
    h.include_prompts(&first);
    assert_actions(&mut h, 3);

    // Row editing's controls take their place.
    let edit = h.bounds("tree-edit-rows".into()).center();
    h.click(edit, MouseButton::Left);
    for ix in 0..3 {
        assert!(!h.drawn(format!("tree-level-{ix}-actions")));
    }
    let insert = h.bounds("tree-level-0-insert-below".into()).center();
    h.click(insert, MouseButton::Left);
    let remove = h.bounds("tree-level-1-remove-row".into());

    // Back, an inserted row has one too, where its remove button was.
    h.click(edit, MouseButton::Left);
    assert_actions(&mut h, 4);
    assert_eq!(h.bounds("tree-level-1-actions".into()), remove);
}

#[gpui_kit::test]
fn every_row_is_named_by_its_number_a_vitamin_and_a_university(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let tree = h.tree();
    let names = |h: &mut Harness| {
        h.cx.read(|cx| {
            tree.read(cx)
                .levels(cx)
                .iter()
                .map(|level| level.name.to_string())
                .collect::<Vec<_>>()
        })
    };
    let assert_name = |name: &str, number: usize| {
        let parts: Vec<_> = name.split(' ').collect();
        assert_eq!(parts.len(), 3, "{name}");
        assert_eq!(parts[0], number.to_string(), "{name}");
        assert!(row_names::VITAMINS.contains(&parts[1]), "{name}");
        assert!(row_names::UNIVERSITIES.contains(&parts[2]), "{name}");
    };

    // The rows the tree starts with are the first three made.
    let started = names(&mut h);
    for (ix, name) in started.iter().enumerate() {
        assert_name(name, ix + 1);
    }
    // The first inserted is the fourth, wherever it goes, and the next the
    // fifth.
    let actions = h.bounds("tree-level-1-actions".into()).center();
    h.click(actions, MouseButton::Left);
    h.keys("down down enter");
    let actions = h.bounds("tree-level-0-actions".into()).center();
    h.click(actions, MouseButton::Left);
    h.keys("down down enter");
    let named = names(&mut h);
    assert_eq!(named.len(), 5);
    assert_eq!(
        [&named[0], &named[2], &named[4]],
        [&started[0], &started[1], &started[2]]
    );
    assert_name(&named[1], 5);
    assert_name(&named[3], 4);
}

#[test]
fn records_flow_down_the_rows_faked_for_the_prototype() {
    use LevelKind::*;
    // Each source sends 100 000 records; an AI Classifier row forwards one in a
    // thousand, an AI analysis row all it receives. The first row receives
    // none and the last forwards none.
    let counts = |received, forwarded| RecordCounts {
        received,
        forwarded,
    };
    assert_eq!(
        record_counts(&[
            (Some(DataSources), 2),
            (Some(AiClassifiers), 2),
            (Some(AiAnalysis), 1)
        ]),
        [
            counts(None, Some(200_000)),
            counts(Some(200_000), Some(200)),
            counts(Some(200), None),
        ]
    );
    assert_eq!(
        record_counts(&[
            (Some(DataSources), 1),
            (Some(AiAnalysis), 1),
            (Some(AiClassifiers), 3),
            (Some(AiClassifiers), 1),
        ]),
        [
            counts(None, Some(100_000)),
            counts(Some(100_000), Some(100_000)),
            counts(Some(100_000), Some(100)),
            counts(Some(100), None),
        ]
    );
    // A row with no boxes, which no arrow runs to, receives and forwards
    // nothing, nor do the rows under it.
    assert_eq!(
        record_counts(&[
            (Some(DataSources), 1),
            (None, 0),
            (Some(AiClassifiers), 1),
            (Some(AiAnalysis), 0),
        ]),
        [
            counts(None, Some(100_000)),
            counts(Some(0), Some(0)),
            counts(Some(0), Some(0)),
            counts(Some(0), None),
        ]
    );
    assert_eq!(format_count(100_000), "100 000");
    assert_eq!(format_count(1_234_567), "1 234 567");
    assert_eq!(format_count(200), "200");
    assert_eq!(format_count(0), "0");
}

#[gpui_kit::test]
fn a_rows_counts_of_records_show_under_its_name(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    h.switch_on(&[0]);
    let classifiers = h.ai_classifiers();
    let first: Vec<usize> = h.cx.read(|cx| {
        let classifiers = classifiers.read(cx);
        classifiers.groups()[0]
            .1
            .iter()
            .map(|(ix, _)| *ix)
            .take(1)
            .collect()
    });
    h.include_prompts(&first);
    // Under the name, while the "…" button is hovered: on the first row the
    // records it forwarded, on the last those it received, and on a row in
    // between both, each line under the one before.
    let lines = [(0, [false, true]), (1, [true, true]), (2, [true, false])];
    for (ix, shown) in lines {
        let actions = h.bounds(format!("tree-level-{ix}-actions")).center();
        h.move_to(actions, None);
        let name = h.bounds(format!("tree-level-{ix}-name"));
        let mut above = name;
        for (part, shown) in ["received", "forwarded"].into_iter().zip(shown) {
            let selector = format!("tree-level-{ix}-{part}");
            assert_eq!(h.drawn(selector.clone()), shown, "{selector}");
            if shown {
                let line = h.bounds(selector.clone());
                assert_eq!(line.left(), name.left(), "{selector}");
                assert!(line.top() >= above.bottom(), "{selector}");
                assert!(h.drawn(format!("{selector}-label")), "{selector}");
                assert!(h.drawn(format!("{selector}-value")), "{selector}");
                above = line;
            }
        }
    }
    // They go with the pointer, as the name does.
    let away = h.bounds("tree-level-0".into()).center();
    h.move_to(away, None);
    assert!(!h.drawn("tree-level-1-received".into()));
}

#[gpui_kit::test]
fn a_rows_name_shows_in_its_top_left_corner_while_its_actions_button_is_hovered(
    cx: &mut TestAppContext,
) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    // A long name for the data sources' row, to be cut short beside its
    // boxes.
    let tree = h.tree();
    tree.update_in(&mut h.cx, |tree, _, cx| {
        let id = tree.levels(cx)[0].id;
        tree.rename_level(id, "1 Pyridoxine Karolinska Institutet".into(), cx)
    });
    h.draw();
    let away = h.bounds("tree-level-0".into()).center();
    let hover = |h: &mut Harness, ix: usize| {
        let actions = h.bounds(format!("tree-level-{ix}-actions")).center();
        h.move_to(actions, None);
    };
    // No row shows its name until the pointer is over its "…" button.
    for ix in 0..3 {
        assert!(!h.drawn(format!("tree-level-{ix}-name")), "row {ix}");
    }
    // Then that row's alone, as far in from the page's edge as the "…"
    // button, level with the top of the row's boxes, and clear of them.
    let assert_names = |h: &mut Harness, rows: usize| {
        for ix in 0..rows {
            hover(h, ix);
            for other in (0..rows).filter(|&other| other != ix) {
                assert!(!h.drawn(format!("tree-level-{other}-name")), "row {other}");
            }
            let row = h.bounds(format!("tree-level-{ix}"));
            let content = h.bounds(format!("tree-level-{ix}-content"));
            let name = h.bounds(format!("tree-level-{ix}-name"));
            let first_box = ["node-0", "add", "add-ai-classifier"]
                .into_iter()
                .map(|part| format!("tree-level-{ix}-{part}"))
                .find(|selector| h.drawn(selector.clone()))
                .unwrap();
            assert_eq!(
                name.left(),
                row.left() + unzoomed(ROW_CONTROLS_INSET),
                "row {ix}"
            );
            assert_eq!(name.top(), h.bounds(first_box).top(), "row {ix}");
            assert!(
                name.right() + unzoomed(ROW_NAME_GAP) <= content.left(),
                "row {ix}"
            );
            // "Row Name:" first, then the name; or the name alone, where
            // the label has been dropped for room.
            let value = h.bounds(format!("tree-level-{ix}-name-value"));
            if h.drawn(format!("tree-level-{ix}-name-label")) {
                let label = h.bounds(format!("tree-level-{ix}-name-label"));
                assert_eq!(label.left(), name.left(), "row {ix}");
                assert!(label.right() < value.left(), "row {ix}");
            } else {
                assert_eq!(value.left(), name.left(), "row {ix}");
            }
            assert!(value.right() <= name.right(), "row {ix}");
        }
    };
    assert_names(&mut h, 3);
    hover(&mut h, 0);
    // With room to spare, the label and the whole name.
    assert!(h.drawn("tree-level-0-name-label".into()));
    let label_width = h.bounds("tree-level-0-name-label".into()).size.width;
    let name_width = h.bounds("tree-level-0-name-value".into()).size.width;
    // It goes with the pointer, and shows again while the button's menu is
    // open.
    h.move_to(away, None);
    assert!(!h.drawn("tree-level-0-name".into()));
    let actions = h.bounds("tree-level-0-actions".into()).center();
    h.click(actions, MouseButton::Left);
    h.move_to(away, None);
    assert!(h.drawn("tree-level-0-name".into()));
    h.keys("escape");
    assert!(!h.drawn("tree-level-0-name".into()));

    // An inserted row's is inside its band. While the rows are edited, no
    // "…" button shows, nor does a name.
    let edit = h.bounds("tree-edit-rows".into()).center();
    h.click(edit, MouseButton::Left);
    let insert = h.bounds("tree-level-0-insert-below".into()).center();
    h.click(insert, MouseButton::Left);
    for ix in 0..4 {
        assert!(!h.drawn(format!("tree-level-{ix}-name")), "row {ix}");
    }
    h.click(edit, MouseButton::Left);
    assert_names(&mut h, 4);
    hover(&mut h, 1);
    let row = h.bounds("tree-level-1".into());
    assert_eq!(
        h.bounds("tree-level-1-name".into()).top(),
        row.top() + unzoomed(INSERTED_ROW_MARGIN)
    );

    // Beside a line of boxes, it is cut short to stay clear of them.
    let (sources, row) = (h.data_sources(), h.sources_row());
    let add_sources = |h: &mut Harness, numbers: std::ops::RangeInclusive<usize>| {
        h.cx.update(|_, cx| {
            sources.update(cx, |sources, cx| {
                for n in numbers.clone() {
                    let route = format!("covidence:{n}");
                    sources.add(
                        DataSource {
                            name: Some(format!("Source {n}").into()),
                            route: route.clone().into(),
                            date_range: None,
                        },
                        cx,
                    );
                    sources.toggle(row, &route.into(), cx);
                }
            })
        });
        h.draw();
    };
    // Beside a line of boxes, with no room for both, the label goes first,
    // and the name is cut short only where it still doesn't fit.
    let page = h.bounds("tree-level-0".into()).size.width;
    let close = |a: Pixels, b: Pixels| (a - b).abs() <= px(0.5);
    for (count, added) in [(4, 1..=4), (6, 5..=6)] {
        add_sources(&mut h, added);
        assert_names(&mut h, 4);
        hover(&mut h, 0);
        let room = row_name_width(RowContent::Chosen(count), page, UI_FONT_SIZE).unwrap();
        assert!(label_width + px(4.) + name_width > room);
        assert!(!h.drawn("tree-level-0-name-label".into()), "{count}");
        let shown = h.bounds("tree-level-0-name-value".into()).size.width;
        assert!(close(shown, name_width.min(room)), "{count}: {shown:?}");
    }

    // With less room than that, it is hidden rather than cut down to a
    // letter or two.
    let page = h.bounds("tree-level-0".into()).size.width;
    assert_eq!(
        row_name_width(RowContent::Add, page, UI_FONT_SIZE),
        Some(
            (page - RowContent::Add.width(page, UI_FONT_SIZE)) / 2.
                - unzoomed(ROW_CONTROLS_INSET)
                - unzoomed(ROW_NAME_GAP)
        )
    );
    let narrow = (1..2000)
        .rev()
        .map(|width| px(width as f32))
        .find(|&width| row_name_width(RowContent::Chosen(6), width, UI_FONT_SIZE).is_none())
        .unwrap();
    let room = |width| {
        (width - RowContent::Chosen(6).width(width, UI_FONT_SIZE)) / 2.
            - unzoomed(ROW_CONTROLS_INSET)
            - unzoomed(ROW_NAME_GAP)
    };
    assert!(room(narrow) < unzoomed(ROW_NAME_MIN_WIDTH));
    assert!(
        row_name_width(RowContent::Chosen(6), narrow + px(1.), UI_FONT_SIZE)
            >= Some(unzoomed(ROW_NAME_MIN_WIDTH))
    );
}

#[gpui_kit::test]
fn the_revision_shows_once_played_and_moves_on_only_when_a_new_layout_is_played(
    cx: &mut TestAppContext,
) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let tree = h.tree();
    let revision = h.cx.read(|cx| tree.read(cx).revision().clone());
    let existing = h.existing_prompts();
    let first = &existing[..1];
    // Each revision's number, and its hash: seven hex digits, a new one
    // for each new number.
    let mut seen: Vec<(usize, String)> = Vec::new();
    let mut assert_revision = |h: &mut Harness, number: usize| {
        let (now, hash) = h.cx.read(|cx| {
            let revision = revision.read(cx);
            (revision.number(), revision.hash().to_string())
        });
        assert_eq!(now, number);
        assert_eq!(hash.len(), 7, "{hash}");
        assert!(
            hash.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')),
            "{hash}"
        );
        match seen.last() {
            Some((last, last_hash)) if *last == number => assert_eq!(*last_hash, hash),
            _ => assert!(seen.iter().all(|(_, seen)| *seen != hash), "{hash}"),
        }
        seen.push((now, hash));
    };

    // Hidden until the play button is first clicked, while boxes come and
    // go without a new revision, or a new hash.
    let hidden = |h: &mut Harness| !h.drawn("tree-revision".into());
    assert!(hidden(&mut h));
    h.switch_on(&[0]);
    h.include_prompts(first);
    h.include_prompts(first);
    h.include_prompts(first);
    assert!(hidden(&mut h));
    assert_revision(&mut h, 1);
    h.cx.read(|cx| assert!(!revision.read(cx).is_shown()));

    // Clicked, the first revision shows right of it, level with it.
    let play = h.bounds("tree-run".into());
    h.play();
    h.cx.read(|cx| assert!(revision.read(cx).is_shown()));
    assert_revision(&mut h, 1);
    let shown = h.bounds("tree-revision".into());
    assert_eq!(shown.left(), play.right() + unzoomed(REVISION_GAP));
    assert!((shown.center().y - play.center().y).abs() <= px(0.5));

    // Paused and played again, the layout is the revision's.
    h.play();
    h.play();
    assert!(h.running());
    assert_revision(&mut h, 1);

    // A change pauses the run, but makes no revision until it is played.
    h.include_prompts(&existing[1..2]);
    assert!(!h.running());
    assert_revision(&mut h, 1);
    h.include_prompts(&existing[2..3]);
    let actions = h.bounds("tree-level-1-actions".into()).center();
    h.click(actions, MouseButton::Left);
    h.keys("down down enter");
    assert_eq!(h.cx.read(|cx| tree.read(cx).levels(cx).len()), 4);
    assert_revision(&mut h, 1);
    h.play();
    assert_revision(&mut h, 2);

    // Changes undone before playing leave the layout the revision's.
    h.include_prompts(&existing[1..2]);
    h.include_prompts(&existing[1..2]);
    assert!(!h.running());
    h.play();
    assert_revision(&mut h, 2);

    // Any change to the layout counts: a row renamed, as on its Row
    // Settings page.
    let id = h.cx.read(|cx| tree.read(cx).levels(cx)[1].id);
    let levels = h.cx.read(|cx| tree.read(cx).levels(cx).len());
    tree.update_in(&mut h.cx, |tree, _, cx| {
        tree.rename_level(id, "Screening".into(), cx)
    });
    h.draw();
    assert_eq!(h.cx.read(|cx| tree.read(cx).levels(cx).len()), levels);
    assert!(!h.running());
    assert_revision(&mut h, 2);
    h.play();
    assert_revision(&mut h, 3);

    // The last data source switched off takes the last box under it away.
    // With nothing to run, the play button is a stop sign, and the revision
    // stays where it was.
    h.switch_on(&[0]);
    assert_revision(&mut h, 3);
    assert!(h.drawn("tree-run-stopped".into()));
    assert_eq!(h.bounds("tree-revision".into()).left(), shown.left());
}

#[gpui_kit::test]
fn a_change_to_the_layout_pauses_the_run(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let tree = h.tree();
    let classifiers = h.ai_classifiers();
    let existing = h.existing_prompts();
    h.switch_on(&[0]);
    h.include_prompts(&existing[..1]);
    h.play();
    assert!(h.running());

    // A box added pauses it: the play button, not the stop sign, is back.
    h.include_prompts(&existing[1..2]);
    assert!(!h.running());
    assert!(h.drawn("tree-run".into()));
    assert!(!h.drawn("tree-run-stopped".into()));

    // So does a row renamed, or a row inserted, though it has no boxes.
    h.play();
    let id = h.cx.read(|cx| tree.read(cx).levels(cx)[1].id);
    tree.update_in(&mut h.cx, |tree, _, cx| {
        tree.rename_level(id, "Screening".into(), cx)
    });
    h.draw();
    assert!(!h.running());
    h.play();
    tree.update_in(&mut h.cx, |tree, _, cx| tree.insert_level_below(1, cx));
    h.draw();
    assert!(!h.running());
    assert!(h.drawn("tree-run".into()));

    // So does a group made.
    h.play();
    tree.update_in(&mut h.cx, |tree, _, cx| tree.group_row(id, cx));
    h.draw();
    assert!(!h.running());
    assert!(h.drawn("tree-run".into()));

    // What isn't the layout leaves it running: a prompt group opened, a
    // prompt shown whole.
    h.play();
    h.cx.update(|_, cx| {
        classifiers.update(cx, |classifiers, cx| {
            let id = classifiers.prompts()[existing[0]].id.clone();
            classifiers.toggle_group(PromptGroup::Covidence, cx);
            classifiers.toggle_expanded(&id, cx);
        })
    });
    h.draw();
    assert!(h.running());

    // In the JSON beside it, an edit that leaves the layout as it is, such
    // as spacing, leaves it running too; one that changes it pauses it.
    let right = h.json_beside_tree();
    assert!(h.running());
    let text = h.json_text(&right);
    h.replace_json(&text.replace("\n", "\n "));
    assert!(h.running());
    h.replace_json(&text.replace("Screening", "Screened"));
    assert!(!h.running());
    assert_eq!(
        h.cx.read(|cx| tree.read(cx).tree(cx).row(id).unwrap().name.to_string()),
        "Screened"
    );
    assert!(h.drawn("tree-run".into()));
}

#[gpui_kit::test]
fn the_json_button_left_of_the_edit_rows_button_shows_the_json_in_the_rows_place(
    cx: &mut TestAppContext,
) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let tree = h.tree();
    let editing = |h: &mut Harness| h.cx.read(|cx| tree.read(cx).is_editing_rows());

    // The size of the button that edits the rows, level with it, just left
    // of it, as the buttons at a tab bar's end are.
    let json = h.bounds("tree-show-json".into());
    let edit = h.bounds("tree-edit-rows".into());
    assert_eq!(
        json.size,
        size(
            unzoomed(EDIT_ROWS_BUTTON_SIZE),
            unzoomed(EDIT_ROWS_BUTTON_SIZE)
        )
    );
    assert_eq!(json.top(), edit.top());
    assert_eq!(json.right() + unzoomed(TOP_BAR_BUTTON_GAP), edit.left());

    // A click opens no tab: the page shows the layout as JSON in the rows'
    // place, under the strip of buttons, which stay where they were. It
    // is focused, and shows the rows the tree starts with, by id, name and
    // kind, the data sources' with no source on and the AI rows with no
    // prompts.
    h.toggle_json();
    assert_eq!(h.labels(&pane), strings(&[TREE_TITLE, "A"]));
    assert_eq!(h.active_label(&pane).as_deref(), Some(TREE_TITLE));
    assert!(!h.drawn("tree-levels".into()));
    assert_eq!(h.bounds("tree-show-json".into()), json);
    assert_eq!(h.bounds("tree-edit-rows".into()), edit);
    let top_bar = h.bounds("tree-top-bar".into());
    assert_eq!(top_bar.size.height, unzoomed(TOP_BAR_HEIGHT));
    assert_eq!(h.bounds("tree-json".into()).top(), top_bar.bottom());
    let views = h.json_views();
    assert_eq!(views.len(), 1);
    let view = views[0].clone();
    let focused = |h: &mut Harness| {
        h.cx.update(|window, cx| view.focus_handle(cx).is_focused(window))
    };
    assert!(focused(&mut h));
    let layout = h.layout();
    assert_eq!(h.json_text(&view), layout.to_json());
    assert_eq!(Layout::parse(&h.json_text(&view)), Ok(layout.clone()));
    let levels = h.cx.read(|cx| tree.read(cx).levels(cx).to_vec());
    assert_eq!(
        layout
            .rows()
            .iter()
            .map(|row| (row.id, row.name.clone(), row.kind))
            .collect::<Vec<_>>(),
        levels
            .iter()
            .map(|level| (level.id, level.name.to_string(), level.kind))
            .collect::<Vec<_>>()
    );
    let rows = layout.rows();
    assert_eq!(rows[0].data_sources, Some(Vec::new()));
    assert_eq!(rows[1].prompts, Some(Vec::new()));
    assert_eq!(
        (rows[2].prompts.as_ref(), rows[2].analysis),
        (None, Some(None))
    );

    // From another tab and back, it still shows, focused.
    let other = h.tab("A").center();
    h.click(other, MouseButton::Left);
    h.click(tab, MouseButton::Left);
    assert_eq!(h.json_views(), std::slice::from_ref(&view));
    assert!(focused(&mut h));

    // Clicked again, the page shows the rows again, and has the focus.
    h.toggle_json();
    assert!(h.drawn("tree-levels".into()));
    assert!(!h.drawn("tree-json".into()));
    assert!(h.json_views().is_empty());
    assert!(h.cx.update(|window, cx| tree.focus_handle(cx).is_focused(window)));

    // Shown while the rows are being edited, it ends row editing; while it
    // shows, the button that edits the rows shows them again, being
    // edited.
    h.click(edit.center(), MouseButton::Left);
    assert!(editing(&mut h));
    h.toggle_json();
    assert!(!editing(&mut h));
    assert!(h.drawn("tree-json".into()));
    h.click(edit.center(), MouseButton::Left);
    assert!(editing(&mut h));
    assert!(h.json_views().is_empty());
    assert!(h.drawn("tree-levels".into()));
}

#[gpui_kit::test]
fn the_json_follows_the_rows_across_a_split(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let right = h.json_beside_tree();
    let panes = h.panes();
    assert_eq!(h.labels(&panes[1]), strings(&[TREE_TITLE]));
    assert_eq!(h.active_label(&panes[0]).as_deref(), Some(TREE_TITLE));
    assert!(h.drawn("tree-levels".into()));
    let existing = h.existing_prompts();

    // The cursor on the last row's name, on the right. Split again, the
    // page's clone shows the JSON too, its cursor on the same name.
    let text = h.json_text(&right);
    let at = text.rfind(r#""name""#).unwrap();
    let state = h.cx.read(|cx| right.read(cx).state().clone());
    h.cx.update(|_, cx| state.update(cx, |state, cx| state.set_selected_range(at..at, cx)));
    h.keys("cmd-k right");
    assert_eq!(h.panes().len(), 3);
    let views = h.json_views();
    assert_eq!(views.len(), 2);
    let clone = views.into_iter().find(|view| *view != right).unwrap();
    assert_eq!(h.json_text(&clone), text);
    let clone_state = h.cx.read(|cx| clone.read(cx).state().clone());
    assert_eq!(
        h.cx.read(|cx| clone_state.read(cx).selected_range()),
        at..at
    );

    // A source switched on and a prompt included show in both at once, in
    // the layout's JSON, the cursor still on the same name.
    h.switch_on(&[0]);
    h.include_prompts(&existing[..1]);
    let (sources, classifiers) = (h.data_sources(), h.ai_classifiers());
    let (route, prompt) = h.cx.read(|cx| {
        (
            sources.read(cx).sources()[0].route.to_string(),
            classifiers.read(cx).prompts()[existing[0]].id.to_string(),
        )
    });
    let json = h.layout().to_json();
    assert_eq!(h.json_text(&right), json);
    assert_eq!(h.json_text(&clone), json);
    assert!(json.contains(&format!("\"{route}\"")), "{json}");
    assert!(json.contains(&format!("\"{prompt}\"")), "{json}");
    let cursor = h.cx.read(|cx| state.read(cx).selected_range());
    assert_eq!(cursor, {
        let at = json.rfind(r#""name""#).unwrap();
        at..at
    });

    // An edit in one shows in the other as typed.
    h.cx.update(|window, cx| window.focus(&clone.focus_handle(cx), cx));
    h.draw();
    let spaced = json.replace("\n", "\n ");
    h.replace_json(&spaced);
    assert_eq!(h.json_text(&right), spaced);

    // A row added from a "…" menu on the 🔬 page left of them shows in
    // both too.
    let actions = h.bounds("tree-level-2-actions".into()).center();
    h.click(actions, MouseButton::Left);
    h.keys("down down enter");
    let layout = h.layout();
    assert_eq!(layout.rows().len(), 4);
    assert_eq!(layout.rows()[3].kind, None);
    assert_eq!(h.json_text(&right), layout.to_json());
    assert_eq!(h.json_text(&clone), layout.to_json());
}

#[gpui_kit::test]
fn an_edit_to_the_json_that_is_a_layout_applies_at_once(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let right = h.json_beside_tree();
    let tree = h.tree();
    let existing = h.existing_prompts();
    let (sources, classifiers) = (h.data_sources(), h.ai_classifiers());
    let (routes, prompts): (Vec<String>, Vec<String>) = h.cx.read(|cx| {
        (
            sources.read(cx).sources()[..3]
                .iter()
                .map(|source| source.route.to_string())
                .collect(),
            existing[..2]
                .iter()
                .map(|&ix| classifiers.read(cx).prompts()[ix].id.to_string())
                .collect(),
        )
    });

    // Typed on one line: sources out of their page's order with one that
    // isn't the project's, the AI Classifiers row renamed with a prompt, and a
    // new AI analysis row under it.
    let mut edited = h.layout();
    edit_rows(&mut edited, |rows| {
        rows[0].data_sources = Some(vec![
            routes[2].clone(),
            "covidence:not-a-source".into(),
            routes[0].clone(),
        ]);
        rows[1].name = "Screening".into();
        rows[1].prompts = Some(vec![prompts[1].clone(), prompts[0].clone()]);
        rows.insert(
            2,
            LayoutRow {
                id: 9,
                name: "Extraction".into(),
                kind: Some(LevelKind::AiAnalysis),
                data_sources: None,
                prompts: None,
                analysis: Some(None),
            },
        );
    });
    let typed = serde_json::to_string(&edited).unwrap();
    h.replace_json(&typed);

    // The rows take it at once, and the 🔬 page beside shows it.
    let levels = h.cx.read(|cx| {
        tree.read(cx)
            .levels(cx)
            .iter()
            .map(|level| (level.id, level.name.to_string(), level.kind))
            .collect::<Vec<_>>()
    });
    assert_eq!(levels.len(), 4);
    assert_eq!(
        levels[1..3],
        [
            (2, "Screening".into(), Some(LevelKind::AiClassifiers)),
            (9, "Extraction".into(), Some(LevelKind::AiAnalysis))
        ]
    );
    let names: Vec<_> = h.cx.read(|cx| {
        sources.read(cx).sources()[..3]
            .iter()
            .map(|source| source.display_name().to_string())
            .collect()
    });
    assert_eq!(h.sources_on(), [names[0].clone(), names[2].clone()]);
    h.cx.read(|cx| {
        let classifiers = classifiers.read(cx);
        assert!(classifiers.is_included(2, &prompts[0]));
        assert!(classifiers.is_included(2, &prompts[1]));
    });
    assert!(h.drawn("tree-level-0-node-1".into()));
    assert!(h.drawn("tree-level-1-node-1".into()));
    assert!(h.drawn("tree-level-2-add".into()));

    // The text stays as typed, and applies: what isn't the project's is
    // left out of the layout, which keeps the pages' order.
    assert_eq!(h.json_text(&right), typed);
    assert!(!h.drawn("tree-json-error".into()));
    let layout = h.layout();
    assert_eq!(
        layout.rows()[0].data_sources,
        Some(vec![routes[0].clone(), routes[2].clone()])
    );
    assert_eq!(layout.rows()[1].prompts, Some(prompts.clone()));

    // Typed key by key, each edit that leaves a layout applies, and the
    // text is left as typed.
    let at = typed.find("Screening").unwrap() + "Screening".len();
    let state = h.cx.read(|cx| right.read(cx).state().clone());
    h.cx.update(|_, cx| state.update(cx, |state, cx| state.set_selected_range(at..at, cx)));
    h.cx.simulate_input("s");
    h.draw();
    assert_eq!(
        h.cx.read(|cx| tree.read(cx).levels(cx)[1].name.to_string()),
        "Screenings"
    );
    assert_eq!(
        h.json_text(&right),
        typed.replace("Screening", "Screenings")
    );
    edit_rows(&mut edited, |rows| rows[1].name = "Screenings".into());

    // A row left out is removed, and the next row inserted is numbered on
    // from the highest id.
    edit_rows(&mut edited, |rows| {
        rows.remove(2);
    });
    h.replace_json(&serde_json::to_string_pretty(&edited).unwrap());
    assert_eq!(h.cx.read(|cx| tree.read(cx).levels(cx).len()), 3);
    tree.update_in(&mut h.cx, |tree, _, cx| tree.insert_level_below(0, cx));
    h.draw();
    let inserted = h.cx.read(|cx| tree.read(cx).levels(cx)[1].clone());
    assert_eq!(inserted.id, 10);
    assert!(inserted.name.starts_with("10 "), "{}", inserted.name);
    // That change on the 🔬 page writes the text anew, which leaves out
    // the source that isn't the project's.
    let json = h.layout().to_json();
    assert_eq!(h.json_text(&right), json);
    assert!(!json.contains("not-a-source"));
    assert!(json.contains(r#""id": 10"#));
}

#[gpui_kit::test]
fn json_that_isnt_a_layout_applies_nothing_and_leaves_nothing_to_run(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let existing = h.existing_prompts();
    h.switch_on(&[0]);
    h.include_prompts(&existing[..1]);
    h.play();
    assert!(h.running());
    let right = h.json_beside_tree();
    let layout = h.tree_layout();
    let error = |h: &mut Harness| {
        h.cx.read(|cx| layout.read(cx).error().map(|error| error.to_string()))
    };
    let before = h.layout();
    let text = h.json_text(&right);

    // A brace short, the JSON doesn't parse: nothing changes but the text,
    // as typed, and the JSON says why under it.
    let broken = text.trim_end().strip_suffix('}').unwrap().to_string();
    h.replace_json(&broken);
    assert_eq!(h.layout(), before);
    assert_eq!(h.json_text(&right), broken);
    assert!(
        error(&mut h).is_some_and(|error| error.contains("EOF while parsing")),
        "{:?}",
        error(&mut h)
    );
    assert!(h.drawn("tree-json-error".into()));
    // Until it applies, there is nothing to run: the run stops, and the
    // play button is a stop sign.
    assert!(!h.running());
    assert!(h.drawn("tree-run-stopped".into()));
    assert!(!h.drawn("tree-run".into()));

    // So with JSON that parses but isn't a layout: the first row an AI
    // Classifier's.
    let wrong = text.replacen(r#""kind": "data_sources""#, r#""kind": "ai_classifier""#, 1);
    h.replace_json(&wrong);
    assert_eq!(h.layout(), before);
    assert!(
        error(&mut h).is_some_and(|error| error.contains("the first row is the data sources'")),
        "{:?}",
        error(&mut h)
    );
    assert!(h.drawn("tree-run-stopped".into()));

    // The layout again: the play button is back, but the run doesn't
    // resume.
    h.replace_json(&text);
    assert_eq!(error(&mut h), None);
    assert!(!h.drawn("tree-json-error".into()));
    assert!(h.drawn("tree-run".into()));
    assert!(!h.running());

    // While it doesn't apply, a change on the 🔬 page writes the text
    // anew.
    h.replace_json(&broken);
    h.switch_on(&[1]);
    assert_eq!(error(&mut h), None);
    assert_eq!(h.json_text(&right), h.layout().to_json());
    assert!(h.drawn("tree-run".into()));

    // Once no 🔬 page in a pane shows the JSON, the text is written anew
    // from the layout, and there is something to run again: the page on
    // the right, unpinned, closed...
    let written = |h: &mut Harness| {
        h.cx.read(|cx| layout.read(cx).text().read(cx).text().to_string())
    };
    h.replace_json(&broken);
    assert!(h.drawn("tree-run-stopped".into()));
    h.keys("cmd-k shift-enter");
    assert!(error(&mut h).is_some(), "the page is still in its pane");
    assert_eq!(written(&mut h), broken);
    h.keys("cmd-w");
    assert_eq!(h.panes().len(), 1);
    assert!(h.json_views().is_empty());
    assert_eq!(error(&mut h), None);
    assert_eq!(written(&mut h), h.layout().to_json());
    assert!(h.drawn("tree-run".into()));

    // ...or showing the rows again.
    h.toggle_json();
    h.replace_json(&broken);
    assert!(h.drawn("tree-run-stopped".into()));
    h.toggle_json();
    assert!(h.json_views().is_empty());
    assert_eq!(error(&mut h), None);
    assert_eq!(written(&mut h), h.layout().to_json());
    assert!(h.drawn("tree-run".into()));
}

#[gpui_kit::test]
fn a_rows_actions_menu_shows_its_row_settings_page_to_rename_it(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let tree = h.tree();
    let levels = h.cx.read(|cx| tree.read(cx).levels(cx).to_vec());
    let name = |h: &mut Harness, id: usize| {
        h.cx.read(|cx| {
            let level = tree
                .read(cx)
                .levels(cx)
                .iter()
                .find(|l| l.id == id)
                .cloned();
            level.map(|level| level.name.to_string())
        })
    };
    let page = |h: &mut Harness| {
        h.cx.read(|cx| {
            pane.read(cx)
                .active_item()
                .and_then(|item| item.to_any_view().downcast::<RowSettingsPage>().ok())
                .expect("a Row Settings page")
        })
    };
    let page_focused = |h: &mut Harness| {
        let page = page(h);
        h.cx.update(|window, cx| page.read(cx).focus_handle(cx).is_focused(window))
    };
    let settings = |h: &mut Harness, ix: usize| {
        h.click(tab, MouseButton::Left);
        let actions = h.bounds(format!("tree-level-{ix}-actions")).center();
        h.click(actions, MouseButton::Left);
        h.keys("down down down enter");
    };

    // "Row Settings", the item of a row's menu after the separator,
    // opens the row's page after the 🔬 tab, active and focused, its title
    // the row's name, its field under "Row Name".
    assert_eq!(ROW_SETTINGS_TITLE, "Row Settings");
    assert_eq!(ROW_NAME_FIELD_LABEL, "Row Name");
    settings(&mut h, 1);
    let classifiers_title = format!("Row Settings: {}", levels[1].name);
    assert_eq!(
        h.labels(&pane),
        strings(&[TREE_TITLE, &classifiers_title, "A"])
    );
    let classifiers_page = page(&mut h);
    assert_eq!(
        h.cx.read(|cx| classifiers_page.read(cx).row()),
        levels[1].id
    );
    assert!(page_focused(&mut h));
    let input = h.cx.read(|cx| classifiers_page.read(cx).name().clone());
    let field = h.cx.read(|cx| input.read(cx).value().to_string());
    assert_eq!(field, levels[1].name.as_ref());

    // Another row's opens its own page; the first row's again shows its
    // page rather than opening another.
    settings(&mut h, 0);
    let sources_title = format!("Row Settings: {}", levels[0].name);
    assert_eq!(
        h.active_label(&pane).as_deref(),
        Some(sources_title.as_str())
    );
    assert_eq!(h.labels(&pane).len(), 4);
    settings(&mut h, 1);
    assert_eq!(
        h.active_label(&pane).as_deref(),
        Some(classifiers_title.as_str())
    );
    assert_eq!(h.labels(&pane).len(), 4);

    // Typing renames the row, and its tab's title follows.
    h.cx.update(|window, cx| {
        input.update(cx, |input, cx| input.set_value("", window, cx));
        window.focus(&input.read(cx).focus_handle(cx), cx);
    });
    h.draw();
    h.cx.simulate_input("Screening");
    h.draw();
    assert_eq!(name(&mut h, levels[1].id).as_deref(), Some("Screening"));
    assert_eq!(
        h.active_label(&pane).as_deref(),
        Some("Row Settings: Screening")
    );

    // An inserted row's page, once the row is removed, says so.
    h.click(tab, MouseButton::Left);
    let actions = h.bounds("tree-level-0-actions".into()).center();
    h.click(actions, MouseButton::Left);
    h.keys("down down enter");
    settings(&mut h, 1);
    let title = h.active_label(&pane).unwrap();
    assert!(title.starts_with("Row Settings: 4 "), "{title}");
    h.click(tab, MouseButton::Left);
    let edit = h.bounds("tree-edit-rows".into()).center();
    h.click(edit, MouseButton::Left);
    let remove = h.bounds("tree-level-1-remove-row".into()).center();
    h.click(remove, MouseButton::Left);
    assert!(
        h.labels(&pane)
            .contains(&"Row Settings: removed".to_string())
    );
}

#[gpui_kit::test]
fn a_rows_actions_menu_adds_a_row_above_or_below_it(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let tree = h.tree();
    let levels = |h: &mut Harness| {
        h.cx.read(|cx| {
            let levels = tree.read(cx).levels(cx);
            levels
                .iter()
                .map(|level| (level.kind, level.inserted))
                .collect::<Vec<_>>()
        })
    };
    let (sources, classifiers, analysis, new) = (
        (Some(LevelKind::DataSources), false),
        (Some(LevelKind::AiClassifiers), false),
        (Some(LevelKind::AiAnalysis), false),
        (None, true),
    );
    let pick = |h: &mut Harness, ix: usize, keys: &str| {
        let actions = h.bounds(format!("tree-level-{ix}-actions")).center();
        h.click(actions, MouseButton::Left);
        h.keys(keys);
    };

    // "Add Row Below", the menu's second item, inserts a row under the
    // last row too, which is then the last, without turning row editing
    // on.
    pick(&mut h, 2, "down down enter");
    assert_eq!(levels(&mut h), [sources, classifiers, analysis, new]);
    h.cx.read(|cx| assert!(!tree.read(cx).is_editing_rows()));
    assert!(h.pane_focused(&pane));
    // "Add Row Above", the first, inserts one above the row, as the insert
    // button above it does.
    pick(&mut h, 2, "down enter");
    assert_eq!(levels(&mut h), [sources, classifiers, new, analysis, new]);
    // "Add Row Below" on a row in between inserts one under it.
    pick(&mut h, 1, "down down enter");
    assert_eq!(
        levels(&mut h),
        [sources, classifiers, new, new, analysis, new]
    );
    // The new last row stays put while editing rows, and the AI analysis
    // row, no longer last, has a handle to drag it by.
    let edit = h.bounds("tree-edit-rows".into()).center();
    h.click(edit, MouseButton::Left);
    assert!(h.drawn("tree-level-4-drag-handle".into()));
    assert!(!h.drawn("tree-level-5-drag-handle".into()));
    h.click(edit, MouseButton::Left);

    // No row goes above the first: there "Add Row Above" is disabled, and
    // does nothing even when picked with the keys, which the first down
    // selects; the next goes to "Add Row Below".
    pick(&mut h, 0, "down enter");
    assert_eq!(
        levels(&mut h),
        [sources, classifiers, new, new, analysis, new]
    );
    pick(&mut h, 0, "down down enter");
    assert_eq!(
        levels(&mut h),
        [sources, new, classifiers, new, new, analysis, new]
    );
}

#[gpui_kit::test]
fn a_rows_actions_menu_removes_it_but_not_the_data_sources_row(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let tree = h.tree();
    let levels = |h: &mut Harness| {
        h.cx.read(|cx| {
            let levels = tree.read(cx).levels(cx);
            levels
                .iter()
                .map(|level| (level.kind, level.inserted))
                .collect::<Vec<_>>()
        })
    };
    let (sources, classifiers, analysis, new) = (
        (Some(LevelKind::DataSources), false),
        (Some(LevelKind::AiClassifiers), false),
        (Some(LevelKind::AiAnalysis), false),
        (None, true),
    );
    let pick = |h: &mut Harness, ix: usize, keys: &str| {
        let actions = h.bounds(format!("tree-level-{ix}-actions")).center();
        h.click(actions, MouseButton::Left);
        h.keys(keys);
    };

    // The data sources' row has no "Remove Row": up from the top, the keys
    // pick its menu's last item, "Group From Here Down", which gives Group 1
    // a second tab, a copy of its rows, rather than removing one. Taken out
    // again, Group 1 is alone.
    pick(&mut h, 0, "up enter");
    assert_eq!(levels(&mut h), [sources, classifiers, analysis]);
    assert_eq!(h.cx.read(|cx| tree.read(cx).shown_groups(cx)), [2]);
    let setup = h.cx.read(|cx| tree.read(cx).setup().clone());
    h.cx.update(|_, cx| {
        setup
            .levels
            .update(cx, |levels, cx| levels.remove_group(2, cx))
    });
    h.draw();
    assert!(h.cx.read(|cx| tree.read(cx).shown_groups(cx)).is_empty());

    // On every other row it is the last item. It removes a row the tree
    // started with as well as an inserted one, the last row too, without
    // turning row editing on, the page keeping the focus.
    pick(&mut h, 0, "down down enter");
    assert_eq!(levels(&mut h), [sources, new, classifiers, analysis]);
    pick(&mut h, 2, "up enter");
    assert_eq!(levels(&mut h), [sources, new, analysis]);
    h.cx.read(|cx| {
        let tree = tree.read(cx);
        assert!(!tree.is_editing_rows());
        assert_eq!(tree.highlighted_row(), None);
    });
    assert!(h.pane_focused(&pane));
    pick(&mut h, 2, "up enter");
    assert_eq!(levels(&mut h), [sources, new]);

    // The only row under the data sources' stays: its "Remove Row" is
    // disabled, and while the rows are edited it has no remove button.
    let only = h.cx.read(|cx| tree.read(cx).levels(cx)[1].id);
    assert!(!h.cx.read(|cx| setup.levels.read(cx).can_remove(only)));
    assert_eq!(levels(&mut h), [sources, new]);
    let edit = h.bounds("tree-edit-rows".into()).center();
    h.click(edit, MouseButton::Left);
    assert!(!h.drawn("tree-level-1-remove-row".into()));
    let insert = h.bounds("tree-level-0-insert-below".into()).center();
    h.click(insert, MouseButton::Left);
    assert!(h.drawn("tree-level-1-remove-row".into()));
    assert!(h.drawn("tree-level-2-remove-row".into()));
}

#[gpui_kit::test]
fn a_rows_settings_page_picks_its_type_and_its_ai_classifiers_prompts(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    h.switch_on(&[0]);
    let (tree, classifiers) = (h.tree(), h.ai_classifiers());
    let kinds = |h: &mut Harness| {
        h.cx.read(|cx| {
            let levels = tree.read(cx).levels(cx);
            levels.iter().map(|level| level.kind).collect::<Vec<_>>()
        })
    };
    let ids = |h: &mut Harness| {
        h.cx.read(|cx| {
            let levels = tree.read(cx).levels(cx);
            levels.iter().map(|level| level.id).collect::<Vec<_>>()
        })
    };
    let settings = |h: &mut Harness, ix: usize| {
        h.click(tab, MouseButton::Left);
        let actions = h.bounds(format!("tree-level-{ix}-actions")).center();
        h.click(actions, MouseButton::Left);
        h.keys("down down down enter");
    };
    let picked = |h: &mut Harness| {
        let page = h.cx.read(|cx| {
            pane.read(cx)
                .active_item()
                .and_then(|item| item.to_any_view().downcast::<RowSettingsPage>().ok())
                .expect("a Row Settings page")
        });
        h.cx.read(|cx| {
            let select = page.read(cx).row_type().read(cx);
            select.selected_value().map(|value| value.to_string())
        })
    };
    let pick = |h: &mut Harness, keys: &str| {
        let select = h.bounds("row-settings-type-field".into()).center();
        h.click(select, MouseButton::Left);
        h.keys(keys);
    };
    let prompt_id = |h: &mut Harness, ix: usize| {
        h.cx.read(|cx| classifiers.read(cx).prompts()[ix].id.clone())
    };
    let included = |h: &mut Harness, row: usize, ix: usize| {
        let id = prompt_id(h, ix);
        h.cx.read(|cx| classifiers.read(cx).is_included(row, &id))
    };
    let started = ids(&mut h);
    // The first two saved prompts, in the group that is open at first.
    let existing: Vec<usize> = h.cx.read(|cx| {
        let classifiers = classifiers.read(cx);
        classifiers.groups()[0]
            .1
            .iter()
            .map(|(ix, _)| *ix)
            .take(2)
            .collect()
    });
    assert_eq!(
        ROW_TYPES.map(LevelKind::page_title),
        ["AI Classifier", "AI analysis"]
    );

    // The data sources' row has a name but no type to pick.
    settings(&mut h, 0);
    assert!(h.drawn("row-settings-name".into()));
    assert!(!h.drawn("row-settings-type".into()));
    assert!(!h.drawn("prompt-drafts".into()));

    // The AI Classifiers row's type is AI Classifier, under which its page
    // shows what its AI Classifier page does: a prompt to write, with "Add
    // Prompt" right of its heading, and the saved prompts by group, the first
    // open.
    settings(&mut h, 1);
    // The title alone heads the page, with no summary after it.
    assert!(!h.drawn("row-settings-summary".into()));
    let name = h.bounds("row-settings-name".into());
    let row_type = h.bounds("row-settings-type".into());
    assert!(name.bottom() < row_type.top());
    assert_eq!(picked(&mut h).as_deref(), Some("AI Classifier"));
    for selector in [
        "prompt-drafts",
        "prompt-group-0-heading",
        "add-prompt-button",
    ] {
        assert!(h.drawn(selector.into()), "{selector}");
    }
    let drafts = h.bounds("prompt-drafts".into());
    let button = h.bounds("add-prompt-button".into());
    assert!(drafts.top() > row_type.bottom());
    assert_eq!(
        (button.top(), button.right()),
        (drafts.top(), drafts.right())
    );
    // Its switches include prompts in the row, whose boxes show on the 🔬
    // page, with arrows from the sources.
    let prompt = h.bounds(format!("prompt-{}", existing[0])).center();
    h.click(prompt, MouseButton::Left);
    assert!(included(&mut h, started[1], existing[0]));
    h.click(tab, MouseButton::Left);
    assert!(h.drawn("tree-level-1-node-0".into()));
    assert_eq!(h.cx.read(|cx| tree.read(cx).edges().len()), 1);

    // Picked, AI analysis makes it an AI analysis row: the AI
    // Classifier's part goes, and so does its box on the 🔬 page, though the
    // prompt stays the row's.
    settings(&mut h, 1);
    pick(&mut h, "down enter");
    assert_eq!(picked(&mut h).as_deref(), Some("AI analysis"));
    assert_eq!(kinds(&mut h)[1], Some(LevelKind::AiAnalysis));
    assert!(!h.drawn("prompt-drafts".into()));
    assert!(!h.drawn("add-prompt-button".into()));
    h.click(tab, MouseButton::Left);
    assert!(!h.drawn("tree-level-1-node-0".into()));
    assert!(h.drawn("tree-level-1-add".into()));
    assert_eq!(h.cx.read(|cx| tree.read(cx).edges().len()), 0);
    assert!(included(&mut h, started[1], existing[0]));

    // A new row has no type until one is picked. Made an AI Classifier, it has
    // its own prompts, none of the other row's, and the arrows run to it,
    // just under the sources.
    let actions = h.bounds("tree-level-0-actions".into()).center();
    h.click(actions, MouseButton::Left);
    h.keys("down down enter");
    let new = ids(&mut h)[1];
    settings(&mut h, 1);
    assert_eq!(picked(&mut h), None);
    assert!(!h.drawn("prompt-drafts".into()));
    pick(&mut h, "down enter");
    assert_eq!(picked(&mut h).as_deref(), Some("AI Classifier"));
    assert_eq!(
        kinds(&mut h),
        [
            Some(LevelKind::DataSources),
            Some(LevelKind::AiClassifiers),
            Some(LevelKind::AiAnalysis),
            Some(LevelKind::AiAnalysis),
        ]
    );
    assert!(!included(&mut h, new, existing[0]));
    let prompt = h.bounds(format!("prompt-{}", existing[1])).center();
    h.click(prompt, MouseButton::Left);
    assert!(included(&mut h, new, existing[1]));
    assert!(!included(&mut h, started[1], existing[1]));
    h.click(tab, MouseButton::Left);
    assert!(h.drawn("tree-level-1-node-0".into()));
    assert!(!h.drawn("tree-level-1-node-1".into()));
    assert_eq!(h.cx.read(|cx| tree.read(cx).edges().len()), 1);
}

#[gpui_kit::test]
fn a_new_rows_add_boxes_show_its_settings_with_their_type_picked(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let tree = h.tree();
    let level = |h: &mut Harness, ix: usize| h.cx.read(|cx| tree.read(cx).levels(cx)[ix].clone());
    let page = |h: &mut Harness| {
        let page = h.cx.read(|cx| {
            pane.read(cx)
                .active_item()
                .and_then(|item| item.to_any_view().downcast::<RowSettingsPage>().ok())
                .expect("a Row Settings page")
        });
        h.cx.read(|cx| {
            let page = page.read(cx);
            let select = page.row_type().read(cx);
            let picked = select.selected_value().map(|value| value.to_string());
            (page.row(), picked)
        })
    };
    // "Add Row Below" on the data sources' row inserts a row under it.
    let insert = |h: &mut Harness| {
        h.click(tab, MouseButton::Left);
        let actions = h.bounds("tree-level-0-actions".into()).center();
        h.click(actions, MouseButton::Left);
        h.keys("down down enter");
        let new = level(h, 1);
        assert_eq!(new.kind, None);
        new
    };

    // A click on "Add AI Classifier" makes the new row an AI Classifier row and
    // shows its Row Settings page, AI Classifier picked, with its prompts.
    let new = insert(&mut h);
    let add = h.bounds("tree-level-1-add-ai-classifier".into()).center();
    h.click(add, MouseButton::Left);
    assert_eq!(level(&mut h, 1).kind, Some(LevelKind::AiClassifiers));
    let title = format!("{ROW_SETTINGS_TITLE}: {}", new.name);
    assert_eq!(h.active_label(&pane).as_deref(), Some(title.as_str()));
    assert_eq!(page(&mut h), (new.id, Some("AI Classifier".into())));
    assert!(h.drawn("prompt-drafts".into()));
    // On the 🔬 page, the row now has the AI Classifiers' add box.
    h.click(tab, MouseButton::Left);
    assert!(h.drawn("tree-level-1-add".into()));
    assert!(!h.drawn("tree-level-1-add-ai-classifier".into()));

    // With the new row's page already open, "Add AI analysis"
    // shows it, AI analysis picked.
    let new = insert(&mut h);
    let actions = h.bounds("tree-level-1-actions".into()).center();
    h.click(actions, MouseButton::Left);
    h.keys("down down down enter");
    assert_eq!(page(&mut h), (new.id, None));
    let open = h.labels(&pane).len();
    h.click(tab, MouseButton::Left);
    let add = h.bounds("tree-level-1-add-ai-analysis".into()).center();
    h.click(add, MouseButton::Left);
    assert_eq!(level(&mut h, 1).kind, Some(LevelKind::AiAnalysis));
    assert_eq!(h.labels(&pane).len(), open);
    assert_eq!(page(&mut h), (new.id, Some("AI analysis".into())));
    assert!(!h.drawn("prompt-drafts".into()));
}

#[gpui_kit::test]
fn a_new_rows_band_fades_away_once_editing_ends(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let tree = h.tree();
    let id_at = |h: &mut Harness, ix: usize| h.cx.read(|cx| tree.read(cx).levels(cx)[ix].id);
    let band = |h: &mut Harness, id: usize| h.cx.read(|cx| tree.read(cx).new_row_opacity(id, cx));
    let wait = |h: &mut Harness, time: std::time::Duration| {
        h.cx.executor().advance_clock(time);
        h.draw();
    };
    let assert_band = |h: &mut Harness, id: usize, expected: f32| {
        let band = band(h, id);
        assert!((band - expected).abs() < 1e-3, "{band} vs {expected}");
    };
    let edit = h.bounds("tree-edit-rows".into()).center();

    // A row inserted while editing rows has its band in full for as long
    // as editing lasts. The rows the tree starts with have none.
    h.click(edit, MouseButton::Left);
    let insert = h.bounds("tree-level-0-insert-below".into()).center();
    h.click(insert, MouseButton::Left);
    let new = id_at(&mut h, 1);
    assert_band(&mut h, new, 1.);
    let first = id_at(&mut h, 0);
    assert_band(&mut h, first, 0.);
    wait(&mut h, NEW_ROW_FADE * 2);
    assert_band(&mut h, new, 1.);

    // Turned off, the band fades away, easing in and out: slowly at first,
    // half gone at half the time, and slowly at the end.
    h.click(edit, MouseButton::Left);
    assert_band(&mut h, new, 1.);
    wait(&mut h, NEW_ROW_FADE / 4);
    assert_band(&mut h, new, 0.875);
    wait(&mut h, NEW_ROW_FADE / 4);
    assert_band(&mut h, new, 0.5);
    wait(&mut h, NEW_ROW_FADE / 4);
    assert_band(&mut h, new, 0.125);
    wait(&mut h, NEW_ROW_FADE / 4);
    assert_band(&mut h, new, 0.);
    // It doesn't show again, editing or not.
    h.click(edit, MouseButton::Left);
    assert_band(&mut h, new, 0.);
    h.click(edit, MouseButton::Left);
    assert_band(&mut h, new, 0.);

    // A row inserted from a "…" menu fades away at once.
    let actions = h.bounds("tree-level-0-actions".into()).center();
    h.click(actions, MouseButton::Left);
    h.keys("down down enter");
    let menu_new = id_at(&mut h, 1);
    assert_ne!(menu_new, new);
    assert_band(&mut h, menu_new, 1.);
    wait(&mut h, NEW_ROW_FADE / 2);
    assert_band(&mut h, menu_new, 0.5);
    wait(&mut h, NEW_ROW_FADE / 2);
    assert_band(&mut h, menu_new, 0.);
}

#[gpui_kit::test]
fn a_rows_actions_button_highlights_the_row(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    h.switch_on(&[0]);
    let tree = h.tree();
    let highlight = |h: &mut Harness| h.cx.read(|cx| tree.read(cx).row_highlight());
    let highlighted = |h: &mut Harness| h.cx.read(|cx| tree.read(cx).highlighted_row());
    let ids: Vec<usize> = h.cx.read(|cx| {
        tree.read(cx)
            .levels(cx)
            .iter()
            .map(|level| level.id)
            .collect()
    });
    let rows: Vec<_> = (0..3)
        .map(|ix| h.bounds(format!("tree-level-{ix}")))
        .collect();
    let away = point(rows[0].center().x, rows[2].bottom() + unzoomed(LEVEL_GAP));
    assert_eq!(highlight(&mut h), None);

    // Over its "…" button, a row has the band of an inserted row: across
    // the page and half way to the rows above and below, with the arrows
    // over it.
    let actions = h.bounds("tree-level-1-actions".into()).center();
    h.move_to(actions, None);
    assert_eq!(highlighted(&mut h), Some(ids[1]));
    let band = highlight(&mut h).expect("a band");
    assert_eq!(band.left(), rows[1].left());
    assert_eq!(band.right(), rows[1].right());
    assert_eq!(rows[1].top() - band.top(), unzoomed(INSERTED_ROW_MARGIN));
    assert_eq!(
        band.bottom() - rows[1].bottom(),
        unzoomed(INSERTED_ROW_MARGIN)
    );
    h.move_to(away, None);
    assert_eq!(highlight(&mut h), None);

    // The first row's reaches as far into the space above it, which keeps
    // it clear of the revision and the buttons in the page's top corners,
    // as far below them as they are below the page's top.
    let first = h.bounds("tree-level-0-actions".into()).center();
    h.move_to(first, None);
    let band = highlight(&mut h).expect("a band");
    assert_eq!(rows[0].top() - band.top(), unzoomed(INSERTED_ROW_MARGIN));
    assert_eq!(
        band.bottom() - rows[0].bottom(),
        unzoomed(INSERTED_ROW_MARGIN)
    );
    let page_top = rows[0].top() - unzoomed(LEVELS_TOP);
    assert_eq!(band.top(), page_top + unzoomed(TOP_BAR_HEIGHT));
    let edit = h.bounds("tree-edit-rows".into());
    assert_eq!(band.top() - edit.bottom(), edit.top() - page_top);

    // While its menu is open, wherever the pointer goes.
    h.click(actions, MouseButton::Left);
    h.move_to(first, None);
    assert_eq!(highlighted(&mut h), Some(ids[1]));
    h.move_to(away, None);
    assert_eq!(highlighted(&mut h), Some(ids[1]));
    h.keys("escape");
    assert_eq!(highlighted(&mut h), None);
    assert_eq!(highlight(&mut h), None);

    // Opening the Row Settings page from the menu leaves no row highlighted
    // when the 🔬 tab is back.
    h.click(actions, MouseButton::Left);
    h.keys("down down down enter");
    let title = h.active_label(&pane).unwrap();
    assert!(title.starts_with(ROW_SETTINGS_TITLE), "{title}");
    h.click(tab, MouseButton::Left);
    assert_eq!(highlighted(&mut h), None);
    assert_eq!(highlight(&mut h), None);

    // Nor does another tab activated from elsewhere while the pointer is
    // over a "…" button, which goes from under it with no hover end.
    h.move_to(actions, None);
    assert_eq!(highlighted(&mut h), Some(ids[1]));
    let activate = |h: &mut Harness, ix: usize| {
        let pane = pane.clone();
        h.cx.update(|window, cx| {
            pane.update(cx, |pane, cx| {
                pane.activate_item(ix, true, true, window, cx)
            })
        });
        h.draw();
    };
    activate(&mut h, 2);
    h.move_to(away, None);
    activate(&mut h, 0);
    assert_eq!(highlighted(&mut h), None);
    assert_eq!(highlight(&mut h), None);

    // An inserted row's band, once it no longer marks the row new, is the
    // same: its boxes have the margin inside the row.
    let edit = h.bounds("tree-edit-rows".into()).center();
    h.click(edit, MouseButton::Left);
    let insert = h.bounds("tree-level-0-insert-below".into()).center();
    h.click(insert, MouseButton::Left);
    h.click(edit, MouseButton::Left);
    h.cx.executor().advance_clock(NEW_ROW_FADE);
    h.draw();
    let inserted = h.bounds("tree-level-1-actions".into()).center();
    h.move_to(inserted, None);
    let row = h.bounds("tree-level-1".into());
    let boxes = h.bounds("tree-level-1-content".into());
    assert_eq!(highlight(&mut h), Some(row));
    assert_eq!(boxes.top() - row.top(), unzoomed(INSERTED_ROW_MARGIN));
    assert_eq!(row.bottom() - boxes.bottom(), unzoomed(INSERTED_ROW_MARGIN));
}

#[gpui_kit::test]
fn the_tree_page_scrolls_when_its_rows_dont_fit(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let button = h.bounds("tree-edit-rows".into());
    h.click(button.center(), MouseButton::Left);
    let page = h.bounds("tree-levels".into());

    // Rows inserted until the last no longer fits on the page.
    let mut count = 3;
    while h.bounds(format!("tree-level-{}", count - 1)).bottom() <= page.bottom() {
        assert!(count < 20, "the rows never overflow the page");
        let insert = h.bounds("tree-level-0-insert-below".into()).center();
        h.click(insert, MouseButton::Left);
        count += 1;
    }
    let last = format!("tree-level-{}", count - 1);
    let first = h.bounds("tree-level-0".into());
    let overflow = h.bounds(last.clone()).bottom() + unzoomed(LEVELS_TOP) - page.bottom();
    assert!(overflow > px(0.));

    // Scrolled to the end, the last row is as far above the page's bottom
    // as the first was below its top; the rows and the button that edits
    // them have moved up as far.
    h.scroll(page.center(), point(px(0.), px(-10000.)));
    assert_eq!(
        h.bounds(last).bottom(),
        page.bottom() - unzoomed(LEVELS_TOP)
    );
    let scrolled = h.bounds("tree-level-0".into());
    assert_eq!(scrolled.top(), first.top() - overflow);
    let moved = h.bounds("tree-edit-rows".into());
    assert_eq!(moved.top(), button.top() - overflow);

    // And back.
    h.scroll(page.center(), point(px(0.), px(10000.)));
    assert_eq!(h.bounds("tree-level-0".into()), first);
}

#[gpui_kit::test]
fn editing_rows_removes_any_row_but_the_data_sources(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let tree = h.tree();
    let kinds = |h: &mut Harness| {
        h.cx.read(|cx| {
            let levels = tree.read(cx).levels(cx);
            levels.iter().map(|level| level.kind).collect::<Vec<_>>()
        })
    };
    let edit = h.bounds("tree-edit-rows".into()).center();
    h.click(edit, MouseButton::Left);

    // The AI Classifiers row, one the tree starts with, goes, the page keeping
    // the focus. The AI analysis row, then the only one under the data
    // sources', stays: it has no remove button.
    let remove = h.bounds("tree-level-1-remove-row".into()).center();
    h.click(remove, MouseButton::Left);
    assert_eq!(
        kinds(&mut h),
        [Some(LevelKind::DataSources), Some(LevelKind::AiAnalysis)]
    );
    assert!(h.pane_focused(&pane));
    assert!(!h.drawn("tree-level-0-remove-row".into()));
    assert!(!h.drawn("tree-level-1-remove-row".into()));

    // With a row inserted above it, it can go too, the last row.
    let insert = h.bounds("tree-level-0-insert-below".into()).center();
    h.click(insert, MouseButton::Left);
    assert!(h.drawn("tree-level-1-remove-row".into()));
    let remove = h.bounds("tree-level-2-remove-row".into()).center();
    h.click(remove, MouseButton::Left);
    assert_eq!(kinds(&mut h), [Some(LevelKind::DataSources), None]);
    assert!(!h.drawn("tree-level-1-remove-row".into()));
}

#[gpui_kit::test]
fn a_dragged_row_trades_places_with_the_rows_it_passes(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let button = h.bounds("tree-edit-rows".into()).center();
    h.click(button, MouseButton::Left);
    let insert = h.bounds("tree-level-1-insert-below".into()).center();
    h.click(insert, MouseButton::Left);
    let tree = h.tree();
    let ids = |h: &mut Harness| {
        h.cx.read(|cx| {
            let levels = tree.read(cx).levels(cx);
            levels.iter().map(|level| level.id).collect::<Vec<_>>()
        })
    };
    let [sources, classifiers, inserted, analysis] = ids(&mut h)[..] else {
        panic!("four rows");
    };
    let drag = |h: &mut Harness, ix: usize, to: Pixels| {
        let handle = h.bounds(format!("tree-level-{ix}-drag-handle")).center();
        h.drag(handle, point(handle.x, to));
    };

    // Dragged up past the middle of the AI Classifiers row, the inserted row
    // trades places with it.
    let row = h.bounds("tree-level-1".into());
    drag(&mut h, 2, row.center().y - px(10.));
    assert_eq!(ids(&mut h), [sources, inserted, classifiers, analysis]);

    // Not past the first row: dragged to the top, it stays second.
    let top = h.bounds("tree-level-0".into()).top();
    drag(&mut h, 1, top + px(5.));
    assert_eq!(ids(&mut h), [sources, inserted, classifiers, analysis]);

    // Nor past the last: dragged to the bottom, it passes the AI Classifiers
    // row and stops above AI analysis.
    let bottom = h.bounds("tree-level-3".into()).bottom();
    drag(&mut h, 1, bottom - px(5.));
    assert_eq!(ids(&mut h), [sources, classifiers, inserted, analysis]);

    // Short of a row's middle, it stays where it is.
    let row = h.bounds("tree-level-1".into());
    drag(&mut h, 2, row.center().y + px(10.));
    assert_eq!(ids(&mut h), [sources, classifiers, inserted, analysis]);

    // The AI Classifiers row drags too.
    let row = h.bounds("tree-level-2".into());
    drag(&mut h, 1, row.center().y + px(10.));
    assert_eq!(ids(&mut h), [sources, inserted, classifiers, analysis]);
}

#[gpui_kit::test]
fn the_ai_analysis_page_picks_one_analysis_whose_box_shows_its_pages(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    h.switch_on(&[0]);
    h.include_prompts(&[0]);
    let tree = h.tree();
    let analyses = h.cx.read(|cx| tree.read(cx).analyses().clone());
    let row = h.cx.read(|cx| tree.read(cx).levels(cx)[2].id);
    assert_eq!(
        h.cx.read(|cx| tree.read(cx).levels(cx)[2].kind),
        Some(LevelKind::AiAnalysis)
    );
    let runs = |h: &mut Harness| h.cx.read(|cx| analyses.read(cx).analysis(row));
    assert_eq!(runs(&mut h), None);
    assert_eq!(Analysis::ALL, [Analysis::AiFilter]);

    // The AI analysis row's add box opens its AI analysis page, which lists
    // the analyses, the AI filter first, each with a switch, none on.
    let add = h.bounds("tree-level-2-add".into()).center();
    h.click(add, MouseButton::Left);
    assert_eq!(h.labels(&pane), strings(&[TREE_TITLE, "AI analysis", "A"]));
    assert_eq!(h.active_label(&pane).as_deref(), Some("AI analysis"));
    assert!(h.drawn("ai-analysis-summary".into()));
    assert!(h.drawn("analysis-0-icon".into()));
    assert!(h.drawn("analysis-0-name".into()));
    assert!(h.drawn("analysis-0-description".into()));
    assert!(!h.drawn("analysis-1".into()));

    // Its switch makes the row run it, and switches it off again: one at a
    // time, or none.
    let filter = h.bounds("analysis-0".into()).center();
    h.click(filter, MouseButton::Left);
    assert_eq!(runs(&mut h), Some(Analysis::AiFilter));
    h.click(filter, MouseButton::Left);
    assert_eq!(runs(&mut h), None);
    h.click(filter, MouseButton::Left);
    assert_eq!(runs(&mut h), Some(Analysis::AiFilter));
    // The layout has it, and so the JSON.
    let layout = h.layout();
    assert_eq!(layout.rows()[2].analysis, Some(Some(Analysis::AiFilter)));
    assert!(layout.to_json().contains(r#""analysis": "ai_filter""#));

    // On the 🔬 page the row shows a box named after it, in the add box's
    // place, with an arrow into it from the AI Classifier's box, and three
    // square buttons side by side inside it, under its name.
    h.click(tab, MouseButton::Left);
    assert!(!h.drawn("tree-level-2-add".into()));
    let node = h.bounds("tree-level-2-node-0".into());
    let label = h.bounds("tree-level-2-node-0-label".into());
    assert!(!h.drawn("tree-level-2-node-1".into()));
    assert_eq!(h.cx.read(|cx| tree.read(cx).edges().len()), 2);
    let buttons =
        ["show", "settings", "actions"].map(|name| h.bounds(format!("tree-level-2-node-0-{name}")));
    for button in &buttons {
        assert_eq!(button.size.width, unzoomed(NODE_BUTTON_SIZE));
        assert_eq!(button.size.height, unzoomed(NODE_BUTTON_SIZE));
        assert_eq!(button.origin.y, buttons[0].origin.y);
        assert!(button.top() > label.bottom());
        assert!(node.contains(&button.origin) && node.contains(&button.bottom_right()));
    }
    for pair in buttons.windows(2) {
        assert_eq!(pair[1].left() - pair[0].right(), unzoomed(NODE_BUTTON_GAP));
    }

    // The eye shows the "Filter analysis" page after the active tab, and
    // shows it again rather than opening another.
    let show = buttons[0].center();
    h.click(show, MouseButton::Left);
    assert_eq!(
        h.labels(&pane),
        strings(&[TREE_TITLE, "Filter analysis", "AI analysis", "A"])
    );
    assert_eq!(h.active_label(&pane).as_deref(), Some("Filter analysis"));
    assert!(h.pane_focused(&pane));
    let page = h.cx.read(|cx| {
        pane.read(cx)
            .active_item()
            .and_then(|item| item.to_any_view().downcast::<AnalysisPage>().ok())
            .expect("the Filter analysis page")
    });
    h.cx.read(|cx| {
        let page = page.read(cx);
        assert_eq!((page.row(), page.analysis()), (row, Analysis::AiFilter));
    });
    assert!(h.drawn("analysis-page-summary".into()));
    assert!(h.drawn("reviews-table".into()));
    assert!(!h.drawn("analysis-page-notice".into()));
    h.click(tab, MouseButton::Left);
    h.click(show, MouseButton::Left);
    assert_eq!(h.labels(&pane).len(), 4);
    assert_eq!(h.active_label(&pane).as_deref(), Some("Filter analysis"));

    // The cog wheel shows the row's AI analysis page.
    h.click(tab, MouseButton::Left);
    h.click(buttons[1].center(), MouseButton::Left);
    assert_eq!(h.labels(&pane).len(), 4);
    assert_eq!(h.active_label(&pane).as_deref(), Some("AI analysis"));

    // The "…" button's menu does the same, and last takes the analysis out
    // of the row, which shows its add box again; the Filter analysis page
    // says it was removed.
    let menu = |h: &mut Harness, downs: usize| {
        let tab = h.tab(TREE_TITLE).center();
        h.click(tab, MouseButton::Left);
        let actions = h.bounds("tree-level-2-node-0-actions".into()).center();
        h.click(actions, MouseButton::Left);
        let page = h.bounds("tree-levels".into());
        h.move_to(page.origin + point(px(4.), px(4.)), None);
        let downs = vec!["down"; downs].join(" ");
        h.keys(&format!("{downs} enter"));
    };
    menu(&mut h, 1);
    assert_eq!(h.active_label(&pane).as_deref(), Some("Filter analysis"));
    menu(&mut h, 2);
    assert_eq!(h.active_label(&pane).as_deref(), Some("AI analysis"));
    menu(&mut h, 3);
    assert_eq!(runs(&mut h), None);
    assert_eq!(h.active_label(&pane).as_deref(), Some(TREE_TITLE));
    assert!(h.pane_focused(&pane));
    assert!(h.drawn("tree-level-2-add".into()));
    assert_eq!(h.cx.read(|cx| tree.read(cx).edges().len()), 1);
    let filter_page = h.tab("Filter analysis").center();
    h.click(filter_page, MouseButton::Left);
    assert!(!h.drawn("analysis-page-summary".into()));
    assert!(h.drawn("analysis-page-notice".into()));
    assert!(!h.drawn("reviews-table".into()));

    // Run again, the box's remove button takes it out too.
    h.click(tab, MouseButton::Left);
    h.cx.update(|_, cx| {
        analyses.update(cx, |analyses, cx| {
            analyses.set(row, Some(Analysis::AiFilter), cx)
        })
    });
    h.draw();
    let node = h.bounds("tree-level-2-node-0".into()).center();
    h.move_to(node, None);
    let remove = h.bounds("tree-level-2-node-0-remove".into()).center();
    h.click(remove, MouseButton::Left);
    assert_eq!(runs(&mut h), None);
    assert_eq!(h.labels(&pane).len(), 4);

    // The row's Row Settings page offers the analyses too.
    h.cx.update(|_, cx| {
        analyses.update(cx, |analyses, cx| {
            analyses.toggle(row, Analysis::AiFilter, cx)
        })
    });
    h.draw();
    row_menu(&mut h, 2, 3);
    assert_eq!(
        h.active_label(&pane),
        Some(format!(
            "{ROW_SETTINGS_TITLE}: {}",
            row_name_of(&mut h, row)
        ))
    );
    assert!(h.drawn("analysis-0-switch".into()));
    let filter = h.bounds("analysis-0".into()).center();
    h.click(filter, MouseButton::Left);
    assert_eq!(runs(&mut h), None);
    h.click(filter, MouseButton::Left);

    // A copy of the row, as "Group Row" makes, runs what it runs.
    h.click(tab, MouseButton::Left);
    row_menu(&mut h, 2, 4);
    let copy = h.cx.read(|cx| tree.read(cx).levels(cx)[2].id);
    assert_ne!(copy, row);
    assert_eq!(
        h.cx.read(|cx| analyses.read(cx).analysis(copy)),
        Some(Analysis::AiFilter)
    );
}

/// The Filter analysis page of a row running the AI filter, shown from its
/// box's eye button, and the list on it.
fn filter_analysis_page(h: &mut Harness) -> (Entity<AnalysisPage>, Entity<ReviewsView>) {
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    h.switch_on(&[0]);
    h.include_prompts(&[0]);
    let tree = h.tree();
    let analyses = h.cx.read(|cx| tree.read(cx).analyses().clone());
    let row = h.cx.read(|cx| tree.read(cx).levels(cx)[2].id);
    h.cx.update(|_, cx| {
        analyses.update(cx, |analyses, cx| {
            analyses.set(row, Some(Analysis::AiFilter), cx)
        })
    });
    h.draw();
    let show = h.bounds("tree-level-2-node-0-show".into()).center();
    h.click(show, MouseButton::Left);
    let pane = h.active_pane();
    let page = h.cx.read(|cx| {
        pane.read(cx)
            .active_item()
            .and_then(|item| item.to_any_view().downcast::<AnalysisPage>().ok())
            .expect("the Filter analysis page")
    });
    let reviews = h.cx.read(|cx| page.read(cx).reviews().clone());
    (page, reviews)
}

#[gpui_kit::test]
fn the_filter_analysis_page_says_what_it_lacks_until_it_is_fed(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let tree = h.tree();
    let analyses = h.cx.read(|cx| tree.read(cx).analyses().clone());
    let (classifier, row) = h.cx.read(|cx| {
        let levels = tree.read(cx).levels(cx);
        (levels[1].id, levels[2].id)
    });
    h.cx.update(|_, cx| {
        analyses.update(cx, |analyses, cx| {
            analyses.set(row, Some(Analysis::AiFilter), cx)
        })
    });
    h.draw();
    let show = h.bounds("tree-level-2-node-0-show".into()).center();
    h.click(show, MouseButton::Left);
    let pane = h.active_pane();
    let page = h.cx.read(|cx| {
        pane.read(cx)
            .active_item()
            .and_then(|item| item.to_any_view().downcast::<AnalysisPage>().ok())
            .expect("the Filter analysis page")
    });
    let missing = |h: &mut Harness| h.cx.read(|cx| page.read(cx).missing(cx));
    let empty = |h: &mut Harness, id: usize, kind: Option<LevelKind>| Missing::Empty {
        name: row_name_of(h, id).into(),
        kind,
    };

    // With no data source on and no prompt in the AI Classifier, the page
    // says so, under the row's name, in place of the articles.
    let no_prompt = empty(&mut h, classifier, Some(LevelKind::AiClassifiers));
    assert_eq!(missing(&mut h), [Missing::DataSource, no_prompt.clone()]);
    assert!(h.drawn("analysis-page-summary".into()));
    assert!(h.drawn("analysis-page-notice".into()));
    assert!(h.drawn("analysis-page-missing-1".into()));
    assert!(!h.drawn("analysis-page-missing-2".into()));
    assert!(!h.drawn("reviews-table".into()));

    // A source on, the prompt is all it lacks; and with it, it lists the
    // articles.
    h.switch_on(&[0]);
    assert_eq!(missing(&mut h), [no_prompt]);
    assert!(h.drawn("analysis-page-missing-0".into()));
    assert!(!h.drawn("analysis-page-missing-1".into()));
    h.include_prompts(&[0]);
    assert_eq!(missing(&mut h), []);
    assert!(!h.drawn("analysis-page-notice".into()));
    assert!(h.drawn("reviews-table".into()));

    // A row inserted between the AI Classifier and the filter passes
    // nothing on until it is an AI Classifier with a prompt.
    h.cx.update(|_, cx| tree.update(cx, |tree, cx| tree.insert_level_below(1, cx)));
    h.draw();
    let inserted = h.cx.read(|cx| tree.read(cx).levels(cx)[2].id);
    assert_eq!(missing(&mut h), [empty(&mut h, inserted, None)]);
    let filter_page = h.tab("Filter analysis").center();
    h.click(filter_page, MouseButton::Left);
    assert!(h.drawn("analysis-page-notice".into()));
    assert!(!h.drawn("reviews-table".into()));
    let (levels, classifiers) = h.cx.read(|cx| {
        let setup = tree.read(cx).setup();
        (setup.levels.clone(), setup.ai_classifiers.clone())
    });
    h.cx.update(|_, cx| {
        levels.update(cx, |levels, cx| {
            levels.set_kind(inserted, LevelKind::AiClassifiers, cx)
        });
        classifiers.update(cx, |classifiers, cx| {
            let id = classifiers.prompts()[1].id.clone();
            classifiers.toggle(inserted, &id, cx);
        });
    });
    h.draw();
    assert_eq!(missing(&mut h), []);
    assert!(h.drawn("reviews-table".into()));
}

#[gpui_kit::test]
fn the_filter_analysis_page_lists_the_judged_articles(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let (_, reviews) = filter_analysis_page(&mut h);
    let read = |h: &mut Harness| {
        h.cx.read(|cx| {
            let view = reviews.read(cx);
            (view.results().len(), view.shown(), view.selected().len())
        })
    };

    // The 100 articles, 50 of them shown, the filters over them.
    assert_eq!(read(&mut h), (100, 50, 0));
    for selector in [
        "reviews-filters",
        "reviews-dates",
        "reviews-heading",
        "reviews-count",
        "reviews-top-toolbar",
        "reviews-table",
        "reviews-header",
        "reviews-row-0",
        "reviews-row-0-title",
        "reviews-row-49",
        "reviews-bottom-toolbar",
    ] {
        assert!(h.drawn(selector.into()), "{selector} is drawn");
    }
    assert!(!h.drawn("reviews-row-50".into()));
    assert!(!h.drawn("reviews-calendar".into()));
    assert!(!h.drawn("reviews-selection".into()));
    assert!(!h.drawn("reviews-empty".into()));
    // The title column takes what room the others leave.
    let table = h.bounds("reviews-table".into());
    let row = h.bounds("reviews-row-0".into());
    assert_eq!(row.size.width, table.size.width - px(2.));
    // With the dock dragged wide, the pane is narrower than the columns,
    // and the table scrolls sideways.
    h.keys("cmd-b");
    let handle = h.bounds("dock-resize-handle".into()).center();
    h.drag(handle, point(px(760.), handle.y));
    let table = h.bounds("reviews-table".into());
    let row = h.bounds("reviews-row-0".into());
    assert!(row.size.width > table.size.width);
    assert_eq!(row.left(), table.left() + px(1.));
    // A sideways scroll over it scrolls it alone, and an upright one the
    // page alone.
    let header = h.bounds("reviews-header".into());
    let over = header.origin + point(px(100.), px(4.));
    h.scroll(over, point(px(-100.), px(0.)));
    let scrolled = h.bounds("reviews-row-0".into());
    assert_eq!(scrolled.left(), row.left() - px(100.));
    assert_eq!(scrolled.top(), row.top());
    h.scroll(over, point(px(0.), px(-100.)));
    let scrolled = h.bounds("reviews-row-0".into());
    assert_eq!(scrolled.left(), row.left() - px(100.));
    assert_eq!(scrolled.top(), row.top() - px(100.));
    h.scroll(over, point(px(100.), px(0.)));
    h.scroll(over, point(px(0.), px(100.)));
    assert_eq!(h.bounds("reviews-row-0".into()).origin, row.origin);
    h.keys("cmd-b");

    // "Select all rows" checks the shown rows; then a note says so and
    // offers every article the filters keep. A row's checkbox unchecks it.
    let select_all = h.bounds("reviews-top-select-all".into()).center();
    h.click(select_all, MouseButton::Left);
    assert_eq!(read(&mut h), (100, 50, 50));
    assert!(h.drawn("reviews-selection".into()));
    let matching = h.bounds("reviews-select-matching".into()).center();
    h.click(matching, MouseButton::Left);
    assert!(h.cx.read(|cx| reviews.read(cx).all_matching()));
    let check = h.bounds("reviews-row-0-check".into()).center();
    h.click(check, MouseButton::Left);
    assert_eq!(read(&mut h), (100, 50, 49));
    assert!(!h.cx.read(|cx| reviews.read(cx).all_matching()));
    assert!(!h.drawn("reviews-selection".into()));
    // The note gone, the table moved up.
    let check = h.bounds("reviews-row-0-check".into()).center();
    h.click(check, MouseButton::Left);
    assert_eq!(read(&mut h), (100, 50, 50));
    h.click(select_all, MouseButton::Left);
    assert_eq!(read(&mut h), (100, 50, 0));

    // "Load More" shows the rest, and then reads "All Loaded".
    let more = h.bounds("reviews-top-load-more".into()).center();
    h.click(more, MouseButton::Left);
    assert_eq!(read(&mut h), (100, 100, 0));
    assert!(h.drawn("reviews-row-99".into()));
    h.click(more, MouseButton::Left);
    assert_eq!(read(&mut h), (100, 100, 0));

    // The calendar button opens a calendar; a day picked starts the range
    // of upload days and the next ends it, which applies it and closes the
    // calendar. "Clear Dates" forgets them.
    let dates = h.bounds("reviews-dates".into()).center();
    h.click(dates, MouseButton::Left);
    assert!(h.cx.read(|cx| reviews.read(cx).calendar_open()));
    assert!(h.drawn("reviews-calendar".into()));
    assert!(!h.drawn("reviews-clear-dates".into()));
    let calendar = h.cx.read(|cx| reviews.read(cx).calendar().clone());
    let day = |text: &str| chrono::NaiveDate::parse_from_str(text, "%Y-%m-%d").unwrap();
    h.cx.update(|_, cx| {
        calendar.update(cx, |calendar, cx| {
            calendar.activate_date(day("2026-09-01"), cx)
        })
    });
    h.draw();
    assert!(h.cx.read(|cx| reviews.read(cx).calendar_open()));
    assert_eq!(read(&mut h).0, 100);
    h.cx.update(|_, cx| {
        calendar.update(cx, |calendar, cx| {
            calendar.activate_date(day("2026-09-30"), cx)
        })
    });
    h.draw();
    assert!(!h.cx.read(|cx| reviews.read(cx).calendar_open()));
    assert!(!h.drawn("reviews-calendar".into()));
    h.cx.read(|cx| {
        let view = reviews.read(cx);
        assert_eq!(
            (view.query().from, view.query().to),
            (Some(day("2026-09-01")), Some(day("2026-09-30")))
        );
        assert!(view.results().all(|article| {
            article.uploaded().is_some_and(|uploaded| {
                day("2026-09-01") <= uploaded && uploaded <= day("2026-09-30")
            })
        }));
    });
    let between = read(&mut h).0;
    assert!(0 < between && between < 100);
    let dates = h.bounds("reviews-dates".into()).center();
    h.click(dates, MouseButton::Left);
    let clear = h.bounds("reviews-clear-dates".into()).center();
    h.click(clear, MouseButton::Left);
    assert_eq!(read(&mut h).0, 100);
    assert!(!h.cx.read(|cx| reviews.read(cx).calendar_open()));
    assert_eq!(h.cx.read(|cx| reviews.read(cx).query().from), None);

    // The title search applies on enter, or the Search button.
    let search = h.cx.read(|cx| reviews.read(cx).search().clone());
    h.cx.update(|window, cx| window.focus(&search.read(cx).focus_handle(cx), cx));
    h.draw();
    h.cx.simulate_input("procalcitonin");
    assert_eq!(h.cx.read(|cx| search.read(cx).value()), "procalcitonin");
    assert_eq!(read(&mut h).0, 100);
    h.keys("enter");
    assert_eq!(
        h.cx.read(|cx| reviews.read(cx).query().search.clone()),
        "procalcitonin"
    );
    let found = read(&mut h).0;
    assert!(0 < found && found < 100);
    h.cx.read(|cx| {
        assert!(
            reviews
                .read(cx)
                .results()
                .all(|article| { article.title().to_lowercase().contains("procalcitonin") })
        );
    });
    h.cx.simulate_input(" zebra");
    let button = h.bounds("reviews-search-button".into()).center();
    h.click(button, MouseButton::Left);
    assert_eq!(read(&mut h).0, 0);
    assert!(h.drawn("reviews-empty".into()));
    assert!(!h.drawn("reviews-table".into()));
}

#[gpui_kit::test]
fn a_filter_analysis_pages_split_keeps_its_filters(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let (page, reviews) = filter_analysis_page(&mut h);
    let calendar = h.cx.read(|cx| reviews.read(cx).calendar().clone());
    let day = |text: &str| chrono::NaiveDate::parse_from_str(text, "%Y-%m-%d").unwrap();
    h.cx.update(|_, cx| {
        calendar.update(cx, |calendar, cx| {
            calendar.activate_date(day("2026-09-01"), cx);
            calendar.activate_date(day("2026-09-30"), cx);
        })
    });
    h.draw();
    let found = h.cx.read(|cx| reviews.read(cx).results().len());
    assert!(0 < found && found < 100);
    h.keys("cmd-k right");
    let panes = h.panes();
    assert_eq!(panes.len(), 2);
    let clone = h.cx.read(|cx| {
        panes[1]
            .read(cx)
            .active_item()
            .and_then(|item| item.to_any_view().downcast::<AnalysisPage>().ok())
            .expect("the clone of the Filter analysis page")
    });
    assert_ne!(clone, page);
    let copy = h.cx.read(|cx| clone.read(cx).reviews().clone());
    assert_ne!(copy, reviews);
    h.cx.read(|cx| {
        assert_eq!(copy.read(cx).query(), reviews.read(cx).query());
        assert_eq!(copy.read(cx).results().len(), found);
    });
}

/// The name of the row `id`.
fn row_name_of(h: &mut Harness, id: usize) -> String {
    let tree = h.tree();
    h.cx.read(|cx| {
        tree.read(cx)
            .tree(cx)
            .row(id)
            .map(|level| level.name.to_string())
            .expect("the row")
    })
}

#[gpui_kit::test]
fn an_ai_classifier_box_opens_its_prompt_page(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let classifier_row = h.classifiers_row();
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let classifiers = h.ai_classifiers();
    let (existing, covidence) = h.cx.read(|cx| {
        let groups = classifiers.read(cx).groups();
        (groups[0].1[0].0, groups[1].1[0].0)
    });
    h.include_prompts(&[existing, covidence]);
    let prompt =
        h.cx.read(|cx| classifiers.read(cx).prompts()[existing].clone());
    assert_eq!(prompt.heading.as_deref(), Some("Study Design Criteria"));

    // A click on its box opens "AI Classifier: <heading>" after the 🔬 tab,
    // active; another click shows it rather than opening another.
    let node = h.bounds("tree-level-1-node-0".into()).center();
    h.click(node, MouseButton::Left);
    let title = format!(
        "{}Study Design Criteria",
        prompt_page_prefix(LevelKind::AiClassifiers)
    );
    assert_eq!(title, "AI Classifier: Study Design Criteria");
    assert_eq!(h.active_label(&pane).as_deref(), Some(title.as_str()));
    assert_eq!(h.labels(&pane), strings(&[TREE_TITLE, &title, "A"]));
    h.click(tab, MouseButton::Left);
    h.click(node, MouseButton::Left);
    assert_eq!(h.labels(&pane).len(), 3);
    assert_eq!(h.active_label(&pane).as_deref(), Some(title.as_str()));

    // It shows the prompt, to edit, and nothing else.
    let page = h.cx.read(|cx| {
        pane.read(cx)
            .active_item()
            .and_then(|item| item.to_any_view().downcast::<PromptPage>().ok())
            .expect("the prompt page")
    });
    assert!(h.drawn("prompt-page-editor".into()));
    assert!(!h.drawn("prompt-page-summary".into()));
    let values = |h: &mut Harness| {
        h.cx.read(|cx| {
            let page = page.read(cx);
            (
                page.heading().read(cx).value().to_string(),
                page.classifications().read(cx).classifications(cx),
                page.text().read(cx).value().to_string(),
            )
        })
    };
    assert_eq!(prompt.answer_type.as_deref(), Some(USUAL_ANSWER_TYPE));
    let original = (
        "Study Design Criteria".to_string(),
        Some(Classifications::YesNoMaybe),
        prompt.text.to_string(),
    );
    assert_eq!(values(&mut h), original);
    let dirty = |h: &mut Harness| h.cx.read(|cx| page.read(cx).has_edits(cx));
    assert!(!dirty(&mut h));

    // An edit is saved with cmd-s, as a file is: the prompt changes, and so
    // do the tab and the box on the 🔬 page.
    h.cx.update(|window, cx| {
        let heading = page.read(cx).heading().clone();
        heading.update(cx, |input, cx| {
            input.set_value("Design Criteria", window, cx)
        });
    });
    h.draw();
    assert!(dirty(&mut h));
    h.keys("cmd-s");
    assert!(!dirty(&mut h));
    let saved =
        h.cx.read(|cx| classifiers.read(cx).prompt(&prompt.id).cloned().unwrap());
    assert_eq!(saved.heading.as_deref(), Some("Design Criteria"));
    assert_eq!(saved.text, prompt.text);
    assert_eq!(
        h.active_label(&pane).as_deref(),
        Some("AI Classifier: Design Criteria")
    );

    // Discarding the edits, as the prompt on closing does, puts the
    // prompt back in the editor.
    h.cx.update(|window, cx| {
        let text = page.read(cx).text().clone();
        text.update(cx, |input, cx| {
            input.set_value("Is it a trial?", window, cx)
        });
    });
    h.draw();
    assert!(dirty(&mut h));
    h.cx.update(|window, cx| page.update(cx, |page, cx| page.discard_edits(window, cx)));
    h.draw();
    assert!(!dirty(&mut h));
    assert_eq!(values(&mut h).2, prompt.text.to_string());

    // On the 🔬 page, a box's remove button leaves its prompt out without
    // opening its page.
    h.click(tab, MouseButton::Left);
    let second = h.bounds("tree-level-1-node-1".into());
    h.move_to(second.center(), None);
    let remove = h.bounds("tree-level-1-node-1-remove".into()).center();
    h.click(remove, MouseButton::Left);
    let covidence_id =
        h.cx.read(|cx| classifiers.read(cx).prompts()[covidence].id.clone());
    assert!(!h.cx.read(|cx| {
        classifiers
            .read(cx)
            .is_included(classifier_row, &covidence_id)
    }));
    assert_eq!(h.active_label(&pane).as_deref(), Some(TREE_TITLE));
    assert_eq!(h.labels(&pane).len(), 3);
}

#[gpui_kit::test]
fn a_prompt_pages_allowed_answers_select_picks_its_answers(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let classifiers = h.ai_classifiers();
    let existing = h.cx.read(|cx| classifiers.read(cx).groups()[0].1[0].0);
    h.include_prompts(&[existing]);
    let id =
        h.cx.read(|cx| classifiers.read(cx).prompts()[existing].id.clone());
    let node = h.bounds("tree-level-1-node-0".into()).center();
    h.click(node, MouseButton::Left);
    let page = h.cx.read(|cx| {
        pane.read(cx)
            .active_item()
            .and_then(|item| item.to_any_view().downcast::<PromptPage>().ok())
            .expect("the prompt page")
    });
    let editor = h.cx.read(|cx| page.read(cx).classifications().clone());
    let picked = |h: &mut Harness| {
        h.cx.read(|cx| {
            let editor = editor.read(cx);
            let label = editor.kind_select().read(cx).selected_value().cloned();
            (
                label.map(|label| label.to_string()),
                editor.classifications(cx),
            )
        })
    };
    let saved = |h: &mut Harness| {
        h.cx.read(|cx| {
            classifiers
                .read(cx)
                .prompt(&id)
                .and_then(|prompt| prompt.answer_type.clone())
        })
    };
    let dirty = |h: &mut Harness| h.cx.read(|cx| page.read(cx).has_edits(cx));
    // The select opens on the kind picked, and arrow keys move from it.
    let pick = |h: &mut Harness, kind: ClassificationKind| {
        let at = |kind| ClassificationKind::ALL.iter().position(|k| *k == kind);
        let current = h.cx.read(|cx| {
            let select = editor.read(cx).kind_select().read(cx);
            select.selected_index(cx).map(|ix| ix.row)
        });
        let steps = at(kind).unwrap() as isize - current.map_or(-1, |row| row as isize);
        let key = if steps > 0 { "down " } else { "up " };
        let select = h.bounds("allowed-answers-select".into()).center();
        h.click(select, MouseButton::Left);
        h.keys(&format!("{}enter", key.repeat(steps.unsigned_abs())));
    };
    assert_eq!(
        ClassificationKind::ALL.map(ClassificationKind::label),
        [
            "Yes or No",
            "Yes, No or Maybe",
            "Yes, No or Unsure",
            "Custom text",
            "Any text",
            "Range"
        ]
    );

    // Under "Allowed Answers", the prompt's answers, 'yes' | 'no' |
    // 'maybe', show picked.
    assert!(h.drawn("prompt-page-classifications".into()));
    assert_eq!(
        picked(&mut h),
        (
            Some("Yes, No or Maybe".into()),
            Some(Classifications::YesNoMaybe)
        )
    );
    assert!(!h.drawn("allowed-answers-custom".into()));
    assert!(!h.drawn("allowed-answers-range".into()));
    assert!(!dirty(&mut h));

    // Picking another is an edit, saved as its answer type.
    pick(&mut h, ClassificationKind::YesNoUnsure);
    assert_eq!(picked(&mut h).1, Some(Classifications::YesNoUnsure));
    assert!(dirty(&mut h));
    h.keys("cmd-s");
    assert!(!dirty(&mut h));
    assert_eq!(saved(&mut h).as_deref(), Some("'yes' | 'no' | 'unsure'"));

    // Custom text starts from the answers picked before, one to a row,
    // with "Add Classification" under them.
    pick(&mut h, ClassificationKind::CustomText);
    assert!(h.drawn("allowed-answers-custom".into()));
    let rows = |h: &mut Harness| {
        h.cx.read(|cx| {
            let rows = editor.read(cx).custom_rows();
            rows.iter()
                .map(|row| row.read(cx).value().to_string())
                .collect::<Vec<_>>()
        })
    };
    assert_eq!(rows(&mut h), ["yes", "no", "unsure"]);
    let row = |h: &mut Harness, ix: usize| h.bounds(format!("allowed-answers-custom-{ix}"));
    let add = |h: &mut Harness| h.bounds("add-classification-button".into());
    let (first, second, third) = (row(&mut h, 0), row(&mut h, 1), row(&mut h, 2));
    assert!(first.bottom() <= second.top() && second.bottom() <= third.top());
    assert!(third.bottom() <= add(&mut h).top());
    // Unchanged, they are what was saved.
    assert!(!dirty(&mut h));

    // A row's remove button takes it out.
    let remove = h.bounds("allowed-answers-custom-1-remove".into());
    assert!(remove.left() >= second.left() && remove.right() <= second.right());
    h.click(remove.center(), MouseButton::Left);
    assert_eq!(rows(&mut h), ["yes", "unsure"]);
    assert!(dirty(&mut h));

    // "Add Classification" adds an empty row last, to type in, and enter in
    // a row adds another under it. Commas are a row's own.
    let button = add(&mut h).center();
    h.click(button, MouseButton::Left);
    assert_eq!(rows(&mut h), ["yes", "unsure", ""]);
    h.cx.simulate_input("it's unclear");
    h.keys("enter");
    h.cx.simulate_input("unclear, maybe");
    h.draw();
    assert_eq!(
        rows(&mut h),
        ["yes", "unsure", "it's unclear", "unclear, maybe"]
    );
    // An empty row, or one that repeats another, adds nothing.
    let button = add(&mut h).center();
    h.click(button, MouseButton::Left);
    h.click(button, MouseButton::Left);
    h.cx.simulate_input("yes ");
    h.draw();
    h.keys("cmd-s");
    assert_eq!(
        saved(&mut h).as_deref(),
        Some("'yes' | 'unsure' | 'it\\'s unclear' | 'unclear, maybe'")
    );
    // Saved, the rows show what was: the empty and repeated rows go.
    assert_eq!(
        rows(&mut h),
        ["yes", "unsure", "it's unclear", "unclear, maybe"]
    );
    assert!(!dirty(&mut h));

    // The last row left has no remove button.
    for _ in 0..3 {
        let remove = h.bounds("allowed-answers-custom-0-remove".into()).center();
        h.click(remove, MouseButton::Left);
    }
    assert_eq!(rows(&mut h), ["unclear, maybe"]);
    assert!(!h.drawn("allowed-answers-custom-0-remove".into()));
    h.keys("cmd-s");
    assert_eq!(saved(&mut h).as_deref(), Some("'unclear, maybe'"));

    // A range starts from 1 to 10, its bounds in fields side by side, and
    // is saved in order.
    pick(&mut h, ClassificationKind::Range);
    assert!(!h.drawn("allowed-answers-custom".into()));
    let from = h.bounds("allowed-answers-from".into());
    let to = h.bounds("allowed-answers-to".into());
    assert!(from.right() < to.left());
    assert_eq!(
        picked(&mut h).1,
        Some(Classifications::Range {
            from: Some(1),
            to: Some(10)
        })
    );
    h.cx.update(|window, cx| {
        let (from, to) = {
            let editor = editor.read(cx);
            (editor.from().clone(), editor.to().clone())
        };
        from.update(cx, |input, cx| input.set_value("5", window, cx));
        to.update(cx, |input, cx| input.set_value("0", window, cx));
    });
    h.draw();
    h.keys("cmd-s");
    assert_eq!(saved(&mut h).as_deref(), Some("0 <= number.integer <= 5"));
    let bounds = h.cx.read(|cx| {
        let editor = editor.read(cx);
        (
            editor.from().read(cx).value().to_string(),
            editor.to().read(cx).value().to_string(),
        )
    });
    assert_eq!(bounds, ("0".to_string(), "5".to_string()));
    assert!(!dirty(&mut h));

    // Any text is a string.
    pick(&mut h, ClassificationKind::AnyText);
    assert!(!h.drawn("allowed-answers-range".into()));
    h.keys("cmd-s");
    assert_eq!(saved(&mut h).as_deref(), Some("string"));

    // Discarding an edit puts the saved classifications back.
    pick(&mut h, ClassificationKind::YesNo);
    assert!(dirty(&mut h));
    h.cx.update(|window, cx| page.update(cx, |page, cx| page.discard_edits(window, cx)));
    h.draw();
    assert!(!dirty(&mut h));
    assert_eq!(
        picked(&mut h),
        (Some("Any text".into()), Some(Classifications::AnyText))
    );
}

#[gpui_kit::test]
fn the_ai_classifier_page_lists_the_prompts_to_include(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let classifier_row = h.classifiers_row();
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let add = h.bounds("tree-level-1-add".into()).center();
    h.click(add, MouseButton::Left);
    assert_eq!(h.active_label(&pane).as_deref(), Some("AI Classifier"));

    // The saved prompts, grouped as the web app groups them, none included.
    // Only an unusual answer type shows: "'yes' | 'no' | 'unsure'", not the
    // usual "'yes' | 'no' | 'maybe'".
    let classifiers = h.ai_classifiers();
    let (groups, first, unusual, usual) = h.cx.read(|cx| {
        let classifiers = classifiers.read(cx);
        let groups = classifiers.groups();
        let first = groups[0].1[0].0;
        let prompts = classifiers.prompts();
        let unusual = prompts
            .iter()
            .filter(|prompt| prompt.shown_answer_type().is_some())
            .count();
        let usual = prompts
            .iter()
            .filter(|prompt| prompt.answer_type.as_deref() == Some(USUAL_ANSWER_TYPE))
            .count();
        let groups: Vec<_> = groups
            .into_iter()
            .map(|(group, rows)| (group, rows.len()))
            .collect();
        (groups, first, unusual, usual)
    });
    assert_eq!(
        groups,
        [(PromptGroup::Existing, 26), (PromptGroup::Covidence, 50)]
    );
    assert_eq!((unusual, usual), (7, 68));
    assert_eq!(PromptGroup::Existing.label(), "Prompts");
    assert_eq!(
        PromptGroup::Covidence.label(),
        "Prompts for Systematic reviews"
    );

    // Under the header, "Add Prompt" sits right of the "New prompt"
    // heading, over one new prompt to write, which can't be removed. Then
    // the groups: the prompts open, the prompts for systematic reviews
    // closed.
    let content = h.content(&pane);
    let header = h.bounds("ai-classifiers-header".into());
    let drafts = h.bounds("prompt-drafts".into());
    let button = h.bounds("add-prompt-button".into());
    assert_eq!(header.top(), content.top());
    assert!(button.top() > header.bottom(), "{button:?}");
    assert_eq!(
        (button.top(), button.right()),
        (drafts.top(), drafts.right())
    );
    assert!(button.bottom() < h.bounds("prompt-draft-0".into()).top());
    assert!(!h.drawn("prompt-draft-0-remove".into()));
    assert!(h.drawn(format!("prompt-{first}")));

    // The new prompt takes typing.
    let heading = h.bounds("prompt-draft-0-heading".into()).center();
    h.click(heading, MouseButton::Left);
    h.cx.simulate_input("Population Criteria");
    h.draw();
    let typed = |h: &mut Harness| {
        h.cx.read(|cx| {
            let classifiers = classifiers.read(cx);
            classifiers.drafts()[0].heading.read(cx).value().to_string()
        })
    };
    assert_eq!(typed(&mut h), "Population Criteria");

    // "Add Prompt" adds another; then either can be removed, down to one.
    h.click(button.center(), MouseButton::Left);
    assert_eq!(h.cx.read(|cx| classifiers.read(cx).drafts().len()), 2);
    assert!(h.drawn("prompt-draft-0-remove".into()));
    let remove = h.bounds("prompt-draft-1-remove".into()).center();
    h.click(remove, MouseButton::Left);
    assert_eq!(h.cx.read(|cx| classifiers.read(cx).drafts().len()), 1);
    assert_eq!(typed(&mut h), "Population Criteria");
    assert!(!h.drawn("prompt-draft-0-remove".into()));

    // The open group shows its prompts: the heading over the start of the
    // text, at most three lines of it.
    let row = h.bounds(format!("prompt-{first}"));
    let title = h.bounds(format!("prompt-{first}-heading"));
    let text = h.bounds(format!("prompt-{first}-text"));
    assert!(row.contains(&title.center()) && title.bottom() <= text.top());
    let line = title.size.height;
    assert!(text.size.height <= line * PREVIEW_LINES as f32, "{text:?}");
    let covidence = h.cx.read(|cx| classifiers.read(cx).groups()[1].1[0].0);
    assert!(!h.drawn(format!("prompt-{covidence}")));

    // A click on the row includes the prompt, moving its thumb right.
    let off = h.bounds(format!("prompt-{first}-thumb"));
    h.click(title.center(), MouseButton::Left);
    let on = h.bounds(format!("prompt-{first}-thumb"));
    assert!(on.left() > off.left(), "{off:?} → {on:?}");
    let id =
        h.cx.read(|cx| classifiers.read(cx).prompts()[first].id.clone());
    assert!(h.cx.read(|cx| classifiers.read(cx).is_included(classifier_row, &id)));

    // The chevron shows the whole prompt, and doesn't switch it.
    let expand = h.bounds(format!("prompt-{first}-expand")).center();
    h.click(expand, MouseButton::Left);
    let whole = h.bounds(format!("prompt-{first}-text"));
    assert!(whole.size.height > text.size.height * 2., "{whole:?}");
    assert!(h.cx.read(|cx| classifiers.read(cx).is_included(classifier_row, &id)));
    h.click(expand, MouseButton::Left);
    assert_eq!(h.bounds(format!("prompt-{first}-text")), text);

    // What is included outlives the page, as does the new prompt: close it
    // and open it again, with the plus button that now follows the
    // included prompt's box on the 🔬 page.
    h.keys("cmd-w");
    assert_eq!(h.active_label(&pane).as_deref(), Some(TREE_TITLE));
    let plus = h.bounds("tree-level-1-add-button".into()).center();
    h.click(plus, MouseButton::Left);
    assert_eq!(h.active_label(&pane).as_deref(), Some("AI Classifier"));
    assert_eq!(h.bounds(format!("prompt-{first}-thumb")), on);
    assert_eq!(
        h.cx.read(|cx| classifiers.read(cx).included_count(classifier_row)),
        1
    );
    assert_eq!(typed(&mut h), "Population Criteria");

    // Its heading closes the group, which stays closed when the page opens
    // again.
    let group = h.bounds("prompt-group-0-heading".into()).center();
    h.click(group, MouseButton::Left);
    assert!(!h.drawn(format!("prompt-{first}")));
    h.keys("cmd-w");
    h.click(plus, MouseButton::Left);
    assert!(h.drawn("prompt-group-0-heading".into()));
    assert!(!h.drawn(format!("prompt-{first}")));
}

#[gpui_kit::test]
fn the_data_source_page_switches_sources_on_and_off(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let add = h.bounds("tree-level-0-add".into()).center();
    h.click(add, MouseButton::Left);
    assert_eq!(h.active_label(&pane).as_deref(), Some("Data Source"));

    // The sources, grouped as the web app groups them, all off, for the
    // data sources row it was opened for.
    let tree = h.tree();
    let sources = h.cx.read(|cx| tree.read(cx).data_sources().clone());
    let row = h.sources_row();
    let groups = h.cx.read(|cx| {
        sources
            .read(cx)
            .groups()
            .into_iter()
            .map(|(group, rows)| (group, rows.len()))
            .collect::<Vec<_>>()
    });
    assert_eq!(
        groups,
        [(ImportGroup::DataSource, 3), (ImportGroup::Covidence, 13)]
    );
    let (first, pubmed, openalex, covidence) = h.cx.read(|cx| {
        let sources = sources.read(cx).sources();
        let source = |ix: usize| sources[ix].clone();
        (source(0), source(1), source(2), source(3))
    });
    // The Europe PMC sources show the records they cover under their names;
    // OpenAlex and the Covidence imports show their routes.
    let range = Some(Subtitle::DateRange(EUROPE_PMC_DATE_RANGE.into()));
    assert_eq!(EUROPE_PMC_DATE_RANGE, "2026-01-01 to today");
    assert_eq!(first.display_name(), "Europe PMC preprints");
    assert_eq!(first.subtitle(), range);
    assert_eq!(pubmed.display_name(), "Europe PMC PubMed Mirror");
    assert_eq!(pubmed.subtitle(), range);
    assert_eq!(openalex.display_name(), "OpenAlex");
    assert_eq!(
        openalex.subtitle(),
        Some(Subtitle::Route("/api/datasources/import/openalex".into()))
    );
    assert_eq!(
        covidence.subtitle(),
        Some(Subtitle::Route(covidence.route.clone()))
    );
    let unnamed = forska_workspace::data_sources::DataSource {
        name: None,
        route: "/api/datasources/import/other".into(),
        date_range: None,
    };
    assert_eq!(unnamed.display_name(), unnamed.route);
    assert_eq!(
        unnamed.subtitle(),
        None,
        "an unnamed source shows its route once"
    );
    assert_eq!(ImportGroup::DataSource.label(), "Life Sciences Databases");

    // The "Add Data Source" button sits top right, in the header.
    let content = h.content(&pane);
    let header = h.bounds("data-sources-header".into());
    let button = h.bounds("add-data-source-button".into());
    assert_eq!(header.top(), content.top());
    assert!(button.top() > header.top() && button.bottom() < header.bottom());
    assert!((content.right() - button.right()) <= px(24.), "{button:?}");

    // A click on a row switches it on, moving the thumb right; another
    // switches it off.
    let switch = h.bounds("data-source-0".into()).center();
    let off = h.bounds("data-source-0-thumb".into());
    h.click(switch, MouseButton::Left);
    let on = h.bounds("data-source-0-thumb".into());
    assert!(h.cx.read(|cx| sources.read(cx).is_enabled(row, &first.route)));
    assert!(on.left() > off.left(), "{off:?} → {on:?}");
    h.click(switch, MouseButton::Left);
    assert!(
        !h.cx
            .read(|cx| sources.read(cx).is_enabled(row, &first.route))
    );

    // What is on outlives the page: close it and open it again.
    h.click(switch, MouseButton::Left);
    h.keys("cmd-w");
    assert_eq!(h.active_label(&pane).as_deref(), Some(TREE_TITLE));
    let plus = h.bounds("tree-level-0-add-button".into()).center();
    h.click(plus, MouseButton::Left);
    assert_eq!(h.active_label(&pane).as_deref(), Some("Data Source"));
    assert_eq!(h.bounds("data-source-0-thumb".into()), on);
    assert_eq!(h.cx.read(|cx| sources.read(cx).enabled_count(row)), 1);
}

#[gpui_kit::test]
fn the_add_data_source_button_shows_its_menu_on_hover(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let add = h.bounds("tree-level-0-add".into()).center();
    h.click(add, MouseButton::Left);
    assert_eq!(h.active_label(&pane).as_deref(), Some("Data Source"));
    let page = h.cx.read(|cx| {
        pane.read(cx)
            .active_item()
            .and_then(|item| item.to_any_view().downcast::<LevelPage>().ok())
            .expect("the Data Source page")
    });
    let picked = Rc::new(RefCell::new(Vec::new()));
    let _subscription = h.cx.update(|_, cx| {
        let picked = picked.clone();
        cx.subscribe(&page, move |_, event: &DataSourcesPageEvent, _| {
            picked.borrow_mut().push(*event)
        })
    });
    let button = h.bounds("add-data-source-button".into());
    let menu_shown = |h: &mut Harness| h.drawn("add-data-source-menu".into());
    let entry = |h: &mut Harness, ix: usize| h.bounds(format!("add-data-source-menu-{ix}"));
    let wait = |h: &mut Harness, time| {
        h.cx.executor().advance_clock(time);
        h.draw();
    };

    // "New…", the Europe PMC sources and the locked patient records, the
    // kinds of source to add, and other Forska projects.
    let sources = h.data_sources();
    let labels: Vec<String> = h.cx.read(|cx| {
        sources
            .read(cx)
            .add_menu_entries()
            .iter()
            .map(|entry| entry.label().to_string())
            .collect()
    });
    assert_eq!(
        labels,
        [
            "New…",
            "Europe PMC preprints",
            "Europe PMC PubMed Mirror",
            "Patient Records – Heart Failure Cohort",
            "Patient Records – ECGs",
            "Covidence",
            "Custom Databases",
            "APIs",
            "Websites",
            "Local Data",
            "Other Forska Projects",
        ]
    );

    // Hovering the button opens the menu under it, right-aligned, with
    // the entries in that order and separators between the sections: after
    // "New…", before and after the patient records, and before "Other
    // Forska Projects".
    assert!(!menu_shown(&mut h));
    h.move_to(button.center(), None);
    let menu = h.bounds("add-data-source-menu".into());
    assert!(
        menu.top() > button.bottom() && menu.top() - button.bottom() <= px(8.),
        "{button:?} {menu:?}"
    );
    assert!((menu.right() - button.right()).abs() <= px(1.), "{menu:?}");
    let tops: Vec<Pixels> = (0..labels.len())
        .map(|ix| entry(&mut h, ix).top())
        .collect();
    assert!(tops.is_sorted(), "{tops:?}");
    let step = tops[2] - tops[1];
    for ix in 1..labels.len() {
        let parted = matches!(ix, 1 | 3 | 5 | 10);
        assert_eq!(tops[ix] - tops[ix - 1] > step, parted, "{ix}: {tops:?}");
    }

    // The patient records, and only they, have a lock at their right end,
    // the entries running to the same right edge.
    for ix in 0..labels.len() {
        assert_eq!(
            h.drawn(format!("add-data-source-menu-{ix}-lock")),
            matches!(ix, 3 | 4),
            "{ix}"
        );
    }
    for ix in [3, 4] {
        let row = entry(&mut h, ix);
        let lock = h.bounds(format!("add-data-source-menu-{ix}-lock"));
        assert_eq!(lock.right(), row.right());
        assert_eq!(
            lock.size,
            size(unzoomed(ADD_MENU_LOCK_SIZE), unzoomed(ADD_MENU_LOCK_SIZE))
        );
        assert!((lock.center().y - row.center().y).abs() <= px(0.5));
        assert_eq!(entry(&mut h, 0).right(), row.right());
    }

    // It stays open as the pointer crosses the gap to it and moves down it,
    // and closes a moment after the pointer leaves both.
    let gap = point(button.center().x, (button.bottom() + menu.top()) / 2.);
    h.move_to(gap, None);
    wait(&mut h, ADD_MENU_CLOSE_DELAY / 2);
    let websites = entry(&mut h, 8).center();
    h.move_to(websites, None);
    wait(&mut h, ADD_MENU_CLOSE_DELAY * 2);
    assert!(menu_shown(&mut h));
    let away = point(menu.left() - px(100.), menu.bottom() + px(50.));
    h.move_to(away, None);
    assert!(menu_shown(&mut h));
    wait(&mut h, ADD_MENU_CLOSE_DELAY);
    assert!(!menu_shown(&mut h));

    // A source's entry switches it on and closes the menu.
    h.move_to(button.center(), None);
    let preprints = entry(&mut h, 1).center();
    h.click(preprints, MouseButton::Left);
    assert!(!menu_shown(&mut h));
    assert_eq!(h.sources_on(), ["Europe PMC preprints"]);

    // A kind of source, or a locked source, is reported, and changes
    // nothing else yet.
    let tabs = h.labels(&pane);
    for ix in [5, 4] {
        h.move_to(button.center(), None);
        let center = entry(&mut h, ix).center();
        h.click(center, MouseButton::Left);
        assert!(!menu_shown(&mut h));
    }
    assert_eq!(
        *picked.borrow(),
        [
            DataSourcesPageEvent::Add(NewDataSource::Covidence),
            DataSourcesPageEvent::Locked(LockedSource::Ecgs),
        ]
    );
    assert_eq!(h.labels(&pane), tabs);
    assert_eq!(h.sources_on(), ["Europe PMC preprints"]);

    // A click on the button keeps the menu open after the pointer leaves,
    // and focuses it, so the keys pick from it too.
    h.click(button.center(), MouseButton::Left);
    h.move_to(away, None);
    wait(&mut h, ADD_MENU_CLOSE_DELAY * 2);
    assert!(menu_shown(&mut h));
    h.keys("down down down enter");
    assert!(!menu_shown(&mut h));
    assert_eq!(
        h.sources_on(),
        ["Europe PMC preprints", "Europe PMC PubMed Mirror"]
    );

    // Escape closes it, and so does another click on the button, while the
    // pointer stays on the button.
    h.click(button.center(), MouseButton::Left);
    h.keys("escape");
    assert!(!menu_shown(&mut h));
    h.click(button.center(), MouseButton::Left);
    assert!(menu_shown(&mut h));
    h.click(button.center(), MouseButton::Left);
    assert!(!menu_shown(&mut h));
    assert_eq!(picked.borrow().len(), 2);
}

/// Picks the item `downs` presses of the down key into the menu of the 🔬
/// row at `ix`'s "…" button: 1 "Add Row Above", 2 "Add Row Below", 3 "Row
/// Settings", 4 "Group Row", 5 "Group From Here Down" and, with two or more
/// groups, 6 "Group Settings". The pointer then goes to the page's top left
/// corner, so that it selects no item where the menu opens over it.
fn row_menu(h: &mut Harness, ix: usize, downs: usize) {
    let actions = h.bounds(format!("tree-level-{ix}-actions")).center();
    h.click(actions, MouseButton::Left);
    let page = h.bounds("tree-levels".into());
    h.move_to(page.origin + point(px(4.), px(4.)), None);
    let downs = vec!["down"; downs].join(" ");
    h.keys(&format!("{downs} enter"));
}

/// The ids of the rows the 🔬 page shows, from the top.
fn row_ids(h: &mut Harness) -> Vec<usize> {
    let tree = h.tree();
    h.cx.read(|cx| {
        let levels = tree.read(cx).levels(cx);
        levels.iter().map(|level| level.id).collect()
    })
}

/// The 🔬 rows' tree written out: rows by id, sets as "{G2: … | G3: …}",
/// and the top set's tabs as "G1: … | G2: …".
fn outline(h: &mut Harness) -> String {
    fn items(items: &[Item<Level>]) -> String {
        let parts: Vec<String> = items
            .iter()
            .map(|item| match item {
                Item::Row(row) => row.id.to_string(),
                Item::Set(set) => format!("{{{}}}", groups(set)),
            })
            .collect();
        parts.join(" ")
    }
    fn groups(set: &GroupSet<Level>) -> String {
        let parts: Vec<String> = set
            .groups
            .iter()
            .map(|group| format!("G{}: {}", group.id, items(&group.items)))
            .collect();
        parts.join(" | ")
    }
    let tree = h.tree();
    h.cx.read(|cx| groups(&tree.read(cx).tree(cx).top))
}

/// The borders the 🔬 page last drew, by the id of each set's group shown.
fn group_borders(h: &mut Harness) -> Vec<(usize, Bounds<Pixels>)> {
    let tree = h.tree();
    h.cx.read(|cx| tree.read(cx).group_borders())
}

/// The ids of the groups whose tabs the 🔬 page shows, one for each set.
fn shown_groups(h: &mut Harness) -> Vec<usize> {
    let tree = h.tree();
    h.cx.read(|cx| tree.read(cx).shown_groups(cx))
}

/// Clicks the tab of the group `id`.
fn click_group_tab(h: &mut Harness, id: usize) {
    let tab = h.bounds(format!("tree-group-{id}-tab")).center();
    h.click(tab, MouseButton::Left);
}

/// The 🔬 rows shown laid out, from the top.
fn row_bounds(h: &mut Harness) -> Vec<Bounds<Pixels>> {
    (0..row_ids(h).len())
        .map(|ix| h.bounds(format!("tree-level-{ix}")))
        .collect()
}

#[gpui_kit::test]
fn group_row_on_the_first_row_gives_two_tabs_each_with_a_data_sources_row(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let page = h.bounds("tree-levels".into());
    let ungrouped = row_bounds(&mut h);
    // With the default group alone, no tabs and no borders.
    assert!(group_borders(&mut h).is_empty());
    assert!(!h.drawn("tree-group-tabs".into()));

    // "Group Row", after "Row Settings", on the data sources row: a set of
    // two tabs, Group 2 holding the row and Group 3 a copy, which shows.
    assert_eq!(GROUP_ROW_LABEL, "Group Row");
    row_menu(&mut h, 0, 4);
    assert_eq!(outline(&mut h), "G1: {G2: 1 | G3: 4} 2 3");
    assert_eq!(shown_groups(&mut h), [3]);
    assert_eq!(row_ids(&mut h), [4, 2, 3]);
    // Each tab holds a data sources row with its add box.
    assert!(h.drawn("tree-level-0-add".into()));
    click_group_tab(&mut h, 2);
    assert_eq!(row_ids(&mut h), [1, 2, 3]);
    assert!(h.drawn("tree-level-0-add".into()));

    // One border, around the first row only, in from the page's sides, with
    // the set's two tabs on its top edge, and none for Group 1.
    let rows = row_bounds(&mut h);
    let borders = group_borders(&mut h);
    let [(id, border)] = borders[..] else {
        panic!("one border: {borders:?}");
    };
    assert_eq!(id, 2);
    assert_eq!(border.left(), page.left() + unzoomed(GROUP_INSET));
    assert_eq!(border.right(), page.right() - unzoomed(GROUP_INSET));
    let band = unzoomed(INSERTED_ROW_MARGIN) + unzoomed(GROUP_PADDING);
    assert_eq!(border.top(), rows[0].top() - band);
    assert_eq!(border.bottom(), rows[0].bottom() + band);
    assert!(border.bottom() < rows[1].top());
    assert!(!h.drawn("tree-group-1-tab".into()));
    let (tab2, tab3) = (
        h.bounds("tree-group-2-tab".into()),
        h.bounds("tree-group-3-tab".into()),
    );
    assert_eq!(tab2.left(), border.left() + unzoomed(GROUP_TAB_INSET));
    assert_eq!(tab3.left(), tab2.right() + unzoomed(GROUP_TAB_GAP));
    // The tab shown covers the border's edge; the other stops at it.
    assert_eq!(tab2.bottom(), border.top() + unzoomed(GROUP_BORDER));
    assert_eq!(tab3.bottom(), border.top());
    assert_eq!(
        tab2.top(),
        page.top() + unzoomed(TOP_BAR_HEIGHT) + unzoomed(GROUP_PADDING)
    );
    // The rows are in from the border, and the first lower by the tabs.
    for (ix, row) in rows.iter().enumerate() {
        assert_eq!(
            row.left(),
            border.left() + unzoomed(GROUP_PADDING),
            "row {ix}"
        );
    }
    assert_eq!(
        rows[0].top(),
        ungrouped[0].top() + unzoomed(GROUP_PADDING) * 2. + unzoomed(GROUP_TAB_HEIGHT)
    );
    // The arrows run between the rows shown: from the first tab's sources.
    h.switch_on(&[0]);
    let existing = h.existing_prompts();
    h.include_prompts(&existing[..1]);
    let tree = h.tree();
    assert_eq!(h.cx.read(|cx| tree.read(cx).edges().len()), 1);
    click_group_tab(&mut h, 3);
    assert_eq!(h.cx.read(|cx| tree.read(cx).edges().len()), 0);
}

#[gpui_kit::test]
fn group_from_here_down_on_the_first_row_outlines_every_row_with_two_tabs(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let page = h.bounds("tree-levels".into());
    // A source on and a prompt included, which the copy takes.
    h.switch_on(&[0]);
    let existing = h.existing_prompts();
    h.include_prompts(&existing[..1]);
    let (sources, classifiers) = (h.data_sources(), h.ai_classifiers());

    assert_eq!(GROUP_FROM_HERE_DOWN_LABEL, "Group From Here Down");
    row_menu(&mut h, 0, 5);
    assert_eq!(outline(&mut h), "G1: 1 2 3 | G2: 4 5 6");
    assert_eq!(shown_groups(&mut h), [2]);
    let tabs = h.bounds("tree-group-tabs".into());
    for id in [1, 2] {
        assert!(tabs.contains(&h.bounds(format!("tree-group-{id}-tab")).center()));
    }
    // One border, around every row.
    let rows = row_bounds(&mut h);
    let borders = group_borders(&mut h);
    let [(2, border)] = borders[..] else {
        panic!("one border, Group 2's: {borders:?}");
    };
    assert_eq!(border.left(), page.left() + unzoomed(GROUP_INSET));
    assert!(border.top() < rows[0].top() && border.bottom() > rows[2].bottom());
    // The copy has what was set: its source and its prompt.
    assert!(h.drawn("tree-level-0-node-0".into()));
    assert!(h.drawn("tree-level-1-node-0".into()));
    h.cx.read(|cx| {
        let first = sources.read(cx).sources()[0].route.clone();
        assert!(sources.read(cx).is_enabled(4, &first));
        let prompt = classifiers.read(cx).prompts()[existing[0]].id.clone();
        assert!(classifiers.read(cx).is_included(5, &prompt));
    });

    // Copies are their own: a second source on in Group 2's tab leaves
    // Group 1's as it was.
    h.switch_on(&[1]);
    assert!(h.drawn("tree-level-0-node-1".into()));
    click_group_tab(&mut h, 1);
    assert_eq!(row_ids(&mut h), [1, 2, 3]);
    assert!(h.drawn("tree-level-0-node-0".into()));
    assert!(!h.drawn("tree-level-0-node-1".into()));
    assert_eq!(group_borders(&mut h)[0].0, 1);

    // "Group From Here Down" on a tab's top row adds a third tab, a copy of
    // that tab, after it, which shows.
    click_group_tab(&mut h, 2);
    row_menu(&mut h, 0, 5);
    assert_eq!(outline(&mut h), "G1: 1 2 3 | G2: 4 5 6 | G3: 7 8 9");
    assert_eq!(shown_groups(&mut h), [3]);
    assert!(h.drawn("tree-level-0-node-1".into()));
}

#[gpui_kit::test]
fn grouping_the_second_row_leaves_the_rows_above_it(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);

    // "Group Row": a border around the AI Classifiers row alone, the data
    // sources row above it and the AI analysis row under it outside.
    row_menu(&mut h, 1, 4);
    assert_eq!(outline(&mut h), "G1: 1 {G2: 2 | G3: 4} 3");
    let rows = row_bounds(&mut h);
    let [(3, border)] = group_borders(&mut h)[..] else {
        panic!("one border");
    };
    assert!(border.top() > rows[0].bottom() && border.top() < rows[1].top());
    assert!(border.bottom() > rows[1].bottom() && border.bottom() < rows[2].top());
    // Its tabs over its row, not in a strip over the first.
    assert!(!h.drawn("tree-group-tabs".into()));
    assert!(h.bounds("tree-group-2-tab".into()).top() > rows[0].bottom());

    // "Group Row" on the row under it, the AI analysis row: a set around it
    // alone, beside the first.
    row_menu(&mut h, 2, 4);
    assert_eq!(outline(&mut h), "G1: 1 {G2: 2 | G3: 4} {G4: 3 | G5: 5}");
}

#[gpui_kit::test]
fn group_from_here_down_is_disabled_with_nothing_under_the_row(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let tree = h.tree();
    let setup = h.cx.read(|cx| tree.read(cx).setup().clone());
    let offered = |h: &mut Harness, id: usize| {
        h.cx.read(|cx| setup.levels.read(cx).can_group_from_here_down(id))
    };
    let pick = |h: &mut Harness, ix: usize, keys: &str| {
        let actions = h.bounds(format!("tree-level-{ix}-actions")).center();
        h.click(actions, MouseButton::Left);
        h.keys(keys);
    };

    // On the page's last row it would group the row alone, as "Group Row"
    // does: it is disabled, and the keys pass over it, as over a disabled
    // "Remove Row". Up from the bottom, past "Remove Row", is "Group Row".
    assert!(offered(&mut h, 1) && offered(&mut h, 2));
    assert!(!offered(&mut h, 3));
    pick(&mut h, 2, "up up enter");
    assert_eq!(outline(&mut h), "G1: 1 2 {G2: 3 | G3: 4}");

    // A bottom row alone in its tab stands for its set, the last item too:
    // down past "Group Row", the keys go to "Group Settings".
    assert!(!offered(&mut h, 3) && !offered(&mut h, 4));
    row_menu(&mut h, 2, 5);
    assert_eq!(
        h.active_label(&pane).as_deref(),
        Some("Group Settings: Group 3")
    );
    assert_eq!(outline(&mut h), "G1: 1 2 {G2: 3 | G3: 4}");
    h.click(tab, MouseButton::Left);
    close_group_tab(&mut h, 3);
    assert_eq!(outline(&mut h), "G1: 1 2 3");

    // The last row of a tab of several, likewise; the tab's top row takes
    // the whole tab, and gives its set a third tab.
    row_menu(&mut h, 1, 5);
    assert_eq!(outline(&mut h), "G1: 1 {G4: 2 3 | G5: 5 6}");
    assert_eq!(row_ids(&mut h), [1, 5, 6]);
    assert!(!offered(&mut h, 6) && !offered(&mut h, 3));
    assert!(offered(&mut h, 5));
    row_menu(&mut h, 1, 5);
    assert_eq!(outline(&mut h), "G1: 1 {G4: 2 3 | G5: 5 6 | G6: 7 8}");
}

#[gpui_kit::test]
fn group_from_here_down_on_the_second_row_leaves_the_rows_above_it(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    // From the AI Classifiers row down: a set around it and the AI analysis
    // row, the data sources row above outside.
    row_menu(&mut h, 1, 5);
    assert_eq!(outline(&mut h), "G1: 1 {G2: 2 3 | G3: 4 5}");
    let rows = row_bounds(&mut h);
    let [(3, border)] = group_borders(&mut h)[..] else {
        panic!("one border");
    };
    assert!(border.top() > rows[0].bottom());
    assert!(border.bottom() > rows[2].bottom());
}

#[gpui_kit::test]
fn group_from_here_down_on_a_row_alone_in_its_tab_groups_its_set_with_every_tab(
    cx: &mut TestAppContext,
) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let page = h.bounds("tree-levels".into());
    // The AI Classifiers row alone in Group 3's tab, shown: "Group From Here
    // Down" on it groups its set and the row under it, every tab with them.
    row_menu(&mut h, 1, 4);
    assert_eq!(outline(&mut h), "G1: 1 {G2: 2 | G3: 4} 3");
    row_menu(&mut h, 1, 5);
    assert_eq!(
        outline(&mut h),
        "G1: 1 {G4: {G2: 2 | G3: 4} 3 | G5: {G6: 5 | G7: 6} 7}"
    );
    // The copy shows, and in it the copy of the tab that showed.
    assert_eq!(shown_groups(&mut h), [5, 7]);
    assert_eq!(row_ids(&mut h), [1, 6, 7]);

    // The data sources row alone in its tab too: on the first row, the
    // whole tree, Group 1 given a tab, a copy of it with every set in it.
    row_menu(&mut h, 0, 4);
    assert_eq!(shown_groups(&mut h), [9, 5, 7]);
    assert_eq!(row_ids(&mut h), [8, 6, 7]);
    h.switch_on(&[0]);
    row_menu(&mut h, 0, 5);
    assert_eq!(
        outline(&mut h),
        "G1: {G8: 1 | G9: 8} {G4: {G2: 2 | G3: 4} 3 | G5: {G6: 5 | G7: 6} 7} \
         | G10: {G11: 9 | G12: 10} {G13: {G14: 11 | G15: 12} 13 | G16: {G17: 14 | G18: 15} 16}"
    );
    // The copies of the rows that showed, the source on in its copy.
    assert_eq!(shown_groups(&mut h), [10, 12, 16, 18]);
    assert_eq!(row_ids(&mut h), [10, 15, 16]);
    assert!(h.drawn("tree-level-0-node-0".into()));
    // An outer border with Group 1's and Group 10's tabs, around every row,
    // and the sets inside it a step in.
    let tabs = h.bounds("tree-group-tabs".into());
    for id in [1, 10] {
        assert!(tabs.contains(&h.bounds(format!("tree-group-{id}-tab")).center()));
    }
    let rows = row_bounds(&mut h);
    let borders = group_borders(&mut h);
    let [(10, outer), (12, first), (16, second), (18, third)] = borders[..] else {
        panic!("four borders: {borders:?}");
    };
    assert_eq!(outer.left(), page.left() + unzoomed(GROUP_INSET));
    assert!(outer.top() < rows[0].top() && outer.bottom() > rows[2].bottom());
    assert_eq!(first.left(), outer.left() + unzoomed(GROUP_NEST_INSET));
    assert_eq!(second.left(), first.left());
    assert_eq!(third.left(), second.left() + unzoomed(GROUP_NEST_INSET));
    // Group 1's tab shows the original as it was.
    click_group_tab(&mut h, 1);
    assert_eq!(shown_groups(&mut h), [1, 9, 5, 7]);
    assert_eq!(row_ids(&mut h), [8, 6, 7]);

    // "Group Row" on a row alone in its tab still gives its set a tab.
    click_group_tab(&mut h, 10);
    row_menu(&mut h, 0, 4);
    let tree = h.tree();
    assert_eq!(
        h.cx.read(|cx| tree.read(cx).tree(cx).tabs_of(12)),
        [11, 12, 19]
    );
    assert_eq!(shown_groups(&mut h), [10, 19, 16, 18]);
}

/// Clicks the close button on the tab of the group `id`, the pointer over
/// the tab first, as it would be.
fn close_group_tab(h: &mut Harness, id: usize) {
    let tab = h.bounds(format!("tree-group-{id}-tab")).center();
    h.move_to(tab, None);
    let close = h.bounds(format!("tree-group-{id}-tab-close")).center();
    h.click(close, MouseButton::Left);
}

/// Presses and releases at `position` without moving the pointer there.
fn press_in_place(h: &mut Harness, position: Point<Pixels>) {
    h.press(position, MouseButton::Left, 1);
    h.release(position, MouseButton::Left, 1);
}

#[gpui_kit::test]
fn a_group_tabs_close_button_shows_while_the_pointer_is_over_the_tab_and_removes_the_group(
    cx: &mut TestAppContext,
) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let page = h.bounds("tree-levels".into());
    // Four tabs around every row: "Group From Here Down" on the first row,
    // then on each copy's.
    for _ in 0..3 {
        row_menu(&mut h, 0, 5);
    }
    let four = "G1: 1 2 3 | G2: 4 5 6 | G3: 7 8 9 | G4: 10 11 12";
    assert_eq!(outline(&mut h), four);
    assert_eq!(shown_groups(&mut h), [4]);

    // Each tab keeps room for its close button after its name: a 16px
    // square, two pixels in from the tab's right end, centred on its
    // height.
    let away = point(page.left() + px(4.), page.bottom() - px(4.));
    h.move_to(away, None);
    let (tab3, label3, close3) = (
        h.bounds("tree-group-3-tab".into()),
        h.bounds("tree-group-3-tab-label".into()),
        h.bounds("tree-group-3-tab-close".into()),
    );
    assert_eq!(
        close3.size,
        size(
            unzoomed(GROUP_TAB_CLOSE_SIZE),
            unzoomed(GROUP_TAB_CLOSE_SIZE)
        )
    );
    assert_eq!(close3.right(), tab3.right() - px(2.));
    assert_eq!(close3.center().y, tab3.center().y);
    assert!(label3.right() < close3.left());

    // Without the pointer over the tab, its close button doesn't show: a
    // press where it would be is the tab's, and shows it.
    press_in_place(&mut h, close3.center());
    assert_eq!(shown_groups(&mut h), [3]);
    assert_eq!(outline(&mut h), four);
    // With the pointer over the tab, the name stays where it was, and once
    // the pointer leaves, the button goes again.
    h.move_to(away, None);
    let (tab3, label3, close3) = (
        h.bounds("tree-group-3-tab".into()),
        h.bounds("tree-group-3-tab-label".into()),
        h.bounds("tree-group-3-tab-close".into()),
    );
    h.move_to(tab3.center(), None);
    assert_eq!(h.bounds("tree-group-3-tab-label".into()), label3);
    h.move_to(away, None);
    press_in_place(&mut h, close3.center());
    assert_eq!(outline(&mut h), four);

    // Over a tab not shown, its button shows, and a press on it removes
    // the group without showing it first: the tab shown stays.
    let (tab2, close2) = (
        h.bounds("tree-group-2-tab".into()).center(),
        h.bounds("tree-group-2-tab-close".into()).center(),
    );
    h.move_to(tab2, None);
    press_in_place(&mut h, close2);
    assert_eq!(outline(&mut h), "G1: 1 2 3 | G3: 7 8 9 | G4: 10 11 12");
    assert_eq!(shown_groups(&mut h), [3]);

    // The tab shown goes for the one shown before it, as a pane's active
    // tab goes for the tab active before it: Group 1, picked after
    // Group 3, rather than Group 3 beside it.
    click_group_tab(&mut h, 1);
    click_group_tab(&mut h, 4);
    close_group_tab(&mut h, 4);
    assert_eq!(outline(&mut h), "G1: 1 2 3 | G3: 7 8 9");
    assert_eq!(shown_groups(&mut h), [1]);
    assert_eq!(row_ids(&mut h), [1, 2, 3]);

    // The default group's set left with one tab shows none.
    close_group_tab(&mut h, 3);
    assert_eq!(outline(&mut h), "G1: 1 2 3");
    assert!(!h.drawn("tree-group-tabs".into()));
    assert!(group_borders(&mut h).is_empty());

    // A set in the rows left with one tab gives way to its rows: the AI
    // Classifiers row grouped, and the copy, shown, closed, the original row
    // shows in its place.
    row_menu(&mut h, 1, 4);
    assert_eq!(outline(&mut h), "G1: 1 {G5: 2 | G6: 13} 3");
    assert_eq!(shown_groups(&mut h), [6]);
    close_group_tab(&mut h, 6);
    assert_eq!(outline(&mut h), "G1: 1 2 3");
    assert!(shown_groups(&mut h).is_empty());
    assert_eq!(row_ids(&mut h), [1, 2, 3]);
}

#[gpui_kit::test]
fn a_page_that_showed_a_removed_tab_shows_the_one_left_of_it_or_else_right(
    cx: &mut TestAppContext,
) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    // Two splits before there are groups: their clones have picked no tab.
    h.keys("cmd-k right");
    h.keys("cmd-k right");
    let pages: Vec<Entity<TreeItem>> = {
        let panes = h.panes();
        h.cx.read(|cx| {
            panes
                .iter()
                .map(|pane| {
                    pane.read(cx)
                        .items()
                        .find_map(|item| item.to_any_view().downcast::<TreeItem>().ok())
                        .expect("a 🔬 page")
                })
                .collect()
        })
    };
    let [first, second, _] = &pages[..] else {
        panic!("three 🔬 pages");
    };
    let shown_on = |h: &mut Harness| -> Vec<Vec<usize>> {
        h.cx.read(|cx| {
            pages
                .iter()
                .map(|page| page.read(cx).shown_groups(cx))
                .collect()
        })
    };
    // Four tabs, made on the first page, which shows the last; the others
    // show the first.
    for id in [1, 4, 7] {
        first.update_in(&mut h.cx, |page, _, cx| page.group_from_here_down(id, cx));
    }
    h.draw();
    assert_eq!(shown_on(&mut h), [[4], [1], [1]]);

    // On the second page, Group 3 shown, then closed: with no other tab
    // shown there before, the one left of it, Group 2, rather than the
    // first. The other pages keep theirs.
    second.update_in(&mut h.cx, |page, _, cx| page.show_group(3, cx));
    second.update_in(&mut h.cx, |page, _, cx| page.remove_group(3, cx));
    h.draw();
    assert_eq!(shown_on(&mut h), [[4], [2], [1]]);

    // Group 1 removed, as its Group Settings page does: the third page,
    // which showed it as the first tab, shows the one right of it.
    let setup = h.cx.read(|cx| first.read(cx).setup().clone());
    h.cx.update(|_, cx| {
        setup
            .levels
            .update(cx, |levels, cx| levels.remove_group(1, cx))
    });
    h.draw();
    assert_eq!(shown_on(&mut h), [[4], [2], [2]]);
}

#[gpui_kit::test]
fn a_set_nests_inside_a_tab_and_its_tabs_stack(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let page = h.bounds("tree-levels".into());
    // Group 1 and Group 2 around every row, then in Group 2's tab, the AI
    // Classifiers row grouped: a set inside the tab.
    row_menu(&mut h, 0, 5);
    row_menu(&mut h, 1, 4);
    assert_eq!(outline(&mut h), "G1: 1 2 3 | G2: 4 {G3: 5 | G4: 7} 6");
    assert_eq!(shown_groups(&mut h), [2, 4]);
    let (outer, inner) = (group_borders(&mut h)[0].1, group_borders(&mut h)[1].1);
    assert_eq!(outer.left(), page.left() + unzoomed(GROUP_INSET));
    assert_eq!(inner.left(), outer.left() + unzoomed(GROUP_NEST_INSET));
    let row = h.bounds("tree-level-1".into());
    assert!(inner.top() < row.top() && inner.bottom() > row.bottom());
    // Every row is a padding in from the innermost border.
    assert_eq!(row.left(), inner.left() + unzoomed(GROUP_PADDING));

    // Grouped again on the tab's first row, a set there starts with
    // Group 2's: its tabs beside the outer set's, a step down, on its own
    // border.
    row_menu(&mut h, 0, 4);
    assert_eq!(
        outline(&mut h),
        "G1: 1 2 3 | G2: {G5: 4 | G6: 8} {G3: 5 | G4: 7} 6"
    );
    let (outer_tabs, inner_tab) = (
        h.bounds("tree-group-set-1".into()),
        h.bounds("tree-group-5-tab".into()),
    );
    assert_eq!(
        inner_tab.left(),
        outer_tabs.right() + unzoomed(GROUP_TAB_GAP)
    );
    assert_eq!(
        inner_tab.top(),
        outer_tabs.top() + unzoomed(GROUP_TAB_HEIGHT) + unzoomed(GROUP_PADDING)
    );
    let first = h.bounds("tree-level-0".into());
    let (_, nested) = group_borders(&mut h)[1];
    assert_eq!(inner_tab.bottom(), nested.top());
    assert!(nested.bottom() < h.bounds("tree-level-1".into()).top());
    assert!(nested.top() < first.top());

    // A split's clone shows the same tabs, then each page its own.
    h.click(tab, MouseButton::Left);
    h.keys("cmd-k right");
    let right = {
        let panes = h.panes();
        h.cx.read(|cx| {
            panes[1]
                .read(cx)
                .active_item()
                .and_then(|item| item.to_any_view().downcast::<TreeItem>().ok())
                .expect("the 🔬 page's clone")
        })
    };
    let tree = h.tree();
    let shown =
        |h: &mut Harness, page: &Entity<TreeItem>| h.cx.read(|cx| page.read(cx).shown_groups(cx));
    assert_eq!(shown(&mut h, &right), shown(&mut h, &tree));
    right.update_in(&mut h.cx, |page, _, cx| page.show_group(1, cx));
    h.draw();
    assert_eq!(shown(&mut h, &right), [1]);
    assert_eq!(shown(&mut h, &tree), [2, 6, 4]);
}

#[gpui_kit::test]
fn tabs_switch_between_copies_edited_apart(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let pane = h.active_pane();
    let existing = h.existing_prompts();
    h.switch_on(&[0]);
    h.include_prompts(&existing[..1]);
    let classifiers = h.ai_classifiers();

    // "Group Row" on the AI Classifiers row: the copy shows, with the prompt.
    row_menu(&mut h, 1, 4);
    assert_eq!(outline(&mut h), "G1: 1 {G2: 2 | G3: 4} 3");
    assert!(h.drawn("tree-level-1-node-0".into()));
    // Another prompt in the copy, by its row's AI Classifier page.
    let copy = row_ids(&mut h)[1];
    h.cx.update(|_, cx| {
        classifiers.update(cx, |classifiers, cx| {
            let id = classifiers.prompts()[existing[1]].id.clone();
            classifiers.toggle(copy, &id, cx)
        })
    });
    h.draw();
    assert!(h.drawn("tree-level-1-node-1".into()));
    // Made an AI analysis row, the copy shows its add box; Group 2's tab
    // shows the AI Classifiers row with its one prompt.
    let tree = h.tree();
    tree.update_in(&mut h.cx, |tree, _, cx| {
        tree.set_level_kind(copy, LevelKind::AiAnalysis, cx)
    });
    h.draw();
    assert!(h.drawn("tree-level-1-add".into()));
    click_group_tab(&mut h, 2);
    assert!(h.drawn("tree-level-1-node-0".into()));
    assert!(!h.drawn("tree-level-1-node-1".into()));
    assert_eq!(h.active_label(&pane).as_deref(), Some(TREE_TITLE));
    // The page keeps the focus as the rows change.
    assert!(h.pane_focused(&pane));
}

#[gpui_kit::test]
fn each_data_sources_row_has_its_own_sources(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    // Two tabs, each with a data sources row.
    row_menu(&mut h, 0, 4);
    assert_eq!(row_ids(&mut h)[0], 4);
    // The copy's add box opens its Data Source page, whose switch turns a
    // source on for it alone.
    let add = h.bounds("tree-level-0-add".into()).center();
    h.click(add, MouseButton::Left);
    assert_eq!(h.active_label(&pane).as_deref(), Some("Data Source"));
    let switch = h.bounds("data-source-0".into()).center();
    h.click(switch, MouseButton::Left);
    h.click(tab, MouseButton::Left);
    assert!(h.drawn("tree-level-0-node-0".into()));
    click_group_tab(&mut h, 2);
    assert!(h.drawn("tree-level-0-add".into()));
    // Group 2's row opens a Data Source page of its own, all off.
    let add = h.bounds("tree-level-0-add".into()).center();
    h.click(add, MouseButton::Left);
    let pages = h.labels(&pane);
    assert_eq!(
        pages.iter().filter(|label| *label == "Data Source").count(),
        2
    );
    let sources = h.data_sources();
    h.cx.read(|cx| {
        let sources = sources.read(cx);
        assert_eq!(sources.enabled_count(1), 0);
        assert_eq!(sources.enabled_count(4), 1);
        let first = sources.sources()[0].route.clone();
        assert!(sources.is_enabled_anywhere(&first));
    });
}

#[gpui_kit::test]
fn removing_a_tabs_last_row_removes_it_and_a_lone_tab_dissolves(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let ungrouped = row_bounds(&mut h);
    let tree = h.tree();
    // The AI Classifiers row in tabs of three, the third showing.
    row_menu(&mut h, 1, 4);
    row_menu(&mut h, 1, 4);
    assert_eq!(outline(&mut h), "G1: 1 {G2: 2 | G3: 4 | G4: 5} 3");
    assert_eq!(shown_groups(&mut h), [4]);

    // "Group Settings" opens the page of the group whose tab the row is on;
    // for a row in no set, Group 1's, which can't be removed. Its name's
    // field is under "Group Name".
    assert_eq!(GROUP_SETTINGS_TITLE, "Group Settings");
    assert_eq!(GROUP_NAME_FIELD_LABEL, "Group Name");
    row_menu(&mut h, 1, 6);
    assert_eq!(
        h.active_label(&pane).as_deref(),
        Some("Group Settings: Group 4")
    );
    assert!(h.drawn("group-settings-remove".into()));
    h.click(tab, MouseButton::Left);
    row_menu(&mut h, 0, 6);
    assert_eq!(
        h.active_label(&pane).as_deref(),
        Some("Group Settings: Group 1")
    );
    assert!(!h.drawn("group-settings-remove".into()));
    // Renamed there, the tab follows.
    let page = h.cx.read(|cx| {
        pane.read(cx)
            .active_item()
            .and_then(|item| item.to_any_view().downcast::<GroupSettingsPage>().ok())
            .expect("a Group Settings page")
    });
    h.click(tab, MouseButton::Left);
    row_menu(&mut h, 1, 6);
    let page4 = h.cx.read(|cx| {
        pane.read(cx)
            .active_item()
            .and_then(|item| item.to_any_view().downcast::<GroupSettingsPage>().ok())
            .expect("a Group Settings page")
    });
    let input = h.cx.read(|cx| page4.read(cx).name().clone());
    h.cx.update(|window, cx| {
        input.update(cx, |input, cx| input.set_value("", window, cx));
        window.focus(&input.read(cx).focus_handle(cx), cx);
    });
    h.draw();
    h.cx.simulate_input("Extraction");
    h.draw();
    assert_eq!(
        h.active_label(&pane).as_deref(),
        Some("Group Settings: Extraction")
    );
    let _ = page;

    // "Remove Group" removes the tab and its row; the page shows the first
    // tab of the set.
    assert_eq!(REMOVE_GROUP_LABEL, "Remove Group");
    let remove = h.bounds("group-settings-remove".into()).center();
    h.click(remove, MouseButton::Left);
    assert_eq!(
        h.active_label(&pane).as_deref(),
        Some("Group Settings: removed")
    );
    h.click(tab, MouseButton::Left);
    assert_eq!(outline(&mut h), "G1: 1 {G2: 2 | G3: 4} 3");
    // Removing a tab's last row removes the tab, and the set, left with
    // one, gives way to its rows.
    click_group_tab(&mut h, 3);
    let last = h.bounds("tree-level-1-actions".into()).center();
    h.click(last, MouseButton::Left);
    h.keys("up enter");
    assert_eq!(outline(&mut h), "G1: 1 2 3");
    assert!(group_borders(&mut h).is_empty());
    assert!(!h.drawn("tree-group-2-tab".into()));
    assert_eq!(row_bounds(&mut h), ungrouped);
    let _ = tree;
}

#[gpui_kit::test]
fn rows_are_added_and_dragged_within_their_sequence(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    // The AI Classifiers row in a set; "Add Row Below" on it adds to its tab.
    row_menu(&mut h, 1, 4);
    row_menu(&mut h, 1, 2);
    assert_eq!(outline(&mut h), "G1: 1 {G2: 2 | G3: 4 5} 3");
    // In edit mode, the insert button under the tab's last row adds to the
    // tab too, and those under the data sources row to Group 1.
    let edit = h.bounds("tree-edit-rows".into()).center();
    h.click(edit, MouseButton::Left);
    let insert = h.bounds("tree-level-2-insert-below".into()).center();
    h.click(insert, MouseButton::Left);
    assert_eq!(outline(&mut h), "G1: 1 {G2: 2 | G3: 4 5 6} 3");
    let insert = h.bounds("tree-level-0-insert-below".into()).center();
    h.click(insert, MouseButton::Left);
    assert_eq!(outline(&mut h), "G1: 1 7 {G2: 2 | G3: 4 5 6} 3");
    // With another row in the tab, its rows between its first and last
    // trade places, with each other only.
    assert!(!h.drawn("tree-level-3-drag-handle".into()));
    let insert = h.bounds("tree-level-3-insert-below".into()).center();
    h.click(insert, MouseButton::Left);
    assert_eq!(outline(&mut h), "G1: 1 7 {G2: 2 | G3: 4 5 8 6} 3");
    let handle = h.bounds("tree-level-3-drag-handle".into()).center();
    let target = h.bounds("tree-level-4".into()).center().y + px(10.);
    h.drag(handle, point(handle.x, target));
    assert_eq!(outline(&mut h), "G1: 1 7 {G2: 2 | G3: 4 8 5 6} 3");
    // In Group 1, the only row between its first and last is the new one,
    // beside the set: it has no row to trade places with.
    assert!(!h.drawn("tree-level-1-drag-handle".into()));
}

#[gpui_kit::test]
fn a_rows_bands_span_the_page_under_the_borders(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let tree = h.tree();
    let page = h.bounds("tree-levels".into());
    row_menu(&mut h, 1, 4);
    let (_, border) = group_borders(&mut h)[0];

    // Over a grouped row's "…" button, its band spans the page, past the
    // border, from as far above its boxes to as far below.
    let actions = h.bounds("tree-level-1-actions".into()).center();
    h.move_to(actions, None);
    let row = h.bounds("tree-level-1".into());
    let band =
        h.cx.read(|cx| tree.read(cx).row_highlight())
            .expect("a band");
    assert_eq!((band.left(), band.right()), (page.left(), page.right()));
    assert!(band.left() < border.left() && border.right() < band.right());
    assert_eq!(row.top() - band.top(), unzoomed(INSERTED_ROW_MARGIN));
    assert!(band.top() > border.top() && band.bottom() < border.bottom());

    // So does the band of a row inserted while it is new.
    let edit = h.bounds("tree-edit-rows".into()).center();
    h.click(edit, MouseButton::Left);
    let insert = h.bounds("tree-level-1-insert-below".into()).center();
    h.click(insert, MouseButton::Left);
    let new = row_ids(&mut h)[2];
    let row = h.bounds("tree-level-2".into());
    let bands = h.cx.read(|cx| tree.read(cx).new_row_bands());
    let [(id, band)] = bands[..] else {
        panic!("one new row's band: {bands:?}");
    };
    assert_eq!(id, new);
    assert_eq!((band.left(), band.right()), (page.left(), page.right()));
    assert_eq!((band.top(), band.bottom()), (row.top(), row.bottom()));
    h.click(edit, MouseButton::Left);
    h.cx.executor().advance_clock(NEW_ROW_FADE);
    h.draw();
    assert!(h.cx.read(|cx| tree.read(cx).new_row_bands()).is_empty());
}

#[gpui_kit::test]
fn the_json_mirrors_the_tree_and_edits_to_it_apply(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tree = h.tree();
    let right = h.json_beside_tree();
    let error = |h: &mut Harness| {
        let layout = h.tree_layout();
        h.cx.read(|cx| layout.read(cx).error().map(|error| error.to_string()))
    };
    // With the default group alone, as before there were groups.
    assert!(!h.json_text(&right).contains("groups"));
    // A set made on the 🔬 page shows as an item of the rows.
    let classifiers = row_ids(&mut h)[1];
    tree.update_in(&mut h.cx, |tree, _, cx| tree.group_row(classifiers, cx));
    h.draw();
    let text = h.json_text(&right);
    assert_eq!(text, h.layout().to_json());
    let value: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(value["rows"][1]["groups"][0]["id"], 2);
    assert_eq!(value["rows"][1]["groups"][1]["rows"][0]["id"], 4);

    // An edit applies at once: Group 3 renamed and a third tab typed in.
    let mut edited = h.layout();
    if let Item::Set(set) = &mut edited.tree.top.groups[0].items[1] {
        set.groups[1].name = "Extraction".into();
        let mut third = set.groups[1].clone();
        third.id = 9;
        third.name = "Group 9".into();
        if let Item::Row(row) = &mut third.items[0] {
            row.id = 20;
        }
        set.groups.push(third);
    }
    let typed = edited.to_json();
    h.replace_json(&typed);
    assert_eq!(error(&mut h), None);
    assert_eq!(h.json_text(&right), typed);
    let tabs: Vec<_> = h.cx.read(|cx| {
        let tree = tree.read(cx).tree(cx);
        tree.groups()
            .iter()
            .map(|group| (group.id, group.name.to_string()))
            .collect()
    });
    assert_eq!(
        tabs,
        [
            (1, "Group 1".into()),
            (2, "Group 2".into()),
            (3, "Extraction".into()),
            (9, "Group 9".into())
        ]
    );
    // A set of one group applies nothing, and says why under the text.
    let mut lone = edited.clone();
    if let Item::Set(set) = &mut lone.tree.top.groups[0].items[1] {
        set.groups.truncate(1);
    }
    h.replace_json(&lone.to_json());
    assert!(
        error(&mut h).is_some_and(|why| why.contains("two or more")),
        "{:?}",
        error(&mut h)
    );
    assert!(h.drawn("tree-json-error".into()));
    // Without sets, as before there were groups, the tree is as it was.
    let mut old = h.layout();
    old.tree = forska_workspace::groups::Tree::new(
        old.first_tabs()
            .into_iter()
            .filter(|row| row.id != 4 && row.id != 20)
            .collect(),
    );
    let text = old.to_json();
    assert!(!text.contains("groups"), "{text}");
    h.replace_json(&text);
    assert_eq!(error(&mut h), None);
    assert!(h.cx.read(|cx| tree.read(cx).shown_groups(cx)).is_empty());
}
