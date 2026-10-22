//! The agent panel's view, after Zed's agent panel (`crates/agent_ui`): a
//! toolbar with the thread's title and a New Thread button, the thread, and
//! a composer at the bottom with the model picker and the send button,
//! which turns into a stop button while an answer streams.
//!
//! As in Zed, the panel zooms on its own: focused, it takes Zoom In, Zoom
//! Out and Reset Zoom itself and changes its UI and buffer font sizes, not
//! the pages', and it is drawn at its UI font size as its rem size (see
//! [`crate::zoom`]).

mod buttons;
mod render;

use std::time::Duration;

use gpui_kit::base::Selectable;
use gpui_kit::component::input::{self as text_input, Textarea, TextareaState};
use gpui_kit::component::menu::{DropdownMenu, PopupMenu, PopupMenuItem};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::text::{TextView, TextViewState, TextViewStyle};
use gpui_kit::component::{ActiveTheme as _, Icon};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use smol::stream::StreamExt as _;

use super::{
    backend::{
        AgentEvent, AgentModel, AgentRequest, ChatMessage, backend, claude_code_models,
        default_model,
    },
    context,
};
use crate::{
    actions::{
        agent::NewThread,
        app::{DecreaseBufferFontSize, IncreaseBufferFontSize, ResetBufferFontSize},
    },
    icons,
    panel::Panel,
    settings::{ModelRole, ProjectSettings, settings_store},
    theme,
    workspace::Workspace,
    zoom::{self, WithRemSize, ZOOM_STEP, Zoom},
};
use buttons::{ModelPickerButton, icon_button};

/// The panel's width as it opens. Zed's agent panel is 640px wide, but
/// shares a window with the editor wider than the demo's 1280px; this
/// leaves the 🔬 page room for a row's boxes and description.
pub const AGENT_PANEL_DEFAULT_WIDTH: Pixels = px(440.);
/// Zed's `MIN_PANEL_WIDTH` for the agent panel.
pub const AGENT_PANEL_MIN_WIDTH: Pixels = px(300.);
/// The toolbar's title while the thread is empty.
pub const NEW_THREAD_TITLE: &str = "New Thread";
/// What screen readers call the panel, its thread and its composer.
pub const PANEL_LABEL: &str = "Agent Panel";
pub const THREAD_LABEL: &str = "Thread";
pub const COMPOSER_LABEL: &str = "Message the assistant";
pub const SEND_LABEL: &str = "Send";
/// Zed's tooltip for its stop button.
pub const STOP_LABEL: &str = "Stop Generation";
/// The composer's placeholder, after Zed's "Message {agent} — …".
pub const PLACEHOLDER: &str = "Ask about the data and content in the app…";
/// The questions the empty thread offers; a click sends one.
pub const EXAMPLE_QUESTIONS: [&str; 3] = [
    "How many data sources are on and what are their record counts?",
    "Which AI Classifier prompts does the tree use, and what do they ask?",
    "Which models are picked in Project Settings?",
];
/// Zed's `message_editor_min_lines`, and twice it as the most the composer
/// grows to.
const COMPOSER_MIN_LINES: usize = 4;
const COMPOSER_MAX_LINES: usize = 8;
/// The line height of gpui-component's inputs (`LINE_HEIGHT` in its
/// `Input`), and the room gpui-base's text element leaves right of the
/// lines it wraps (its `RIGHT_MARGIN`): the composer's placeholder wraps
/// with them, as typed text does.
const TEXTAREA_LINE_HEIGHT: Rems = Rems(1.25);
const TEXTAREA_WRAP_MARGIN: Pixels = px(10.);
const BUTTON_SIZE: Rems = rems(1.375);
/// The toolbar's height: the tab bar's 32px at the 16px rem, so that the
/// two line up.
const TOOLBAR_HEIGHT: Rems = rems(2.);
/// How long the "Generating…" label takes to pulse once.
const PULSE: Duration = Duration::from_millis(1600);

/// How an answer stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnswerState {
    /// Streaming in; `thinking` while the model thinks before it writes.
    Streaming {
        thinking: bool,
    },
    Done,
    /// Stopped with the stop button, or by a new thread.
    Stopped,
}

