# Development

How the native app behaves, how it is tested and checked, and how its
production bundles are built, signed and released. See the
[README](../README.md) for what Forska is and how to install it.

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

The left dock's panel (`crates/agent/`) is a chat, after Zed's agent panel,
for questions about what the app holds. It opens 440px wide, from Zed's
640px agent panel cut down so the 🔬 page keeps room for a row's boxes and
description in the 1280×800 demo window, and resizes down to Zed's 300px.

- A toolbar shows the thread's title, its first question or "New Thread"
  while it is empty, and a plus button, New Thread (Zed's
  `agent::NewThread`, `⌘N`, `Ctrl+N`, in the panel), which stops any answer
  and empties the thread and the composer.
- An empty thread says what the assistant knows and offers three example
  questions; a click sends one.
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
runs and its revision, and its layout as the `{}` view's JSON; the Data
Source page's sources, grouped, on or off; the AI Classifier prompts (whole
when a row includes them, else their first 400 characters), and the new
prompt being written; the AI analysis page's analyses and the rows that run them;
the providers and Project Settings' models;
and the text of every open document. It is told it is Forska's assistant in
the app, to answer from the snapshot, and to say so when the snapshot
doesn't hold the answer.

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

### Pinned tabs and the 🔬 tab

Tabs pin as in Zed: "Pin Tab" in a tab's menu, or `pane::TogglePinTab`
(`⌘K ⇧↩`; `Ctrl+K Shift+Enter`), moves the tab to the end of the pinned tabs
at the left of the bar, which don't scroll with the others. A pinned tab
shows a pin in place of the close button; clicking it unpins the tab, as do
"Unpin Tab" and `pane::UnpinAllTabs` (unbound, as in Zed). Following the
keymap's `close_pinned: false`, `⌘W`, a middle click, Close Others, Left,
Right and All leave pinned tabs open (`⌘W` on one activates the first
unpinned tab instead); only the tab's own "Close" closes it. Dragging a tab
onto a pinned tab pins it, and dragging a pinned tab past the pinned tabs
unpins it; dropped first in another pane, or on a pane's edge, a pinned tab
stays pinned.

