# Development

How the native app behaves and how it is tested and checked. See the
[README](../README.md) for what Forska is and how to install it, and
[Production builds](production-builds.md) for how its bundles are
built, signed and released.

## Workspace shell

`forska` is the app. Its shell, the `workspace` crate, is a copy of Zed's
workspace shell: tabbed panes that split and nest, and a left dock. Content
plugs in through two traits: `Item` for what a tab shows and `Panel` for
what the dock shows (see "Architecture" for the crates). The items so far
are a text editor and the 🔬 tab; the dock holds the agent panel, a chat
about the app's data and content. Behaviour follows Zed's source (its
`crates/workspace`, `crates/editor` and `crates/agent_ui`) with Zed's
default settings, and the look follows One Dark.

```bash
cargo run --release -p forska
FORSKA_WORKSPACE_DEMO=placeholders cargo run --release -p forska  # 🔬, five placeholder tabs and a placeholder panel
FORSKA_AGENT_BACKEND=scripted cargo run --release -p forska  # the agent panel answers from a script, not Claude Code
script/run-latest  # fast-forward main, build, and quit and reopen a running instance (on macOS as a forska.ai.app dev bundle)
script/run-preview  # the same, for main with every open PR merged in, in a worktree of its own
```

The demo opens on the 🔬 tab, followed by a Markdown file (`Welcome.md`,
written to a `forska-demo` directory under the temporary directory), with
the agent panel in the dock.

### The agent panel

See [The agent panel](agent-panel.md).

### Pinned tabs and the 🔬 tab

See [Pinned tabs and the 🔬 tab](tabs.md).

### Projects

See [Projects](projects.md).

### The app folders

