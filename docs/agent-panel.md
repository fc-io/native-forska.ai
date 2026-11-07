# The agent panel

See [Development](development.md) for the workspace shell it is
part of.

The left dock's panel (`crates/agent/`) is a chat, after Zed's agent panel,
for questions about what the app holds. It opens 440px wide, from Zed's
640px agent panel cut down so the 🔬 page keeps room for a row's boxes and
description in the 1280×800 demo window, and resizes down to Zed's 300px.

- A toolbar shows the thread's title, its first question or "New Thread"
  while it is empty, and a plus button, New Thread (Zed's
  `agent::NewThread`, `⌘N`, `Ctrl+N`, in the panel), which stops any answer
  and empties the thread and the composer.
- An empty thread says what the assistant knows and offers three example
  questions; a click sends one: "Set up a project for me that tracks the
  latest publications on AI and healthcare", "How does the AI Classifier
  work?" and "How does Compare work?".
- The composer at the bottom grows from four lines to eight. Enter sends,
  shift-enter starts a new line, as in Zed. Its placeholder, "Ask about
  the data and content in the app…", wraps as typed text does, as Zed's
  does; gpui-component's placeholder doesn't wrap, so the panel draws its
  own over the empty textarea. Under it, the model picker
  lists Project Settings' Claude Code models (Claude Opus 5.5 and Claude
  Sonnet 5.5, effort high). It starts on the AI suggestions model when that
  is a Claude Code one and on Claude Sonnet 5.5 otherwise, and follows
  Project Settings until a model is picked here.
- A question shows in a bordered box on the editor's background, in the
  buffer font; the answer streams in under it as Markdown, piece by piece,
  with "Generating…" (or "Thinking…") under it meanwhile. While it streams,
  the send button is a red stop button ("Stop Generation"), and escape in
  the composer stops it too; what came stays, marked "Stopped". The thread
  follows the end of the answer unless scrolled up.
- Follow-ups keep the conversation: each send gives the model the thread so
  far.
- A failure, such as no `claude` to run or one not signed in, shows in the
  thread as an error with the reason; the thread goes on.

On each send the model gets a fresh snapshot of the app as its system
prompt (`crates/agent/src/context.rs`): the open tabs; the 🔬 tab's rows, their
names, kinds, boxes and the records they receive and forward, whether it
runs and its revision, and its layout as the `{}` view's TOML; the Data
Source page's sources, grouped, on or off; the AI Classifier prompts (whole
when a row includes them, else their first 400 characters), and the new
prompt being written; the Analysis or transformation page's analyses and the rows that run them;
the providers and Project Settings' models;
and the text of every open document. It is told it is Forska's assistant in
the app, to answer questions about the project from the snapshot, and to
say so when the snapshot doesn't hold the answer. A short guide to how the
app works (the tree, data sources, the AI Classifier, the analyses,
Compare and the settings) goes with it, for questions about how the app
works, and asked to set something up, which it can't do itself, it gives
the steps, with the sources to switch on and the prompts to write.

The model is behind the `AgentBackend` trait, held as a GPUI Global. The
app runs the local Claude Code CLI, the "claude-code" provider
(`crates/agent/src/claude_code.rs`): `claude -p` once per send, on the background
executor, in an empty directory under the temporary directory, with
stream-json output and partial messages, the system prompt in a file, the
conversation on stdin, the model's `--model` and `--effort`, no tools, MCP
servers or customizations (`--tools ""`, `--strict-mcp-config`,
`--safe-mode`) and no saved session. Stopping drops the task, which kills
the process. It finds `claude` on PATH, or, as a GUI app's PATH may lack
it, in `~/.local/bin`, `~/.claude/local`, `/opt/homebrew/bin` and
`/usr/local/bin` (`%APPDATA%\npm` on Windows); `FORSKA_CLAUDE_PATH` names
it outright. Tests and snapshots use `ScriptedBackend`, which streams a
scripted answer on the executor's clock.

The panel, its toolbar, the thread (a log), each message ("You: …",
"Assistant: …", "Error: …"), the composer, the send, stop, New Thread and
model buttons and the example questions have accessibility roles and
labels, which the end-to-end tests read.
