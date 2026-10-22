//! Snapshot tests. Renders the demo workspace offscreen with GPUI's Metal
//! headless renderer and compares each state with its baseline PNG in
//! `tests/snapshots/`. No window opens.
//!
//! ```sh
//! cargo test -p forska-workspace --test screenshots
//! UPDATE_SNAPSHOTS=1 cargo test -p forska-workspace --test screenshots
//! ```
//!
//! The second form rewrites the baselines. On a mismatch, the render and a
//! diff (differing pixels in red over a dimmed baseline) are written to
//! `target/forska-workspace-snapshots/`.
//!
//! Renders are deterministic: the window is 1280×800 at the test window's
//! fixed 2× scale, text uses the bundled IBM Plex Sans, and nothing in the
//! shell animates or blinks once settled. GPUI's headless app must stay on
//! the main thread, so this target has its own harness, run one test at a
//! time. On other platforms there is no headless renderer and the tests are
//! skipped.

use libtest_mimic::Arguments;

fn main() {
    let mut args = Arguments::from_args();
    args.test_threads = Some(1);
    #[cfg(target_os = "macos")]
    let trials = macos::trials();
    #[cfg(not(target_os = "macos"))]
    let trials = {
        println!("screenshots: skipped; GPUI has no headless renderer on this platform");
        Vec::<libtest_mimic::Trial>::new()
    };
    libtest_mimic::run(&args, trials).exit();
}

#[cfg(target_os = "macos")]
mod snapshot {
    use std::path::{Path, PathBuf};

    use image::{Rgba, RgbaImage};

    /// The most a channel may differ before the pixel counts as changed.
    /// Absorbs antialiasing noise between GPUs.
    pub const CHANNEL_TOLERANCE: u8 = 4;
    /// The share of changed pixels a render may have and still match.
    /// 0.005% of a 2560×1600 render is 204 pixels: less than a changed
    /// tab label, more than stray edge pixels.
    pub const MAX_DIFF_RATIO: f64 = 0.00005;

