//! The model behind the agent panel, as a trait held in a GPUI Global, so
//! that tests and screenshots answer with a scripted fake while the app
//! asks the local Claude Code CLI ([`super::claude_code`]).
//!
//! A backend turns a request, the system prompt and the conversation, into
//! a stream of [`AgentEvent`]s. Dropping the stream cancels the answer: the
//! panel holds the GPUI task that reads it, and Stop drops the task.

use std::{pin::Pin, rc::Rc, time::Duration};

use gpui_kit::*;
use smol::stream::Stream;

use crate::settings::{Model, ProjectSettings};

/// Who said a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChatRole {
    User,
    Assistant,
}

/// A message of the conversation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatMessage {
    pub role: ChatRole,
    pub text: String,
}

impl ChatMessage {
    pub fn user(text: impl Into<String>) -> Self {
        Self {
            role: ChatRole::User,
            text: text.into(),
        }
    }

    pub fn assistant(text: impl Into<String>) -> Self {
        Self {
            role: ChatRole::Assistant,
            text: text.into(),
        }
    }
}

/// A Claude Code model the panel's picker offers, from Project Settings'
/// models.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentModel {
    /// Its id among Project Settings' models.
    pub id: SharedString,
    /// What the picker shows, such as "Claude Sonnet 5.5 (effort: high)".
    pub label: SharedString,
    /// What the CLI's `--model` takes, such as "claude-sonnet-5-5".
    pub model_name: SharedString,
    /// What the CLI's `--effort` takes, if the model's version is one.
    pub effort: Option<SharedString>,
}

/// The efforts `claude --effort` takes.
pub const EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

/// The model the panel picks when Project Settings' AI suggestions model
/// isn't a Claude Code one.
pub const FALLBACK_MODEL_NAME: &str = "claude-sonnet-5-5";

impl AgentModel {
    /// `model`, if Claude Code serves it.
    pub fn from_settings(model: &Model) -> Option<Self> {
        if model.provider.as_deref() != Some("claude-code") {
            return None;
        }
        Some(Self {
            id: model.id.clone(),
            label: model.label.clone(),
            model_name: model.model_name.clone()?,
            effort: model
                .version
                .clone()
                .filter(|version| EFFORTS.contains(&version.as_ref())),
        })
    }
}

/// The Claude Code models among Project Settings' models, in its order.
pub fn claude_code_models(settings: &ProjectSettings) -> Vec<AgentModel> {
    settings
        .models()
        .iter()
        .filter_map(AgentModel::from_settings)
        .collect()
}

/// The model a new panel uses: the one picked for AI suggestions, if it is
/// in `models`, else Claude Sonnet 5.5, else the first.
pub fn default_model(models: &[AgentModel], ai_suggestions: Option<&str>) -> Option<AgentModel> {
    let by = |pick: &dyn Fn(&AgentModel) -> bool| models.iter().find(|model| pick(model)).cloned();
    ai_suggestions
        .and_then(|id| by(&|model| model.id == id))
        .or_else(|| by(&|model| model.model_name == FALLBACK_MODEL_NAME))
        .or_else(|| models.first().cloned())
}

/// What a backend is asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentRequest {
    /// The instructions and the app's state (see [`super::context`]).
    pub system_prompt: String,
    /// The conversation, oldest first, ending with the user's new message.
    pub messages: Vec<ChatMessage>,
    pub model: AgentModel,
}

/// What an answer brings, in order. A stream ends after `Done` or `Error`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AgentEvent {
    /// The model is thinking before it answers.
    Thinking,
    /// The next piece of the answer's Markdown.
    Text(String),
    /// The answer failed, and why, in words for the user.
    Error(String),
    /// The answer is complete.
    Done,
}

/// An answer as it streams in. Dropping it cancels the answer.
pub type AgentStream = Pin<Box<dyn Stream<Item = AgentEvent>>>;

/// A model to answer the panel's questions.
pub trait AgentBackend: 'static {
    /// Starts answering `request`. Work that blocks runs on the background
    /// executor; the stream is read on the main thread.
    fn stream(&self, request: AgentRequest, cx: &App) -> AgentStream;
}

/// The app's [`AgentBackend`]. Without one set, the panel asks Claude
/// Code.
#[derive(Clone)]
pub struct GlobalAgentBackend(pub Rc<dyn AgentBackend>);

impl Global for GlobalAgentBackend {}

/// Makes `backend` the one every agent panel asks.
pub fn set_backend(backend: impl AgentBackend, cx: &mut App) {
    cx.set_global(GlobalAgentBackend(Rc::new(backend)));
}

/// The backend the panels ask: the one set, else Claude Code.
pub fn backend(cx: &mut App) -> Rc<dyn AgentBackend> {
    if !cx.has_global::<GlobalAgentBackend>() {
        set_backend(super::claude_code::ClaudeCodeBackend::default(), cx);
    }
    cx.global::<GlobalAgentBackend>().0.clone()
}

type Reply = dyn Fn(&AgentRequest) -> Result<String, String>;

