//! The agent panel's real backend: the local Claude Code CLI, the
//! "claude-code" provider the app lists.
//!
//! Each send runs `claude -p` once, in an empty directory under the
//! temporary directory, with the system prompt in a file
//! (`--system-prompt-file`), the conversation on stdin, and every built-in
//! tool, MCP server and customization off (`--tools ""`,
//! `--strict-mcp-config`, `--safe-mode`), so it can only answer: it can't
//! read or change files. Nothing is saved (`--no-session-persistence`), so
//! a follow-up sends the conversation again, with a fresh snapshot of the
//! app. The output is stream-json with partial messages, which
//! [`StreamParser`] turns into [`AgentEvent`]s as they arrive.
//!
//! The process runs on the background executor, through `smol`'s async
//! process; dropping the stream drops the task, which kills it.

use std::{
    collections::HashSet,
    io,
    path::{Path, PathBuf},
    process::Stdio,
    sync::atomic::{AtomicUsize, Ordering},
};

use gpui_kit::*;
use serde::Deserialize;
use smol::io::{AsyncBufReadExt as _, AsyncReadExt as _, AsyncWriteExt as _, BufReader};
use smol::stream::StreamExt as _;

use super::backend::{AgentBackend, AgentEvent, AgentRequest, AgentStream, ChatMessage, ChatRole};

/// Names the CLI's path, overriding the search.
pub const PATH_VARIABLE: &str = "FORSKA_CLAUDE_PATH";
/// How much of the CLI's stderr an error shows.
const STDERR_TAIL_CHARS: usize = 600;

/// Runs the Claude Code CLI found by [`find_claude`], or `program`.
#[derive(Clone, Debug, Default)]
pub struct ClaudeCodeBackend {
    program: Option<PathBuf>,
}

impl ClaudeCodeBackend {
    /// A backend that runs `program` instead of searching for `claude`.
    pub fn with_program(program: impl Into<PathBuf>) -> Self {
        Self {
            program: Some(program.into()),
        }
    }
}

impl AgentBackend for ClaudeCodeBackend {
    fn stream(&self, request: AgentRequest, cx: &App) -> AgentStream {
        let (tx, rx) = smol::channel::unbounded();
        let program = self.program.clone();
        let task = cx.background_executor().spawn(async move {
            let program = match program.map(Ok).unwrap_or_else(find_claude) {
                Ok(program) => program,
                Err(error) => {
                    tx.send(AgentEvent::Error(error)).await.ok();
                    return;
                }
            };
            if let Err(error) = run(&program, &request, &tx).await {
                tx.send(AgentEvent::Error(format!(
                    "Couldn't run Claude Code ({}): {error}",
                    program.display()
                )))
                .await
                .ok();
            }
        });
        // The stream holds the task: dropping it kills the process.
        Box::pin(smol::stream::unfold((rx, task), |(rx, task)| async move {
            let event = rx.recv().await.ok()?;
            Some((event, (rx, task)))
        }))
    }
}

/// Where a GUI app may find `claude` when its PATH is the system's, as on
/// macOS when launched from the Finder: the installers' directories.
fn install_dirs() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from);
    let mut dirs = Vec::new();
    if let Some(home) = &home {
        dirs.push(home.join(".local/bin"));
        dirs.push(home.join(".claude/local"));
        dirs.push(home.join(".npm-global/bin"));
        dirs.push(home.join(".bun/bin"));
    }
    if cfg!(target_os = "windows") {
        if let Some(appdata) = std::env::var_os("APPDATA") {
            dirs.push(PathBuf::from(appdata).join("npm"));
        }
    } else {
        dirs.push("/opt/homebrew/bin".into());
        dirs.push("/usr/local/bin".into());
        dirs.push("/usr/bin".into());
    }
    dirs
}

/// The file names `claude` may have here.
fn program_names() -> &'static [&'static str] {
    if cfg!(target_os = "windows") {
        &["claude.exe", "claude.cmd"]
    } else {
        &["claude"]
    }
}

