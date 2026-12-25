//! The demo workspace in GPUI's headless app, and what the snapshots do to it.

mod compare;
mod deduplicate;
mod filter_keeps;
mod human;
mod source_dates;
mod trials;

use std::sync::Arc;

use agent::{AGENT_PANEL_MIN_WIDTH, AgentPanel, AgentRequest, ScriptedBackend, set_backend};
use editor::{Buffer, Editor};
use gpui_kit::{
    AnyWindowHandle, AppContext, Bounds, Context, HeadlessAppContext, InputEvent, Keystroke,
    Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point,
    ScrollDelta, ScrollWheelEvent, TouchPhase, Window, WindowBounds, WindowOptions, assets::Assets,
    point, px, size,
};
use libtest_mimic::Trial;
use project::{
    analyses::{Analysis, AnalysisPage, TextKeep, classifiers_above, open_analysis_settings},
    data_sources::DataSource,
    level::LevelKind,
    reviews::open_article_page,
    tree::TreeItem,
};
use workspace::{
    Workspace,
    app_actions::OpenProjectSettings,
    placeholder::{PlaceholderItem, PlaceholderPanel},
    workspace_actions::NewFile,
};

use crate::snapshot;

/// Every snapshot, in order.
pub fn trials() -> Vec<Trial> {
    let mut trials = trials::trials();
    trials.extend(compare::trials());
    trials.extend(deduplicate::trials());
    trials.extend(filter_keeps::trials());
    trials.extend(human::trials());
    trials.extend(source_dates::trials());
    trials
}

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

/// The demo's five placeholder tabs, numbered on by `NewFile`.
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
            include_str!("../../../assets/demo/Welcome.md"),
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

/// Where [`writable_editors`] keeps Welcome.md: a directory that exists,
/// unlike `/forska-snapshots`, so its writes succeed.
fn writable_welcome() -> std::path::PathBuf {
    std::env::temp_dir()
        .join(format!("forska-snapshots-{}", std::process::id()))
        .join("Welcome.md")
}

