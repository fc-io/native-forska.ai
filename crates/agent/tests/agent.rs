//! The agent panel, driven as a user would through a headless window, with
//! a scripted backend in place of the Claude Code CLI: sending from the
//! composer and from the example questions, the answer streaming in,
//! stopping it, follow-ups, new threads, errors, the model picker, the
//! composer's placeholder and growth, and what the model is told about the
//! app.

use std::{cell::RefCell, rc::Rc, time::Duration};

use editor::{Buffer, Editor};
use project::tree::TreeItem;
use settings::{ModelRole, settings_store};
use ui::{
    theme::BUFFER_FONT_SIZE,
    zoom::{self, Zoom},
};
use workspace::{Panel, Workspace, app_actions::ResetAllZoom};

use agent::{
    AGENT_PANEL_DEFAULT_WIDTH, AGENT_PANEL_MIN_WIDTH, AgentBackend, AgentPanel, AgentRequest,
    AgentStream, AnswerState, ChatMessage, ClaudeCodeBackend, EXAMPLE_QUESTIONS, NEW_THREAD_TITLE,
    ScriptedBackend, ThreadEntry, set_backend,
};
use gpui_kit::{
    App, AppContext, Bounds, Entity, InputEvent, Modifiers, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, Point, TestAppContext, VisualTestContext, WindowBounds,
    WindowOptions, px, size,
};

/// How long the scripted backend waits between pieces of an answer, each
/// [`CHUNK`] characters.
const DELAY: Duration = Duration::from_millis(10);
const CHUNK: usize = 4;
const REPLY: &str = "There are **2** data sources on.";
/// A line of the composer: gpui-component's input line height, 1.25rem.
const LINE_HEIGHT: Pixels = px(20.);

/// Records each request, then answers as `inner` does.
struct Recording<B> {
    inner: B,
    requests: Rc<RefCell<Vec<AgentRequest>>>,
}

impl<B: AgentBackend> AgentBackend for Recording<B> {
    fn stream(&self, request: AgentRequest, cx: &App) -> AgentStream {
        self.requests.borrow_mut().push(request.clone());
        self.inner.stream(request, cx)
    }
}

struct Harness {
    cx: VisualTestContext,
    workspace: Entity<Workspace>,
    panel: Entity<AgentPanel>,
    requests: Rc<RefCell<Vec<AgentRequest>>>,
}

impl Harness {
    /// The demo's layout, the 🔬 tab and Welcome.md, with the agent panel
    /// in the open dock, answering [`REPLY`] a few characters at a time.
    fn new(cx: &mut TestAppContext) -> Self {
        Self::with_backend(
            cx,
            ScriptedBackend::new(|_| Ok(REPLY.into()))
                .delay(DELAY)
                .chunk_chars(CHUNK),
        )
    }