/// The Claude Code CLI: [`PATH_VARIABLE`], else `claude` on PATH, else in
/// an installer's directory. The error says where it looked.
pub fn find_claude() -> Result<PathBuf, String> {
    if let Some(path) = std::env::var_os(PATH_VARIABLE) {
        let path = PathBuf::from(path);
        return if path.is_file() {
            Ok(path)
        } else {
            Err(format!(
                "{PATH_VARIABLE} is set to {}, which isn't a file.",
                path.display()
            ))
        };
    }
    let path_dirs = std::env::var_os("PATH")
        .map(|path| std::env::split_paths(&path).collect::<Vec<_>>())
        .unwrap_or_default();
    let install_dirs = install_dirs();
    path_dirs
        .iter()
        .chain(&install_dirs)
        .flat_map(|dir| program_names().iter().map(move |name| dir.join(name)))
        .find(|candidate| candidate.is_file())
        .ok_or_else(|| {
            let looked: Vec<_> = install_dirs
                .iter()
                .map(|dir| dir.display().to_string())
                .collect();
            format!(
                "Couldn't find the Claude Code CLI (`claude`). Install Claude Code and sign \
                 in, or set {PATH_VARIABLE} to its path. Looked on PATH and in {}.",
                looked.join(", ")
            )
        })
}

/// The arguments for answering with `request`'s model, the system prompt
/// in `system_prompt_file`.
pub fn arguments(request: &AgentRequest, system_prompt_file: &Path) -> Vec<String> {
    let mut args: Vec<String> = [
        "--print",
        "--output-format",
        "stream-json",
        "--include-partial-messages",
        // stream-json output needs it.
        "--verbose",
        "--input-format",
        "text",
        "--tools",
        "",
        "--strict-mcp-config",
        "--safe-mode",
        "--disable-slash-commands",
        "--no-session-persistence",
        "--permission-mode",
        "dontAsk",
        "--model",
    ]
    .map(String::from)
    .into();
    args.push(request.model.model_name.to_string());
    if let Some(effort) = &request.model.effort {
        args.push("--effort".into());
        args.push(effort.to_string());
    }
    args.push("--system-prompt-file".into());
    args.push(system_prompt_file.display().to_string());
    args
}

/// What the CLI reads on stdin: the user's message, or for a follow-up the
/// conversation so far and then it.
pub fn conversation_prompt(messages: &[ChatMessage]) -> String {
    let [earlier @ .., last] = messages else {
        return String::new();
    };
    if earlier.is_empty() {
        return last.text.clone();
    }
    let mut prompt =
        String::from("Here is our conversation so far, oldest first. Answer my last message.\n\n");
    for message in earlier {
        let tag = match message.role {
            ChatRole::User => "user",
            ChatRole::Assistant => "assistant",
        };
        prompt.push_str(&format!(
            "<{tag}>\n{}\n</{tag}>\n\n",
            message.text.trim_end()
        ));
    }
    prompt.push_str(&format!("My last message:\n\n{}", last.text));
    prompt
}

/// A file that goes when dropped: the system prompt's.
struct TempFile(PathBuf);

impl Drop for TempFile {
    fn drop(&mut self) {
        std::fs::remove_file(&self.0).ok();
    }
}