An item can be permanent (`Item::is_permanent`): always pinned and first in
its pane. Nothing closes it, it has no close button or pin entries, it
can't be dragged, and a tab dropped on it lands after it. A split from it,
even Split and Move, clones it into the new pane, pinned but not permanent,
so that pane closes once its tabs do. The 🔬 tab (`crates/project/src/tree/`) is one; its
clone is a second view of the same setup. Its page is a node
graph to come, on React Flow's dot grid, with rows of boxes for its levels.
The levels are data sources, AI Classifiers and AI analysis. An empty
level shows an add box ("Add Data Source", "Add AI Classifier", "Add AI
analysis"). A click opens the level's page in a tab titled without "Add"
("Data Source", "AI Classifier", "AI analysis"), or shows it if it is
already open, in the active pane first. The Data Source page lists the data
sources as the web app's project creation page groups them ("Life
Sciences Databases", "Covidence imports"), each with a switch, under a header with an "Add
Data Source" button top right; which are on is kept by the 🔬 tab for each
data sources row, so it outlives the page, and each row's page switches its
own. Hovering the button opens its menu, its sections parted
by separators: "New…"; the Europe PMC sources, checked while on, which an
entry switches on and off; two patient records ("Patient Records – Heart
Failure Cohort" and "Patient Records – ECGs") with a closed lock at the
entry's right end; the kinds of source to add (Covidence, Custom Databases,
APIs, Websites, Local Data); and last "Other Forska Projects". Nothing
handles the kinds or the locked sources yet. The
menu stays open while the pointer is over the button or the menu, and
closes a moment after it leaves both; a click on the button, or enter or
space, keeps it open and focuses it for the keys. Once any are on, the data-sources level shows a box for
each, named after it, in place of the add box and its description, with a
small plus button on their right that opens the page too, spaced so that
two boxes and the plus line up with the add box and description below. The
boxes and the plus stay on one line: the boxes that don't fit beside the
plus stack under the last one that does, as one outline showing below it,
and that box says "…and 2 additional data sources" (or classifiers) under its
name. A name too long
for its box wraps onto at most three lines and ends in an ellipsis. Hovering a box
shows a remove button over its top right corner, which switches the source
off. The list is a local copy of the server's import routes
(`crates/project/src/data_sources/`), not yet fetched. The AI Classifier page offers the
prompts as the same web page does (`crates/project/src/ai_classifiers/`): a new prompt to
write (a heading, the allowed answers, picked in the select a prompt's page
has and starting at Yes, No or Maybe, and the prompt; "Add Prompt", right
of the "New prompt" heading and dimmed while there is no prompt text,
adds it first among the saved prompts, dated today, switched on in the
row whose page added it, its group opened to show it, queues it in the
outbox, so the next launch has it, and empties the fields for the next),
then the saved prompts in groups that
open and close, "Prompts" (open at first) and "Prompts for Systematic reviews",
each with a switch to include it. A row shows
the prompt's heading, its answers only when they aren't the usual
`'yes' | 'no' | 'maybe'`, the day it was saved and the start of its text in
the buffer font, with a chevron to show it all. The included prompts show
on the 🔬 page's AI Classifiers level as the data sources do on theirs: a box
each, named by its heading, with the plus button and the remove button.
A click on one opens its page (`crates/project/src/ai_classifiers/prompt_page.rs`), "AI Classifier:
<heading>": the prompt's details (group, saved, ID and length), then its
heading, allowed answers and text to edit. "Allowed Answers" is a
select (`crates/project/src/ai_classifiers/classifications.rs`): Yes or No, Yes, No or Maybe, Yes, No
or Unsure, Custom text (its classifications under it, one to a row, each
with a button on its right that removes it while there are others, and
"Add Classification", which adds a row, under them, as does enter in a
row; they start from the yes or no answers picked before), Any text,
or Range (whole numbers, From and to, starting at 1 to 10). They are saved
as the server's prompt `type`, the arktype definition the judge checks
answers against (`'yes' | 'no' | 'maybe'`, `'include' | 'exclude'`,
`string`, `1 <= number.integer <= 10`), and a type the select doesn't offer
shows as itself, with nothing picked, and stays as it is until one is.
The prompt's text shows whole as the page opens, however long it is, so
the page scrolls rather than its textarea. Edits apply as they are typed,
with nothing to save and no dot on the tab, and go to the outbox for the
server (see "Saving"), so a crash mid-typing keeps them; the fields stay
as typed (a range's bounds out of order, a repeated answer), and the
prompt's type has them sorted out. A split's clone shows the other
page's edits. A button top right takes the prompt out of the row, keeping
it among the prompts, or puts it back. The
prompts are a local copy of the server's `/api/prompts`. The AI analysis
page (`crates/project/src/analyses/`) lists the analyses a row can run, as the AI
Classifier page lists its prompts, under "Analyses": so far the AI filter,
with an icon, what it does and a switch. A row runs one at a time, so
switching one on switches off the one it ran, and switching it off leaves
none. The row's analysis shows on the 🔬 page's AI analysis level as a box
named after it, the arrows running into it, with the remove button, and
under its name three square buttons side by side: an eye ("Show AI filter
analysis") that opens an "AI filter analysis" tab for the row, or shows the
open one, where the analysis's results show (below); a
cog wheel ("Show AI filter settings") that opens an "AI filter settings"
tab for the row, or shows the open one (`crates/project/src/analyses/settings_page.rs`); and
a "…" button whose menu has "Show AI filter analysis", "Show AI filter
settings" and "Remove Analysis". The AI filter settings page lists the AI
Classifiers added on the 🔬 page, each prompt an AI Classifier row includes,
by its heading, under the name of the group whose tab
the row is on, in the order of the groups and rows; with only the default
group there are no group names, and with no AI Classifier it says so.
Under each heading, one to a line, a checkbox for each of its prompt's
allowed answers (yes, no, maybe; custom text's) picks the answers the
filter keeps: a record is kept when each AI Classifier gives it an answer
picked, or any answer where none is. A prompt whose answers are any text
offers radio buttons instead: "Keep every answer" (at first); "Includes",
which keeps the answers that include the text typed in a field under it,
case and all, as `str::contains` and JavaScript's `includes` do; "Matches
regex", which keeps those a regex (the `regex` crate's syntax) matches
anywhere, and says under its field why the pattern isn't one while it
isn't; and "LLM as a judge", with a textarea for the criteria the LLM
judges the answers against. Picking one focuses its field, and each keeps
its text while another is picked. One whose answers are a range's whole numbers
offers a range slider from its From to its To, whose two ends, there at
first, pick the numbers kept, which "Keep answers from 4 to 8" over it
says. Numbers with no lower or upper bound, or a type the select doesn't
offer, say every answer is kept. What is set is the row's, kept while the
AI Classifier or the analysis is gone, copied with the row, and in the
JSON as the row's `"keep"` (`"answers"`; one of `"includes"`, `"regex"`
and `"judge"`; or `"from"` and `"to"`). Once the row no longer runs the analysis, the AI
filter analysis and AI filter settings pages say it was removed. Until a
data source feeds the row through an AI Classifier, the AI filter analysis
page says what is missing instead, a line each: a data source to
turn on, an AI Classifier row to add above the row, and any row between
that passes no records on (an AI Classifier with no prompt, an AI analysis
row running nothing, or an inserted row with no type), by name. Records
flow as the 🔬 page counts them, and with sets of tabs, any way through
them that feeds the row will do. Once it is fed, it lists the records the analysis
judged (`crates/project/src/reviews/`), after the web app's reviews page for those the
LLM assessed (`/projects/:id/reviews-llm`), cut down, on mock data for now:
100 articles on antibiotic stewardship, the sample prompts' topic, in the
shape of the server's `/api/articles/reviews` rows. Under the page's header,
the filters, unboxed: the title search (enter or Search; every word in the
title) and a calendar button. The calendar button opens a calendar under it: a day picks the
first upload day and the next the last, which applies them and closes it;
the button then shows them, and "Clear Dates" in the calendar forgets them.
Then how many show of how many, and a bar with
"Add to sub-project" and "Download PDFs for selected" once rows are checked
(they don't act yet), and "Load More", which adds 50, as the web page's
cursor pagination does, until it reads "All Loaded". With every shown row
checked, a note offers every article the filters keep. The table's columns:
a checkbox, whose header is a checkbox that checks every shown row, the title on at most three lines with Covidence's Conflict and
Duplicate badges, the journal and the day it was uploaded. The
title takes the room the other columns leave; in a pane narrower than
them, the table scrolls sideways, and a sideways scroll over it moves it
alone. A change to the filters starts again from the first page, nothing
checked, and a split's clone starts with the page's filters. Arrows run from each data source's box down
to each AI Classifier's, as every classifier screens every source's records (the
server's judge queue cross-joins them), drawn as React Flow's default edges:
a Bézier curve from the middle of the source's bottom to the middle of the
classifier's top, with a filled arrowhead. The boxes are laid out
first and the arrows drawn under them from where they ended up, in the same
frame. To the right of
each level's boxes, a description in a narrow, wrapping column says what the
level is for; boxes and description are centred together across the page. At
each row's right end, a "…" button opens the row's menu: "Add Row Above" and
"Add Row Below" insert a row as the insert buttons do (not above the first
row), and "Row Settings" opens the row's Row Settings page
(`crates/project/src/rows/settings_page.rs`), or shows it where it is open: "Row Settings: <name>",
with the row's name to change under "Row Name" and, on every row but the data
sources', a select of its type, AI Classifier or AI analysis, which makes it one.
A new row's
two add boxes, "Add AI Classifier" and "Add AI analysis", do that too: a
click makes the row that type and shows its Row Settings page, the type
picked. An AI Classifier
row's page then shows what its AI Classifier page does: the new prompt to write,
with "Add Prompt", and the saved prompts with their switches; an AI
analysis row's, what its AI analysis page does. Each AI Classifier row
includes its own prompts, from the project's, and the arrows run from the data
sources to the AI Classifier row just under them. Last in the menu, on every row
but the data sources', "Remove Row" removes the row, unless it is the only one
under the data sources'. Every row is named when it is made: its number
in the order the rows were made (the first inserted row is 4), a vitamin and a
university picked at random from the lists in `crates/project/src/rows/names/` (the 13
essential vitamins by their chemical names, and 50 universities, mostly known
for medicine), such as "4 Ascorbic Karolinska". The name shows, after a muted
"Row Name:", while the pointer is over the row's "…" button or its menu is
open, in the row's top left corner, level with the top of its boxes. Under it
come the records the row received and forwarded ("Total records received:",
"Total records forwarded:"; the last row only receives, and the data sources'
row shows what they hold in all, "Total records:"), faked for now: each data source's box sends 100 000, an AI Classifier
row forwards one in 1 000 and an AI analysis row all it receives. Where a line
would run under the boxes, its label goes first, then its value is cut short
with an ellipsis. Once there is something to run, a play button in the page's
top left corner runs the tree (its state only, for now), and a pause button
pauses it. While it runs, the arrows are dashed and the dashes flow towards the
arrowheads, as React Flow's animated edges do (still, with reduced motion). Any change to the layout pauses it, wherever it is made, and only
the play button starts it again; with nothing to run, or while a JSON page
holds text that doesn't apply, it is a disabled stop sign. Once the play
button has first been clicked, the page shows the project's revision right of
it, or of its place, and never hides it again: "Revision: 3 1f0c7a2", its
number in One Dark's blue, its hash in its yellow. The first click makes revision 1, of the layout it runs; from then on
each click that runs a layout other than the revision's moves the number one
up and picks a new hash at random, and changes in between make none. A darker
band marks a new row
only: it shows on a row inserted while editing rows, and fades away, easing in
and out, once editing is turned off; a row inserted from a "…" menu fades at
once. While the pointer is over a "…" button or its menu is open, the row has
the same band. Arrows run from one row to the next only, so a row inserted
between the data sources and the AI Classifiers leaves none. The levels are
local state, not yet from the API. Screen readers call the tab "Tree".

The rows can be grouped into tabbed alternatives (`crates/project/src/groups/`), each tab
holding rows of its own. The rows are a tree: a sequence holds rows and sets
of groups, and each group of a set, a tab, holds a sequence of its own, so
sets nest. The top is the default group, "Group 1". A row's "…" menu, after
"Row Settings", groups rows of the sequence that holds it: "Group Row" the
row alone, and "Group From Here Down" the row and those after it in its
sequence, never the rows above it. If that is all the sequence holds, its
group gets another tab, a copy of itself, after it: on the first row,
"Group From Here Down" puts every row in a set with tabs Group 1 and Group
2. Otherwise the rows go into a new set in their place, its first tab
holding them and its second a copy: "Group Row" on the first of several
rows makes a set around it alone, with tabs Group 2 and Group 3, each with a
data sources row, and no set around the rest. From here down, a row alone
in its tab takes the tab's set with it, every tab of it, and on out while
that set is all its own tab holds: on the first row, alone in its tab,
"Group From Here Down" copies the whole tree, every set in it, and puts it
in a set with tabs Group 1 and the copy. Where that leaves the last of
several items, as on the page's last row or the last row of a tab of
several, nothing is under it to group, and "Group From Here Down" is
disabled, as "Remove Row" is where the row can't go, the keys passing over
it; it stays on a tab's top row, where it gives the set a tab. A copy is
deep and its own: new
rows, named as new rows are, with their kinds, data sources and prompts,
and new groups. New groups are "Group 2", "Group 3" and so on, a number
never used twice, and the page shows the copy, and in it the copies of the
tabs it showed. Every way through the tabs
starts with a data sources row, has no other, and has a row after it; edits
that would break that are refused. A row added next to another goes in its
sequence, as does one from an insert button, under the row above. On a row
that starts a tab, the "…" menu's first item, "Add Row Above Outside the
Group", adds one above the tab's set instead, in the sequence that holds
it, disabled on a data sources row as "Add Row Above" is; on a row that
ends a tab, "Add Row Below Outside the Group", after "Add Row Below", adds
one under the set. Under the top set's tabs, the set and the new row go into
a new group, the top's only one, so the row shows under every tab. Every
row but the data sources' has a handle, and a dragged row goes a step at a
time: past another row's middle, next to it, in its sequence; past a set's
top edge from above or bottom edge from below, into its tab shown; past its
own group's edge, out of it, next to the set, even with no row beyond. It
never leaves a tab empty, so a row alone in its tab stays. Removing a tab's last row
removes the tab, and a set left with one tab gives way to that tab's rows.

The 🔬 page shows one tab of each set at a time, its first until another is
picked, then the one picked last, and its rows are those of the tabs shown;
arrows run between them, across the sets' edges. Which tabs show is the
page's own, as whether it shows the JSON is, and a split's clone starts with
them. Each set has a
rounded border around its shown tab's rows, in that group's colour (One
Dark's accents by the group's number, then hues a golden angle apart), inset
from the page's sides and further for each set that holds it, so that it
stretches with the page. Its tabs stand along its top edge: the one shown
in its colour, joining the border, the others tinted with theirs, and a
click on one shows its rows. As on a pane's tabs, a close button (×) shows
on a tab while the pointer is over it, in room the tab keeps after its name
so that the name stays put; screen readers call it "Remove <name>", as
"Remove Group 3". A click on it removes the group, as "Remove Group" on its
Group Settings page does, without showing it first, and a set left with one
tab gives way to its rows. A page that showed the group removed shows the
tab of its set it showed last, or else the one left of it, or right: Zed's
`activate_on_close: history`, as a pane picks its next tab. The tabs of sets
that start on the same row go
side by side, each a step down on its own border. While editing rows, the
edges in a gap move apart to make room for an insert button on each side
of every edge, under the last row too: the first adds a row under the row
above, in its sequence, and the others outside each set that ends on it,
from the innermost out, then inside each that starts on the row below,
from the outermost in. A new row's band and a
highlighted row's span the page, under the borders. With one group there
are no tabs or borders, and the page is as it was. The menu then also has
"Group Settings", which shows the Group Settings page
(`crates/project/src/groups/settings_page.rs`) of the group whose tab the row is on, Group 1 for
a row in no set: "Group Settings: <name>", with the group's name to change
under "Group Name" and its rows, and while its set has another tab, a "Remove Group" button top
right, after which the page says "Group Settings: removed". The groups
belong to the layout: a split's clone shows the same ones, and a change to
them pauses the run.

Left of the button that edits the rows, a `{}` button ("Show JSON") switches
the 🔬 page from the rows to the tree's layout as JSON (`crates/project/src/layout/`),
in a code editor under the page's buttons, and back again when pressed again;
the button that edits the rows also shows them again. No tab opens: each 🔬
page shows the rows or the JSON on its own, and a split's clone shows what its
page did. The JSON lists the rows from the top, each with its id, name and
kind (`data_sources`, `ai_classifier`, `ai_analysis`, or `null` for a new row),
with the routes of the data sources that are on, the ids of the prompts
each AI Classifier row includes and the analysis each AI analysis row runs
(`"analysis": "ai_filter"`, or `null`). A set of groups is an item among the rows, in its
place, `{"groups": [{"id": 2, "name": "Group 2", "rows": [...]}, ...]}`,
each group with its own `"rows"`. The top level is Group 1's `"rows"`, or
once Group 1 is in a set of tabs, or named otherwise, that set's
`"groups"`, Group 1 first; so JSON without sets is as it was before there
were groups. A set needs two or more groups, a group rows, the ids their
own, and every way through the tabs its data sources row first and alone,
or the JSON doesn't fit the schema. A change to the rows writes it anew on every page that
shows it, keeping each cursor on its text. Editing the JSON edits the rows:
each edit that leaves a layout applies at once, and the text stays as typed;
one that doesn't, JSON that doesn't parse or doesn't fit the schema, changes
nothing, and the editor says why under the text, until no page shows the JSON
any more, when it is written anew from the rows. Routes and ids that aren't
the project's are left out of the layout, for now. There is nothing to save.

### Projects

A project is the 🔬 tab's layout kept in a JSON file: the text the `{}`
view shows (`crates/project/src/file/`). File > Create New Project… asks
where in the save dialog, suggesting "Untitled Project.json" in the
directory of the project opened last, or else Documents, writes the layout
a fresh 🔬 tab starts with there, and opens it. File > Open Project… asks
for one file and opens it, unless its text isn't a layout: then an alert
says why, the JSON's syntax error or the part of the schema it breaks, and
nothing opens. Both work with no window open, and neither has a key.

Each project opens in a window of its own (`crates/forska/src/window.rs`),
built as the launch window is: the app's title bar, the agent panel in the
open dock, and the 🔬 tab pinned first, active and focused, its rows,
groups, data sources, prompts, analyses and what the AI filters keep the
file's. The title bar shows the file's name. A project already open isn't
opened again: its window comes to the front, as Zed's does for a folder.

Nothing is saved by hand: each change to the layout, on the 🔬 page, a
level's or a row's page or in the JSON, writes the file again by itself, on
a background thread, at most every half second while changes keep coming,
so that typing in the JSON doesn't write at each keystroke. Nothing is
written while the JSON holds text that doesn't parse; as the window closes
or the app quits, the file gets the layout the rows hold. A write goes to a
temporary file renamed over the project file, and one that fails is tried
again after 1, 2, 4… seconds, up to a minute apart. Routes and prompt ids
that aren't the project's are left out, as the JSON leaves them out.

A project window keeps its panes and tabs in a session of its own, named
for its file, beside the launch window's: opened again, the project comes
back with them. The project windows open at quit open again on the next
launch, each as it was; one whose file is gone, or no longer a layout,
stays closed.

### The editor

An editor tab (`crates/editor/`) is gpui-component's code editor in Zed's
default settings: Lilex (Zed's `.ZedMono`) at 15px with the `comfortable`
line height, line numbers, the cursor's line highlighted, One Dark's editor
and syntax colors, tab size 4, auto-indent and undo. Zed's soft wrap is off
except for Markdown and plain text, which wrap at the editor's width. Find
is gpui-component's find bar. Tree-sitter highlights Markdown, JSON, TOML
and YAML by file extension; other files are plain text.

- A `Buffer` holds the text and the file; an `Editor` shows a buffer. A
  split (or an option-drag) opens a second editor on the same buffer, as in
  Zed: edits show in both, and each keeps its own cursor and scroll
  position. Opening a file that is already open reuses its buffer, and in
  the same pane activates its tab.
- The tab is titled by the file name. An untitled buffer is titled by its
  first line, or "untitled" while empty, as in Zed. Tabs with the same file
  name show their directory, and the tooltip shows the full path.
- Nothing is saved by hand, and nothing is ever unsaved (see "Saving"):
  there is no Save or Save As, no dot for unsaved changes and no prompt on
  closing a tab, the window or the app. The file is written as it is,
  without Zed's on-save trailing-whitespace and final-newline edits, which
  would change the text under the cursor while typing. CRLF files keep
  their line endings.
- The tab's start slot, where Zed shows its dot, shows one only when the
  editor needs the user: in Zed's error red while the file can't be
  written (a click tries again at once), or in Zed's warning yellow, its
  conflict dot, when the file changed on disk under edits not yet written
  to it. Its tooltip says which.
- File > Move To… (macOS's; no key) asks where in the save dialog and
  moves the file there, or gives an untitled buffer its first file. It
  isn't a save: the buffer was saved all along.

The keys are Zed's defaults for each platform (`default-macos.json`,
`default-linux.json`, `default-windows.json`):

| macOS | Linux and Windows | Action |
| --- | --- | --- |
| `⌘Q` | `Ctrl+Q` | Quit |
| `⌘=` or `⌘+` / `⌘-` / `⌘0` | `Ctrl+=` or `Ctrl++` (Windows `Ctrl+Shift+=`) / `Ctrl+-` / `Ctrl+0` | Zoom in / out / reset |
| `⌘B` | `Ctrl+B` | Toggle the left dock |
| `⌘N` in the agent panel | `Ctrl+N` in the agent panel | New thread |
| `↩` / `⇧↩` in the agent panel's composer | `Enter` / `Shift+Enter` | Send / new line |
| `Esc` in the agent panel's composer | `Esc` | Stop the answer |
| `⌘N` | `Ctrl+N` | New untitled editor |
| `⌘O` | `Ctrl+O` | Open files |
| `⇧⌘W` | `Ctrl+Shift+W`; Windows also `Alt+F4` | Close the window |
| `⌘W` | `Ctrl+W` (`Ctrl+F4`) | Close the tab |
| `⌥⌘T` | `Ctrl+Alt+T`; Windows `Ctrl+Alt+Shift+T` | Close the other tabs |
| `⌘K E` / `⌘K T` | `Ctrl+K E` / `Ctrl+K T` | Close the tabs to the left / right |
| `⌘K W` | `Ctrl+K W` | Close all tabs |
| `⌘K ⌘W` | `Ctrl+K Ctrl+W` | Close all tabs and split panes |
| `⌃⌥⌘W` | `Ctrl+Alt+Shift+W` | Close the other panes and inactive tabs |
| `⇧⌘T` | `Ctrl+Shift+T` | Reopen the last tab closed in the active pane |
| `⌘K ⇧↩` | `Ctrl+K Shift+Enter` | Pin or unpin the active tab |
| `⌘{` / `⌘}` (`⌥⌘←` / `⌥⌘→`) | `Ctrl+PgUp` / `Ctrl+PgDn` (`Ctrl+Shift+Tab` / `Ctrl+Tab`) | Previous / next tab |
| `⌃1`…`⌃9`, `⌃0` | `Alt+1`…`Alt+9`, `Alt+0` | Go to tab 1–9, last tab |
| `⌃⇧PgUp` / `⌃⇧PgDn` | `Ctrl+Shift+PgUp` / `Ctrl+Shift+PgDn` | Move the tab left / right |
| `⌘K ←` `→` `↑` `↓` (`⌘\` in an editor) | `Ctrl+K Left` … (`Ctrl+\` in an editor) | Split left / right / up / down |
| `⌘K ⌘←` `→` `↑` `↓` | `Ctrl+K Ctrl+Left` … | Focus the pane in that direction |
| `⌘K ⇧←` `→` `↑` `↓` | `Ctrl+K Shift+Left` … | Swap with the pane in that direction |
| `⌘1`…`⌘9` | `Alt+1`…`Alt+9` outside a pane (the dock) | Focus pane 1–9 |
| `⌃⌥W` | `Ctrl+Alt+W` | Close the focused dock |

Zed binds `Ctrl+Tab` to its tab switcher, which the shell doesn't have, so
here it steps through tabs. Menus show each action's binding from the
keymap in use.

Zoom is Zed's: `⌘+` or `⌘=` zooms in, `⌘-` out and `⌘0` back, as do View's
Zoom In, Zoom Out and Reset Zoom, a pixel of Zed's buffer font size a step,
between 6 and 100 pixels, for the session only (Zed's `persist: false`;
nothing is saved yet). Every page zooms together, as every editor does in
Zed: an editor's text is the buffer font size, and the other pages, the 🔬
page with its arrows and borders included, are drawn at a rem size zoomed
as much (`crates/ui/src/zoom.rs`), as are the menus, selects and popovers opened from
them. The title bar, tab bars and dock stay as they are. The agent panel
zooms on its own, as Zed's does: with the focus in it, the keys change its
UI and buffer font sizes, from 16 and 12 pixels, and leave the pages alone.
Reset All Zoom, in View, puts everything back.

On macOS the menu bar follows Zed's: forska.ai, whose Settings submenu
holds Open Settings (`⌘,`; `Ctrl+,` elsewhere) and Open Project Settings,
each opening its page or showing the open one; File, with Create New
Project… and Open Project… (see "Projects"), then New File, Open…, Move
To… and Close Window, and no Save or Save As; and View, which
starts as Zed's does with Zoom In (`⌘+`), Zoom Out (`⌘-`), Reset Zoom
(`⌘0`) and Reset All Zoom, and for now then holds only Toggle Left Dock
(`⌘B`). The menu bar shows an action's first binding, where the app's own
menus show the last, so `⌘+` is bound before `⌘=`; Zed binds `⌘=` first,
and its Zoom In reads `⌘=`. `forska::app_menus()` builds it.

The Settings page (`crates/settings/`) lists the providers as the web app's
`/providers` page does: each with its kind, a switch to turn it on or off,
its details (base URL, auth, the prompts in progress limit, secret, worker
URLs, last check and, for SGLang and vLLM, the worker mode) and its Open,
Test, Sync Models and Remove buttons, under a Providers heading with "Add
Provider" on its right. The Project Settings page has three sections, AI
suggestions, Default AI Classifier model and Default AI analysis model,
each "Using model:" and a select of the models, in the order of the web app's project creation page. Both are local copies of the server's
`/api/provider-connections` and `/api/models`; what is picked outlives the
pages, and the buttons don't act yet.

In the editor, Zed's editing keys apply per platform where gpui-component's
editor has the action: undo and redo (`⌘Z`, `⇧⌘Z`; `Ctrl+Z`, `Ctrl+Y` and
`Ctrl+Shift+Z`), cut, copy, paste and select all, moving and selecting by
word, line and document, deleting by word and line, indenting (`⌘]`,
`⌘[`), and find (`⌘F`; `Ctrl+F`, and `Ctrl+H` to replace). macOS also has
Zed's Emacs keys (`⌃A`, `⌃E`, `⌃F`, `⌃B`, `⌃N`, `⌃P`, `⌃D`, `⌃H`).

The title bar is drawn by the app, as in Zed. On macOS it holds the traffic
lights. On Windows it draws minimize, maximize and close buttons that the
system hit-tests, so snapping and double-click to maximize work. On Linux
the app asks for client-side decorations and draws the buttons in the
desktop's button layout; where the window manager decorates instead (X11
without a compositor, or `FORSKA_WINDOW_DECORATIONS=server`), it leaves
them out.

With the mouse:

- Drag a tab to reorder it, onto another pane's tab bar to move it there,
  or onto an edge of a pane to split. Dropping in the middle of a pane moves
  the tab into it, and `⌥`-dragging clones it.
- Middle-click closes a tab (not a pinned one), and right-click opens the
  close, pin and split menu.
- Double-click the empty part of a tab bar for a new tab.
- Drag the dividers or the dock's edge to resize. Double-click them to reset.
  As in Zed, a divider dragged into a pane at its minimum size pushes on,
  shrinking the panes beyond it.

Tabs, tab lists, panes, dividers, the dock, its resize handle, the tab bar
buttons and the agent panel's parts have accessibility roles and labels,
which the end-to-end tests read.
`--features screenshot` runs a script of keystrokes and clicks against the real
window (see "Screenshots" below).

### Saving

Content is only ever saved automatically, as Linear and the web app save
it: the app has no Save, no save options and no save prompts. What is
typed survives a crash or a power cut in the middle of typing, losing at
most the last 150 ms or so.

- The app's one database, `forska.db` (`crates/db/`), is SQLite in WAL
  mode with `synchronous=FULL`, `fullfsync` and `checkpoint_fullfsync`
  (a plain fsync on macOS leaves data in the drive's cache), in
  `~/Library/Application Support/forska.ai` on macOS, `$XDG_DATA_HOME/forska.ai`
  (`~/.local/share/forska.ai`) on Linux and `%APPDATA%\forska.ai` on Windows;
  `FORSKA_DATA_DIR` names another directory. One background thread does
  every write, and commits what is queued at most every 150 ms while writes
  keep coming, and at once after a quiet spell: a throttle, not a wait for
  a pause.
- Each document, a file's text or an untitled buffer's, has an id that
  stays across launches, and its journal is a snapshot and the edits made
  since, each as the byte range of the version before and what replaces it
  (`documents` and `operations`), not copies of the whole text. The same
  rows can later go to the server as a sync's outbox. Changes to the
  server's data, such as a prompt's edits or a prompt added, go to the `outbox` table in the
  same commits: one pending change per thing, applied over the server's
  data on launch, until the API takes them.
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
- A project file is written as its layout changes (see "Projects"), and
  each window keeps its own session: the launch window's, and each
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
  days where it doesn't. The project windows open at quit open again.

### Tests

The shell is tested in three tiers:

1. **Behaviour** (`crates/forska/tests/workspace/` and `splits.rs`,
   `crates/editor/tests/editor.rs` and `crates/agent/tests/agent.rs`). GPUI
   tests drive a headless window with pointer and key events and check the result
   against Zed's behaviour: reordering, splitting on each edge, nesting,
   closing, history, reopening, the dock and where focus goes, resizing and
   scrolling, pinning, and the 🔬 tab's permanence, its add boxes, the
   data sources' and included prompts' boxes and their stacks, the arrows
   between them, row editing's controls, inserting, removing and
   dragging rows, scrolling, the play button, the descriptions a narrow page hides, the rows' actions
   buttons, the row they highlight, the rows their menus add, new rows'
   bands fading, the rows' names, shown in their top left corners while
   their "…" buttons are hovered, and the Row Settings page that renames them
   and picks their type, the revision, shown once the tree has first run,
   that moves on only when a new layout is played, the pause each change to
   the layout makes, the JSON that the `{}` button shows in the rows' place,
   which follows the rows across a split and whose edits apply, or with JSON
   that isn't a layout, change nothing and leave nothing to run, each AI Classifier row's own
   prompts, the sets of tabs the rows' menus make, around one row, from a
   row down or adding a tab, their copies, which keep what was set and are
   their own, each data sources row's sources, the tabs that switch the
   rows shown, their borders and stacked tabs, the rows' bands across them,
   adding, dragging and removing rows in their sequences, the tabs and sets
   that go with their last rows, their Group Settings pages that rename and
   remove them, and the JSON that mirrors the tree, and
   the AI Classifier page's prompts, and the AI analysis page's analyses,
   one to a row, whose box's eye, cog wheel and "…" menu show the Filter
   analysis and AI analysis pages or take the analysis out, and the Filter
   analysis page's articles, shown once a data source feeds the row
   through an AI Classifier, and before that what it lacks: the first
   page, "Load More", the calendar's upload days, the title search,
   selecting rows, the
   table scrolling sideways, and a split keeping the filters; and in
   the editor,
   typing, the file written a second after typing stops and at once on a
   tab switch, focus loss, closing a tab or the window, never a prompt, no
   Save, a failed write's dot and its retries, a file changed underneath
   with each answer to the conflict prompt, the journal keeping up with
   typing that never pauses, and what a relaunch after a power cut brings
   back (untitled buffers in their panes, files the journal is ahead of,
   both versions of a file changed meanwhile, a closed untitled tab for
   `⇧⌘T`), Move To…, split views of one buffer, opening files and the
   Linux and Windows keys; Create New Project… and Open Project… from the
   File menu, with the dialogs' answers simulated: the file a new project
   writes, the window each opens on its 🔬 tab and the file's layout, a
   project already open coming to the front, a file that isn't a layout
   refused with an alert, the file written again as the rows change and as
   the window closes, and each project window's own session, kept apart
   from the launch window's, coming back with the project and on the next
   launch; the prompt page's edits applying without `⌘S`,
   reaching the outbox and coming back on the next launch, as does a
   prompt "Add Prompt" adds; the database's
   commits while writes keep coming, what survives killing the process
   mid-typing, the journal's compaction and the outbox (`crates/db/tests/`);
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
   opens (`crates/ui/tests/`), the mock reviews and their filters, what an
   analysis row lacks to be fed, project files (a new one reading back, a
   file's layout applying in full, changes written back at most every half
   second and never while the JSON doesn't parse, and files that aren't
   layouts refused), and the File menu's items and the shortcuts the macOS
   menu bar shows beside View's items.
   They run on every platform. The workspace harness draws every view
   again after each event; what shows as a page opens is checked with
   `platform_click`, which draws only the frames the platform would, so a
   view that changes as it is drawn and asks for no other frame shows as
   it would in the app.
2. **Snapshots** (`crates/forska/tests/screenshots/`). Eighty states
   (default, panel hidden, hover, splits, menus, drags; an editor, one with
   a line typed and written, one whose file can't be written, and one whose
   file changed on disk; the 🔬 tab, a pinned tab and the menu's
   "Pin Tab"; a drag over an editor and three split editors; the 🔬 page's
   add box hovered, the Data Source page with sources on, and their boxes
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
   Source page's "Add Data Source" menu; a 🔬 page showing the JSON
   beside one showing the rows, as it opens and with JSON that doesn't apply;
   the agent panel's empty thread, and a conversation with Markdown answers;
   and "Group Row" and "Group From Here Down" on the first row and on the
   second, a third tab, sets nested in a tab with their tabs stacked, tabs
   switched after a copy was edited, the last row's "…" menu with "Add Row
   Below Outside the Group" and "Group From
   Here Down" disabled, editing rows with a
   row inserted, a group's Group Settings page, the JSON beside them,
   "Group From Here Down" on a data sources row alone in its tab, copying
   the whole tree; the agent panel's empty thread at its narrowest, its
   placeholder wrapped; a group's tab under the pointer with its close
   button; zoomed in three steps, the 🔬 page with its arrows, the
   agent panel answering with a table, and an editor; and the AI analysis
   page, as it opens and with the AI filter on, the AI filter's box with its
   three buttons, its "…" menu, and the AI filter analysis page, as it opens
   and with the dock hidden and its rows scrolled to, saying what it lacks
   with no source on and no prompt, and with its calendar open on the upload
   days picked; an AI Classifier's page with Range picked, and with
   Custom text picked; and the AI filter settings page, as it opens, with
   groups, with answers picked to keep, a range slider and an LLM
   judging any text, and with a regex that isn't one) are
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

(`project` needs `editor`, whose code editor shows the 🔬 page's JSON, but
not `settings`.)

- `db`: the app's SQLite database and its single background writer: the
  document journal, the session and the mutation outbox (see "Saving").
  It depends on no other crate of the app.
- `ui`: the look every crate shares: One Dark's colours and the fonts
  (`theme`), the icons, zoom, `list_page`, the page chrome of the
  settings and project pages, `select`, which draws every select as a
  button: a lighter fill than the inputs', a hand under the pointer and
  chevrons up and down, as Zed's and macOS's pop-up buttons, so it doesn't
  read as a field to type in, and `textarea`, which every textarea that
  grows with its text is drawn through. It holds the fonts in `assets/fonts/`.
- `workspace`: the Zed-style shell: the workspace, panes, the split tree,
  the dock, tabs, the window controls and the placeholder item and panel,
  and the session that brings them back, one for each window.
  `actions.rs` holds every action and the keymap, as Zed's `zed_actions`
  and default keymaps do.
- `editor`: `Buffer`, which journals its edits and writes its file, and
  `Editor`.
- `settings`: the providers, the models and Project Settings, kept in a
  store (`lib.rs`), and their pages (`page.rs`), with the sample JSON.
- `project`: the 🔬 project's setup and its pages, a folder per feature.
  The model the pages share is at the top: the rows and their kinds
  (`level.rs`), the setup with its run and revision (`setup.rs`) and the
  record counts (`records.rs`). Each folder holds its model in `mod.rs`
  and its pages beside it: `tree/` (the 🔬 page), `layout/` (its JSON and
  the JSON view), `file/` (the project files that JSON is kept in, and the
  🔬 tab built from one), `groups/`, `rows/`, `data_sources/`,
  `ai_classifiers/`, `analyses/` and `reviews/`.
- `agent`: the agent panel, its snapshot of the app, its backend trait and
  the Claude Code backend.
- `forska`: the app: `lib.rs` runs each crate's `init` in order,
  `menus.rs` builds the menu bar, `window.rs` builds the windows, the
  launch window and the project windows, `projects.rs` handles Create New
  Project… and Open Project… and keeps track of the project windows, and
  `main.rs` sets the app up and opens the windows. Its `tests/` hold the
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

## Production builds

Production bundles use the `dist` profile (`release` plus fat LTO, one codegen
unit and stripped symbols) and are packaged with
[cargo-packager](https://github.com/crabnebula-dev/cargo-packager). Every crate
with a `[package.metadata.packager]` table is an app: `forska`
ships as "forska.ai" (`ai.forska.app`). The bundle scripts build every app, or only the packages
you name (`script/bundle-mac forska`), and put the results in
`target/packages/`, named after the product and version.

Install the packager once: `cargo install cargo-packager --version 0.11.8 --locked`.

| OS | Command | Result in `target/packages/`, for "forska.ai" 0.1.0 |
| --- | --- | --- |
| macOS, Apple Silicon (11.0+) | `script/bundle-mac` | `forska.ai.app`, `forska.ai-0.1.0-macos-aarch64.dmg` |
| Linux x86_64 (glibc 2.35+) | `script/bundle-linux` | `forska.ai-0.1.0-linux-x86_64.AppImage`, `forska_0.1.0_amd64.deb`, `forska.ai-0.1.0-linux-x86_64.tar.gz` |
| Windows x86_64 | `script/bundle-windows` (Git Bash) | `forska.ai-0.1.0-windows-x86_64-setup.exe` (NSIS), `forska.ai-0.1.0-windows-x86_64.msi` |

- **macOS**: needs only Xcode's command line tools. The app is ad-hoc signed
  unless the signing variables below are set.
- **Linux**: on Linux the script builds on the host after
  `script/install-linux-deps` (apt). On macOS it runs itself in an Ubuntu 22.04
  Docker container (OrbStack or Docker Desktop), as the release workflow does.
  `LINUX_ARCH=arm64 script/bundle-linux` builds natively on Apple Silicon,
  which is much faster than the emulated x86_64 default, for a local check.
  At runtime the app needs X11 or Wayland and a GPU driver (Mesa or a vendor
  driver). It renders with Vulkan and falls back to OpenGL ES through EGL; the
  .deb depends on both loaders, and on Noto Color Emoji
  (`fonts-noto-color-emoji`) for the 🔬 tab's title. cargo-packager can't
  write a Recommends field, so it is a Depends.
- **Windows**: there is no cross-compile from macOS; build on a Windows
  machine or let the release workflow do it. You need the Visual Studio Build
  Tools with the "Desktop development with C++" workload (MSVC and a Windows
  SDK), rustup's default `x86_64-pc-windows-msvc` toolchain, Git for Windows
  and cargo-packager. Then run `script/bundle-windows` in Git Bash.
  cargo-packager downloads NSIS and WiX itself.

To replace the placeholder icon (the forska.ai favicon's navy disc, with an
"F"), run `script/make-icons path/to/logo-1024.png`. It regenerates every
format in `resources/icons/`.

### Releasing

1. Set `version` in `[workspace.package]` in `Cargo.toml`, then commit.
2. Tag and push: `git tag v0.1.0 && git push origin v0.1.0`.
3. The Release workflow (`.github/workflows/release.yml`) builds on macOS,
   Windows and Linux runners and collects every bundle, plus
   `SHA256SUMS.txt`, into a **draft** GitHub Release named "forska.ai v0.1.0".
   Check it on the Releases page, then publish it.

To build all three without releasing, run `gh workflow run release.yml`;
`-f macos=false` (or `windows`, `linux`) skips a platform. The bundles are
attached to the run as artifacts (`macos-aarch64`, `windows-x86_64`,
`linux-x86_64`), and `gh run download <run-id>` fetches them.

### Running unsigned builds

Until signing is set up, the bundles are unsigned (ad-hoc signed on macOS).
Builds made on your own machine run normally; downloaded ones are flagged:

- **macOS**: Gatekeeper blocks a downloaded app ("Apple could not verify…").
  Open it once, then choose System Settings → Privacy & Security → Open
  Anyway. Or remove the quarantine flag:
  `xattr -dr com.apple.quarantine /Applications/forska.ai.app`.
- **Windows**: SmartScreen shows "Windows protected your PC". Choose More
  info → Run anyway. The installer is per-user and needs no admin rights.
- **Linux**: nothing is signed or checked. Use `chmod +x
  forska.ai-0.1.0-linux-x86_64.AppImage` and run it, or `sudo apt install
  ./forska_0.1.0_amd64.deb`, or `tar -xzf forska.ai-0.1.0-linux-x86_64.tar.gz
  -C ~/.local --strip-components=1`.

### Signing

Signing turns on when its secrets exist (Settings → Secrets and variables →
Actions). Without them the release workflow skips signing and still succeeds.
The scripts read the same names from the environment for local signed builds.

macOS needs the Apple Developer Program ($99/year). Create a "Developer ID
Application" certificate in it.

| Secret | Value |
| --- | --- |
| `APPLE_SIGNING_IDENTITY` | `Developer ID Application: <Name> (<TEAMID>)` |
| `APPLE_CERTIFICATE` | The certificate and its private key exported as .p12, base64 (`base64 -i cert.p12`) |
| `APPLE_CERTIFICATE_PASSWORD` | The .p12 export password |
| `APPLE_API_KEY`, `APPLE_API_ISSUER`, `APPLE_API_KEY_P8` | Notarization with an App Store Connect API key: key ID, issuer ID and the `.p8` file's contents. Locally, use `APPLE_API_KEY_PATH` (the path to the .p8) instead of `_P8`. |
| `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID` | Or notarization with an Apple ID: the Apple ID, an app-specific password and the team ID |

With an identity, the app is signed with the hardened runtime and a secure
timestamp, and so is the .dmg. With notarization credentials too, the .dmg is
notarized and the ticket is stapled. Locally, an identity in the login
keychain is enough; leave `APPLE_CERTIFICATE` unset.

Windows needs one of these:

| Secret | Value |
| --- | --- |
| `AZURE_TENANT_ID`, `AZURE_CLIENT_ID`, `AZURE_CLIENT_SECRET` | [Azure Artifact Signing](https://learn.microsoft.com/azure/artifact-signing/) (formerly Trusted Signing, about $10/month): an app registration that has the "Artifact Signing Certificate Profile Signer" role |
| `AZURE_SIGNING_ENDPOINT`, `AZURE_SIGNING_ACCOUNT`, `AZURE_CERTIFICATE_PROFILE` | The account's regional endpoint (e.g. `https://weu.codesigning.azure.net/`), the account name and the certificate profile name |
| `WINDOWS_CERTIFICATE`, `WINDOWS_CERTIFICATE_PASSWORD` | Or a code-signing certificate as a base64 .pfx and its password, used with `signtool`. New publicly trusted certificates come on hardware tokens or cloud HSMs and can't be exported as .pfx, so Artifact Signing is the simpler route. |

Either way, the executable is signed before it is packaged and the installers
after. Linux bundles are not signed.

### Adding an app

The scripts and both workflows pick up every crate that has a
`[package.metadata.packager]` table. To ship another app:

1. Copy the `[package.metadata.packager]` tables from
   `crates/forska/Cargo.toml`. Change `product-name`, `identifier` and
   `package-name`, and add a `description`.
2. Copy `build = "../../resources/windows/build.rs"` and the
   `[target.'cfg(windows)'.build-dependencies]` entry. They embed the icon
   and version info into the .exe.
3. Add `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]` to
   its `main.rs`, so the Windows build doesn't open a console window.