    fn with_backend(cx: &mut TestAppContext, backend: impl AgentBackend) -> Self {
        let requests = Rc::new(RefCell::new(Vec::new()));
        let recording = Recording {
            inner: backend,
            requests: requests.clone(),
        };
        cx.update(|cx| {
            gpui_kit::init(cx);
            ui::init(cx);
            workspace::init_with_keymap(cx, workspace::Keymap::MacOs);
            editor::init(cx);
            settings::init(cx);
            set_backend(recording, cx);
        });
        let panel_slot = Rc::new(RefCell::new(None));
        let slot = panel_slot.clone();
        let (window, workspace) = cx.update(|cx| {
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(Bounds {
                        origin: Point::default(),
                        size: size(px(1280.), px(800.)),
                    })),
                    ..Default::default()
                },
                cx,
                |window, cx| {
                    cx.new(|cx| {
                        let mut workspace = Workspace::new(window, cx);
                        let welcome =
                            cx.new(|cx| Buffer::new("# Welcome\n\nHello from Forska.\n", None, cx));
                        let editor = cx.new(|cx| Editor::new(welcome, window, cx));
                        workspace.add_item_to_active_pane(Box::new(editor), false, window, cx);
                        let tree = cx.new(TreeItem::new);
                        workspace.add_item_to_active_pane(Box::new(tree), false, window, cx);
                        let weak = workspace.weak_handle();
                        let panel = cx.new(|cx| AgentPanel::new(weak, window, cx));
                        *slot.borrow_mut() = Some(panel.clone());
                        workspace.add_panel(panel, window, cx);
                        workspace.set_left_dock_open(true, window, cx);
                        workspace.focus_active_pane(window, cx);
                        workspace
                    })
                },
            )
            .expect("open the workspace window")
        });
        cx.update_window(window, |_, window, _| window.activate_window())
            .unwrap();
        let panel = panel_slot.borrow_mut().take().expect("the agent panel");
        let mut harness = Self {
            cx: VisualTestContext::from_window(window, cx),
            workspace,
            panel,
            requests,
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

    fn bounds(&mut self, selector: &'static str) -> Option<Bounds<Pixels>> {
        self.cx.debug_bounds(selector)
    }

    fn click(&mut self, selector: &'static str) {
        let position = self
            .bounds(selector)
            .unwrap_or_else(|| panic!("nothing drawn for {selector:?}"))
            .center();
        self.event(MouseMoveEvent {
            position,
            pressed_button: None,
            modifiers: Modifiers::default(),
        });
        self.event(MouseDownEvent {
            button: MouseButton::Left,
            position,
            modifiers: Modifiers::default(),
            click_count: 1,
            first_mouse: false,
        });
        self.event(MouseUpEvent {
            button: MouseButton::Left,
            position,
            modifiers: Modifiers::default(),
            click_count: 1,
        });
    }

    fn keys(&mut self, keystrokes: &str) {
        self.cx.simulate_keystrokes(keystrokes);
        self.draw();
    }

    fn type_text(&mut self, text: &str) {
        self.cx.simulate_input(text);
        self.draw();
    }

    /// Focuses the composer, as opening the dock does.
    fn focus_composer(&mut self) {
        let panel = self.panel.clone();
        self.cx.update(|window, cx| {
            let handle = panel.read(cx).activation_focus_handle(cx);
            window.focus(&handle, cx);
        });
        self.draw();
    }

    fn composer_focused(&mut self) -> bool {
        let panel = self.panel.clone();
        self.cx.update(|window, cx| {
            panel
                .read(cx)
                .activation_focus_handle(cx)
                .is_focused(window)
        })
    }

    /// Types `question` into the composer and presses enter.
    fn ask(&mut self, question: &str) {
        self.focus_composer();
        self.type_text(question);
        self.keys("enter");
    }

    /// Lets the scripted answer stream in for `ms` milliseconds.
    fn advance(&mut self, ms: u64) {
        self.cx.executor().advance_clock(Duration::from_millis(ms));
        self.draw();
    }

    /// Lets the answer stream in to the end.
    fn finish(&mut self) {
        self.advance(10_000);
    }

    fn read<R>(&mut self, f: impl FnOnce(&AgentPanel, &App) -> R) -> R {
        let panel = self.panel.clone();
        self.cx.read(|cx| f(panel.read(cx), cx))
    }

    /// Each entry as `(kind, text)`.
    fn entries(&mut self) -> Vec<(&'static str, String)> {
        self.read(|panel, _| {
            panel
                .entries()
                .iter()
                .map(|entry| {
                    let kind = match entry {
                        ThreadEntry::User { .. } => "user",
                        ThreadEntry::Assistant { .. } => "assistant",
                        ThreadEntry::Error { .. } => "error",
                    };
                    (kind, entry.text().to_string())
                })
                .collect()
        })
    }

    /// The last answer's state.
    fn answer_state(&mut self) -> Option<AnswerState> {
        self.read(|panel, _| {
            panel.entries().iter().rev().find_map(|entry| match entry {
                ThreadEntry::Assistant { state, .. } => Some(*state),
                _ => None,
            })
        })
    }

    fn composer_text(&mut self) -> String {
        self.read(|panel, cx| panel.composer_text(cx).to_string())
    }

    fn requests(&self) -> Vec<AgentRequest> {
        self.requests.borrow().clone()
    }

    /// The 🔬 tab, whose data sources the tests switch on.
    fn tree(&mut self) -> Entity<TreeItem> {
        let workspace = self.workspace.clone();
        self.cx.read(|cx| {
            workspace.read(cx).panes()[0]
                .read(cx)
                .items()
                .find_map(|item| item.to_any_view().downcast::<TreeItem>().ok())
                .expect("the 🔬 tab")
        })
    }
}

