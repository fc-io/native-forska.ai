//! Drives the shell the way a user would, through real pointer and key
//! events in a headless window, and checks the result against Zed's
//! behaviour.

mod add_boxes;
mod analyses;
mod analysis_page;
mod app_folders;
mod article_page;
mod boxes;
mod branch_rows;
mod branches;
mod compare;
mod deduplicate;
mod filter_keeps;
mod human;
mod menus;
mod pages;
mod panes;
mod pinned_tabs;
mod projects;
mod rename;
mod rows;
mod run;
mod save;
mod source_dates;
mod title_bar_menus;
mod toml_view;

use std::{cell::RefCell, rc::Rc};

use project::{
    ai_classifiers::{
        ClassificationKind, Classifications, PREVIEW_LINES, PromptGroup, PromptLibrary, PromptPage,
        Prompts, USUAL_ANSWER_TYPE,
        prompt_file::{Answers, PromptFile},
        prompt_page_prefix,
    },
    analyses::{
        Analysis, AnalysisPage, AnalysisSettingsPage, ClassifierId, Missing, TextKeep,
        classifiers_above,
    },
    branches::{
        BRANCH_NAME_FIELD_LABEL, BRANCH_SETTINGS_TITLE, BranchSet, BranchSettingsPage, Item,
        REMOVE_BRANCH_LABEL,
    },
    data_sources::{
        ADD_MENU_CLOSE_DELAY, ADD_MENU_LOCK_SIZE, DATABASE_DATE_RANGE, DataSource, DataSources,
        DataSourcesPageEvent, EDIT_DATES_LABEL, ImportGroup, LockedSource, NO_SOURCES_TEXT,
        NewDataSource, REMOVE_SOURCE_LABEL, Subtitle,
    },
    layout::{Kept, Layout, LayoutRow, TomlView, TreeLayout},
    level::{Level, LevelKind},
    records::RecordCounts,
    reviews::ReviewsView,
    rows::{ROW_NAME_FIELD_LABEL, ROW_SETTINGS_TITLE, ROW_TYPES, RowSettingsPage, names},
    tree::{
        ADD_BRANCH_LABEL, ADD_BUTTON_SIZE, ADD_ROW_ABOVE_OUTSIDE_LABEL, ARROW_LENGTH,
        BRANCH_BORDER, BRANCH_FROM_HERE_LABEL, BRANCH_INSET, BRANCH_NEST_INSET, BRANCH_PADDING,
        BRANCH_TAB_CLOSE_SIZE, BRANCH_TAB_GAP, BRANCH_TAB_HEIGHT, BRANCH_TAB_INSET, CHOSEN_GAP,
        CURVE_LEAD, DESCRIPTION_GAP, DESCRIPTION_WIDTH, EDGE_DASH, EDIT_ROWS_BUTTON_SIZE, Edge,
        FAN_STEM, INSERTED_ROW_MARGIN, JUNCTION_LENGTH, Junction, LEVEL_GAP, LEVELS_TOP, LevelPage,
        NEW_ROW_FADE, NODE_BUTTON_GAP, NODE_BUTTON_SIZE, NODE_GAP, NODE_HEIGHT, NODE_NAME_LINES,
        NODE_WIDTH, REMOVE_BUTTON_SIZE, REVISION_GAP, ROW_CONTROL_GAP, ROW_CONTROL_SIZE,
        ROW_CONTROLS_INSET, ROW_HANDLES_INSET, ROW_NAME_GAP, ROW_NAME_MIN_WIDTH, Route, RowContent,
        STACK_INSET, STACK_OFFSET, TOP_BAR_BUTTON_GAP, TOP_BAR_HEIGHT, TREE_TITLE, TreeEvent,
        TreeItem, boxes_shown, description_fits, flowing_dashes, row_name_width,
    },
};
use settings::{ModelRole, SettingsPage};
use ui::{
    theme::{BUFFER_FONT_SIZE, UI_FONT_SIZE},
    zoom,
};
use workspace::{
    DEFAULT_PANEL_WIDTH, Keymap, Member, Pane, SplitDirection, Workspace,
    app_actions::{
        DecreaseBufferFontSize, IncreaseBufferFontSize, OpenProjectSettings, OpenSettings, Quit,
        ResetAllZoom, ResetBufferFontSize,
    },
    pane_actions::{SplitAndMoveRight, UnpinAllTabs},
    placeholder::{PlaceholderItem, PlaceholderPanel},
    workspace_actions::ToggleLeftDock,
};

