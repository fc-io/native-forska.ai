//! The agent panel's view, after Zed's agent panel (`crates/agent_ui`): a
//! toolbar with the thread's title and a New Thread button, the thread, and
//! a composer at the bottom with the model picker and the send button,
//! which turns into a stop button while an answer streams.
//!
//! As in Zed, the panel zooms on its own: focused, it takes Zoom In, Zoom
//! Out and Reset Zoom itself and changes its UI and buffer font sizes, not
//! the pages', and it is drawn at its UI font size as its rem size (see
//! [`crate::zoom`]).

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

    fn render_toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        let empty = self.entries.is_empty();
        let title = self.title();
        div()
            .id("agent-toolbar")
            .role(Role::Toolbar)
            .aria_label("Agent Panel Toolbar")
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .gap_2()
            .h(TOOLBAR_HEIGHT)
            .pl_2()
            .pr_1()
            .bg(colors.tab_bar_background)
            .border_b_1()
            .border_color(colors.border)
            .child(
                div()
                    .id("agent-thread-title")
                    .debug_selector(|| "agent-thread-title".into())
                    .role(Role::Label)
                    .aria_label(title.clone())
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(theme::TEXT_UI_SIZE)
                    .text_color(if empty {
                        colors.text_muted
                    } else {
                        colors.text
                    })
                    .child(title),
            )
            .child(
                icon_button("agent-new-thread", icons::PLUS, "New Thread", colors)
                    .debug_selector(|| "agent-new-thread".into())
                    .on_click(cx.listener(|this, _, window, cx| this.new_thread(window, cx))),
            )
    }

    fn render_empty_state(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        let questions = EXAMPLE_QUESTIONS.iter().enumerate().map(|(ix, question)| {
            div()
                .id(("agent-example", ix))
                .debug_selector(move || format!("agent-example-{ix}"))
                .role(Role::Button)
                .aria_label(*question)
                .w_full()
                .px_2()
                .py_1p5()
                .rounded_md()
                .border_1()
                .border_color(colors.border_variant)
                .text_size(theme::TEXT_UI_SM_SIZE)
                .text_color(colors.text)
                .cursor_pointer()
                .hover(|style| style.bg(colors.ghost_element_hover))
                .active(|style| style.bg(colors.ghost_element_active))
                .child(*question)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.send(question.to_string(), cx);
                    window.focus(&this.composer.focus_handle(cx), cx);
                }))
        });
        div()
            .id("agent-empty-state")
            .debug_selector(|| "agent-empty-state".into())
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .justify_center()
            .gap_3()
            .px_4()
            .py_4()
            .overflow_hidden()
            .child(
                div()
                    .text_size(theme::TEXT_UI_SIZE)
                    .text_color(colors.text)
                    .child("Ask about this project"),
            )
            .child(
                div()
                    .text_size(theme::TEXT_UI_SM_SIZE)
                    .text_color(colors.text_muted)
                    .child(
                        "Answers come from what the app holds: the 🔬 tree and its rows, the \
                         data sources, the prompts, the settings and the open files.",
                    ),
            )
            .child(
                div()
                    .id("agent-examples")
                    .role(Role::List)
                    .aria_label("Example questions")
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .children(questions),
            )
    }

    fn render_thread(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        div()
            .id("agent-thread")
            .debug_selector(|| "agent-thread".into())
            .role(Role::Log)
            .aria_label(THREAD_LABEL)
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(
                list(
                    self.list.clone(),
                    cx.processor(|this, ix: usize, window, cx| {
                        this.render_entry(ix, window, cx).into_any_element()
                    }),
                )
                .size_full()
                .pt_1(),
            )
            .vertical_scrollbar(&self.list)
    }

    fn render_entry(&self, ix: usize, _: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let colors = theme::colors(cx);
        let last = ix + 1 == self.entries.len();
        let Some(entry) = self.entries.get(ix) else {
            return Empty.into_any_element();
        };
        let base = div()
            .id(("agent-entry", ix))
            .debug_selector(move || format!("agent-entry-{ix}"))
            .role(Role::Group)
            .aria_label(entry.label())
            .w_full();
        match entry {
            // Zed's user message: a bordered box on the editor's background.
            ThreadEntry::User { text } => base
                .pt_2()
                .pb_3()
                .px_2()
                .child(
                    div()
                        .py_3()
                        .px_2()
                        .rounded_md()
                        .bg(colors.editor_background)
                        .border_1()
                        .border_color(colors.border)
                        .shadow_md()
                        .font_family(theme::BUFFER_FONT_FAMILY)
                        .text_size(zoom::zoom(cx).agent_buffer_font_size())
                        .text_color(colors.text)
                        .child(text.clone()),
                )
                .into_any_element(),
            // Zed's assistant message: Markdown, with no bubble.
            ThreadEntry::Assistant {
                text,
                markdown,
                state,
            } => {
                let streaming = matches!(state, AnswerState::Streaming { .. });
                let status = match state {
                    AnswerState::Streaming { thinking: true } => Some("Thinking…"),
                    AnswerState::Streaming { thinking: false } => Some("Generating…"),
                    AnswerState::Stopped => Some("Stopped"),
                    AnswerState::Done => None,
                };
                let reduce_motion = cx.reduce_motion();
                base.px_5()
                    .py_1p5()
                    .when(last, |entry| entry.pb_4())
                    .flex()
                    .flex_col()
                    .gap_2()
                    .text_size(theme::TEXT_UI_SIZE)
                    .text_color(colors.text)
                    .when(!text.is_empty(), |entry| {
                        entry.child(
                            TextView::new(markdown)
                                .style(markdown_style())
                                .stream_fade(streaming && !reduce_motion)
                                .selectable(true),
                        )
                    })
                    .children(status.map(|status| {
                        let label = div()
                            .id(("agent-status", ix))
                            .role(Role::Status)
                            .aria_label(status)
                            .text_size(theme::TEXT_UI_SM_SIZE)
                            .text_color(colors.text_muted)
                            .child(status);
                        if streaming && !reduce_motion {
                            label
                                .with_animation(
                                    ("agent-status-pulse", ix),
                                    Animation::new(PULSE)
                                        .repeat()
                                        .with_easing(pulsating_between(0.4, 1.)),
                                    |label, delta| label.opacity(delta),
                                )
                                .into_any_element()
                        } else {
                            label.into_any_element()
                        }
                    }))
                    .into_any_element()
            }
            // Zed's error callout, in the thread.
            ThreadEntry::Error { message } => base
                .px_2()
                .py_2()
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .p_2()
                        .rounded_md()
                        .bg(colors.error.opacity(0.08))
                        .border_1()
                        .border_color(colors.error.opacity(0.3))
                        .child(
                            Icon::default()
                                .data(icons::X_CIRCLE)
                                .size(theme::TEXT_UI_SIZE)
                                .text_color(colors.error)
                                .flex_none()
                                .mt(rems(0.125)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .min_w_0()
                                .child(
                                    div()
                                        .text_size(theme::TEXT_UI_SM_SIZE)
                                        .text_color(colors.text)
                                        .child("An Error Happened"),
                                )
                                .child(
                                    div()
                                        .text_size(theme::TEXT_UI_SM_SIZE)
                                        .text_color(colors.text_muted)
                                        .child(message.clone()),
                                ),
                        ),
                )
                .into_any_element(),
        }
    }

    fn render_composer(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        let generating = self.is_generating();
        let can_send = !self.composer_text(cx).trim().is_empty();
        // Zed's stop button is tinted with the error colour, and its send
        // button filled, in the accent colour, or muted with nothing to send.
        let send = if generating {
            icon_button("agent-stop", icons::STOP, STOP_LABEL, colors)
                .debug_selector(|| "agent-stop".into())
                .colors(
                    colors.error,
                    colors.error.opacity(0.15),
                    colors.error.opacity(0.25),
                )
                .on_click(cx.listener(|this, _, _, cx| this.stop(cx)))
        } else if can_send {
            icon_button("agent-send", icons::SEND, SEND_LABEL, colors)
                .debug_selector(|| "agent-send".into())
                .colors(
                    colors.text_accent,
                    colors.element_background,
                    colors.ghost_element_hover,
                )
                .on_click(cx.listener(|this, _, window, cx| this.chat(window, cx)))
        } else {
            icon_button("agent-send", icons::SEND, SEND_LABEL, colors)
                .debug_selector(|| "agent-send".into())
                .colors(
                    colors.icon_disabled,
                    colors.element_background,
                    colors.element_background,
                )
                .disabled()
        };
        div()
            .id("agent-composer")
            .debug_selector(|| "agent-composer".into())
            .flex()
            .flex_col()
            .flex_none()
            .gap_2()
            .px_2()
            .py_2()
            .bg(colors.editor_background)
            .when(!self.entries.is_empty(), |composer| {
                composer.border_t_1().border_color(colors.border)
            })
            .child(
                div()
                    .relative()
                    .child(
                        Textarea::new(&self.composer)
                            .appearance(false)
                            .aria_label(COMPOSER_LABEL)
                            .font_family(theme::BUFFER_FONT_FAMILY)
                            .text_size(zoom::zoom(cx).agent_buffer_font_size()),
                    )
                    .when(self.composer_text(cx).is_empty(), |this| {
                        this.child(composer_placeholder(cx))
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap_1()
                    .child(self.render_model_picker(cx))
                    .child(send),
            )
    }

    fn render_model_picker(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let label: SharedString = self
            .model
            .as_ref()
            .map_or("Select a Model".into(), |model| model.label.clone());
        let models = self.models.clone();
        let picked = self.model.as_ref().map(|model| model.id.clone());
        let panel = cx.weak_entity();
        ModelPickerButton {
            base: div().id("agent-model-picker"),
            label,
            open: false,
        }
        .dropdown_menu_with_anchor(Anchor::BottomRight, move |menu: PopupMenu, _, _| {
            models.iter().fold(menu, |menu, model| {
                let (id, panel) = (model.id.clone(), panel.clone());
                menu.item(
                    PopupMenuItem::new(model.label.clone())
                        .checked(picked.as_ref() == Some(&model.id))
                        .on_click(move |_, _, cx| {
                            panel.update(cx, |panel, cx| panel.pick_model(&id, cx)).ok();
                        }),
                )
            })
        })
    }
}

/// The answers' Markdown style: gpui-component's, with its table cells'
/// padding, `px_3`, set rather than left to it. Left unset, gpui-base sizes
/// a table's columns for 24px of padding, which `px_3` is only at the
/// 16px rem; set, it measures the padding at the panel's zoom, so that the
/// columns fit their text at any size.
fn markdown_style() -> TextViewStyle {
    TextViewStyle::default().table_cell(StyleRefinement::default().px_3())
}

/// The empty composer's [`PLACEHOLDER`], wrapped at the composer's width as
/// typed text is, as Zed's message editor wraps its placeholder.
/// gpui-component's own placeholder doesn't wrap: gpui-base's text element
/// shapes it a line at a time with no wrap width (`layout_lines`), so a
/// narrow panel cut it off. This one lies over the textarea, where its
/// text starts and in its font and colour, inside a default-size input's
/// padding; it has no hitbox, so clicks reach the textarea.
fn composer_placeholder(cx: &App) -> impl IntoElement {
    let size = gpui_kit::component::Size::Medium;
    div()
        .absolute()
        .inset_0()
        .overflow_hidden()
        .pt(size.input_py())
        .pl(size.input_px())
        .pr(size.input_px() + TEXTAREA_WRAP_MARGIN)
        .font_family(theme::BUFFER_FONT_FAMILY)
        .text_size(zoom::zoom(cx).agent_buffer_font_size())
        .line_height(TEXTAREA_LINE_HEIGHT)
        .text_color(cx.theme().muted_foreground)
        .child(
            div()
                .debug_selector(|| "agent-composer-placeholder".into())
                .child(PLACEHOLDER),
        )
}

/// A small square icon button, as Zed's toolbar and composer buttons.
fn icon_button(
    id: &'static str,
    icon: &'static [u8],
    label: &'static str,
    colors: theme::ThemeColors,
) -> IconButton {
    IconButton {
        base: div()
            .id(id)
            .role(Role::Button)
            .aria_label(label)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(BUTTON_SIZE)
            .rounded_sm(),
        icon,
        icon_color: colors.icon,
        background: None,
        hover_background: colors.ghost_element_hover,
        active_background: colors.ghost_element_active,
        enabled: true,
    }
}

#[derive(IntoElement)]
struct IconButton {
    base: Stateful<Div>,
    icon: &'static [u8],
    icon_color: Hsla,
    background: Option<Hsla>,
    hover_background: Hsla,
    active_background: Hsla,
    enabled: bool,
}

impl IconButton {
    /// Its icon's colour and its fill, at rest and hovered.
    fn colors(mut self, icon: Hsla, background: Hsla, hover: Hsla) -> Self {
        self.icon_color = icon;
        self.background = Some(background);
        self.hover_background = hover;
        self.active_background = hover;
        self
    }

    fn disabled(mut self) -> Self {
        self.enabled = false;
        self
    }

    fn debug_selector(mut self, selector: impl FnOnce() -> String) -> Self {
        self.base = self.base.debug_selector(selector);
        self
    }

    fn on_click(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.base = self.base.on_click(handler);
        self
    }
}

impl RenderOnce for IconButton {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let (hover, active) = (self.hover_background, self.active_background);
        self.base
            .when_some(self.background, |button, background| button.bg(background))
            .when(self.enabled, |button| {
                button
                    .cursor_pointer()
                    .hover(move |style| style.bg(hover))
                    .active(move |style| style.bg(active))
            })
            .child(
                Icon::default()
                    .data(self.icon)
                    .size(theme::TEXT_UI_SIZE)
                    .text_color(self.icon_color),
            )
    }
}