#[gpui_kit::test]
fn the_empty_thread_offers_example_questions_and_a_click_sends_one(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx);
    assert_eq!(h.read(|panel, _| panel.title()), NEW_THREAD_TITLE);
    assert!(h.bounds("agent-empty-state").is_some());
    for ix in 0..EXAMPLE_QUESTIONS.len() {
        let selector: &'static str = Box::leak(format!("agent-example-{ix}").into_boxed_str());
        assert!(h.bounds(selector).is_some(), "{selector} is drawn");
    }
    assert!(h.bounds("agent-thread").is_none());

    h.click("agent-example-1");
    assert_eq!(
        h.requests()[0].messages,
        [ChatMessage::user(EXAMPLE_QUESTIONS[1])]
    );
    h.finish();
    assert_eq!(
        h.entries(),
        [
            ("user", EXAMPLE_QUESTIONS[1].to_string()),
            ("assistant", REPLY.to_string())
        ]
    );
    assert_eq!(h.answer_state(), Some(AnswerState::Done));
    assert!(h.bounds("agent-empty-state").is_none());
    assert!(h.bounds("agent-thread").is_some());
    assert_eq!(h.read(|panel, _| panel.title()), EXAMPLE_QUESTIONS[1]);
    // Zed's message editor keeps the focus for the next question.
    assert!(h.composer_focused());
}

#[gpui_kit::test]
fn enter_sends_and_the_answer_streams_in_piece_by_piece(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx);
    h.focus_composer();
    h.type_text("How many data sources are on?");
    assert!(h.bounds("agent-send").is_some());
    h.keys("enter");

    // The question moves from the composer into the thread.
    assert_eq!(h.composer_text(), "");
    assert_eq!(
        h.entries()[0],
        ("user", "How many data sources are on?".into())
    );
    assert!(h.read(|panel, _| panel.is_generating()));
    assert_eq!(
        h.answer_state(),
        Some(AnswerState::Streaming { thinking: false })
    );
    // While it streams, the send button is a stop button.
    assert!(h.bounds("agent-stop").is_some());
    assert!(h.bounds("agent-send").is_none());

    h.advance(DELAY.as_millis() as u64 * 2);
    let partial = h.entries()[1].1.clone();
    assert!(
        !partial.is_empty() && partial.len() < REPLY.len() && REPLY.starts_with(&partial),
        "part of the answer has come: {partial:?}"
    );
    h.advance(DELAY.as_millis() as u64);
    let more = h.entries()[1].1.clone();
    assert!(more.len() > partial.len(), "more comes: {more:?}");

    h.finish();
    assert_eq!(h.entries()[1], ("assistant", REPLY.into()));
    assert_eq!(h.answer_state(), Some(AnswerState::Done));
    assert!(!h.read(|panel, _| panel.is_generating()));
    assert!(h.bounds("agent-stop").is_none());
    assert!(h.bounds("agent-send").is_some());
}

#[gpui_kit::test]
fn shift_enter_starts_a_new_line_and_an_empty_composer_sends_nothing(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx);
    h.focus_composer();
    h.keys("enter");
    h.type_text("Which rows");
    h.keys("shift-enter");
    h.type_text("are there?");
    assert_eq!(h.composer_text(), "Which rows\nare there?");
    assert!(h.entries().is_empty());
    assert!(h.requests().is_empty());

    h.keys("enter");
    assert_eq!(h.entries()[0], ("user", "Which rows\nare there?".into()));
}

#[gpui_kit::test]
fn the_model_is_told_about_the_app_as_it_is_on_each_send(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx);
    let tree = h.tree();
    let sources = h.cx.read(|cx| tree.read(cx).data_sources().clone());
    let row = h.cx.read(|cx| tree.read(cx).levels(cx)[0].id);
    h.cx.update(|_, cx| {
        sources.update(cx, |sources, cx| {
            sources.toggle(row, &"/api/datasources/import/pubmed".into(), cx)
        })
    });
    h.ask("How many data sources are on and what are their record counts?");
    h.finish();

    let request = &h.requests()[0];
    let system = &request.system_prompt;
    assert!(system.starts_with("You are Forska's assistant"));
    assert!(system.contains("1 of 16 data sources are on."));
    assert!(system.contains("   - Data source \"Europe PMC PubMed Mirror\": 100 000 records"));
    assert!(system.contains("   - Total records: 100 000"));
    assert!(system.contains("data_sources = [\"/api/datasources/import/pubmed\"]"));
    assert!(
        system.contains("Hello from Forska."),
        "the open document's text"
    );
    assert!(system.contains("- AI suggestions: using model"));
    assert_eq!(request.model.model_name, "claude-sonnet-5-5");
    assert_eq!(request.model.effort.as_deref(), Some("high"));

    // A second source on: the next send's snapshot has it.
    h.cx.update(|_, cx| {
        sources.update(cx, |sources, cx| {
            sources.toggle(row, &"/api/datasources/import/europe-pmc-ppr".into(), cx)
        })
    });
    h.ask("And now?");
    h.finish();
    let system = &h.requests()[1].system_prompt;
    assert!(system.contains("2 of 16 data sources are on."));
    assert!(system.contains("   - Total records: 200 000"));
}