use forska::{APP_NAME, app_menus};
use gpui_kit::component::slider::SliderValue;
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
            forska::init_with_keymap(cx, keymap);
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

    /// Runs the frames views ask for (`Window::on_next_frame`) until none
    /// do. With it a test draws what the platform would: GPUI's tests draw a
    /// window as soon as it is invalidated, as the platform does on its next
    /// frame, and nothing else. [`Self::draw`] draws every view again, which
    /// hides a view that changes as it is drawn and asks for no other frame.
    fn run_frames(&mut self) {
        for _ in 0..8 {
            self.cx.run_until_parked();
            if self.cx.update(|window, cx| window.simulate_next_frame(cx)) == 0 {
                return;
            }
        }
        panic!("views ask for frames without end");
    }

    /// Clicks at `position` as [`Self::click`] does, drawing only what the
    /// platform would ([`Self::run_frames`]).
    fn platform_click(&mut self, position: Point<Pixels>) {
        let (button, modifiers) = (MouseButton::Left, Modifiers::default());
        let events = [
            MouseMoveEvent {
                position,
                pressed_button: None,
                modifiers,
            }
            .to_platform_input(),
            MouseDownEvent {
                button,
                position,
                modifiers,
                click_count: 1,
                first_mouse: false,
            }
            .to_platform_input(),
            MouseUpEvent {
                button,
                position,
                modifiers,
                click_count: 1,
            }
            .to_platform_input(),
        ];
        for event in events {
            self.cx
                .update(|window, cx| window.dispatch_event(event, cx));
            self.run_frames();
        }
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

    /// A new untitled tab, `count` times, as a double-click on the tab bar
    /// makes one: no key does, as cmd-n makes a project.
    fn new_files(&mut self, count: usize) {
        for _ in 0..count {
            self.cx
                .dispatch_action(workspace::workspace_actions::NewFile);
        }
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
    fn click_selector(&mut self, selector: &str) {
        let center = self.bounds(selector.into()).center();
        self.click(center, MouseButton::Left);
    }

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

    /// Adds `count` file imports, "Trials 1" to "Trials {count}", at the
    /// end of the list, all off: for more sources than fit on a line of
    /// boxes.
    fn add_sources(&mut self, count: usize) {
        let sources = self.data_sources();
        self.cx.update(|_, cx| {
            sources.update(cx, |sources, cx| {
                for n in 1..=count {
                    let source = DataSource {
                        name: Some(format!("Trials {n}").into()),
                        route: format!("imported-file:trials-{n}.ris").into(),
                        date_range: None,
                    };
                    sources.add(source, cx);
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

    /// The project's layout, which the TOML shows.
    fn tree_layout(&mut self) -> Entity<TreeLayout> {
        let tree = self.tree();
        self.cx.read(|cx| tree.read(cx).layout().clone())
    }

    /// What the rows hold now.
    fn layout(&mut self) -> Layout {
        let layout = self.tree_layout();
        self.cx.read(|cx| layout.read(cx).layout().clone())
    }

    /// The TOML of the 🔬 pages that show it, pane by pane.
    fn toml_views(&mut self) -> Vec<Entity<TomlView>> {
        let panes = self.panes();
        self.cx.read(|cx| {
            panes
                .iter()
                .flat_map(|pane| {
                    pane.read(cx)
                        .items()
                        .filter_map(|item| item.to_any_view().downcast::<TreeItem>().ok())
                        .filter_map(|tree| tree.read(cx).toml_view().cloned())
                        .collect::<Vec<_>>()
                })
                .collect()
        })
    }

    fn toml_text(&mut self, view: &Entity<TomlView>) -> String {
        self.cx.read(|cx| view.read(cx).text(cx))
    }

    /// Clicks the 🔬 page's `{}` button.
    fn toggle_toml(&mut self) {
        let button = self.bounds("tree-show-toml".into()).center();
        self.click(button, MouseButton::Left);
    }

    /// Splits the 🔬 page right, and shows the layout as TOML on the page
    /// on the right, focused, whose TOML it returns: the rows on the left,
    /// the TOML on the right.
    fn toml_beside_tree(&mut self) -> Entity<TomlView> {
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
            tree.toggle_toml(window, cx)
        });
        self.draw();
        let views = self.toml_views();
        assert_eq!(views.len(), 1);
        views[0].clone()
    }

    /// Replaces the focused TOML's text with `text`, pasted over all
    /// of it: one edit.
    fn replace_toml(&mut self, text: &str) {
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

/// Edits the rows of `layout`, which has no sets of branches, from the top.
fn edit_rows(layout: &mut Layout, edit: impl FnOnce(&mut Vec<LayoutRow>)) {
    let items = &mut layout.tree.top.branches[0].items;
    let mut rows: Vec<LayoutRow> = items
        .drain(..)
        .map(|item| match item {
            Item::Row(row) => row,
            Item::Set(_) => panic!("a set of branches among the rows"),
        })
        .collect();
    edit(&mut rows);
    *items = rows.into_iter().map(Item::Row).collect();
}

fn strings(labels: &[&str]) -> Vec<String> {
    labels.iter().map(|label| label.to_string()).collect()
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

/// Picks the item `downs` presses of the down key into the menu of the 🔬
/// row at `ix`'s "…" button: 1 "Add Row Above", 2 "Add Row Below", 3 "Row
/// Settings", 4 "Branch From Here", or "Add Branch", and, with two or more
/// branches, 5 "Branch Settings". On a row that starts a branch of a set of
/// tabs, "Add Row Above Outside the Branch" comes first, one more press for
/// the items after it. The keys pass over a disabled item, but for the
/// first, which the first press selects. The pointer then goes to the
/// page's top left corner, so that it selects no item where the menu opens
/// over it.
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