/// A backend that answers from a script: the reply `reply` gives for the
/// request, streamed a few characters at a time with `delay` between
/// pieces, on the executor's clock, so tests can stop it halfway. An
/// `Err` streams as an error.
pub struct ScriptedBackend {
    reply: Box<Reply>,
    delay: Duration,
    chunk_chars: usize,
}

impl ScriptedBackend {
    pub fn new(reply: impl Fn(&AgentRequest) -> Result<String, String> + 'static) -> Self {
        Self {
            reply: Box::new(reply),
            delay: Duration::from_millis(30),
            chunk_chars: 12,
        }
    }

    /// The time between pieces; zero streams them all at once.
    pub fn delay(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }

    /// How many characters each piece holds, at least one.
    pub fn chunk_chars(mut self, chunk_chars: usize) -> Self {
        self.chunk_chars = chunk_chars.max(1);
        self
    }
}

/// `text` in pieces of `size` characters.
pub fn chunks(text: &str, size: usize) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    chars
        .chunks(size.max(1))
        .map(|chunk| chunk.iter().collect())
        .collect()
}

impl AgentBackend for ScriptedBackend {
    fn stream(&self, request: AgentRequest, cx: &App) -> AgentStream {
        let mut events: Vec<AgentEvent> = match (self.reply)(&request) {
            Ok(reply) => chunks(&reply, self.chunk_chars)
                .into_iter()
                .map(AgentEvent::Text)
                .chain([AgentEvent::Done])
                .collect(),
            Err(error) => vec![AgentEvent::Error(error)],
        };
        events.reverse();
        let executor = cx.background_executor().clone();
        let delay = self.delay;
        Box::pin(smol::stream::unfold(events, move |mut events| {
            let executor = executor.clone();
            async move {
                let event = events.pop()?;
                if !delay.is_zero() {
                    executor.timer(delay).await;
                }
                Some((event, events))
            }
        }))
    }
}

/// The scripted demo reply, for `FORSKA_AGENT_BACKEND=scripted`: it says
/// what it was asked and how much of the app it was shown.
pub fn demo_reply(request: &AgentRequest) -> Result<String, String> {
    let question = request
        .messages
        .last()
        .map(|message| message.text.as_str())
        .unwrap_or_default();
    Ok(format!(
        "This is the **scripted** assistant, so it doesn't read the app.\n\n\
         - You asked: *{question}*\n\
         - The snapshot it was given is {} characters long.",
        request.system_prompt.chars().count()
    ))
}

#[cfg(test)]
mod tests {
    // `gpui_kit::*` has a `test` attribute of its own.
    use core::prelude::v1::test;

    use super::*;

    fn model(id: &str, provider: &str, model_name: &str, version: Option<&str>) -> Model {
        Model {
            id: id.to_string().into(),
            label: format!("{model_name} ({})", version.unwrap_or("-")).into(),
            provider: Some(provider.to_string().into()),
            model_name: Some(model_name.to_string().into()),
            version: version.map(|version| version.to_string().into()),
        }
    }

    #[test]
    fn only_claude_code_models_are_offered_with_their_effort() {
        let opus = model("opus", "claude-code", "claude-opus-5-5", Some("high"));
        let api = model("api", "anthropic", "claude-opus-4-7", Some("max"));
        let odd = model("odd", "claude-code", "claude-haiku-5-5", Some("thinking"));
        let models: Vec<_> = [&opus, &api, &odd]
            .into_iter()
            .filter_map(AgentModel::from_settings)
            .collect();
        assert_eq!(models.len(), 2);
        assert_eq!(models[0].model_name, "claude-opus-5-5");
        assert_eq!(models[0].effort.as_deref(), Some("high"));
        // A version that isn't an effort isn't passed on.
        assert_eq!(models[1].effort, None);
    }

    #[test]
    fn the_sample_offers_opus_and_sonnet_and_defaults_to_sonnet() {
        let settings = ProjectSettings::sample();
        let models = claude_code_models(&settings);
        let names: Vec<_> = models.iter().map(|model| model.label.as_ref()).collect();
        assert_eq!(
            names,
            [
                "Claude Opus 5.5 (effort: high)",
                "Claude Sonnet 5.5 (effort: high)"
            ]
        );
        // The sample's AI suggestions model is Anthropic's API, not Claude Code.
        let picked = settings.model(crate::settings::ModelRole::AiSuggestions);
        let default = default_model(&models, picked.map(|id| id.as_ref())).unwrap();
        assert_eq!(default.model_name, "claude-sonnet-5-5");
        // A Claude Code pick wins.
        let opus = default_model(&models, Some(&models[0].id)).unwrap();
        assert_eq!(opus.model_name, "claude-opus-5-5");
        assert_eq!(default_model(&[], None), None);
    }

    #[test]
    fn chunks_split_on_characters() {
        assert_eq!(chunks("åäöx", 3), ["åäö", "x"]);
        assert_eq!(chunks("", 3), Vec::<String>::new());
    }
}