#[gpui_kit::test]
fn a_follow_up_sends_the_conversation_so_far(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx);
    h.ask("How many data sources are on?");
    h.finish();
    h.ask("Which ones?");
    h.finish();
    assert_eq!(
        h.requests()[1].messages,
        [
            ChatMessage::user("How many data sources are on?"),
            ChatMessage::assistant(REPLY),
            ChatMessage::user("Which ones?"),
        ]
    );
    assert_eq!(
        h.entries()
            .iter()
            .map(|(kind, _)| *kind)
            .collect::<Vec<_>>(),
        ["user", "assistant", "user", "assistant"]
    );
    // The title stays the first question.
    assert_eq!(
        h.read(|panel, _| panel.title()),
        "How many data sources are on?"
    );
}

#[gpui_kit::test]
fn stop_keeps_what_came_and_nothing_more_comes(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx);
    h.ask("How many data sources are on?");
    h.advance(DELAY.as_millis() as u64 * 2);
    h.click("agent-stop");

    let partial = h.entries()[1].1.clone();
    assert!(!partial.is_empty() && partial.len() < REPLY.len());
    assert_eq!(h.answer_state(), Some(AnswerState::Stopped));
    assert!(!h.read(|panel, _| panel.is_generating()));
    assert!(h.bounds("agent-send").is_some());
    h.finish();
    assert_eq!(h.entries()[1].1, partial, "the answer stays as it was");

    // A follow-up carries the part that came.
    h.ask("Go on.");
    assert_eq!(h.requests()[1].messages[1], ChatMessage::assistant(partial));
}

#[gpui_kit::test]
fn escape_in_the_composer_stops_the_answer(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx);
    h.ask("How many data sources are on?");
    h.advance(DELAY.as_millis() as u64);
    h.keys("escape");
    assert_eq!(h.answer_state(), Some(AnswerState::Stopped));
    assert!(!h.read(|panel, _| panel.is_generating()));
}

#[gpui_kit::test]
fn new_thread_empties_the_thread_and_the_composer(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx);
    h.ask("How many data sources are on?");
    h.finish();
    h.type_text("a draft");
    h.click("agent-new-thread");
    assert!(h.entries().is_empty());
    assert_eq!(h.composer_text(), "");
    assert_eq!(h.read(|panel, _| panel.title()), NEW_THREAD_TITLE);
    assert!(h.bounds("agent-empty-state").is_some());
    assert!(h.composer_focused());

    // A new question starts a new conversation.
    h.ask("Which rows are there?");
    let requests = h.requests();
    assert_eq!(
        requests.last().unwrap().messages,
        [ChatMessage::user("Which rows are there?")]
    );
}

#[gpui_kit::test]
fn new_thread_stops_an_answer_streaming_in(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx);
    h.ask("How many data sources are on?");
    h.advance(DELAY.as_millis() as u64);
    // Zed's agent::NewThread: cmd-n in the panel starts a thread, not a
    // project or a tab.
    let tabs = |h: &mut Harness| {
        let workspace = h.workspace.clone();
        h.cx.read(|cx| workspace.read(cx).panes()[0].read(cx).items().count())
    };
    let before = tabs(&mut h);
    h.keys("cmd-n");
    assert_eq!(tabs(&mut h), before);
    assert!(h.entries().is_empty());
    assert!(!h.read(|panel, _| panel.is_generating()));
    h.finish();
    assert!(h.entries().is_empty(), "the old answer doesn't come back");
}