/// What the thread holds, in order.
pub enum ThreadEntry {
    User {
        text: SharedString,
    },
    Assistant {
        text: String,
        markdown: Entity<TextViewState>,
        state: AnswerState,
    },
    /// Why an answer failed.
    Error {
        message: SharedString,
    },
}

impl ThreadEntry {
    /// The entry's text: the message, or the error.
    pub fn text(&self) -> &str {
        match self {
            Self::User { text } | Self::Error { message: text } => text,
            Self::Assistant { text, .. } => text,
        }
    }

    /// What screen readers call it.
    fn label(&self) -> SharedString {
        match self {
            Self::User { text } => format!("You: {text}").into(),
            Self::Assistant { text, state, .. } => match state {
                AnswerState::Streaming { .. } if text.is_empty() => "Assistant: Generating…".into(),
                _ => format!("Assistant: {text}").into(),
            },
            Self::Error { message } => format!("Error: {message}").into(),
        }
    }
}

/// The left dock's agent panel: a chat about the app's data and content.
pub struct AgentPanel {
    focus_handle: FocusHandle,
    workspace: WeakEntity<Workspace>,
    entries: Vec<ThreadEntry>,
    list: ListState,
    composer: Entity<TextareaState>,
    project: Entity<ProjectSettings>,
    /// The Claude Code models the picker offers, and the one picked.
    models: Vec<AgentModel>,
    model: Option<AgentModel>,
    /// Whether the user picked the model here, rather than it following
    /// Project Settings' AI suggestions model.
    model_picked: bool,
    /// The answer streaming in: dropping it stops the answer.
    generation: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl AgentPanel {
    /// A panel whose answers are about `workspace`'s contents.
    pub fn new(
        workspace: WeakEntity<Workspace>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        // No placeholder here: the composer draws its own, which wraps (see
        // `composer_placeholder`).
        let composer = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(COMPOSER_MIN_LINES, COMPOSER_MAX_LINES)
                .submit_on_enter(true)
        });
        let (_, project) = settings_store(cx);
        let subscriptions = vec![
            cx.subscribe_in(
                &composer,
                window,
                |this, _, event: &text_input::InputEvent, window, cx| match event {
                    // Zed's `agent::Chat`: enter sends, shift-enter is a new
                    // line.
                    text_input::InputEvent::PressEnter {
                        shift: false,
                        secondary: false,
                    } => this.chat(window, cx),
                    text_input::InputEvent::Change => cx.notify(),
                    _ => {}
                },
            ),
            // The model follows Project Settings until one is picked here.
            cx.observe(&project, |this, _, cx| this.refresh_models(cx)),
            // Zoomed, the thread's messages are as tall as their new sizes
            // make them.
            cx.observe_global::<Zoom>(|this, cx| {
                this.list.remeasure();
                cx.notify();
            }),
        ];
        let list = ListState::new(0, ListAlignment::Top, px(2048.));
        list.set_follow_mode(FollowMode::Tail);
        let mut panel = Self {
            focus_handle: cx.focus_handle(),
            workspace,
            entries: Vec::new(),
            list,
            composer,
            project,
            models: Vec::new(),
            model: None,
            model_picked: false,
            generation: None,
            _subscriptions: subscriptions,
        };
        panel.refresh_models(cx);
        panel
    }

    pub fn entries(&self) -> &[ThreadEntry] {
        &self.entries
    }

    /// Whether an answer is streaming in.
    pub fn is_generating(&self) -> bool {
        self.generation.is_some()
    }

    /// The models the picker offers.
    pub fn models(&self) -> &[AgentModel] {
        &self.models
    }

    /// The model the next answer comes from.
    pub fn model(&self) -> Option<&AgentModel> {
        self.model.as_ref()
    }

    /// The composer's text.
    pub fn composer_text(&self, cx: &App) -> SharedString {
        self.composer.read(cx).value()
    }

    /// The toolbar's title: the first question, or "New Thread".
    pub fn title(&self) -> SharedString {
        self.entries
            .iter()
            .find_map(|entry| match entry {
                ThreadEntry::User { text } => Some(text.clone()),
                _ => None,
            })
            .unwrap_or_else(|| NEW_THREAD_TITLE.into())
    }

    /// Picks the model whose id is `id` for the next answers.
    pub fn pick_model(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(model) = self.models.iter().find(|model| model.id == id) {
            self.model = Some(model.clone());
            self.model_picked = true;
            cx.notify();
        }
    }

    fn refresh_models(&mut self, cx: &mut Context<Self>) {
        let project = self.project.read(cx);
        self.models = claude_code_models(project);
        let picked = self
            .model
            .as_ref()
            .filter(|_| self.model_picked)
            .and_then(|model| self.models.iter().find(|m| m.id == model.id).cloned());
        self.model_picked = picked.is_some();
        self.model = picked.or_else(|| {
            default_model(
                &self.models,
                project
                    .model(ModelRole::AiSuggestions)
                    .map(|id| id.as_ref()),
            )
        });
        cx.notify();
    }

    /// Sends the composer's text, as enter does, unless an answer is still
    /// streaming in.
    pub fn chat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.composer_text(cx).trim().to_string();
        if text.is_empty() || self.is_generating() {
            return;
        }
        self.composer
            .update(cx, |composer, cx| composer.set_value("", window, cx));
        self.send(text, cx);
    }

    /// Asks `question`, with the app's state as it is now, after the
    /// conversation so far.
    pub fn send(&mut self, question: String, cx: &mut Context<Self>) {
        if question.trim().is_empty() {
            return;
        }
        self.stop(cx);
        let mut messages: Vec<ChatMessage> = self
            .entries
            .iter()
            .filter_map(|entry| match entry {
                ThreadEntry::User { text } => Some(ChatMessage::user(text.to_string())),
                ThreadEntry::Assistant { text, .. } if !text.is_empty() => {
                    Some(ChatMessage::assistant(text.clone()))
                }
                _ => None,
            })
            .collect();
        messages.push(ChatMessage::user(question.clone()));
        self.push(
            ThreadEntry::User {
                text: question.into(),
            },
            cx,
        );
        let Some(model) = self.model.clone() else {
            self.push(
                ThreadEntry::Error {
                    message: "There is no Claude Code model to answer with: Project Settings \
                              lists none."
                        .into(),
                },
                cx,
            );
            return;
        };
        let snapshot = match self.workspace.upgrade() {
            Some(workspace) => context::collect(&workspace, cx),
            None => context::AppSnapshot::default(),
        };
        let request = AgentRequest {
            system_prompt: context::system_prompt(&snapshot),
            messages,
            model,
        };
        let mut stream = backend(cx).stream(request, cx);
        let markdown = cx.new(|cx| TextViewState::markdown("", cx).selectable(true));
        self.push(
            ThreadEntry::Assistant {
                text: String::new(),
                markdown,
                state: AnswerState::Streaming { thinking: false },
            },
            cx,
        );
        self.list.set_follow_mode(FollowMode::Tail);
        self.list.scroll_to_end();
        self.generation = Some(cx.spawn(async move |this, cx| {
            while let Some(event) = stream.next().await {
                let finished = matches!(event, AgentEvent::Done | AgentEvent::Error(_));
                if this.update(cx, |this, cx| this.apply(event, cx)).is_err() || finished {
                    return;
                }
            }
            // The stream ended without saying how.
            this.update(cx, |this, cx| this.apply(AgentEvent::Done, cx))
                .ok();
        }));
        cx.notify();
    }

    /// Takes in the next event of the answer streaming in.
    fn apply(&mut self, event: AgentEvent, cx: &mut Context<Self>) {
        let Some(ix) = self.streaming_ix() else {
            return;
        };
        let ThreadEntry::Assistant {
            text,
            markdown,
            state,
        } = &mut self.entries[ix]
        else {
            return;
        };
        match event {
            AgentEvent::Thinking => *state = AnswerState::Streaming { thinking: true },
            AgentEvent::Text(delta) => {
                *state = AnswerState::Streaming { thinking: false };
                text.push_str(&delta);
                markdown.update(cx, |markdown, cx| markdown.push_str(&delta, cx));
            }
            AgentEvent::Done => {
                *state = AnswerState::Done;
                self.generation = None;
            }
            AgentEvent::Error(message) => {
                self.generation = None;
                let empty = text.is_empty();
                *state = AnswerState::Stopped;
                if empty {
                    self.remove(ix);
                }
                self.push(
                    ThreadEntry::Error {
                        message: message.into(),
                    },
                    cx,
                );
            }
        }
        let last = self.entries.len().saturating_sub(1);
        self.list.remeasure_items(ix.min(last)..self.entries.len());
        cx.notify();
    }

    /// The answer streaming in, by its place.
    fn streaming_ix(&self) -> Option<usize> {
        self.entries.iter().rposition(|entry| {
            matches!(
                entry,
                ThreadEntry::Assistant {
                    state: AnswerState::Streaming { .. },
                    ..
                }
            )
        })
    }

    /// Stops the answer streaming in, as the stop button does, keeping
    /// what has come.
    pub fn stop(&mut self, cx: &mut Context<Self>) {
        // Dropping the task drops the stream, which kills the process.
        if self.generation.take().is_none() {
            return;
        }
        if let Some(ix) = self.streaming_ix()
            && let ThreadEntry::Assistant { state, .. } = &mut self.entries[ix]
        {
            *state = AnswerState::Stopped;
            self.list.remeasure_items(ix..ix + 1);
        }
        cx.notify();
    }

    /// Zed's `agent::NewThread`: stops any answer and empties the thread
    /// and the composer, focused.
    pub fn new_thread(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.stop(cx);
        self.entries.clear();
        self.list.reset(0);
        self.list.set_follow_mode(FollowMode::Tail);
        self.composer
            .update(cx, |composer, cx| composer.set_value("", window, cx));
        window.focus(&self.composer.focus_handle(cx), cx);
        cx.notify();
    }

    fn push(&mut self, entry: ThreadEntry, cx: &mut Context<Self>) {
        let ix = self.entries.len();
        self.entries.push(entry);
        self.list.splice(ix..ix, 1);
        cx.notify();
    }

    fn remove(&mut self, ix: usize) {
        self.entries.remove(ix);
        self.list.splice(ix..ix + 1, 0);
    }
}