/// [`editors`], with Welcome.md in a file the editor can write, fresh from
/// the sample.
fn writable_editors(workspace: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
    let path = writable_welcome();
    let text = include_str!("../../../assets/demo/Welcome.md");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, text).unwrap();
    let welcome = cx.new(|cx| Buffer::new(text, Some(path), cx));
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
            include_str!("../../../assets/demo/Welcome.md"),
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
            forska::init_with_keymap(cx, workspace::Keymap::MacOs);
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
            route: format!("imported-file:{name}").into(),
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
        self.sources_on(&[
            "/api/datasources/import/europe-pmc-ppr",
            "/api/datasources/import/pubmed",
        ]);
    }

    /// Adds Europe PMC preprints and OpenAlex to the 🔬 tab's data sources
    /// row.
    fn preprints_and_openalex_on(&mut self) {
        self.sources_on(&[
            "/api/datasources/import/europe-pmc-ppr",
            "/api/datasources/import/openalex",
        ]);
    }

    /// Switches the 🔬 tab's data sources whose routes are `routes` on.
    fn sources_on(&mut self, routes: &[&str]) {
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
                for route in routes {
                    sources.toggle(row, &(*route).into(), cx);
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

    /// Picks `from` to `to` in the active Filter analysis page's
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
                .expect("the Filter analysis page");
            let calendar = page.read(cx).reviews().read(cx).calendar().clone();
            calendar.update(cx, |calendar, cx| {
                calendar.activate_date(from, cx);
                calendar.activate_date(to, cx);
            });
        });
        self.draw();
    }

    /// Branches the 🔬 tab's rows as their "…" menus' "Branch From Here"
    /// does: for each of `rows`, from the row at its place shown down.
    fn branch_rows(&mut self, rows: &'static [usize]) {
        let tree = self.tree();
        self.cx.update(|cx| {
            tree.update(cx, |tree, cx| {
                for &ix in rows {
                    let id = tree.levels(cx)[ix].id;
                    tree.branch_from_here(id, cx)
                }
            })
        });
        self.draw();
    }

    /// Shows the Branch Settings page of the branch `branch`, as a row's
    /// "…" menu does for the innermost branch that holds it.
    fn show_branch_settings(&mut self, branch: usize) {
        let tree = self.tree();
        self.cx
            .update_window(self.window, |_, window, cx| {
                tree.update(cx, |tree, cx| tree.show_branch_settings(branch, window, cx))
            })
            .unwrap();
        self.draw();
    }

    /// Shows the Filter settings page of the Analysis or transformation row at `ix`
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

    /// Shows the page of the sample's article at `ix`, as its title on the
    /// Filter analysis page does.
    fn show_article(&mut self, ix: usize) {
        let workspace = self._workspace.clone();
        self.cx
            .update_window(self.window, |_, window, cx| {
                workspace.update(cx, |workspace, cx| {
                    open_article_page(workspace, ix, window, cx)
                })
            })
            .unwrap();
        self.draw();
    }

    /// Picks for the Filter of the Analysis or transformation row at `ix` on the 🔬 tab
    /// the answers `picks` to keep, as its settings page's checkboxes do:
    /// each the index of an AI Classifier in the page's list, and an
    /// answer.
    fn keep_answers(&mut self, ix: usize, picks: &[(usize, &str)]) {
        let tree = self.tree();
        self.cx.update(|cx| {
            let setup = tree.read(cx).setup().clone();
            let row = tree.read(cx).levels(cx)[ix].id;
            let classifiers = classifiers_above(&setup, row, cx);
            setup.analyses.update(cx, |analyses, cx| {
                for &(c, answer) in picks {
                    analyses.toggle_kept(row, &classifiers[c].id(), &answer.into(), cx);
                }
            })
        });
        self.draw();
    }

    /// Keeps the numbers `from` to `to` of the AI Classifier at
    /// `classifier` in the list of the settings page of the AI
    /// analysis row at `ix`, as its range slider's ends do.
    fn keep_range(&mut self, ix: usize, classifier: usize, range: (i64, i64)) {
        let tree = self.tree();
        self.cx.update(|cx| {
            let setup = tree.read(cx).setup().clone();
            let row = tree.read(cx).levels(cx)[ix].id;
            let id = classifiers_above(&setup, row, cx)[classifier].id();
            setup
                .analyses
                .update(cx, |analyses, cx| analyses.set_range(row, &id, range, cx))
        });
        self.draw();
    }

    /// Keeps the answers of the AI Classifier at `classifier` in the list
    /// of the settings page of the Analysis or transformation row at `ix`, answers
    /// that are any text, the way `way` by `text`, as its radio button and
    /// the text typed under it do.
    fn keep_text(&mut self, ix: usize, classifier: usize, way: TextKeep, text: &'static str) {
        let tree = self.tree();
        self.cx.update(|cx| {
            let setup = tree.read(cx).setup().clone();
            let row = tree.read(cx).levels(cx)[ix].id;
            let id = classifiers_above(&setup, row, cx)[classifier].id();
            setup.analyses.update(cx, |analyses, cx| {
                analyses.set_text_keep(row, &id, way, cx);
                analyses.set_text(row, &id, way, text.into(), cx);
            })
        });
        self.draw();
    }

    /// Gives the prompt at `ix` in the 🔬 tab's list the answers
    /// `answer_type`, as its page's "Allowed Answers" saves them.
    fn set_answer_type(&mut self, ix: usize, answer_type: &str) {
        let tree = self.tree();
        self.cx.update(|cx| {
            let prompts = tree.read(cx).ai_classifiers().clone();
            prompts.update(cx, |prompts, cx| {
                let saved = prompts.prompts()[ix].clone();
                let heading = saved.heading.as_deref().unwrap_or_default();
                prompts.edit_prompt(&saved.id, heading, answer_type, &saved.text, cx)
            })
        });
        self.draw();
    }

    /// Makes the row at `ix` on the 🔬 tab an Analysis or transformation row, as its Row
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

    /// Makes the Analysis or transformation row at `ix` on the 🔬 tab run the Filter,
    /// as its Analysis or transformation page's switch does.
    fn run_ai_filter(&mut self, ix: usize) {
        self.run_analysis(ix, Analysis::AiFilter);
    }

    /// Makes the Analysis or transformation row at `ix` on the 🔬 tab run `analysis`, as
    /// its Analysis or transformation page's switch does.
    fn run_analysis(&mut self, ix: usize, analysis: Analysis) {
        let tree = self.tree();
        self.cx.update(|cx| {
            let id = tree.read(cx).levels(cx)[ix].id;
            let analyses = tree.read(cx).analyses().clone();
            analyses.update(cx, |analyses, cx| analyses.set(id, Some(analysis), cx));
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

/// [`editor_snapshot`], with Welcome.md in a file it can write.
fn writable_editor_snapshot(name: &'static str, steps: fn(&mut Shot)) -> Trial {
    Trial::test(name, move || {
        let mut shot = Shot::with_items(writable_editors);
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
        let mut shot = Shot::with_items(|ws, window, cx| with_tree(demo_editors, ws, window, cx));
        steps(&mut shot);
        shot.check(name)
    })
}

/// The demo with the agent panel, after `steps`.
fn agent_snapshot(name: &'static str, steps: fn(&mut Shot)) -> Trial {
    Trial::test(name, move || {
        let mut shot = Shot::with_agent();
        steps(&mut shot);
        shot.check(name)
    })
}