#[gpui_kit::test]
fn a_failed_answer_shows_an_error_in_the_thread(cx: &mut TestAppContext) {
    let mut h = Harness::with_backend(
        cx,
        ScriptedBackend::new(|request| {
            if request.messages.len() == 1 {
                Err("Not logged in · Please run /login".into())
            } else {
                Ok("Fine now.".into())
            }
        })
        .delay(DELAY),
    );
    h.ask("How many data sources are on?");
    h.finish();
    assert_eq!(
        h.entries(),
        [
            ("user", "How many data sources are on?".into()),
            ("error", "Not logged in · Please run /login".into()),
        ]
    );
    assert!(h.bounds("agent-entry-1").is_some(), "the error is drawn");
    assert!(!h.read(|panel, _| panel.is_generating()));

    // The thread goes on; the error isn't part of the conversation.
    h.ask("Again?");
    h.finish();
    assert_eq!(
        h.requests()[1].messages,
        [
            ChatMessage::user("How many data sources are on?"),
            ChatMessage::user("Again?"),
        ]
    );
    assert_eq!(
        h.entries().last().unwrap(),
        &("assistant", "Fine now.".into())
    );
}

#[gpui_kit::test]
fn a_missing_claude_cli_is_an_error_in_the_thread(cx: &mut TestAppContext) {
    let mut h = Harness::with_backend(
        cx,
        ClaudeCodeBackend::with_program("/nonexistent/forska-test/claude"),
    );
    h.ask("How many data sources are on?");
    // The process is spawned on the background executor, off the clock.
    for _ in 0..20 {
        if !h.read(|panel, _| panel.is_generating()) {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
        h.draw();
    }
    let entries = h.entries();
    assert_eq!(entries.len(), 2, "{entries:?}");
    assert_eq!(entries[1].0, "error");
    assert!(
        entries[1]
            .1
            .starts_with("Couldn't run Claude Code (/nonexistent/forska-test/claude)"),
        "{entries:?}"
    );
}

#[gpui_kit::test]
fn the_model_picker_follows_project_settings_until_a_model_is_picked(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx);
    let labels = h.read(|panel, _| {
        panel
            .models()
            .iter()
            .map(|model| model.label.to_string())
            .collect::<Vec<_>>()
    });
    assert_eq!(
        labels,
        [
            "Claude Opus 5.5 (effort: high)",
            "Claude Sonnet 5.5 (effort: high)"
        ]
    );
    // The sample's AI suggestions model isn't Claude Code's: Sonnet.
    let model = |h: &mut Harness| h.read(|panel, _| panel.model().unwrap().model_name.to_string());
    assert_eq!(model(&mut h), "claude-sonnet-5-5");
    assert!(h.bounds("agent-model-picker").is_some());

    // AI suggestions on Claude Code's Opus: the panel follows.
    let (opus, sonnet) =
        h.read(|panel, _| (panel.models()[0].id.clone(), panel.models()[1].id.clone()));
    let project = h.cx.update(|_, cx| settings_store(cx).1);
    h.cx.update(|_, cx| {
        project.update(cx, |project, cx| {
            project.set_model(ModelRole::AiSuggestions, opus.clone(), cx)
        })
    });
    assert_eq!(model(&mut h), "claude-opus-5-5");

    // Picked here, the model stays.
    let panel = h.panel.clone();
    h.cx.update(|_, cx| panel.update(cx, |panel, cx| panel.pick_model(&sonnet, cx)));
    h.cx.update(|_, cx| {
        project.update(cx, |project, cx| {
            project.set_model(ModelRole::AiSuggestions, opus, cx)
        })
    });
    h.draw();
    assert_eq!(model(&mut h), "claude-sonnet-5-5");
    h.ask("Hi?");
    assert_eq!(h.requests()[0].model.model_name, "claude-sonnet-5-5");
}

/// Whether `actual` is `expected` laid out on whole device pixels.
fn assert_laid_out(actual: Pixels, expected: Pixels, what: &str) {
    assert!(
        (actual - expected).abs() <= px(0.5),
        "{what}: {actual:?}, expected about {expected:?}"
    );
}