See [The app folders](projects.md#the-app-folders).

### The editor

See [The editor](editor.md).

### Saving

Content is saved automatically, as Linear and the web app save it: the
app has no save options and no save prompts, and Save and Save As only
give what has never been saved to a file, an untitled buffer or the
untitled project, its first. What is typed survives a crash or a power
cut in the middle of typing, losing at most the last 150 ms or so.

- The app's one database, `forska.db` (`crates/db/`), is SQLite in WAL
  mode with `synchronous=FULL`, `fullfsync` and `checkpoint_fullfsync`
  (a plain fsync on macOS leaves data in the drive's cache), in
  `~/Library/Application Support/forska.ai` on macOS, `$XDG_DATA_HOME/forska.ai`
  (`~/.local/share/forska.ai`) on Linux and `%LOCALAPPDATA%\forska.ai` on
  Windows, out of a roaming profile as Zed's is (launch moves one earlier
  builds left in `%APPDATA%\forska.ai`); `FORSKA_DATA_DIR` names another
  directory. One background thread does
  every write, and commits what is queued at most every 150 ms while writes
  keep coming, and at once after a quiet spell: a throttle, not a wait for
  a pause.
- Each document, a file's text or an untitled buffer's, has an id that
  stays across launches, and its journal is a snapshot and the edits made
  since, each as the byte range of the version before and what replaces it
  (`documents` and `operations`), not copies of the whole text. The same
  rows can later go to the server as a sync's outbox. Changes to the
  server's data go to the `outbox` table in the same commits: one pending
  change per thing, until the API takes them. The prompts' edits and the
  prompts added went there before the prompts were files (see "The user
  folder"); the first launch with prompt files applies what is left. Your
  decisions on the human classification rows' records go to the
  `human_decisions` table, by the project's text's id, row and article:
  they move with the project to another file, after Save As or a rename,
  and go with it.
- The file is written a second after typing stops (Zed's `after_delay`
  autosave), and at once when the editor loses focus, its tab is switched
  away from or closes, or the window goes to the back, closes or the app
  quits; closing and quitting wait for it, two seconds at most. A write
  goes to a temporary file, synced, renamed over the file, and then the
  directory is synced (not on Windows, where NTFS journals the rename).
  Then the snapshot becomes the file's version and the edits up to it
  go. An untitled buffer's journal is compacted the same way, to a
  snapshot.
- A write that fails, say into a directory that is gone, shows the red
  dot and is tried again after 1, 2, 4… seconds, up to a minute apart.
- Before each write, and as the window comes to the front, the file is
  checked against its modified time and length, and its text when those
  changed. A buffer whose file holds all its edits takes the file's new
  text, as Zed reloads one. One with edits the file doesn't have, under a
  file changed by something else, keeps both, as Zed does: the editor keeps
  its text, which the journal holds, the file is left alone, and the tab
  shows Zed's conflict dot. A click on it asks Zed's question, "This file
  has changed on disk since you started editing it. Do you want to
  overwrite it?": Overwrite writes the editor's text, Discard takes the
  file's (undo brings the editor's back), Cancel leaves both. That dot and
  that prompt, which Zed shows on Save, are the whole of the conflict UI.
- A project's text is journaled and its file written as an editor's are,
  under an id named for the file, or `project:untitled` for the untitled
  project, its layout and revision kept beside it (see [Projects](projects.md)); a
  prompt's file is written as the prompt changes (see [The app folders](projects.md#the-app-folders));
  and each window keeps its own session: the untitled window's, and each
  project window's under a key named for its file.
- Launching brings back the panes and tabs (the session, kept as they
  change), and editors open from the journal where it holds edits the file
  doesn't, writing them, or keeping both as above if the file changed while
  the app was down. Files the journal is ahead of that no tab shows, their
  tabs closed while a write kept failing, open too. The first launch opens
  `Welcome.md`. Untitled buffers live in the journal alone and come back
  after a quit or a crash. Closing one keeps it in the journal, and
  `⇧⌘T` brings it back, after a relaunch too: the closed tabs of each pane
  are part of the session (unlike Zed's, a closed pane's go to the pane
  that takes over). Closed tabs older than 30 days, or past the 50 most
  recent in a pane, are forgotten, and the documents no window's session
  keeps any more go: at once where the file holds everything, after 30
  days where it doesn't; the untitled project and the projects open stay
  whatever their age. The windows open at quit open again (see
  [Projects](projects.md)), the first of them opening the files the journal is ahead
  of.

### Tests

The shell is tested in three tiers:

1. **Behaviour** (`crates/forska/tests/workspace/` and `splits.rs`,
   `crates/editor/tests/editor.rs` and `crates/agent/tests/agent.rs`). GPUI
   tests drive a headless window with pointer and key events and check the result
   against Zed's behaviour: reordering, splitting on each edge, nesting,
   closing, history, reopening, the dock and where focus goes, resizing and
   scrolling, pinning, and the 🔬 tab's permanence, its add boxes, the
   data sources' and included prompts' boxes and their stacks, the Data
   Source page listing only the sources added (its empty line, its remove ×,
   OpenAlex's menu entry), a Europe
   PMC source's date range form (its menu entry, Cancel, the dates it
   refuses, Add Data Source, the entry of a source added opening its
   form, a click on its row and Save, its × not opening it, and the range in the
   TOML, typed in too), the arrows
   between them, row editing's controls, inserting, removing and
   dragging rows, scrolling, the play button, the descriptions a narrow page hides, the rows' actions
   buttons, the row they highlight, the rows their menus add, new rows'
   bands fading, the rows' names, shown in their top left corners while
   their "…" buttons are hovered, and the Row Settings page that renames them
   and picks their type, the revision, shown once the tree has first run,
   that moves on only when a new layout is played, the pause each change to
   the layout makes, the TOML that the `{}` button shows in the rows' place,
   which follows the rows across a split and whose edits apply, or with TOML
   that isn't a layout, change nothing and leave nothing to run, each AI Classifier row's own
   prompts, the sets of branches the rows' menus make, from a row down, the
   last row alone, or adding a tab, "Add Branch", their copies, which keep
   what was set and are their own, each data sources row's sources, the
   tabs that switch the rows shown, their borders and stacked tabs, the
   rows' bands across them, adding, dragging and removing rows in their
   sequences, never under a set, the tabs and sets that go with their last
   rows, their Branch Settings pages that rename and remove them, and the
   TOML that mirrors the tree, rows typed after a set going into its tabs,
   and
   the AI Classifier page's prompts, and the Analysis or transformation page's analyses,
   one to a row, whose box's eye, cog wheel and "…" menu show the Filter
   analysis and Analysis or transformation pages or take the analysis out,
   Compare's pages, the projects its settings page picks, imports from the
   open dialog, changes the kind of and removes, as the TOML has them, and
   its page's statistics and articles, narrowed by title and by whether
   their judges agree, a human classification row added from an inserted
   row's add box, its box's eye, cog wheel and "…" menu, its settings
   page's import and judges, its page at random, where Yes, N and S
   decide and skip and the counts follow, and a notice shows in place of
   a card once none is left to screen or resolve, and the Filter
   analysis page's articles, shown once a data source feeds the row
   through an AI Classifier, and before that what it lacks: the first
   page, "Load More", the calendar's upload days, the title search,
   the AI Classifiers' answer filters (a select for each prompt that
   allows a list of answers, its answers toggling in a list that stays
   open, its chips' crosses and the cross that clears it, the selects
   following the prompts, and "Save Configuration" making the answers
   picked those the Filter keeps, which a page opened anew starts on),
   what the Filter keeps of a range or any text narrowing the list as it
   does the records forwarded, and saying so beside the selects, and the
   sample's answers kept as the article page shows them,
   selecting rows, the
   table scrolling sideways, a split keeping the filters, and a title
   opening its article's page, or showing it where it is open, with its
   LLM assessment folding, the human reviewers' decision and the study's
   other records; and in
   the editor,
   typing, the file written a second after typing stops and at once on a
   tab switch, focus loss, closing a tab or the window, never a prompt, no
   Save on a file, a failed write's dot and its retries, a file changed underneath
   with each answer to the conflict prompt, the journal keeping up with
   typing that never pauses, and what a relaunch after a power cut brings
   back (untitled buffers in their panes, files the journal is ahead of,
   both versions of a file changed meanwhile, a closed untitled tab for
   `⇧⌘T`), Save giving an untitled buffer its file, split views of one
   buffer, opening files and the
   Linux and Windows keys; Create New Project… and Open Project… from the
   File menu and `⌘N` and `⌘O`, typed into: the name dialog, a blank name
   and Escape writing nothing, the file named for the name a new project
   writes in the app folders' `projects/`, the names offered, the window
   each opens on its 🔬 tab, titled by the name, and the file's layout, the
   projects' list by name, newest first, filtered, picked with Down, a
   file that isn't a project listed but not opening, a project already
   open coming to the front, the file written again as the rows change and
   as the window closes; Rename Project…, on only in a project window, and
   a `name` typed in the TOML moving the file, the window's title, session
   and record with it, and a launch naming and renaming the files; and each project window's own session, kept apart
   from the launch window's, coming back with the project and on the next
   launch; the projects' state after a relaunch (the untitled project's
   layout, revision and unparsed TOML as typed, a journal ahead of its file
   shown and written, a file changed underneath as a conflict), the windows
   open at quit opening again, the untitled one left out once closed, Save
   and Save As on only for the untitled 🔬 tab and untitled editors (as
   GPUI reports them to the menu bar, and off with no window open), `⌘S`
   asking the name and making the untitled window a project's, a name
   another project has numbered on, TOML that isn't a layout refused with
   an alert, and the unsaved dot on the untitled 🔬 tab and untitled editors
   only; the prompt page's edits applying without `⌘S`,
   writing the prompt's file and coming back on the next launch, as does a
   prompt "Add Prompt" adds, in a file named after its heading; the database's
   commits while writes keep coming, what survives killing the process
   mid-typing, the journal's compaction, the outbox and the human
   decisions (`crates/db/tests/`);
   and in the demo's layout plus an untitled editor tab, every way to split:
   dragging onto each edge, the keys, the split menu, the dividers, and
   closing back down; and in the agent panel, with a scripted backend,
   sending with enter and from an example question, shift-enter's new line,
   the answer streaming in, stopping it with the button and with escape,
   follow-ups, New Thread from the button and the key, errors, a missing
   `claude`, the model picker, the panel's width and focus, the composer's
   placeholder wrapping in a narrow panel and its growth, and the snapshot
   of the app each send gives the model; and zoom: each platform's keys and
   Reset All Zoom, the pages growing together while the tab bar stays, a
   description that no longer fits once zoomed in, and the agent panel,
   focused, zooming itself and not the pages. Unit tests cover the snapshot
   builder, the stream parser on output recorded from `claude`, zoom's
   steps, limits and resets, a textarea showing its whole text as it
   opens (`crates/ui/tests/`), the sample reviews and their filters, the
   article details and how their answers stand with the human reviewers',
   Compare's made-up answers and its statistics (Cohen's kappa,
   sensitivity and specificity), the projects it makes of project files
   and of files imported, the human classification boxes' TOML, their
   sample and made-up decisions, the third of the records the sample
   leaves to screen, and counts over the records received, your
   decisions combining, splitting and resolving, the records left at
   random, those no one has decided, until none is, the page's notice
   then, and your decisions kept in the
   database, the seeded projects (written
   once, a deleted one staying deleted, and opening with their boxes), what an
   analysis row lacks to be fed, project files (a new one reading back, a
   file's layout applying in full, changes written back at most every half
   second and never while the TOML doesn't parse, files that aren't
   layouts refused, a project keeping the prompt ids and routes the app
   doesn't know, and one left playing playing again as it opens, but not
   paused, with "Continue playing on open" off, which a relaunch keeps, or
   with its layout changed), the app folders (in the data directory, `projects/` made
   as needed, the files of `~/Documents/forska.ai` moved in, none over
   one there, with the projects' records), the prompt files (each kind of answers round-tripping
   through the format, the first launch filling the folder from the sample
   and the outbox, an empty folder left empty, a folder's valid, invalid
   and id-less files, edits and new prompts writing their files, one
   library shared by two projects that include their own prompts, and
   files changed, added, broken and removed outside the app showing up,
   through the real watcher, and the TOML they are written as), the JSON
   prompt and project files converted to TOML once, never over a TOML
   file, and the File menu's items and the shortcuts
   the macOS menu bar shows beside File's and View's items.
   They run on every platform. The workspace harness draws every view
   again after each event; what shows as a page opens is checked with
   `platform_click`, which draws only the frames the platform would, so a
   view that changes as it is drawn and asks for no other frame shows as
   it would in the app.
