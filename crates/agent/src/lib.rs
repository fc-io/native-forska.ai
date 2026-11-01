//! The left dock's agent panel: a chat, after Zed's agent panel, for
//! questions about the app's data and content.
//!
//! The user types in the composer at the bottom: enter sends and
//! shift-enter starts a new line, as in Zed. The answer streams in token by
//! token as Markdown, under the question; the send button turns into a stop
//! button meanwhile, and escape stops it too. Follow-ups keep the
//! conversation, and New Thread in the toolbar (`agent::NewThread`, cmd-n
//! or ctrl-n in the panel) starts over. An empty thread offers example
//! questions, which a click sends.
//!
//! Each send gives the model a snapshot of the app as it is then
//! ([`context`]): the 🔬 tab's rows, data sources, prompts and record
//! counts, and its layout as TOML; the Data Source page's list; the AI
//! Classifier and Analysis or transformation prompts; the providers and Project Settings'
//! models; and the open tabs and documents. The model is behind
//! [`AgentBackend`], a GPUI Global ([`backend`]): the app asks the local
//! Claude Code CLI ([`claude_code`]), tests and screenshots a scripted
//! [`ScriptedBackend`]. The picker in the composer lists Project Settings'
//! Claude Code models, starting on its AI suggestions model when it is one
//! and on Claude Sonnet 5.5 otherwise. A failure shows in the thread.
//!
//! It depends on `ui`, `workspace`, `editor`, `settings` and `project`, all
//! of which its snapshot reads.

pub mod backend;
pub mod claude_code;
pub mod context;
mod panel;

pub use backend::{
    AgentBackend, AgentEvent, AgentModel, AgentRequest, AgentStream, ChatMessage, ChatRole,
    GlobalAgentBackend, ScriptedBackend, set_backend,
};
pub use claude_code::ClaudeCodeBackend;
pub use panel::{
    AGENT_PANEL_DEFAULT_WIDTH, AGENT_PANEL_MIN_WIDTH, AgentPanel, AnswerState, COMPOSER_LABEL,
    EXAMPLE_QUESTIONS, NEW_THREAD_TITLE, PANEL_LABEL, PLACEHOLDER, SEND_LABEL, STOP_LABEL,
    THREAD_LABEL, ThreadEntry,
};