    fn baselines() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots")
    }

    fn failures() -> PathBuf {
        let target = std::env::var_os("CARGO_TARGET_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target"));
        target.join("forska-workspace-snapshots")
    }

    fn updating() -> bool {
        std::env::var("UPDATE_SNAPSHOTS").is_ok_and(|value| !value.is_empty() && value != "0")
    }

    fn save(image: &RgbaImage, path: &Path) -> PathBuf {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        image
            .save(path)
            .unwrap_or_else(|err| panic!("write {}: {err}", path.display()));
        path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
    }

    /// Compares `actual` with the baseline `name`, or rewrites the baseline
    /// under `UPDATE_SNAPSHOTS=1`.
    pub fn check(name: &str, actual: &RgbaImage) -> Result<(), String> {
        let baseline_path = baselines().join(format!("{name}.png"));
        let actual_path = failures().join(format!("{name}.actual.png"));
        let diff_path = failures().join(format!("{name}.diff.png"));
        let _ = std::fs::remove_file(&actual_path);
        let _ = std::fs::remove_file(&diff_path);

        if updating() {
            save(actual, &baseline_path);
            return Ok(());
        }
        let baseline = match image::open(&baseline_path) {
            Ok(baseline) => baseline.to_rgba8(),
            Err(err) => {
                let actual_path = save(actual, &actual_path);
                return Err(format!(
                    "no baseline at {} ({err}).\n  render: {}\n  \
                     Run with UPDATE_SNAPSHOTS=1 to create it.",
                    baseline_path.display(),
                    actual_path.display(),
                ));
            }
        };
        if baseline.dimensions() != actual.dimensions() {
            let actual_path = save(actual, &actual_path);
            return Err(format!(
                "{name}: the render is {:?}, the baseline {:?}.\n  render: {}",
                actual.dimensions(),
                baseline.dimensions(),
                actual_path.display(),
            ));
        }

        if baseline.as_raw() == actual.as_raw() {
            return Ok(());
        }
        let mut diff = RgbaImage::new(actual.width(), actual.height());
        let mut changed = 0usize;
        let mut max_delta = 0u8;
        for ((expected, got), out) in baseline
            .pixels()
            .zip(actual.pixels())
            .zip(diff.pixels_mut())
        {
            let delta = expected
                .0
                .iter()
                .zip(got.0)
                .map(|(a, b)| a.abs_diff(b))
                .max()
                .unwrap_or(0);
            max_delta = max_delta.max(delta);
            *out = if delta > CHANNEL_TOLERANCE {
                changed += 1;
                Rgba([255, 0, 0, 255])
            } else {
                let [r, g, b, _] = expected.0.map(u32::from);
                let luma = ((r * 299 + g * 587 + b * 114) / 1000 / 3) as u8;
                Rgba([luma, luma, luma, 255])
            };
        }
        let total = (actual.width() * actual.height()) as usize;
        let ratio = changed as f64 / total as f64;
        if ratio <= MAX_DIFF_RATIO {
            return Ok(());
        }
        let actual_path = save(actual, &actual_path);
        let diff_path = save(&diff, &diff_path);
        Err(format!(
            "{name}: {changed} of {total} pixels ({:.4}%) differ by more than {CHANNEL_TOLERANCE} \
             (largest difference {max_delta}); at most {:.4}% may.\n  \
             baseline: {}\n  render:   {}\n  diff:     {}\n  \
             If the change is intended, rerun with UPDATE_SNAPSHOTS=1.",
            ratio * 100.,
            MAX_DIFF_RATIO * 100.,
            baseline_path.display(),
            actual_path.display(),
            diff_path.display(),
        ))
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use std::sync::Arc;

    use forska_workspace::{
        Workspace,
        agent::{AGENT_PANEL_MIN_WIDTH, AgentPanel, AgentRequest, ScriptedBackend, set_backend},
        analyses::{Analysis, AnalysisPage},
        analysis_settings::open_analysis_settings,
        app_actions::OpenProjectSettings,
        data_sources::DataSource,
        editor::{Buffer, Editor},
        placeholder::{PlaceholderItem, PlaceholderPanel},
        tree::{LevelKind, TreeItem},
    };
    use gpui_kit::{
        AnyWindowHandle, AppContext, Bounds, Context, HeadlessAppContext, InputEvent, Keystroke,
        Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point,
        ScrollDelta, ScrollWheelEvent, TouchPhase, Window, WindowBounds, WindowOptions,
        assets::Assets, point, px, size,
    };
    use libtest_mimic::Trial;

    use crate::snapshot;

    /// The window size, in logical pixels.
    const WIDTH: f32 = 1280.;
    const HEIGHT: f32 = 800.;
    /// GPUI's test window renders at a fixed 2× scale.
    const SCALE: f32 = 2.;

    /// Tab centres in the demo layout: the dock is 240px wide and each
    /// "Untitled N" tab about 107px.
    fn tab(n: usize) -> Point<Pixels> {
        point(px(240. + 53. + 107. * (n as f32 - 1.)), px(51.))
    }

    struct Shot {
        cx: HeadlessAppContext,
        window: AnyWindowHandle,
        _workspace: gpui_kit::Entity<Workspace>,
        agent_panel: Option<gpui_kit::Entity<AgentPanel>>,
    }

    /// The scripted agent's answers: Markdown with a table, and a list for
    /// the follow-up.
    fn agent_reply(request: &AgentRequest) -> Result<String, String> {
        let question = &request.messages.last().expect("a question").text;
        Ok(if question.starts_with("How many") {
            "**2 of 16** data sources are on, both in *Life Sciences Databases*:\n\n\
             | Data source | Records |\n\
             | --- | ---: |\n\
             | Europe PMC preprints | 100 000 |\n\
             | Europe PMC PubMed Mirror | 100 000 |\n\n\
             Together they hold **200 000** records, which the AI Classifier row under \
             them receives."
                .into()
        } else {
            "No AI Classifier prompts are included yet, so the row forwards nothing. To add \
             one:\n\n\
             1. Open the **AI Classifier** page from the row's add box.\n\
             2. Switch on a prompt under *Prompts*.\n\n\
             The `Default AI Classifier model` in Project Settings would then judge the records."
                .into()
        })
    }

    /// The demo's five placeholder tabs, numbered on by cmd-n.
    fn placeholders(workspace: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
        // New tabs continue the demo's numbering.
        let next = std::rc::Rc::new(std::cell::Cell::new(6));
        workspace.set_new_item(move |_, cx| {
            let n = next.replace(next.get() + 1);
            Box::new(cx.new(|cx| PlaceholderItem::new(format!("Untitled {n}"), cx)))
        });
        for n in 1..=5 {
            let item = cx.new(|cx| PlaceholderItem::new(format!("Untitled {n}"), cx));
            workspace.add_item_to_active_pane(Box::new(item), false, window, cx);
        }
    }

    /// The demo's Markdown file next to an untitled buffer, the file active.
    /// Its path needn't exist: nothing reads or writes it.
    fn editors(workspace: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
        let welcome = cx.new(|cx| {
            Buffer::new(
                include_str!("../assets/demo/Welcome.md"),
                Some("/forska-snapshots/Welcome.md".into()),
                cx,
            )
        });
        let untitled = cx.new(|cx| Buffer::new("", None, cx));
        for buffer in [untitled, welcome] {
            let editor = cx.new(|cx| Editor::new(buffer, window, cx));
            workspace.add_item_to_active_pane(Box::new(editor), false, window, cx);
        }
    }

    /// The demo's editor: Welcome.md.
    fn demo_editors(workspace: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
        let welcome = cx.new(|cx| {
            Buffer::new(
                include_str!("../assets/demo/Welcome.md"),
                Some("/forska-snapshots/Welcome.md".into()),
                cx,
            )
        });
        let editor = cx.new(|cx| Editor::new(welcome, window, cx));
        workspace.add_item_to_active_pane(Box::new(editor), false, window, cx);
    }

    /// The permanent 🔬 tab, which goes first and is active, then `others`.
    /// The rows' names and the revisions' hashes are picked at random, by a
    /// generator seeded here so they come out the same each time.
    fn with_tree(
        others: fn(&mut Workspace, &mut Window, &mut Context<Workspace>),
        workspace: &mut Workspace,
        window: &mut Window,
        cx: &mut Context<Workspace>,
    ) {
        others(workspace, window, cx);
        fastrand::seed(4);
        let tree = cx.new(TreeItem::new);
        workspace.add_item_to_active_pane(Box::new(tree), false, window, cx);
    }

    impl Shot {
        fn new() -> Self {
            Self::with_items(placeholders)
        }

        /// The demo layout, with `add_items` filling the pane.
        fn with_items(add_items: fn(&mut Workspace, &mut Window, &mut Context<Workspace>)) -> Self {
            Self::build(add_items, false)
        }

        /// The demo as it opens, the agent panel in the dock answering from
        /// [`agent_reply`] at once.
        fn with_agent() -> Self {
            Self::build(
                |ws, window, cx| with_tree(demo_editors, ws, window, cx),
                true,
            )
        }

        fn build(
            add_items: fn(&mut Workspace, &mut Window, &mut Context<Workspace>),
            agent: bool,
        ) -> Self {
            let mut cx = HeadlessAppContext::with_platform(
                gpui_kit::platform::current_platform(true).text_system(),
                Arc::new(Assets),
                gpui_kit::platform::current_headless_renderer,
            );
            cx.update(|cx| {
                gpui_kit::init(cx);
                forska_workspace::init_with_keymap(cx, forska_workspace::Keymap::MacOs);
                set_backend(
                    ScriptedBackend::new(agent_reply).delay(std::time::Duration::ZERO),
                    cx,
                );
            });
            let agent_panel = std::rc::Rc::new(std::cell::RefCell::new(None));
            let panel_slot = agent_panel.clone();
            let (window, workspace) = cx
                .update(|cx| {
                    gpui_kit::open_window(
                        WindowOptions {
                            window_bounds: Some(WindowBounds::Windowed(Bounds {
                                origin: Point::default(),
                                size: size(px(WIDTH), px(HEIGHT)),
                            })),
                            focus: false,
                            show: false,
                            ..Default::default()
                        },
                        cx,
                        |window, cx| {
                            cx.new(|cx| {
                                let mut workspace = Workspace::new(window, cx);
                                add_items(&mut workspace, window, cx);
                                if agent {
                                    let weak = workspace.weak_handle();
                                    let panel = cx.new(|cx| AgentPanel::new(weak, window, cx));
                                    *panel_slot.borrow_mut() = Some(panel.clone());
                                    workspace.add_panel(panel, window, cx);
                                } else {
                                    workspace.add_panel(cx.new(PlaceholderPanel::new), window, cx);
                                }
                                workspace.set_left_dock_open(true, window, cx);
                                workspace.focus_active_pane(window, cx);
                                workspace
                            })
                        },
                    )
                })
                .expect("open the workspace window");
            cx.update_window(window, |_, window, _| window.activate_window())
                .unwrap();
            let agent_panel = agent_panel.borrow_mut().take();
            let mut shot = Self {
                cx,
                window,
                _workspace: workspace,
                agent_panel,
            };
            shot.draw();
            shot
        }

        /// Adds a data source named `name` to the 🔬 tab's list, on.
        fn add_source_on(&mut self, name: &str) {
            let workspace = self._workspace.clone();
            let source = DataSource {
                name: Some(name.to_string().into()),
                route: format!("covidence:{name}").into(),
                date_range: None,
            };
            self.cx.update(|cx| {
                let pane = workspace.read(cx).panes()[0].clone();
                let tree = pane
                    .read(cx)
                    .items()
                    .next()
                    .and_then(|item| item.to_any_view().downcast::<TreeItem>().ok())
                    .expect("the 🔬 tab");
                let sources = tree.read(cx).data_sources().clone();
                let row = tree.read(cx).levels(cx)[0].id;
                sources.update(cx, |sources, cx| {
                    let route = source.route.clone();
                    sources.add(source, cx);
                    sources.toggle(row, &route, cx);
                });
            });
            self.draw();
        }

        /// Switches the 🔬 tab's two Europe PMC data sources on.
        fn europe_pmc_on(&mut self) {
            let workspace = self._workspace.clone();
            self.cx.update(|cx| {
                let pane = workspace.read(cx).panes()[0].clone();
                let tree = pane
                    .read(cx)
                    .items()
                    .find_map(|item| item.to_any_view().downcast::<TreeItem>().ok())
                    .expect("the 🔬 tab");
                let sources = tree.read(cx).data_sources().clone();
                let row = tree.read(cx).levels(cx)[0].id;
                sources.update(cx, |sources, cx| {
                    for route in [
                        "/api/datasources/import/europe-pmc-ppr",
                        "/api/datasources/import/pubmed",
                    ] {
                        sources.toggle(row, &route.into(), cx);
                    }
                });
            });
            self.draw();
        }

        /// Resizes the left dock to `width`, as dragging its edge does.
        fn resize_left_dock(&mut self, width: Pixels) {
            let workspace = self._workspace.clone();
            self.cx
                .update_window(self.window, |_, window, cx| {
                    workspace.update(cx, |workspace, cx| {
                        workspace.resize_left_dock(width, window, cx)
                    })
                })
                .unwrap();
            self.draw();
        }

        /// Asks the agent panel `question`, as the composer's enter does,
        /// and lets the scripted answer stream in and its Markdown parse.
        fn ask(&mut self, question: &str) {
            let panel = self.agent_panel.clone().expect("the agent panel");
            self.cx
                .update_window(self.window, |_, _, cx| {
                    panel.update(cx, |panel, cx| panel.send(question.to_string(), cx))
                })
                .unwrap();
            self.draw();
            self.settle();
        }

        /// Inserts an AI Classifier row on the 🔬 tab at `ix` that includes
        /// the prompts in `prompts` of its list.
        fn add_classifier_row(&mut self, ix: usize, prompts: std::ops::Range<usize>) {
            let workspace = self._workspace.clone();
            self.cx.update(|cx| {
                let pane = workspace.read(cx).panes()[0].clone();
                let tree = pane
                    .read(cx)
                    .items()
                    .next()
                    .and_then(|item| item.to_any_view().downcast::<TreeItem>().ok())
                    .expect("the 🔬 tab");
                let row = tree.update(cx, |tree, cx| {
                    tree.insert_level_below(ix - 1, cx);
                    let id = tree.levels(cx)[ix].id;
                    tree.set_level_kind(id, LevelKind::AiClassifiers, cx);
                    id
                });
                let classifiers = tree.read(cx).ai_classifiers().clone();
                classifiers.update(cx, |classifiers, cx| {
                    let ids: Vec<_> = classifiers.prompts()[prompts]
                        .iter()
                        .map(|prompt| prompt.id.clone())
                        .collect();
                    for id in ids {
                        classifiers.include(row, &id, cx);
                    }
                });
            });
            self.draw();
        }

        /// The 🔬 tab, first in the first pane.
        fn tree(&mut self) -> gpui_kit::Entity<TreeItem> {
            let workspace = self._workspace.clone();
            self.cx.update(|cx| {
                let pane = workspace.read(cx).panes()[0].clone();
                pane.read(cx)
                    .items()
                    .next()
                    .and_then(|item| item.to_any_view().downcast::<TreeItem>().ok())
                    .expect("the 🔬 tab")
            })
        }

        /// Picks `from` to `to` in the active AI filter analysis page's
        /// calendar, as two clicks on its days do.
        fn pick_upload_days(&mut self, from: &str, to: &str) {
            let workspace = self._workspace.clone();
            let day = |text: &str| chrono::NaiveDate::parse_from_str(text, "%Y-%m-%d").unwrap();
            let (from, to) = (day(from), day(to));
            self.cx.update(|cx| {
                let pane = workspace.read(cx).panes()[0].clone();
                let page = pane
                    .read(cx)
                    .active_item()
                    .and_then(|item| item.to_any_view().downcast::<AnalysisPage>().ok())
                    .expect("the AI filter analysis page");
                let calendar = page.read(cx).reviews().read(cx).calendar().clone();
                calendar.update(cx, |calendar, cx| {
                    calendar.activate_date(from, cx);
                    calendar.activate_date(to, cx);
                });
            });
            self.draw();
        }

        /// Groups the 🔬 tab's rows as their "…" menus do: for each of
        /// `groups`, the row at its place from there down, or alone.
        fn group_rows(&mut self, groups: &'static [(usize, bool)]) {
            let tree = self.tree();
            self.cx.update(|cx| {
                tree.update(cx, |tree, cx| {
                    for &(ix, down) in groups {
                        let id = tree.levels(cx)[ix].id;
                        if down {
                            tree.group_from_here_down(id, cx)
                        } else {
                            tree.group_row(id, cx)
                        }
                    }
                })
            });
            self.draw();
        }

        /// Shows the Group Settings page of the group `group`, as a row's
        /// "…" menu does for the innermost group that holds it.
        fn show_group_settings(&mut self, group: usize) {
            let tree = self.tree();
            self.cx
                .update_window(self.window, |_, window, cx| {
                    tree.update(cx, |tree, cx| tree.show_group_settings(group, window, cx))
                })
                .unwrap();
            self.draw();
        }

        /// Shows the AI filter settings page of the AI analysis row at `ix`
        /// on the 🔬 tab, as its box's cog wheel does.
        fn show_analysis_settings(&mut self, ix: usize) {
            let (tree, workspace) = (self.tree(), self._workspace.clone());
            self.cx
                .update_window(self.window, |_, window, cx| {
                    let setup = tree.read(cx).setup().clone();
                    let id = tree.read(cx).levels(cx)[ix].id;
                    workspace.update(cx, |workspace, cx| {
                        open_analysis_settings(workspace, setup, id, Analysis::AiFilter, window, cx)
                    })
                })
                .unwrap();
            self.draw();
        }

        /// Makes the row at `ix` on the 🔬 tab an AI analysis row, as its Row
        /// Settings page does.
        fn make_analysis(&mut self, ix: usize) {
            let tree = self.tree();
            self.cx.update(|cx| {
                tree.update(cx, |tree, cx| {
                    let id = tree.levels(cx)[ix].id;
                    tree.set_level_kind(id, LevelKind::AiAnalysis, cx)
                })
            });
            self.draw();
        }

        /// Makes the AI analysis row at `ix` on the 🔬 tab run the AI filter,
        /// as its AI analysis page's switch does.
        fn run_ai_filter(&mut self, ix: usize) {
            let tree = self.tree();
            self.cx.update(|cx| {
                let id = tree.read(cx).levels(cx)[ix].id;
                let analyses = tree.read(cx).analyses().clone();
                analyses.update(cx, |analyses, cx| {
                    analyses.set(id, Some(Analysis::AiFilter), cx)
                });
            });
            self.draw();
        }

        /// Inserts a row on the 🔬 tab under the row at `ix`, as the insert
        /// button in the gap under it does.
        fn insert_row_below(&mut self, ix: usize) {
            let tree = self.tree();
            self.cx
                .update(|cx| tree.update(cx, |tree, cx| tree.insert_level_below(ix, cx)));
            self.draw();
        }

        /// Includes the first `count` prompts of the 🔬 tab's list.
        fn include_prompts(&mut self, count: usize) {
            let workspace = self._workspace.clone();
            self.cx.update(|cx| {
                let pane = workspace.read(cx).panes()[0].clone();
                let tree = pane
                    .read(cx)
                    .items()
                    .next()
                    .and_then(|item| item.to_any_view().downcast::<TreeItem>().ok())
                    .expect("the 🔬 tab");
                let classifiers = tree.read(cx).ai_classifiers().clone();
                let row = tree
                    .read(cx)
                    .levels(cx)
                    .iter()
                    .find(|level| level.kind == Some(LevelKind::AiClassifiers))
                    .expect("an AI Classifiers row")
                    .id;
                classifiers.update(cx, |classifiers, cx| {
                    let ids: Vec<_> = classifiers.prompts()[..count]
                        .iter()
                        .map(|prompt| prompt.id.clone())
                        .collect();
                    for id in ids {
                        classifiers.toggle(row, &id, cx);
                    }
                });
            });
            self.draw();
        }

        fn draw(&mut self) {
            self.cx.run_until_parked();
            self.cx
                .update_window(self.window, |_, window, cx| {
                    window.refresh();
                    window.draw(cx).clear(cx);
                })
                .unwrap();
            self.cx.run_until_parked();
        }

        fn event(&mut self, event: impl InputEvent) {
            self.cx
                .update_window(self.window, |_, window, cx| {
                    window.dispatch_event(event.to_platform_input(), cx);
                })
                .unwrap();
            self.draw();
        }

        fn move_to(&mut self, position: Point<Pixels>, pressed_button: Option<MouseButton>) {
            self.event(MouseMoveEvent {
                position,
                pressed_button,
                modifiers: Modifiers::default(),
            });
        }

        fn press(&mut self, position: Point<Pixels>, button: MouseButton) {
            self.event(MouseDownEvent {
                button,
                position,
                modifiers: Modifiers::default(),
                click_count: 1,
                first_mouse: false,
            });
        }

        fn release(&mut self, position: Point<Pixels>, button: MouseButton) {
            self.event(MouseUpEvent {
                button,
                position,
                modifiers: Modifiers::default(),
                click_count: 1,
            });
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

        /// Presses at `from` and moves to `to`, leaving the button down.
        fn drag_to(&mut self, from: Point<Pixels>, to: Point<Pixels>) {
            self.move_to(from, None);
            self.press(from, MouseButton::Left);
            for step in 1..=8 {
                let t = step as f32 / 8.;
                let at = point(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t);
                self.move_to(at, Some(MouseButton::Left));
            }
        }

        fn drag(&mut self, from: Point<Pixels>, to: Point<Pixels>) {
            self.drag_to(from, to);
            self.release(to, MouseButton::Left);
        }

        /// Lets wall-clock animations, such as a popover opening, finish.
        fn settle(&mut self) {
            for _ in 0..10 {
                std::thread::sleep(std::time::Duration::from_millis(50));
                self.cx.advance_clock(std::time::Duration::from_millis(50));
                self.draw();
            }
        }

        /// Lets the scrollbars that a scroll showed fade away, on the wall
        /// clock: they stay two seconds, then fade for half a second.
        fn hide_scrollbars(&mut self) {
            for _ in 0..6 {
                self.settle();
            }
        }

        fn click(&mut self, position: Point<Pixels>) {
            self.move_to(position, None);
            self.press(position, MouseButton::Left);
            self.release(position, MouseButton::Left);
        }

        fn key(&mut self, keystroke: &str) {
            let keystroke = Keystroke::parse(keystroke).unwrap();
            self.cx
                .update_window(self.window, |_, window, cx| {
                    window.dispatch_keystroke(keystroke, cx);
                })
                .unwrap();
            self.draw();
        }

        /// Dispatches `action` to the focused window, as a menu item does.
        fn dispatch(&mut self, action: Box<dyn gpui_kit::Action>) {
            self.cx
                .update_window(self.window, |_, window, cx| {
                    window.dispatch_action(action, cx);
                })
                .unwrap();
            self.draw();
        }

        /// Types `text` key by key, as the keyboard would.
        fn type_text(&mut self, text: &str) {
            for ch in text.chars() {
                match ch {
                    ' ' => self.key("space"),
                    '\n' => self.key("enter"),
                    ch => self.key(&ch.to_string()),
                }
            }
        }

        /// Renders the window and compares it with the baseline `name`.
        fn check(mut self, name: &str) -> Result<(), libtest_mimic::Failed> {
            self.draw();
            let image = self
                .cx
                .capture_screenshot(self.window)
                .map_err(|err| format!("Metal headless rendering failed: {err}"))?;
            let expected = ((WIDTH * SCALE) as u32, (HEIGHT * SCALE) as u32);
            if image.dimensions() != expected {
                return Err(format!(
                    "the render is {:?}, expected {expected:?}; did the test window's scale change?",
                    image.dimensions()
                )
                .into());
            }
            snapshot::check(name, &image).map_err(Into::into)
        }
    }

    fn snapshot(name: &'static str, steps: fn(&mut Shot)) -> Trial {
        Trial::test(name, move || {
            let mut shot = Shot::new();
            steps(&mut shot);
            shot.check(name)
        })
    }

    fn editor_snapshot(name: &'static str, steps: fn(&mut Shot)) -> Trial {
        Trial::test(name, move || {
            let mut shot = Shot::with_items(editors);
            steps(&mut shot);
            shot.check(name)
        })
    }

    /// The 🔬 tab before the placeholder tabs, or before the editors.
    fn tree_snapshot(name: &'static str, with_editors: bool, steps: fn(&mut Shot)) -> Trial {
        Trial::test(name, move || {
            let mut shot = if with_editors {
                Shot::with_items(|ws, window, cx| with_tree(editors, ws, window, cx))
            } else {
                Shot::with_items(|ws, window, cx| with_tree(placeholders, ws, window, cx))
            };
            steps(&mut shot);
            shot.check(name)
        })
    }

    /// The demo as it opens: the 🔬 tab, active, then Welcome.md in an
    /// editor tab.
    fn demo_snapshot(name: &'static str, steps: fn(&mut Shot)) -> Trial {
        Trial::test(name, move || {
            let mut shot =
                Shot::with_items(|ws, window, cx| with_tree(demo_editors, ws, window, cx));
            steps(&mut shot);
            shot.check(name)
        })
    }

    pub fn trials() -> Vec<Trial> {
        vec![
            snapshot("01-default", |_| {}),
            snapshot("02-panel-hidden", |shot| shot.key("cmd-b")),
            snapshot("03-tab-hover", |shot| shot.move_to(tab(2), None)),
            // Untitled 5 to the right edge, then Untitled 4 to the bottom of
            // the left pane: a three-way split.
            snapshot("04-split", |shot| {
                shot.drag(tab(5), point(px(1270.), px(430.)));
                shot.drag(tab(4), point(px(500.), px(790.)));
                shot.move_to(point(px(900.), px(600.)), None);
            }),
            snapshot("05-context-menu", |shot| {
                shot.move_to(tab(3), None);
                shot.press(tab(3), MouseButton::Right);
                shot.release(tab(3), MouseButton::Right);
                shot.settle();
            }),
            // Holding Untitled 2 near the content's right edge.
            snapshot("06-drag-split-overlay", |shot| {
                shot.drag_to(tab(2), point(px(1220.), px(420.)));
            }),
            // Holding Untitled 1 over Untitled 4's tab: the drop indicator.
            snapshot("07-drag-reorder", |shot| shot.drag_to(tab(1), tab(4))),
            // More tabs than fit: the bar scrolls and keeps the active tab
            // in view.
            snapshot("08-tab-overflow", |shot| {
                for _ in 0..8 {
                    shot.key("cmd-n");
                }
            }),
            // The split button's menu in the right pane of a split.
            snapshot("09-split-menu", |shot| {
                shot.drag(tab(5), point(px(1270.), px(430.)));
                shot.click(point(px(1266.), px(51.)));
                shot.settle();
            }),
            // A Markdown file in an editor: highlighting, line numbers and
            // the cursor's line, after an untitled tab.
            editor_snapshot("10-editor", |shot| {
                for _ in 0..5 {
                    shot.key("down");
                }
            }),
            // Unsaved changes: the tab's dot. The scrollbar that going to
            // the end showed fades first, on the wall clock, so that it
            // isn't caught half way.
            editor_snapshot("11-editor-dirty", |shot| {
                shot.key("cmd-down");
                shot.type_text("unsaved line");
                shot.hide_scrollbars();
            }),
            // Closing it asks about them. macOS asks in a native alert,
            // which renders nothing offscreen; this is GPUI's in-window
            // prompt, which Linux shows, with the same text and buttons.
            editor_snapshot("12-editor-save-prompt", |shot| {
                shot.cx
                    .update(|cx| cx.set_prompt_builder(gpui_kit::fallback_prompt_renderer));
                shot.key("cmd-down");
                shot.type_text("unsaved line");
                shot.key("cmd-w");
                shot.settle();
            }),
            // The permanent 🔬 tab, active: the dot grid, and on the first
            // level, with no data sources, the box to add one.
            tree_snapshot("13-tree-tab", false, |_| {}),
            // Welcome.md pinned next to it: the pin in place of the close
            // button.
            tree_snapshot("14-pinned-tabs", true, |shot| {
                shot.key("ctrl-3");
                shot.key("cmd-k");
                shot.key("shift-enter");
            }),
            // The menu of the tab after it, with "Pin Tab". The 🔬 tab is
            // about 60px wide, so Untitled 1 spans about 300 to 407.
            tree_snapshot("15-pin-tab-menu", false, |shot| {
                let tab = point(px(353.), px(51.));
                shot.move_to(tab, None);
                shot.press(tab, MouseButton::Right);
                shot.release(tab, MouseButton::Right);
                shot.settle();
            }),
            // Welcome.md, the 🔬 tab's neighbour, active and held near the
            // right edge of its own editor: the overlay covers the editor's
            // right half, text and all.
            demo_snapshot("16-editor-drag-split-overlay", |shot| {
                shot.key("ctrl-2");
                shot.drag_to(point(px(355.), px(51.)), point(px(1230.), px(420.)));
            }),
            // Welcome.md split right and then down: three editors on one
            // buffer, the last one focused.
            demo_snapshot("17-editor-three-way-split", |shot| {
                shot.key("ctrl-2");
                shot.key("cmd-k");
                shot.key("right");
                shot.key("cmd-k");
                shot.key("down");
                shot.move_to(point(px(700.), px(600.)), None);
            }),
            // The add box hovered. Box and description are centred together
            // in the 1040px-wide pane right of the dock, so the box spans 539
            // to 707 across and 139 to 247 down.
            tree_snapshot("18-tree-add-data-source-hover", false, |shot| {
                shot.move_to(point(px(623.), px(169.)), None);
            }),
            // A click on it opens the Data Source page after the 🔬 tab:
            // the data sources by group, all off, under a header with the
            // "Add Data Source" button top right.
            tree_snapshot("19-data-source-page", false, |shot| {
                shot.click(point(px(623.), px(169.)));
                shot.move_to(point(px(640.), px(86.)), None);
            }),
            // Two sources switched on: Europe PMC preprints and the first
            // Covidence import.
            tree_snapshot("20-data-sources-on", false, |shot| {
                shot.click(point(px(623.), px(169.)));
                shot.click(point(px(700.), px(170.)));
                shot.click(point(px(700.), px(382.)));
                shot.move_to(point(px(640.), px(86.)), None);
            }),
            // The same two and a source with a long name, back on the 🔬
            // tab: a box each in place of the add box and its description,
            // left of a small plus button. The long name stops at three lines
            // with an ellipsis. The first box is hovered, which shows its
            // remove button: boxes and plus are centred together, so the
            // first box spans 440.5 to 608.5 across.
            tree_snapshot("21-tree-data-sources", false, |shot| {
                shot.click(point(px(623.), px(169.)));
                shot.click(point(px(700.), px(170.)));
                shot.click(point(px(700.), px(382.)));
                shot.key("cmd-w");
                shot.add_source_on(
                    "cov | GPT 5.5 xhigh | long-term outcomes after paediatric cardiac \
                     surgery, second screening round",
                );
                shot.move_to(point(px(532.), px(169.)), None);
            }),
            // The two sources of 20, back on the 🔬 tab: their boxes and the
            // plus span what the add box and description below do, so the
            // first box lines up with the add boxes.
            tree_snapshot("22-tree-two-data-sources", false, |shot| {
                shot.click(point(px(623.), px(169.)));
                shot.click(point(px(700.), px(170.)));
                shot.click(point(px(700.), px(382.)));
                shot.key("cmd-w");
                shot.move_to(point(px(640.), px(600.)), None);
            }),
            // The AI Classifier page, opened from its add box: a new prompt to
            // write under "New prompt", with "Add Prompt" on its right, then
            // the saved prompts' groups, "Prompts" open.
            tree_snapshot("23-ai-classifier-page", false, |shot| {
                shot.click(point(px(623.), px(325.)));
                shot.move_to(point(px(640.), px(700.)), None);
            }),
            // The first prompt included: each shows its heading and the day
            // it was saved, then the start of its text in the buffer font,
            // with a chevron to show it all.
            tree_snapshot("24-ai-classifier-prompts", false, |shot| {
                shot.click(point(px(623.), px(325.)));
                shot.click(point(px(640.), px(422.)));
                shot.move_to(point(px(640.), px(30.)), None);
            }),
            // The first two prompts included, back on the 🔬 tab:
            // a box each on the AI Classifiers level, named by its heading,
            // left of a small plus button. The first box is hovered, which
            // shows its remove button.
            tree_snapshot("25-tree-ai-classifiers", false, |shot| {
                shot.click(point(px(623.), px(325.)));
                shot.click(point(px(640.), px(422.)));
                shot.click(point(px(640.), px(524.)));
                shot.key("cmd-w");
                shot.move_to(point(px(623.), px(325.)), None);
            }),
            // Three sources on and two prompts included: an arrow from each
            // source down to each classifier, curving out of the middle of the
            // source's bottom and into the middle of the classifier's top.
            tree_snapshot("26-tree-arrows", false, |shot| {
                shot.click(point(px(623.), px(169.)));
                shot.click(point(px(700.), px(170.)));
                shot.click(point(px(700.), px(382.)));
                shot.key("cmd-w");
                shot.click(point(px(623.), px(325.)));
                shot.click(point(px(640.), px(422.)));
                shot.click(point(px(640.), px(524.)));
                shot.key("cmd-w");
                shot.add_source_on("cov | GPT 5.5 xhigh | 4");
                shot.move_to(point(px(640.), px(700.)), None);
            }),
            // Settings, opened with cmd-,: the providers, each with its kind,
            // a switch, its details and its buttons.
            snapshot("27-settings", |shot| {
                shot.key("cmd-,");
                shot.move_to(point(px(640.), px(30.)), None);
            }),
            // Project Settings, from the app menu: the models for AI
            // suggestions and, by default, AI Classifiers and AI analysis,
            // each in a select.
            snapshot("28-project-settings", |shot| {
                shot.dispatch(Box::new(OpenProjectSettings));
                shot.move_to(point(px(640.), px(30.)), None);
            }),
            // Its select opened: the models, as the web app lists them.
            snapshot("29-project-settings-models", |shot| {
                shot.dispatch(Box::new(OpenProjectSettings));
                shot.click(point(px(807.), px(178.)));
                shot.move_to(point(px(640.), px(30.)), None);
                shot.settle();
            }),
            // Six sources on and five prompts included: four boxes fit on
            // each line beside the plus, and the rest stack under the
            // fourth, which says how many more there are.
            tree_snapshot("30-tree-stacked", false, |shot| {
                for n in 1..=6 {
                    shot.add_source_on(&format!("cov | GPT 5.5 xhigh | {n}"));
                }
                shot.include_prompts(5);
                shot.move_to(point(px(640.), px(700.)), None);
            }),
            // The first included prompt's box clicked: its page, "AI
            // Classifier: Study Design Criteria", with the prompt to edit: its
            // heading, allowed answers and text under section headings.
            tree_snapshot("31-prompt-page", false, |shot| {
                shot.click(point(px(623.), px(325.)));
                shot.click(point(px(640.), px(422.)));
                shot.click(point(px(640.), px(524.)));
                shot.key("cmd-w");
                shot.click(point(px(623.), px(325.)));
                shot.move_to(point(px(640.), px(30.)), None);
            }),
            // The sources and classifiers of "26-tree-arrows", with the button
            // in the page's top right corner turned on: no arrows, plus
            // buttons or description, and down the page's right side a
            // button to insert a row in each gap between rows, and at its
            // edge a remove button on each row but the data sources'. No
            // handles: with three rows, none can move.
            tree_snapshot("32-tree-edit-rows", false, |shot| {
                shot.click(point(px(623.), px(169.)));
                shot.click(point(px(700.), px(170.)));
                shot.click(point(px(700.), px(382.)));
                shot.key("cmd-w");
                shot.click(point(px(623.), px(325.)));
                shot.click(point(px(640.), px(422.)));
                shot.click(point(px(640.), px(524.)));
                shot.key("cmd-w");
                shot.add_source_on("cov | GPT 5.5 xhigh | 4");
                shot.click(point(px(1248.), px(90.)));
                shot.move_to(point(px(640.), px(700.)), None);
            }),
            // "32-tree-edit-rows" with the insert button under the data
            // sources clicked: a row there, in a darker band with as much
            // band above and below its add boxes, for an AI Classifier and an
            // AI analysis, as there is page between it and the rows
            // next to it; its handle where the insert button was, and its
            // remove button right of that, as the rows under it have.
            tree_snapshot("33-tree-inserted-row", false, |shot| {
                shot.click(point(px(623.), px(169.)));
                shot.click(point(px(700.), px(170.)));
                shot.click(point(px(700.), px(382.)));
                shot.key("cmd-w");
                shot.click(point(px(623.), px(325.)));
                shot.click(point(px(640.), px(422.)));
                shot.click(point(px(640.), px(524.)));
                shot.key("cmd-w");
                shot.add_source_on("cov | GPT 5.5 xhigh | 4");
                shot.click(point(px(1248.), px(90.)));
                shot.click(point(px(1208.), px(270.)));
                shot.move_to(point(px(640.), px(780.)), None);
            }),
            // A row inserted under the AI Classifiers, dragged by its handle up
            // past the AI Classifiers' middle and not yet dropped: it has
            // traded places with them, dimmed, and the pointer carries its
            // handle.
            tree_snapshot("34-tree-drag-row", false, |shot| {
                shot.click(point(px(623.), px(169.)));
                shot.click(point(px(700.), px(170.)));
                shot.click(point(px(700.), px(382.)));
                shot.key("cmd-w");
                shot.click(point(px(623.), px(325.)));
                shot.click(point(px(640.), px(422.)));
                shot.click(point(px(640.), px(524.)));
                shot.key("cmd-w");
                shot.add_source_on("cov | GPT 5.5 xhigh | 4");
                shot.click(point(px(1248.), px(90.)));
                shot.click(point(px(1208.), px(427.)));
                shot.drag_to(point(px(1208.), px(504.)), point(px(1208.), px(324.)));
            }),
            // Three rows inserted under the data sources, more than the
            // page holds, scrolled to the end: the last row as far above
            // the page's bottom as the first sits below its top, the dots
            // scrolled with the rows, and insert buttons in the half gaps
            // between the inserted rows.
            tree_snapshot("35-tree-scrolled", false, |shot| {
                shot.click(point(px(1248.), px(90.)));
                shot.click(point(px(1208.), px(270.)));
                shot.click(point(px(1208.), px(258.)));
                shot.click(point(px(1208.), px(258.)));
                shot.scroll(point(px(640.), px(400.)), point(px(0.), px(-10000.)));
                shot.move_to(point(px(100.), px(700.)), None);
            }),
            // The sources and classifiers of "26-tree-arrows", running: the
            // play button in the page's top left corner clicked, a pause
            // button in its place, and the arrows dashed, at the start of
            // their flow. The data sources' "…" button is hovered: the
            // row's name, and the records the sources hold in all.
            tree_snapshot("36-tree-running", false, |shot| {
                shot.click(point(px(623.), px(169.)));
                shot.click(point(px(700.), px(170.)));
                shot.click(point(px(700.), px(382.)));
                shot.key("cmd-w");
                shot.click(point(px(623.), px(325.)));
                shot.click(point(px(640.), px(422.)));
                shot.click(point(px(640.), px(524.)));
                shot.key("cmd-w");
                shot.add_source_on("cov | GPT 5.5 xhigh | 4");
                shot.click(point(px(272.), px(90.)));
                shot.move_to(point(px(1248.), px(192.)), None);
            }),
            // The AI Classifiers row's "…" button clicked: pressed, with its
            // menu under it, "Row Settings" and "Remove Row", and the row
            // highlighted.
            tree_snapshot("37-tree-row-actions-menu", false, |shot| {
                shot.click(point(px(1248.), px(348.)));
                shot.settle();
            }),
            // The sources and classifiers of "26-tree-arrows", the pointer over
            // the AI Classifiers row's "…" button: the row's band, under the
            // arrows, half way to the rows above and below.
            tree_snapshot("38-tree-row-highlight", false, |shot| {
                shot.click(point(px(623.), px(169.)));
                shot.click(point(px(700.), px(170.)));
                shot.click(point(px(700.), px(382.)));
                shot.key("cmd-w");
                shot.click(point(px(623.), px(325.)));
                shot.click(point(px(640.), px(422.)));
                shot.click(point(px(640.), px(524.)));
                shot.key("cmd-w");
                shot.add_source_on("cov | GPT 5.5 xhigh | 4");
                shot.move_to(point(px(1248.), px(348.)), None);
                shot.settle();
            }),
            // "33-tree-inserted-row" with row editing turned off again and the
            // inserted row's band faded away, as it marks the row new only:
            // its "…" button where its remove button was.
            tree_snapshot("39-tree-inserted-row-faded", false, |shot| {
                shot.click(point(px(623.), px(169.)));
                shot.click(point(px(700.), px(170.)));
                shot.click(point(px(700.), px(382.)));
                shot.key("cmd-w");
                shot.click(point(px(623.), px(325.)));
                shot.click(point(px(640.), px(422.)));
                shot.click(point(px(640.), px(524.)));
                shot.key("cmd-w");
                shot.add_source_on("cov | GPT 5.5 xhigh | 4");
                shot.click(point(px(1248.), px(90.)));
                shot.click(point(px(1208.), px(270.)));
                shot.click(point(px(1248.), px(90.)));
                shot.move_to(point(px(640.), px(780.)), None);
                for _ in 0..3 {
                    shot.settle();
                }
            }),
            // The AI Classifiers row's Row Settings page, from its "…" menu:
            // the row's name to change.
            tree_snapshot("40-row-settings", false, |shot| {
                shot.click(point(px(1248.), px(348.)));
                shot.settle();
                for key in ["down", "down", "down", "enter"] {
                    shot.key(key);
                }
                shot.settle();
            }),
            // The 🔬 tab split right: two panes of about 520px, too narrow
            // for each level's description to clear its "…" button, so the
            // descriptions are hidden and each add box centred alone.
            tree_snapshot("41-tree-narrow", false, |shot| {
                shot.key("cmd-k");
                shot.key("right");
                shot.move_to(point(px(100.), px(700.)), None);
            }),
            // Two sources, two prompts in the AI Classifiers row, and a second
            // AI Classifier row under it with a fourth, its band faded: arrows
            // from each source to each classifier of the first row, and from
            // each of those to the second row's.
            tree_snapshot("42-tree-arrows-rows", false, |shot| {
                shot.add_source_on("cov | GPT 5.5 xhigh | 1");
                shot.add_source_on("cov | GPT 5.5 xhigh | 2");
                shot.include_prompts(2);
                shot.add_classifier_row(2, 3..4);
                shot.move_to(point(px(100.), px(780.)), None);
                for _ in 0..3 {
                    shot.settle();
                }
            }),
            // A source on and a prompt included, then left out again: with
            // nothing to run, the play button that showed stays, a disabled
            // stop sign.
            tree_snapshot("43-tree-stopped", false, |shot| {
                shot.add_source_on("cov | GPT 5.5 xhigh | 1");
                shot.include_prompts(1);
                shot.include_prompts(1);
                shot.move_to(point(px(100.), px(780.)), None);
            }),
            // The Data Source page with the pointer on its "Add Data Source"
            // button, which spans about 1123 to 1264 across and 75 to 98
            // down: its menu under it, right-aligned: "New…", the Europe PMC
            // sources, the patient records, locked, the kinds of source, and
            // "Other Forska Projects", each section apart.
            tree_snapshot("44-data-source-add-menu", false, |shot| {
                shot.click(point(px(623.), px(169.)));
                shot.move_to(point(px(1194.), px(86.)), None);
                shot.settle();
            }),
            // The sources and classifiers of "26-tree-arrows", the 🔬 tab
            // split right, and the `{}` button of the page on the right
            // clicked, which spans about 1211 to 1233 across: that page shows
            // the layout as JSON in its rows' place, the data sources' routes
            // and the prompts' ids in the rows, under its buttons, the `{}`
            // pressed, beside the rows of the 🔬 page on the left.
            tree_snapshot("45-tree-json", false, |shot| {
                shot.click(point(px(623.), px(169.)));
                shot.click(point(px(700.), px(170.)));
                shot.click(point(px(700.), px(382.)));
                shot.key("cmd-w");
                shot.click(point(px(623.), px(325.)));
                shot.click(point(px(640.), px(422.)));
                shot.click(point(px(640.), px(524.)));
                shot.key("cmd-w");
                shot.key("cmd-k");
                shot.key("right");
                shot.click(point(px(1222.), px(90.)));
                shot.move_to(point(px(100.), px(780.)), None);
            }),
            // The JSON of "45-tree-json" with its last brace deleted: it
            // says why it doesn't apply under the text, and with nothing to
            // run, both 🔬 pages' play buttons are stop signs. The
            // scrollbars that going to the end showed have faded.
            tree_snapshot("46-tree-json-error", false, |shot| {
                shot.click(point(px(623.), px(169.)));
                shot.click(point(px(700.), px(170.)));
                shot.click(point(px(700.), px(382.)));
                shot.key("cmd-w");
                shot.click(point(px(623.), px(325.)));
                shot.click(point(px(640.), px(422.)));
                shot.click(point(px(640.), px(524.)));
                shot.key("cmd-w");
                shot.key("cmd-k");
                shot.key("right");
                shot.click(point(px(1222.), px(90.)));
                shot.key("cmd-down");
                shot.key("backspace");
                shot.key("backspace");
                shot.move_to(point(px(100.), px(780.)), None);
                shot.hide_scrollbars();
            }),
            // The demo as it opens, the agent panel's thread empty: its
            // hint, the example questions, and the composer with the model
            // picker and the send button, muted with nothing to send.
            agent_snapshot("47-agent-panel", |_| {}),
            // Two Europe PMC sources on, a question answered with a
            // Markdown table, and a follow-up answered with a list.
            agent_snapshot("48-agent-conversation", |shot| {
                shot.europe_pmc_on();
                shot.ask("How many data sources are on and what are their record counts?");
                shot.ask("Which AI Classifier prompts does the tree use?");
            }),
            // "Group Row" on the data sources row: a border around it
            // alone, with two tabs, Group 2 and Group 3, each holding a data
            // sources row with its add box, Group 3, the copy, shown, and no
            // border around the rows under it.
            tree_snapshot("49-tree-group-row", false, |shot| {
                shot.group_rows(&[(0, false)]);
                shot.move_to(point(px(100.), px(780.)), None);
            }),
            // Two sources on and two prompts included, then "Group From Here
            // Down" on the data sources row: one border around every row,
            // Group 1's set, with tabs Group 1 and Group 2, Group 2's copy
            // shown, with the same sources and prompts.
            tree_snapshot("50-tree-group-from-here-down", false, |shot| {
                shot.add_source_on("cov | GPT 5.5 xhigh | 1");
                shot.add_source_on("cov | GPT 5.5 xhigh | 2");
                shot.include_prompts(2);
                shot.group_rows(&[(0, true)]);
                shot.move_to(point(px(100.), px(780.)), None);
            }),
            // The sources and prompts of "50-tree-group-from-here-down",
            // "Group Row" on the AI Classifiers row: a border around it alone,
            // its tabs over it, the data sources row above and the AI
            // analysis row under it outside, the arrows running across the
            // border's edges.
            tree_snapshot("51-tree-group-row-second", false, |shot| {
                shot.add_source_on("cov | GPT 5.5 xhigh | 1");
                shot.add_source_on("cov | GPT 5.5 xhigh | 2");
                shot.include_prompts(2);
                shot.group_rows(&[(1, false)]);
                shot.move_to(point(px(100.), px(780.)), None);
            }),
            // "Group From Here Down" on the AI Classifiers row: a border around
            // it and the AI analysis row, the data sources row above it
            // outside.
            tree_snapshot("52-tree-group-from-here-down-second", false, |shot| {
                shot.add_source_on("cov | GPT 5.5 xhigh | 1");
                shot.add_source_on("cov | GPT 5.5 xhigh | 2");
                shot.include_prompts(2);
                shot.group_rows(&[(1, true)]);
                shot.move_to(point(px(100.), px(780.)), None);
            }),
            // "Group From Here Down" on the data sources row, then again on
            // Group 2's top row: a third tab, a copy of Group 2, after it,
            // shown.
            tree_snapshot("53-tree-group-third-tab", false, |shot| {
                shot.add_source_on("cov | GPT 5.5 xhigh | 1");
                shot.group_rows(&[(0, true), (0, true)]);
                shot.move_to(point(px(100.), px(780.)), None);
            }),
            // Group 1 and Group 2 around every row, then in Group 2's tab
            // the AI Classifiers row grouped, and the data sources row: two
            // sets inside the tab, each with its border further in, the data
            // sources row's tabs beside the outer set's, a step down.
            tree_snapshot("54-tree-group-nested", false, |shot| {
                shot.add_source_on("cov | GPT 5.5 xhigh | 1");
                shot.add_source_on("cov | GPT 5.5 xhigh | 2");
                shot.include_prompts(2);
                shot.group_rows(&[(0, true), (1, false), (0, false)]);
                shot.move_to(point(px(100.), px(780.)), None);
                for _ in 0..3 {
                    shot.settle();
                }
            }),
            // The AI Classifiers row grouped, then its copy, shown, made an AI
            // analysis row and Group 2's tab clicked: the AI Classifiers row
            // with its two prompts, while Group 3 holds the AI analysis
            // row.
            tree_snapshot("55-tree-group-tabs-switched", false, |shot| {
                shot.add_source_on("cov | GPT 5.5 xhigh | 1");
                shot.add_source_on("cov | GPT 5.5 xhigh | 2");
                shot.include_prompts(2);
                shot.group_rows(&[(1, false)]);
                shot.make_analysis(1);
                shot.click(point(px(294.), px(289.)));
                shot.move_to(point(px(100.), px(780.)), None);
            }),
            // The groups of "54-tree-group-nested", the AI analysis row's
            // "…" button clicked: the row highlighted across the page,
            // under the borders, and its menu, with "Group Settings" now
            // that there are groups, and "Group From Here Down" disabled,
            // the row the last of its tab's.
            tree_snapshot("56-tree-groups-row-actions-menu", false, |shot| {
                shot.add_source_on("cov | GPT 5.5 xhigh | 1");
                shot.add_source_on("cov | GPT 5.5 xhigh | 2");
                shot.include_prompts(2);
                shot.group_rows(&[(0, true), (1, false), (0, false)]);
                shot.click(point(px(1216.), px(628.)));
                shot.move_to(point(px(100.), px(780.)), None);
                shot.settle();
            }),
            // The groups of "54-tree-group-nested" while editing rows, with
            // a row inserted under the AI Classifiers row, in its tab: the new
            // row's band across the page, under the borders, and the
            // borders stopping short of the insert buttons.
            tree_snapshot("57-tree-groups-edit-rows", false, |shot| {
                shot.add_source_on("cov | GPT 5.5 xhigh | 1");
                shot.add_source_on("cov | GPT 5.5 xhigh | 2");
                shot.include_prompts(2);
                shot.group_rows(&[(0, true), (1, false), (0, false)]);
                shot.click(point(px(1248.), px(90.)));
                shot.insert_row_below(1);
                shot.move_to(point(px(100.), px(780.)), None);
            }),
            // The Group Settings page of the AI Classifiers row's tab, Group 4,
            // with its name to change, its row, and "Remove Group" top right.
            tree_snapshot("58-group-settings", false, |shot| {
                shot.add_source_on("cov | GPT 5.5 xhigh | 1");
                shot.include_prompts(2);
                shot.group_rows(&[(0, true), (1, false)]);
                shot.show_group_settings(4);
                shot.move_to(point(px(640.), px(30.)), None);
                shot.settle();
            }),
            // The groups of "54-tree-group-nested" on the 🔬 page split
            // right, and the page on the right showing the JSON, its cursor
            // gone down to the first set: Group 1's set is the top level,
            // and each set an item of the rows, its "groups".
            tree_snapshot("59-tree-groups-json", false, |shot| {
                shot.add_source_on("cov | GPT 5.5 xhigh | 1");
                shot.add_source_on("cov | GPT 5.5 xhigh | 2");
                shot.include_prompts(2);
                shot.group_rows(&[(0, true), (1, false), (0, false)]);
                shot.key("cmd-k");
                shot.key("right");
                shot.click(point(px(1222.), px(90.)));
                for _ in 0..40 {
                    shot.key("down");
                }
                shot.move_to(point(px(100.), px(780.)), None);
                shot.hide_scrollbars();
            }),
            // The AI Classifiers row and the data sources row grouped, then
            // "Group From Here Down" on the data sources row, alone in its
            // tab: the whole tree copied, a border around every row with
            // tabs Group 1 and Group 6, the copy, shown, and in it copies of
            // both sets, each showing the copy of the tab that showed.
            tree_snapshot("60-tree-group-from-here-down-wraps-sets", false, |shot| {
                shot.add_source_on("cov | GPT 5.5 xhigh | 1");
                shot.add_source_on("cov | GPT 5.5 xhigh | 2");
                shot.include_prompts(2);
                shot.group_rows(&[(1, false), (0, false), (0, true)]);
                shot.move_to(point(px(100.), px(780.)), None);
                for _ in 0..3 {
                    shot.settle();
                }
            }),
            // "47-agent-panel" with the dock at its narrowest: the
            // composer's placeholder wraps onto a second line, as typed
            // text would, and the composer stays four lines tall.
            agent_snapshot("61-agent-panel-narrow", |shot| {
                shot.resize_left_dock(AGENT_PANEL_MIN_WIDTH);
            }),
            // Group 1 and Group 2 around every row, Group 2 shown, and the
            // AI Classifiers row grouped, the pointer over Group 1's tab: its
            // close button shows after its name, in the room the tab keeps
            // for it, and no other tab's does.
            tree_snapshot("62-tree-group-tab-close", false, |shot| {
                shot.add_source_on("cov | GPT 5.5 xhigh | 1");
                shot.add_source_on("cov | GPT 5.5 xhigh | 2");
                shot.include_prompts(2);
                shot.group_rows(&[(0, true), (1, false)]);
                shot.move_to(point(px(290.), px(132.)), None);
            }),
            // "26-tree-arrows" zoomed in three steps with cmd-=, to an 18px
            // buffer font: the page, its boxes, text, arrows, dots and
            // buttons a fifth larger, the tab bar and dock as they were.
            tree_snapshot("63-tree-zoomed", false, |shot| {
                shot.click(point(px(623.), px(169.)));
                shot.click(point(px(700.), px(170.)));
                shot.click(point(px(700.), px(382.)));
                shot.key("cmd-w");
                shot.click(point(px(623.), px(325.)));
                shot.click(point(px(640.), px(422.)));
                shot.click(point(px(640.), px(524.)));
                shot.key("cmd-w");
                shot.add_source_on("cov | GPT 5.5 xhigh | 4");
                shot.move_to(point(px(640.), px(780.)), None);
                for _ in 0..3 {
                    shot.key("cmd-=");
                }
            }),
            // The first question of "48-agent-conversation" answered, then
            // the panel, focused, zoomed in three steps: its
            // UI font 19px and its buffer font 15px, the table's columns
            // still fitting their text; the 🔬 page as it was.
            agent_snapshot("64-agent-panel-zoomed", |shot| {
                shot.europe_pmc_on();
                shot.ask("How many data sources are on and what are their record counts?");
                // A click in the composer, at about 200 by 690, focuses it.
                shot.click(point(px(200.), px(690.)));
                for _ in 0..3 {
                    shot.key("cmd-=");
                }
            }),
            // "10-editor" zoomed in three steps: the buffer font 18px, its
            // lines and line numbers taller.
            editor_snapshot("65-editor-zoomed", |shot| {
                for _ in 0..5 {
                    shot.key("down");
                }
                for _ in 0..3 {
                    shot.key("cmd-=");
                }
            }),
            // The AI analysis page, opened from its add box: the analyses,
            // the AI filter alone so far, with its icon, what it does and a
            // switch, off.
            tree_snapshot("66-ai-analysis-page", false, |shot| {
                shot.click(point(px(623.), px(481.)));
                shot.move_to(point(px(640.), px(700.)), None);
            }),
            // Its switch on: the row runs the AI filter.
            tree_snapshot("67-ai-analysis-filter-on", false, |shot| {
                shot.click(point(px(623.), px(481.)));
                shot.run_ai_filter(2);
                shot.move_to(point(px(640.), px(700.)), None);
            }),
            // A source on, a prompt included and the AI filter run: the AI
            // analysis row's box, named after it, an arrow into it from the
            // AI Classifier's box, and under its name its three square
            // buttons, an eye, a cog wheel and "…". The pointer is over the
            // box, which shows its remove button.
            tree_snapshot("68-tree-ai-filter", false, |shot| {
                shot.add_source_on("cov | GPT 5.5 xhigh | 1");
                shot.include_prompts(1);
                shot.run_ai_filter(2);
                shot.move_to(point(px(721.), px(476.)), None);
            }),
            // Its "…" button clicked: pressed, with its menu under it, "Show
            // AI filter analysis", "Show AI filter settings" and "Remove
            // Analysis".
            tree_snapshot("69-tree-ai-filter-menu", false, |shot| {
                shot.add_source_on("cov | GPT 5.5 xhigh | 1");
                shot.include_prompts(1);
                shot.run_ai_filter(2);
                shot.click(point(px(757.), px(520.)));
                shot.settle();
            }),
            // Its eye clicked: the "AI filter analysis" page, after the 🔬 tab,
            // under the row's name: the mock articles, after the web app's
            // reviews page, the filters over the first 50.
            tree_snapshot("70-filter-analysis-page", false, |shot| {
                shot.add_source_on("cov | GPT 5.5 xhigh | 1");
                shot.include_prompts(1);
                shot.run_ai_filter(2);
                shot.click(point(px(685.), px(520.)));
                shot.move_to(point(px(120.), px(400.)), None);
            }),
            // The dock hidden and the page scrolled to the rows.
            tree_snapshot("71-filter-analysis-table", false, |shot| {
                shot.add_source_on("cov | GPT 5.5 xhigh | 1");
                shot.include_prompts(1);
                shot.run_ai_filter(2);
                shot.click(point(px(685.), px(520.)));
                shot.key("cmd-b");
                shot.scroll(point(px(640.), px(500.)), point(px(0.), px(-300.)));
                shot.move_to(point(px(900.), px(86.)), None);
            }),
            // The AI filter run with no data source on and no prompt in
            // the AI Classifier: its eye clicked, the AI filter analysis page
            // says what it lacks in place of the articles.
            tree_snapshot("72-filter-analysis-not-connected", false, |shot| {
                shot.run_ai_filter(2);
                shot.click(point(px(685.), px(520.)));
                shot.move_to(point(px(120.), px(400.)), None);
            }),
            // September 2026's upload days picked, and the calendar button,
            // which shows them, clicked again: the calendar opens under it
            // on September with the days picked, and "Clear Dates".
            tree_snapshot("73-filter-analysis-dates", false, |shot| {
                shot.add_source_on("cov | GPT 5.5 xhigh | 1");
                shot.include_prompts(1);
                shot.run_ai_filter(2);
                shot.click(point(px(685.), px(520.)));
                shot.pick_upload_days("2026-09-01", "2026-09-30");
                // The calendar button, at about 822 by 179.
                shot.click(point(px(822.), px(179.)));
                shot.move_to(point(px(120.), px(400.)), None);
            }),
            // "31-prompt-page" with Range picked from its Valid
            // Classifications select, four items down from "Yes, No or
            // Maybe": its bounds, From 1 to 10, side by side under it.
            tree_snapshot("74-prompt-page-range", false, |shot| {
                shot.click(point(px(623.), px(325.)));
                shot.click(point(px(640.), px(422.)));
                shot.click(point(px(640.), px(524.)));
                shot.key("cmd-w");
                shot.click(point(px(623.), px(325.)));
                // The select, at about 758 by 252.
                shot.click(point(px(758.), px(252.)));
                for key in ["down", "down", "down", "down", "enter"] {
                    shot.key(key);
                }
                shot.move_to(point(px(640.), px(30.)), None);
            }),
            // "31-prompt-page" with Custom text picked, two items down from
            // "Yes, No or Maybe": its answers, yes, no and maybe, one to a
            // row, each with a remove button on its right, and "Add
            // Classification" under them.
            tree_snapshot("75-prompt-page-custom-text", false, |shot| {
                shot.click(point(px(623.), px(325.)));
                shot.click(point(px(640.), px(422.)));
                shot.click(point(px(640.), px(524.)));
                shot.key("cmd-w");
                shot.click(point(px(623.), px(325.)));
                shot.click(point(px(758.), px(252.)));
                for key in ["down", "down", "enter"] {
                    shot.key(key);
                }
                shot.move_to(point(px(640.), px(30.)), None);
            }),
            // The AI filter's cog wheel clicked: the "AI filter settings"
            // page, after the 🔬 tab, listing the AI Classifier row's two
            // prompts, with no group's name, as there is only the default
            // group.
            tree_snapshot("76-ai-filter-settings", false, |shot| {
                shot.add_source_on("cov | GPT 5.5 xhigh | 1");
                shot.include_prompts(2);
                shot.run_ai_filter(2);
                // The cog wheel, right of the eye.
                shot.click(point(px(721.), px(520.)));
                shot.move_to(point(px(120.), px(400.)), None);
            }),
            // The AI Classifier row grouped, "Group Row": the page lists its
            // prompts under "Group 2" and its copy's under "Group 3".
            tree_snapshot("77-ai-filter-settings-groups", false, |shot| {
                shot.add_source_on("cov | GPT 5.5 xhigh | 1");
                shot.include_prompts(2);
                shot.run_ai_filter(2);
                shot.group_rows(&[(1, false)]);
                shot.show_analysis_settings(2);
                shot.move_to(point(px(120.), px(400.)), None);
            }),
        ]
    }

    /// The demo with the agent panel, after `steps`.
    fn agent_snapshot(name: &'static str, steps: fn(&mut Shot)) -> Trial {
        Trial::test(name, move || {
            let mut shot = Shot::with_agent();
            steps(&mut shot);
            shot.check(name)
        })
    }
}