#[gpui_kit::test]
fn focused_the_panel_zooms_itself_and_not_the_pages(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx);
    h.ask("How many data sources are on?");
    h.finish();
    let button = h.bounds("agent-new-thread").unwrap().size;
    let answer = h.bounds("agent-entry-1").unwrap().size;
    let add = h.bounds("tree-level-0-add").unwrap();
    let zoom = |h: &mut Harness| h.cx.read(zoom::zoom);

    // In the panel, Zed's zoom keys change its own UI and buffer font
    // sizes, a pixel a step each, from 16 and 12, and leave the pages'.
    assert!(h.composer_focused());
    h.keys("cmd-=");
    h.keys("cmd-+");
    let zoomed = zoom(&mut h);
    assert_eq!(zoomed.agent_ui_font_size(), px(18.));
    assert_eq!(zoomed.agent_buffer_font_size(), px(14.));
    assert_eq!(zoomed.buffer_font_size(), BUFFER_FONT_SIZE);
    // It is drawn at its UI font size as its rem size, its thread measured
    // again at the new size.
    let scale = 18. / 16.;
    let zoomed_button = h.bounds("agent-new-thread").unwrap().size;
    assert_laid_out(zoomed_button.width, button.width * scale, "button width");
    assert_laid_out(zoomed_button.height, button.height * scale, "button height");
    let zoomed_answer = h.bounds("agent-entry-1").unwrap().size;
    assert!(
        zoomed_answer.height > answer.height,
        "{zoomed_answer:?} vs {answer:?}"
    );
    assert_eq!(h.bounds("tree-level-0-add").unwrap(), add);

    // On the page, the same keys zoom the pages, and not the panel.
    let workspace = h.workspace.clone();
    h.cx.update(|window, cx| {
        workspace.update(cx, |workspace, cx| workspace.focus_active_pane(window, cx))
    });
    h.keys("cmd-=");
    assert_eq!(zoom(&mut h).buffer_font_size(), BUFFER_FONT_SIZE + px(1.));
    assert_eq!(zoom(&mut h).agent_ui_font_size(), px(18.));
    assert_ne!(h.bounds("tree-level-0-add").unwrap(), add);

    // cmd-0 in the panel resets the panel only, and Reset All Zoom every
    // size.
    h.focus_composer();
    h.keys("cmd-0");
    let reset = zoom(&mut h);
    assert_eq!(reset.agent_ui_font_size(), px(16.));
    assert_eq!(reset.agent_buffer_font_size(), px(12.));
    assert_eq!(reset.buffer_font_size(), BUFFER_FONT_SIZE + px(1.));
    assert_eq!(h.bounds("agent-new-thread").unwrap().size, button);
    assert_eq!(h.bounds("agent-entry-1").unwrap().size, answer);
    h.keys("cmd-=");
    h.cx.update(|window, cx| window.dispatch_action(Box::new(ResetAllZoom), cx));
    h.draw();
    assert_eq!(zoom(&mut h), Zoom::default());
    assert_eq!(h.bounds("tree-level-0-add").unwrap(), add);
}

#[gpui_kit::test]
fn the_dock_opens_wider_for_the_agent_panel_and_focuses_its_composer(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx);
    let dock = h.bounds("left-dock").expect("the dock is open");
    assert_eq!(dock.size.width, AGENT_PANEL_DEFAULT_WIDTH);
    h.keys("cmd-b");
    assert!(!h.composer_focused());
    h.keys("cmd-b");
    assert!(
        h.composer_focused(),
        "opening the dock focuses the composer"
    );

    let workspace = h.workspace.clone();
    h.cx.update(|window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.resize_left_dock(px(100.), window, cx)
        })
    });
    h.draw();
    let dock = h.bounds("left-dock").unwrap();
    assert_eq!(dock.size.width, AGENT_PANEL_MIN_WIDTH);
}

#[gpui_kit::test]
fn the_composer_s_placeholder_wraps_to_the_panel_and_gives_way_to_typing(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx);
    let composer = h.bounds("agent-composer").unwrap();
    let wide = h
        .bounds("agent-composer-placeholder")
        .expect("the empty composer shows its placeholder");
    assert_eq!(wide.size.height, LINE_HEIGHT, "one line in a wide panel");

    let workspace = h.workspace.clone();
    h.cx.update(|window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.resize_left_dock(AGENT_PANEL_MIN_WIDTH, window, cx)
        })
    });
    h.draw();
    let narrow = h.bounds("agent-composer-placeholder").unwrap();
    assert_eq!(
        narrow.size.height,
        LINE_HEIGHT * 2.,
        "it wraps onto a second line, as typed text does"
    );
    assert!(narrow.right() < h.bounds("agent-composer").unwrap().right());
    assert_eq!(
        h.bounds("agent-composer").unwrap().size.height,
        composer.size.height,
        "the composer stays four lines tall"
    );

    assert!(!h.composer_focused());
    h.click("agent-composer-placeholder");
    assert!(
        h.composer_focused(),
        "a click on the placeholder reaches the textarea"
    );
    h.type_text("Hi");
    assert_eq!(h.bounds("agent-composer-placeholder"), None);
    h.keys("backspace backspace");
    assert!(h.bounds("agent-composer-placeholder").is_some());
}