/// Zed's model selector: the model's name and a chevron, muted, and in the
/// accent colour while its menu is open.
#[derive(IntoElement)]
struct ModelPickerButton {
    base: Stateful<Div>,
    label: SharedString,
    open: bool,
}

impl InteractiveElement for ModelPickerButton {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.base.interactivity()
    }
}

impl StatefulInteractiveElement for ModelPickerButton {}

impl Styled for ModelPickerButton {
    fn style(&mut self) -> &mut StyleRefinement {
        self.base.style()
    }
}

impl Selectable for ModelPickerButton {
    fn selected(mut self, selected: bool) -> Self {
        self.open = selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.open
    }
}

impl DropdownMenu for ModelPickerButton {}

impl RenderOnce for ModelPickerButton {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = theme::colors(cx);
        let color = if self.open {
            colors.text_accent
        } else {
            colors.text_muted
        };
        self.base
            .debug_selector(|| "agent-model-picker".into())
            .role(Role::Button)
            .aria_label(SharedString::from(format!("Model: {}", self.label)))
            .aria_expanded(self.open)
            .flex()
            .flex_none()
            .items_center()
            .gap_0p5()
            .h(BUTTON_SIZE)
            .px_1p5()
            .rounded_sm()
            .text_size(theme::TEXT_UI_SM_SIZE)
            .text_color(color)
            .cursor_pointer()
            .hover(|style| style.bg(colors.ghost_element_hover))
            .when(self.open, |button| button.bg(colors.ghost_element_active))
            .child(self.label)
            .child(
                Icon::default()
                    .data(icons::CHEVRON_DOWN)
                    .size(theme::TEXT_UI_SM_SIZE)
                    .text_color(color),
            )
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

impl Render for AgentPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme::colors(cx);
        let mut key_context = KeyContext::new_with_defaults();
        key_context.add("AgentPanel");
        let panel = div()
            .id("agent-panel")
            .key_context(key_context)
            .track_focus(&self.focus_handle)
            .role(Role::Group)
            .aria_label(PANEL_LABEL)
            .size_full()
            .flex()
            .flex_col()
            .bg(colors.panel_background)
            .on_action(cx.listener(|this, _: &NewThread, window, cx| this.new_thread(window, cx)))
            // Zed's agent panel zooms itself, its UI and buffer font sizes
            // together, rather than the pages; Reset All Zoom goes on to
            // the workspace.
            .on_action(|_: &IncreaseBufferFontSize, _, cx| {
                zoom::update_zoom(cx, |zoom| zoom.adjust_agent_font_sizes(ZOOM_STEP))
            })
            .on_action(|_: &DecreaseBufferFontSize, _, cx| {
                zoom::update_zoom(cx, |zoom| zoom.adjust_agent_font_sizes(-ZOOM_STEP))
            })
            .on_action(|_: &ResetBufferFontSize, _, cx| {
                zoom::update_zoom(cx, Zoom::reset_agent_font_sizes)
            })
            // The composer sends on enter (its `PressEnter`) and passes the
            // action on; taken here, it isn't typed as a new line too, even
            // with nothing to send.
            .on_action(|_: &text_input::Enter, _, _| {})
            // Zed's escape in the message editor: stop the answer.
            .on_action(cx.listener(|this, _: &text_input::Escape, _, cx| {
                if this.is_generating() {
                    this.stop(cx);
                } else {
                    cx.propagate();
                }
            }))
            .child(self.render_toolbar(cx))
            .map(|panel| {
                if self.entries.is_empty() {
                    panel.child(self.render_empty_state(cx))
                } else {
                    panel.child(self.render_thread(cx))
                }
            })
            .child(self.render_composer(cx));
        // The panel at its own zoom, its UI font size as its rem size.
        WithRemSize::new(zoom::zoom(cx).agent_ui_font_size())
            .size_full()
            .text_size(rems(1.))
            .child(panel)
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