impl Focusable for AgentPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Panel for AgentPanel {
    fn default_size(&self, _: &Window, _: &App) -> Pixels {
        AGENT_PANEL_DEFAULT_WIDTH
    }

    fn min_size(&self, _: &Window, _: &App) -> Option<Pixels> {
        Some(AGENT_PANEL_MIN_WIDTH)
    }

    /// The composer, as Zed focuses its message editor.
    fn activation_focus_handle(&self, cx: &App) -> FocusHandle {
        self.composer.focus_handle(cx)
    }
}

/// An opacity that rises from `min` to `max` and back.
fn pulsating_between(min: f32, max: f32) -> impl Fn(f32) -> f32 {
    move |t| {
        let wave = (1. - (t * std::f32::consts::TAU).cos()) / 2.;
        min + (max - min) * wave
    }
}

#[cfg(test)]
mod tests {
    // `gpui_kit::*` has a `test` attribute of its own.
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn the_pulse_runs_between_its_bounds() {
        let pulse = pulsating_between(0.4, 1.);
        assert!((pulse(0.) - 0.4).abs() < 1e-6);
        assert!((pulse(0.5) - 1.).abs() < 1e-6);
        assert!((pulse(1.) - 0.4).abs() < 1e-6);
    }

    #[test]
    fn entries_are_labelled_for_screen_readers() {
        let user = ThreadEntry::User { text: "Hi".into() };
        assert_eq!(user.label(), "You: Hi");
        let error = ThreadEntry::Error {
            message: "No CLI".into(),
        };
        assert_eq!(error.label(), "Error: No CLI");
        assert_eq!(error.text(), "No CLI");
    }
}