#[gpui_kit::test]
fn the_composer_grows_from_four_lines_to_eight(cx: &mut TestAppContext) {
    let mut h = Harness::new(cx);
    let empty = h.bounds("agent-composer").unwrap().size.height;
    h.focus_composer();
    for lines in 1..=10 {
        if lines > 1 {
            h.keys("shift-enter");
        }
        h.type_text("Row");
        let grown = lines.clamp(4, 8) - 4;
        assert_eq!(
            h.bounds("agent-composer").unwrap().size.height,
            empty + LINE_HEIGHT * grown as f32,
            "{lines} lines"
        );
    }
}

/// The real backend, end to end: asks the local Claude Code CLI about the
/// demo with its two Europe PMC sources on, and prints the answer as it
/// streamed in. It needs `claude`, signed in, and the network, so it is
/// ignored by default:
///
/// ```sh
/// cargo test -p agent --test agent -- --ignored live --nocapture
/// ```
#[gpui_kit::test]
#[ignore = "asks the real Claude Code CLI: needs it installed, signed in and online"]
fn live_claude_code_answers_from_the_app_s_state(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let mut h = Harness::with_backend(cx, ClaudeCodeBackend::default());
    let tree = h.tree();
    let sources = h.cx.read(|cx| tree.read(cx).data_sources().clone());
    let row = h.cx.read(|cx| tree.read(cx).levels(cx)[0].id);
    h.cx.update(|_, cx| {
        sources.update(cx, |sources, cx| {
            for route in [
                "/api/datasources/import/europe-pmc-ppr",
                "/api/datasources/import/pubmed",
            ] {
                sources.toggle(row, &route.into(), cx);
            }
        })
    });
    let question = EXAMPLE_QUESTIONS[0];
    h.ask(question);
    let started = std::time::Instant::now();
    let mut lengths = Vec::new();
    while h.read(|panel, _| panel.is_generating()) {
        assert!(
            started.elapsed() < Duration::from_secs(180),
            "no answer in 3 minutes"
        );
        std::thread::sleep(Duration::from_millis(20));
        h.draw();
        let length = h.entries().get(1).map_or(0, |entry| entry.1.len());
        if lengths.last() != Some(&length) {
            lengths.push(length);
        }
    }
    let entries = h.entries();
    println!(
        "model: {}\nquestion: {question}\nanswer ({} pieces, {:.1} s):\n{}",
        h.requests()[0].model.label,
        lengths.len(),
        started.elapsed().as_secs_f32(),
        entries.last().map_or("", |entry| entry.1.as_str())
    );
    assert_eq!(entries.len(), 2, "{entries:?}");
    assert_eq!(entries[1].0, "assistant", "{entries:?}");
    assert_eq!(h.answer_state(), Some(AnswerState::Done));
    let answer = &entries[1].1;
    for name in ["Europe PMC preprints", "Europe PMC PubMed Mirror"] {
        assert!(answer.contains(name), "the answer names {name}: {answer}");
    }
    assert!(
        answer.contains("100 000") || answer.contains("100,000") || answer.contains("100000"),
        "the answer gives each source's 100 000 records: {answer}"
    );
    assert!(
        lengths.len() > 2,
        "the answer streamed in pieces: {lengths:?}"
    );

    // A follow-up that leans on the first answer.
    let follow_up = "Which of those covers preprints, and from what date?";
    h.ask(follow_up);
    while h.read(|panel, _| panel.is_generating()) {
        assert!(
            started.elapsed() < Duration::from_secs(360),
            "no answer in 6 minutes"
        );
        std::thread::sleep(Duration::from_millis(20));
        h.draw();
    }
    let entries = h.entries();
    let answer = &entries.last().expect("an answer").1;
    println!("follow-up: {follow_up}\nanswer:\n{answer}");
    assert_eq!(entries.len(), 4, "{entries:?}");
    assert_eq!(h.requests()[1].messages.len(), 3);
    assert!(answer.contains("Europe PMC preprints"), "{answer}");
    assert!(answer.contains("2026-01-01"), "{answer}");
}