2. **Snapshots** (`crates/forska/tests/screenshots/`). A hundred and one states
   (default, panel hidden, hover, splits, menus, drags; an editor, one with
   a line typed and written, one whose file can't be written, and one whose
   file changed on disk; the 🔬 tab, a pinned tab and the menu's
   "Pin Tab"; a drag over an editor and three split editors; the 🔬 page's
   add box hovered, the Data Source page with sources added, and their boxes
   on the 🔬 page; the AI Classifier page, as it opens and with a prompt included, the included
   prompts' boxes, the arrows from sources to classifiers, and the boxes that
   don't fit stacked; the Settings
   page, and the Project Settings page with its select closed and open; an
   AI Classifier's page; the 🔬 page editing rows, with a row inserted,
   with a row being dragged, and scrolled; running, the revision right of
   the play button; a row's "…" menu; a row highlighted; an inserted row once its band
   has faded; a row's Row Settings page; and two
   🔬 pages split too narrow for their descriptions; arrows down three
   rows; the play button as a stop sign, with nothing to run; the Data
   Source page's "Add Data Source" menu; a Europe PMC source's date range
   form as it opens, the source added with its range, its box showing the
   range, the form a click on its row opens, and a row's remove ×
   hovered; a 🔬 page showing the TOML
   beside one showing the rows, as it opens and with TOML that doesn't apply;
   the agent panel's empty thread, and a conversation with Markdown answers;
   and "Branch From Here" on the last row, on the first and on the second,
   "Add Branch" on the second's copy, a third tab, sets nested in a tab
   with their tabs stacked, tabs switched after a copy was edited, a tab's
   first row's "…" menu with "Add Row Above Outside the Branch" and "Add
   Branch", editing rows with a row inserted, a branch's Branch Settings
   page, the TOML beside them, "Branch From Here" on a data sources row
   alone in its tab, copying the whole tree; the agent panel's empty
   thread at its narrowest, its placeholder wrapped; a branch's tab under
   the pointer with its close
   button; zoomed in three steps, the 🔬 page with its arrows, the
   agent panel answering with a table, and an editor; and the Analysis or transformation
   page, as it opens and with the Filter on, the Filter's box with its
   three buttons, its "…" menu, and the Filter analysis page, as it opens
   and with the dock hidden and its rows scrolled to, saying what it lacks
   with no source on and no prompt, with its calendar open on the upload
   days picked, and with an answer filter's list open on two answers
   picked beside "Save Configuration"; an AI Classifier's page with Range picked, and with
   Custom text picked; and the Filter settings page, as it opens, in a
   branch, with answers picked to keep, a range slider and an LLM
   judging any text, and with a regex that isn't one; the Filter
   analysis page saying what the Filter keeps of a range and of any text,
   and the 🔬 page with Count records under it counting what it forwards;
   Count records' box
   with the count; Deduplicate's with the duplicates and the rest; an
   article's page; Compare's box, its page comparing with three
   projects, and its settings page with a project imported; and the
   seeded "Human screening" and "Conflict resolutions" projects' 🔬 pages
   with their human classification boxes, each box's settings page and
   its page, the human screening's page at random, and the conflict
   resolution's, with the notice that none is left) are
   rendered
   offscreen with GPUI's Metal
   headless renderer, at 1280×800 and 2× scale with the bundled font, and
   compared with the baselines in `crates/forska/tests/snapshots/`.
   A pixel counts as changed when a channel differs by more than 4. A render
   fails when more than 0.005% of its pixels change, and the render and a diff
   go to `target/forska-snapshots/`. macOS only; on other platforms
   they are skipped.
3. **End to end** (`crates/forska/tests/e2e/`). These launch the release binary, drive it
   with real mouse and key events (CGEvent), and read tab titles and order,
   panes, the dock, an editor's text, the agent panel's buttons and
   messages and the 🔬 page's add box, as `⌘=`, `⌘+`, `⌘-` and `⌘0` zoom
   it, from the macOS accessibility tree. The shell's tests run the
   placeholder demo, and the editor's and the agent panel's the default one;
   the agent panel answers from a script there. They are ignored by
   default: they take over the mouse and keyboard, need an unlocked screen,
   and need the Accessibility permission for the app that runs cargo (System
   Settings → Privacy & Security → Accessibility; Screen Recording too, for
   screenshots of failures). A failure leaves a screenshot and the
   accessibility tree in `target/forska-e2e/`.

```bash
cargo test --workspace                                   # behaviour and snapshots
UPDATE_SNAPSHOTS=1 cargo test -p forska --test screenshots  # rewrite the baselines
cargo test -p forska --test e2e -- --ignored --test-threads=1
cargo test -p agent --test agent -- --ignored live --nocapture  # ask the real Claude Code CLI
```

## Architecture

The app is a Cargo workspace of eight crates under `crates/`, after Zed's.
They depend one way, each only on those before it:

```
db, ui ← workspace ← editor ┐
                   ← settings ┘ ← project ← agent ← forska
```

(`project` needs `editor`, whose code editor shows the 🔬 page's TOML, and
`settings`, whose "Continue playing on open" a project reads as it opens.)

- `db`: the app's SQLite database and its single background writer: the
  document journal, the session, the mutation outbox and your human
  classification decisions (see "Saving").
  It depends on no other crate of the app.
- `ui`: the look every crate shares: One Dark's colours and the fonts
  (`theme`), the icons, zoom, `list_page`, the page chrome of the
  settings and project pages, `select`, which draws every select as a
  button: a lighter fill than the inputs', a hand under the pointer and
  chevrons up and down, as Zed's and macOS's pop-up buttons, so it doesn't
  read as a field to type in, and `textarea`, which every textarea that
  grows with its text is drawn through. It holds the fonts in `assets/fonts/`.
- `workspace`: the Zed-style shell: the workspace, panes, the split tree,
  the dock, tabs, the window controls, the title bar's menus on Linux and
  Windows (`application_menu.rs`) and the placeholder item and panel,
  and the session that brings them back, one for each window.
  `actions.rs` holds every action and the keymap, as Zed's `zed_actions`
  and default keymaps do.
- `editor`: `Buffer`, which journals its edits and writes its file, and
  `Editor`.
- `settings`: the user's settings, kept in the database, the providers, the
  models and Project Settings, kept in a store (`lib.rs`), and their pages
  (`page.rs`), with the sample JSON.
- `project`: the 🔬 project's setup and its pages, a folder per feature.
  The model the pages share is at the top: the rows and their kinds
  (`level.rs`), the setup with its run and revision (`setup.rs`) and the
  record counts (`records/`, with the sample sources' records). Each folder holds its model in `mod.rs`
  and its pages beside it: `tree/` (the 🔬 page), `layout/` (its TOML and
  the TOML view), `file/` (the project files that TOML is kept in, the 🔬
  tab built from one, the `FileWriter` that writes them and the prompt
  files, and `convert.rs`, which converts the JSON files from before they
  were TOML), `branches/`, `rows/`, `data_sources/`, `ai_classifiers/` (with the
  prompt library, `library/`, and its files' format, `prompt_file.rs`),
  `human_classifiers/`, `analyses/` and `reviews/`. `app_folders.rs` says where the app folders
  are, and moves those of builds before out of Documents.
- `agent`: the agent panel, its snapshot of the app, its backend trait and
  the Claude Code backend.
- `forska`: the app: `lib.rs` runs each crate's `init` in order,
  `menus.rs` builds the menu bar, `window.rs` builds the windows, the
  untitled window and the project windows, which handle Rename Project…,
  `projects.rs` handles Create New Project… and Open Project…, keeps track
  of the windows open and opens them again at launch, and `main.rs` sets
  the app up, with the database and the app folders, and opens the
  windows. Its
  `tests/` hold the
  tests that need the whole app, with the snapshot baselines. It is the
  only crate with `[package.metadata.packager]`.

A crate never depends on one after it. Where the shell has to reach a
later crate, the later crate plugs in from its `init`, as in Zed: it
handles a workspace action with `Workspace::register_action` (as
`settings` handles Open Settings), and the editor registers what files
open as with `register_path_opener`. Each crate's `lib.rs` says what it
holds and what it may depend on. A test goes in the lowest crate whose
dependencies cover it.

Where a new aspect goes:

- A new kind of row: a `LevelKind` variant (`crates/project/src/level.rs`)
  and a folder of its own, `crates/project/src/<kind>/`, with its model in
  `mod.rs` and its page beside it.
- A new analysis: an `Analysis` in `crates/project/src/analyses/`.
- A new kind of tab: an `Item`, in the crate of the feature it shows.
- A new dock panel: a `Panel`, in its feature's crate, added in
  `crates/forska/src/window.rs`.
- A new workspace action: defined and bound in `crates/workspace/src/actions.rs`,
  and handled with `register_action` from the `init` of the crate that
  owns what it does.
- The target architecture's data layer ("State and retries" in
  `AGENTS.md`) slots in under `project` and `agent`: `crates/api` for the
  `Backend` trait, `ApiError` and `Retrying`, and `crates/store` for the
  `Store`, each depending on `ui` at most, with the `Store`'s tables in
  `db`'s database, written by its writer, beside the journal and outbox.

Outside the crates: `script/` holds the run and production bundle scripts,
and `resources/` the app icons, the shared Windows build script and the
.deb dependency list.

## Checks

```bash
cargo fmt --check
cargo clippy --workspace --all-targets
cargo test --workspace
```

CI (`.github/workflows/ci.yml`) runs these on Linux for every push and pull
request to `main`. The macOS and Windows jobs run only when started by hand (`gh workflow run ci.yml`),
because their minutes cost 10x and 2x.

## Screenshots

The `screenshot` feature runs a script of keystrokes and clicks
(`crates/forska/src/screenshot.rs`) and saves offscreen renders, which needs no
screen-recording permission:

```bash
FORSKA_SCREENSHOT_STEPS="wait:800,shot:/tmp/a.png,key:cmd-b,wait:300,shot:/tmp/b.png,quit" \
cargo run --release -p forska --features screenshot
```