/// The directory the CLI runs in, empty, so that it finds no project
/// files, and holds the system prompt files.
fn work_dir() -> io::Result<PathBuf> {
    let dir = std::env::temp_dir().join("forska-agent");
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// Runs the CLI for `request`, sending what it streams to `tx`.
async fn run(
    program: &Path,
    request: &AgentRequest,
    tx: &smol::channel::Sender<AgentEvent>,
) -> io::Result<()> {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let dir = work_dir()?;
    let file = TempFile(dir.join(format!(
        "system-prompt-{}-{}.md",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    )));
    std::fs::write(&file.0, &request.system_prompt)?;

    let mut command = std::process::Command::new(program);
    command
        .args(arguments(request, &file.0))
        .current_dir(&dir)
        // A Claude Code session that started the app mustn't make this one
        // a nested session.
        .env_remove("CLAUDECODE")
        .env_remove("CLAUDE_CODE_ENTRYPOINT");
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt as _;
        // No console window over the app.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    // The pipes are set on smol's command: it doesn't take them from
    // std's.
    let mut command = smol::process::Command::from(command);
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let mut child = command.spawn()?;

    let prompt = conversation_prompt(&request.messages);
    let mut stdin = child.stdin.take().expect("stdin is piped");
    let write = async move {
        stdin.write_all(prompt.as_bytes()).await?;
        stdin.close().await
    };
    let mut stderr = child.stderr.take().expect("stderr is piped");
    let read_stderr = async move {
        let mut text = String::new();
        stderr.read_to_string(&mut text).await.ok();
        text
    };
    let mut lines = BufReader::new(child.stdout.take().expect("stdout is piped")).lines();
    let read_stdout = async {
        let mut parser = StreamParser::default();
        while let Some(line) = lines.next().await {
            for event in parser.parse_line(&line?) {
                if tx.send(event).await.is_err() {
                    // The stream was dropped: the answer was stopped.
                    return Ok(parser);
                }
            }
        }
        io::Result::Ok(parser)
    };
    let ((written, stderr), parser) =
        smol::future::zip(smol::future::zip(write, read_stderr), read_stdout).await;
    let parser = parser?;
    let status = child.status().await?;
    if parser.finished() {
        return Ok(());
    }
    // It stopped without a result: say why, as far as it said.
    let tail = tail(stderr.trim(), STDERR_TAIL_CHARS);
    let reason = match (written, tail.is_empty()) {
        (_, false) => tail,
        (Err(error), true) => format!("couldn't send the question: {error}"),
        (Ok(()), true) => format!("it exited with {status} and no answer"),
    };
    tx.send(AgentEvent::Error(format!("Claude Code failed: {reason}")))
        .await
        .ok();
    Ok(())
}

/// The last `max` characters of `text`.
fn tail(text: &str, max: usize) -> String {
    let count = text.chars().count();
    if count <= max {
        return text.to_string();
    }
    let start = text.char_indices().nth(count - max).map_or(0, |(ix, _)| ix);
    format!("…{}", &text[start..])
}

// MARK: Stream parser

/// A line of `claude --output-format stream-json`, with the fields the
/// parser reads.
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Line {
    StreamEvent {
        event: StreamEvent,
        #[serde(default)]
        parent_tool_use_id: Option<String>,
    },
    Assistant {
        message: AssistantMessage,
        #[serde(default)]
        parent_tool_use_id: Option<String>,
        #[serde(default)]
        error: Option<String>,
    },
    Result {
        #[serde(default)]
        is_error: bool,
        #[serde(default)]
        result: Option<String>,
        #[serde(default)]
        subtype: Option<String>,
    },
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum StreamEvent {
    MessageStart {
        message: MessageStart,
    },
    ContentBlockStart {
        content_block: ContentBlock,
    },
    ContentBlockDelta {
        delta: Delta,
    },
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
struct MessageStart {
    id: String,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum ContentBlock {
    Thinking,
    RedactedThinking,
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Delta {
    #[serde(rename = "text_delta")]
    Text { text: String },
    #[serde(rename = "thinking_delta")]
    Thinking,
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
struct AssistantMessage {
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    content: Vec<AssistantContent>,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum AssistantContent {
    Text {
        text: String,
    },
    #[serde(other)]
    Other,
}

/// Turns `claude`'s stream-json lines into [`AgentEvent`]s: the text
/// deltas of the answer, thinking, and the result, done or an error.
/// Subagents' lines and lines that aren't JSON are skipped.
#[derive(Debug, Default)]
pub struct StreamParser {
    /// The message streaming now.
    current: Option<String>,
    /// The messages whose text has streamed, by id.
    streamed: HashSet<String>,
    /// Whether any text has come, and from which message the last did.
    text: bool,
    text_from: Option<String>,
    /// Whether the last event was thinking, so it shows once a stretch.
    thinking: bool,
    finished: bool,
}

impl StreamParser {
    /// Whether the result came: the answer is done, or failed.
    pub fn finished(&self) -> bool {
        self.finished
    }

    /// The events in `line`.
    pub fn parse_line(&mut self, line: &str) -> Vec<AgentEvent> {
        if self.finished {
            return Vec::new();
        }
        let Ok(line) = serde_json::from_str::<Line>(line.trim()) else {
            return Vec::new();
        };
        match line {
            Line::StreamEvent {
                event,
                parent_tool_use_id: None,
            } => match event {
                StreamEvent::MessageStart { message } => {
                    self.current = Some(message.id);
                    Vec::new()
                }
                StreamEvent::ContentBlockStart {
                    content_block: ContentBlock::Thinking | ContentBlock::RedactedThinking,
                }
                | StreamEvent::ContentBlockDelta {
                    delta: Delta::Thinking,
                } => self.think(),
                StreamEvent::ContentBlockDelta {
                    delta: Delta::Text { text },
                } => self.text(text, self.current.clone()),
                _ => Vec::new(),
            },
            // A message whose text didn't stream, as from a CLI that sends
            // no partial messages. An API error's message is its result's.
            Line::Assistant {
                message,
                parent_tool_use_id: None,
                error: None,
            } if message
                .id
                .as_ref()
                .is_none_or(|id| !self.streamed.contains(id)) =>
            {
                let text: String = message
                    .content
                    .into_iter()
                    .filter_map(|content| match content {
                        AssistantContent::Text { text } => Some(text),
                        AssistantContent::Other => None,
                    })
                    .collect();
                if text.is_empty() {
                    Vec::new()
                } else {
                    self.text(text, message.id)
                }
            }
            Line::Result {
                is_error,
                result,
                subtype,
            } => {
                self.finished = true;
                let result = result.filter(|result| !result.trim().is_empty());
                if is_error {
                    let reason = result
                        .or(subtype)
                        .unwrap_or_else(|| "it gave no reason".into());
                    vec![AgentEvent::Error(reason)]
                } else {
                    let mut events = Vec::new();
                    if !self.text
                        && let Some(result) = result
                    {
                        events.push(AgentEvent::Text(result));
                    }
                    events.push(AgentEvent::Done);
                    events
                }
            }
            _ => Vec::new(),
        }
    }

    fn think(&mut self) -> Vec<AgentEvent> {
        if std::mem::replace(&mut self.thinking, true) {
            Vec::new()
        } else {
            vec![AgentEvent::Thinking]
        }
    }

    fn text(&mut self, text: String, message: Option<String>) -> Vec<AgentEvent> {
        self.thinking = false;
        // A second message's text starts a paragraph of its own.
        let text = if self.text && message != self.text_from {
            format!("\n\n{text}")
        } else {
            text
        };
        self.text = true;
        if let Some(id) = &message {
            self.streamed.insert(id.clone());
        }
        self.text_from = message;
        vec![AgentEvent::Text(text)]
    }
}

#[cfg(test)]
mod tests {
    // `gpui_kit::*` has a `test` attribute of its own.
    use core::prelude::v1::test;

    use super::*;
    use crate::agent::backend::AgentModel;

    fn parse(lines: &str) -> Vec<AgentEvent> {
        let mut parser = StreamParser::default();
        let events = lines
            .lines()
            .flat_map(|line| parser.parse_line(line))
            .collect();
        assert!(parser.finished(), "the stream ends in a result");
        events
    }

    fn text(events: &[AgentEvent]) -> String {
        events
            .iter()
            .filter_map(|event| match event {
                AgentEvent::Text(text) => Some(text.as_str()),
                _ => None,
            })
            .collect()
    }

    /// Recorded from `claude` 2.1.303 (Sonnet 5.5), its init line trimmed.
    #[test]
    fn a_markdown_reply_streams_its_deltas_then_done() {
        let events = parse(include_str!("fixtures/markdown_reply.jsonl"));
        assert_eq!(
            events,
            [
                AgentEvent::Text("- **Red**\n-".into()),
                AgentEvent::Text(" Blue".into()),
                AgentEvent::Done,
            ]
        );
    }

    /// Recorded from `claude` 2.1.303 (Haiku 5.5): many small deltas, and
    /// the whole message repeated after them, which mustn't show twice.
    #[test]
    fn a_reply_shows_once_though_the_whole_message_follows_its_deltas() {
        let events = parse(include_str!("fixtures/short_reply.jsonl"));
        assert_eq!(
            text(&events),
            "Hej, världen! Hälsningar från **Claude** här."
        );
        assert!(events.len() > 5, "it streams in pieces: {events:?}");
        assert_eq!(events.last(), Some(&AgentEvent::Done));
    }

    /// Recorded from `claude` 2.1.303 with a model it doesn't know.
    #[test]
    fn an_unknown_model_is_an_error_with_the_cli_s_words() {
        let events = parse(include_str!("fixtures/unknown_model.jsonl"));
        assert_eq!(
            events,
            [AgentEvent::Error(
                "There's an issue with the selected model (claude-nonexistent-9). It may not \
                 exist or you may not have access to it. Run --model to pick a different model."
                    .into()
            )]
        );
    }

    #[test]
    fn thinking_shows_once_before_the_text() {
        let lines = [
            r#"{"type":"stream_event","event":{"type":"message_start","message":{"id":"m1"}},"parent_tool_use_id":null}"#,
            r#"{"type":"stream_event","event":{"type":"content_block_start","index":0,"content_block":{"type":"thinking","thinking":""}},"parent_tool_use_id":null}"#,
            r#"{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"thinking_delta","thinking":"Hmm"}},"parent_tool_use_id":null}"#,
            r#"{"type":"stream_event","event":{"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"Two."}},"parent_tool_use_id":null}"#,
            r#"{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"x"}},"parent_tool_use_id":"toolu_1"}"#,
            "not json",
            r#"{"type":"result","subtype":"success","is_error":false,"result":"Two."}"#,
        ];
        assert_eq!(
            parse(&lines.join("\n")),
            [
                AgentEvent::Thinking,
                AgentEvent::Text("Two.".into()),
                AgentEvent::Done
            ]
        );
    }

    #[test]
    fn a_reply_that_did_not_stream_comes_from_its_message_or_result() {
        let message = r#"{"type":"assistant","message":{"id":"m1","content":[{"type":"text","text":"Whole."}]},"parent_tool_use_id":null}
{"type":"result","subtype":"success","is_error":false,"result":"Whole."}"#;
        assert_eq!(
            parse(message),
            [AgentEvent::Text("Whole.".into()), AgentEvent::Done]
        );
        let result =
            r#"{"type":"result","subtype":"success","is_error":false,"result":"Only here."}"#;
        assert_eq!(
            parse(result),
            [AgentEvent::Text("Only here.".into()), AgentEvent::Done]
        );
        let failed = r#"{"type":"result","subtype":"error_max_turns","is_error":true}"#;
        assert_eq!(parse(failed), [AgentEvent::Error("error_max_turns".into())]);
    }

    fn request(messages: Vec<ChatMessage>, effort: Option<&str>) -> AgentRequest {
        AgentRequest {
            system_prompt: "You are Forska's assistant.".into(),
            messages,
            model: AgentModel {
                id: "sonnet".into(),
                label: "Claude Sonnet 5.5 (effort: high)".into(),
                model_name: "claude-sonnet-5-5".into(),
                effort: effort.map(|effort| effort.to_string().into()),
            },
        }
    }

    #[test]
    fn the_cli_streams_with_no_tools_or_session_and_the_model_s_effort() {
        let file = Path::new("/tmp/forska-agent/system.md");
        let args = arguments(&request(vec![], Some("high")), file);
        let joined = args.join(" ");
        for flag in [
            "--print --output-format stream-json --include-partial-messages --verbose",
            "--tools  --strict-mcp-config --safe-mode",
            "--no-session-persistence",
            "--model claude-sonnet-5-5 --effort high",
            "--system-prompt-file /tmp/forska-agent/system.md",
        ] {
            assert!(joined.contains(flag), "{flag:?} in {joined:?}");
        }
        // `--tools` takes an empty list: no tools at all.
        let tools = args.iter().position(|arg| arg == "--tools").unwrap();
        assert_eq!(args[tools + 1], "");
        let without = arguments(&request(vec![], None), file);
        assert!(!without.contains(&"--effort".to_string()));
    }

    #[test]
    fn a_follow_up_sends_the_conversation_so_far() {
        assert_eq!(conversation_prompt(&[ChatMessage::user("Hi?")]), "Hi?");
        let prompt = conversation_prompt(&[
            ChatMessage::user("How many sources are on?"),
            ChatMessage::assistant("Two.\n"),
            ChatMessage::user("Which?"),
        ]);
        assert_eq!(
            prompt,
            "Here is our conversation so far, oldest first. Answer my last message.\n\n\
             <user>\nHow many sources are on?\n</user>\n\n\
             <assistant>\nTwo.\n</assistant>\n\n\
             My last message:\n\nWhich?"
        );
    }

    #[test]
    fn errors_show_the_end_of_stderr() {
        assert_eq!(tail("abcdef", 3), "…def");
        assert_eq!(tail("åäö", 3), "åäö");
    }
}
