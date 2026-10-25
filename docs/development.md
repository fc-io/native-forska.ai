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
row whose page added it, its group opened to show it, writes it to a file
of its own (see "The app folders"), and empties the fields for the next),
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
with nothing to save and no dot on the tab, and write the prompt's file
(see "The app folders"), so every window shows them and a crash
mid-typing loses at most the last half second; the fields stay
as typed (a range's bounds out of order, a repeated answer), and the
prompt's type has them sorted out. A split's clone shows the other
page's edits. A button top right takes the prompt out of the row, keeping
it among the prompts, or puts it back. The
prompts are the app's, one library every window and project shows, kept
in the app folders and first filled from a local copy of the server's
`/api/prompts`; which a row includes is the project's. The AI analysis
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
Classifiers that feed the row, each prompt an AI Classifier row above it
on a way through the tabs that holds it includes (those on other tabs, or
under it, never send it records), by its heading, under the names of the
groups from the outermost in to the one whose tab the row is on ("Group 1
» Group 4"), in the order of the groups and rows; the same path follows
the filter row's name at the top. With only the default group there are
no group names, and with no AI Classifier above the row it says so; the
AI filter analysis page's answer filters are of the same AI Classifiers.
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
TOML as the row's `[[rows.keep]]` tables (`answers`; one of `includes`,
`regex` and `judge`; or `from` and `to`). Once the row no longer runs the analysis, the AI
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
the play button starts it again; with nothing to run, or while a TOML page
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
page's own, as whether it shows the TOML is, and a split's clone starts with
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

Left of the button that edits the rows, a `{}` button ("Show TOML") switches
the 🔬 page from the rows to the tree's layout as TOML (`crates/project/src/layout/`),
in a code editor under the page's buttons, and back again when pressed again;
the button that edits the rows also shows them again. No tab opens: each 🔬
page shows the rows or the TOML on its own, and a split's clone shows what its
page did. The TOML lists the rows from the top, a `[[rows]]` table each, with
its id, name and kind (`data_sources`, `ai_classifier`, `ai_analysis`, or no
`kind` for a new row), the routes of the data sources that are on, the ids of
the prompts each AI Classifier row includes and the analysis each AI analysis
row runs (`analysis = "ai_filter"`, or none). TOML has no null: what is none
is left out. A set of groups is an item among the rows, in its place, a
`[[rows]]` table with `[[rows.groups]]` tables and nothing else, each group
with its id, name and its own `[[rows.groups.rows]]`. The top level is Group
1's `rows`, or once Group 1 is in a set of tabs, or named otherwise, that
set's `[[groups]]`, Group 1 first; so TOML without sets reads as it did
before there were groups. A set needs two or more groups, a group rows, the
ids their own, and every way through the tabs its data sources row first and
alone, or the TOML doesn't fit the schema. A change to the rows writes it
anew on every page that shows it, as `toml` writes it, keeping each cursor on
its text. Editing the TOML edits the rows: each edit that leaves a layout
applies at once, and the text stays as typed; one that doesn't, TOML that
doesn't parse or doesn't fit the schema, changes nothing, and the editor says
why under the text, a mistake in the TOML at its line and column, until no
page shows the TOML any more, when it is written anew from the rows. Routes
and ids the app doesn't know, such as a prompt whose file is gone, stay in the
layout, after the others, and an AI filter's settings for such a prompt as
they are, though no box shows them. There is nothing to save.

### Projects

A project is the 🔬 tab's layout kept in a TOML file: the text the `{}`
view shows (`crates/project/src/file/`), which starts with the project's
`name`. No dialog asks where a project goes: each is kept in the app
folders' `projects/`, in a file named for it, the slug of its name
(`crates/project/src/slug.rs`): lowercase ASCII letters, digits and single
hyphens, the rest transliterated (`deunicode`: "Åsa's Ögon-studie" is
`asas-ogon-studie.toml`), at most 80 characters, "project" when nothing is
left, never a name Windows keeps for a device (`con`, `nul`, `com1` and so
on, which get `-project` after them), and numbered on, `-2`, `-3`…, while
another file has the name in any case. The AI Classifier prompts' files are
named by the same slug of their headings.

File > Create New Project… asks for the project's name in a dialog over
the window in front, titled "New Project"
(`crates/project/src/file/name_dialog.rs`, gpui-component's dialog): its
"Name" field holds "Untitled Project", or "Untitled Project 2" and so on
while a project has that name, selected; Create, or Enter, takes it, and is
off while the name is blank; Cancel, or Escape, closes the dialog and
writes nothing. It writes the layout a fresh 🔬 tab starts with, named, to
the file named for the name, and opens it. File > Open Project… lists
every project in `projects/` in a dialog
(`crates/project/src/file/picker.rs`): each by its name, or a file without
one by its stem, the most recently changed first, under a field that
filters them as it is typed in, by the letters of the name in order. Up
and Down pick one, Enter or a click opens it, or brings its window to the
front, and Escape closes the dialog. A file that isn't a project is listed
with why, greyed out, and doesn't open; with none, the list says so. Both
work with no window open, when the untitled window opens for the dialog,
and have Zed's New File and Open… keys: `⌘N` (`Ctrl+N`), bound in the
workspace so the agent panel keeps it for New Thread, and `⌘O` (`Ctrl+O`).
A project file from before projects were TOML is converted at launch (see
"The app folders").

Each project opens in a window of its own (`crates/forska/src/window.rs`),
built as the launch window is: the app's title bar, the agent panel in the
open dock, and the 🔬 tab pinned first, active and focused, its rows,
groups, data sources, prompts, analyses and what the AI filters keep the
file's. The title bar shows the project's name, or a file without one its
stem. A project already open isn't opened again: its window comes to the
front, as Zed's does for a folder.

The file follows the name. File > Rename Project… (no key), on only in a
project window, asks for a new name in the same dialog, titled "Rename
Project", holding the name; a `name` typed in the TOML view renames the
project too. The title follows at once, and at the file's next write, a
second after changes stop, the project moves to the file named for the new
name: written there, then gone from the old one, the window's session, its
place among the windows kept and what the journal keeps of it, its
`project:<path>` text and its layout, moving with it. A name of the same
slug keeps the file. At launch, before the windows open again, a file in
`projects/` without a `name` is given its stem, written back, and one whose
stem isn't its name's slug, or the slug numbered on, is renamed to the
slug, if no other file has it; a window kept on it opens on the file it
went to. A file the journal holds edits for that it doesn't is left alone.

A project with a file saves itself. Its text, the TOML, is an editor buffer
on its file (`crates/project/src/file/state.rs`), kept as an editor's text
is (see "Saving"): each change, to the layout on the 🔬 page, a level's or a
row's page, or to the TOML as typed, goes to the journal as it is made, and
the file is written a second after changes stop, as the window goes to the
back or closes, and as the app quits. Only a text that is a layout goes to
the file: while the TOML holds text that doesn't parse, the journal keeps
it as typed and the file keeps the last layout. Beside the text, the
journal keeps the layout the rows hold and the project's revision; the run
isn't kept, and starts paused. Each project is kept under its file's path.
Routes and prompt ids the app doesn't know stay in the file, as they stay
in the TOML.

A project opens, from Open Project… or at launch, on its latest state: the
journal's, where it holds changes the file doesn't, written to the file
once it is a layout, or else the file's; text typed that doesn't parse
comes back as typed, the rows holding the last layout. If the file changed
on disk under changes not yet written to it, the file is left alone and
the 🔬 tab shows the editor's conflict dot, which asks which to keep; a
write that fails shows its red dot. During the usual writes the tab shows
no dot. Create New Project… on a file the journal kept a project in
forgets that project.

The launch window, the untitled window, has a project of its own, the
untitled project, which has no file: the journal alone keeps it, and it
comes back as it was left. Its 🔬 tab shows Zed's unsaved dot, in the
accent colour, said to screen readers as "Not saved to a file"; a click on
it is File > Save. Save and Save As… (`⌘S`, `⇧⌘S`) on that tab do the same:
the name dialog, titled "Save Project", holding "Untitled Project" or the
next name free, and its Save button give the untitled project its name and
its first file, named for it in `projects/`. The untitled window then
becomes the project's window: its title is the name, its session and its
place among the windows kept are the file's, it handles Rename Project…,
and the untitled project, with the untitled window's tabs, starts anew the
next time it opens. While the TOML isn't a layout an alert says why, as
the `{}` view does, and nothing is saved. A project with a file
has nothing to save: on its 🔬 tab Save and Save As are greyed out and
their keys do nothing.

A project window keeps its panes and tabs in a session of its own, named
for its file, beside the untitled window's: opened again, the project comes
back with them. The windows open at quit open again on the next launch,
each as it was: the project windows, and the untitled window if it was
open, or if none was, as on the first launch; closed while project windows
stay open, the untitled window doesn't come back. A project whose file is
gone, with nothing of it in the journal, or no longer a layout, stays
closed, and one whose file was a JSON one opens on the `.toml` it was
converted to, with its tabs.

### The app folders

The project files and the AI Classifier prompts are the app's state, kept
as files for agents to read and write and for debugging to reproduce, not
documents the user manages. They are in the app folders
(`crates/project/src/app_folders.rs`), beside the database in the app data
directory (see "Saving"): `~/Library/Application Support/forska.ai` on
macOS, `~/.local/share/forska.ai` on Linux, `%LOCALAPPDATA%\forska.ai` on
Windows, or the directory `FORSKA_DATA_DIR` names, as the end-to-end
tests' app does. Two folders, both made at launch: `projects/`, the
project files (see "Projects"), and `classification_prompts/`, the AI
Classifier prompts, a TOML file each. Save on an untitled editor starts in
Documents.

Builds before kept both in `~/Documents/forska.ai` (the home directory's
`forska.ai` where there is no Documents). At launch, before the prompts
and projects load, and unless `FORSKA_DATA_DIR` is set, each file in them
moves into the folder of the same name in the app folders: renamed, or
across volumes copied, its modification time with it, and removed. None
goes over a file there already: that one stays where it is, the reason
logged. The folders left empty go, Finder's `.DS_Store` aside, and
`~/Documents/forska.ai` too if it is. Each project moved keeps what the
database holds of it under its new file (`crates/forska/src/projects.rs`):
its text in the journal, with what wasn't written yet, its layout and
revision, its window's session and its place among the windows open, so
it opens again as it was.

Both held JSON files before they were TOML. At launch, each `.json` file
in them without a `.toml` of its name is converted to one, once
(`crates/project/src/file/convert.rs`): the `.toml` holds what the JSON
did, a text's `\r\n` line breaks `\n`, and the JSON file goes to the system
Trash (through the file manager on macOS, which asks no permission), or if
it can't, stays, the reason logged. A `.toml` that is there is never
written over, and a JSON file that isn't a project or a prompt stays as it
is.

The prompts are one library for the whole app
(`crates/project/src/ai_classifiers/library/`), a GPUI Global: every window
and every 🔬 tab shows the same prompts, and an edit in one shows in all.
Which prompts each AI Classifier row includes stays the project's, in its
layout. The folder is the prompts' source of truth: they load from it at
launch, and every change is written to it.

- A prompt's file (`crates/project/src/ai_classifiers/prompt_file.rs`)
  is TOML: its format's `version` (1), its `id`, which projects list it
  by, its `heading`, its `group` (`"prompts"` or `"systematic_reviews"`),
  when it was `created`, a day or an RFC 3339 moment, its `text`, and last
  its `[answers]` table. A text with more than one line is a multi-line
  string on lines of its own, as typed: a literal `'''` one, or for a text
  with `'''` or control characters in it, a basic `"""` one with those
  escaped; its line breaks are `\n`, and a `\r\n` read is one. The answers
  are structured, by `kind`: `"yes_no"`, `"yes_no_maybe"`,
  `"yes_no_unsure"`, `"custom"` with its `options`, `"any_text"`,
  `"range"` with `from` and `to`, or `"arktype"` with a `type` the
  "Allowed Answers" select doesn't offer, kept as it is. Only `text` is
  needed; a file written by hand without an `id`, or with another file's,
  gets one, written back.
- A new prompt's file is named by a slug of its heading, as a project's
  is by its name (see "Projects"): `study-design-criteria.toml`, then
  `study-design-criteria-2.toml`. It keeps that name when the heading
  changes.
- On the first launch, while there is no `classification_prompts/`, it is
  made and filled with the sample prompts, with the prompts added and the
  edits made before there were files applied once, those the outbox still
  held: written to a folder beside it, then renamed into place, so a crash
  leaves all of them or none. A folder that is there, even empty, is never
  filled again, and the outbox no longer gets the prompts' changes.
- Edits on a prompt's page and "Add Prompt" write the prompt's file as a
  project file is written: on a background thread, to a temporary file
  renamed over it, at most every half second while typing, and at once as
  the app quits.
- The folder is watched (the `notify` crate): files added, changed or
  removed by other programs show up at once, in every window, and a file
  changed under edits still to be written wins. A file that isn't a prompt,
  TOML that doesn't parse or doesn't fit the format, or a later version, is
  skipped, with the reason logged, and never written to; its prompt is gone
  until it is one again.
- The prompts are listed newest first, as `created` has them, those made
  at the same time by their files' names.
- A project keeps the ids of prompts whose files are gone or not there
  yet, and the routes of data sources the app doesn't have: their boxes
  don't show, and the project file keeps them.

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
- A file saves itself, and is never unsaved (see "Saving"): there is no
  dot for edits not yet written and no prompt on closing a tab, the window
  or the app. The file is written as it is, without Zed's on-save
  trailing-whitespace and final-newline edits, which would change the text
  under the cursor while typing. CRLF files keep their line endings.
- File > Save and Save As… (`⌘S`, `⇧⌘S`) apply only to an untitled
  buffer, and do the same: the save dialog, starting in Documents,
  gives it its first file, and the tab is that file's, saving itself, from
  then on. On an editor with a file they are greyed out and their keys do
  nothing. On the untitled 🔬 tab they save the project (see "Projects").
- The tab's start slot, where Zed shows its dot, shows Zed's unsaved dot,
  in the accent colour, on an untitled buffer ("Not saved to a file"; a
  click is Save), and otherwise one only when the editor needs the user:
  in Zed's error red while the file can't be written (a click tries again
  at once), or in Zed's warning yellow, its conflict dot, when the file
  changed on disk under edits not yet written to it. Its tooltip says
  which.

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
| `⌘N` | `Ctrl+N` | Create a new project (File > Create New Project…) |
| `⌘O` | `Ctrl+O` | Open a project (File > Open Project…) |
| `⌘S` / `⇧⌘S` | `Ctrl+S` / `Ctrl+Shift+S` | Save / Save As, only what has never been saved to a file |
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
Project… (`⌘N`) and Open Project… (`⌘O`), Zed's New File and Open… keys
(see "Projects"), then Save (`⌘S`) and Save As… (`⇧⌘S`), on only while
the active tab of the window in front has never been saved to a file,
Rename Project…, on only in a project window, and Close Window, and no New File or Open…: a new untitled editor comes
from a pane's "+" menu or a double-click on its tab bar, as in Zed; and
View, which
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
  folder"); the first launch with prompt files applies what is left.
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
  project, its layout and revision kept beside it (see "Projects"); a
  prompt's file is written as the prompt changes (see "The app folders");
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
  "Projects"), the first of them opening the files the journal is ahead
  of.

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
   the layout makes, the TOML that the `{}` button shows in the rows' place,
   which follows the rows across a split and whose edits apply, or with TOML
   that isn't a layout, change nothing and leave nothing to run, each AI Classifier row's own
   prompts, the sets of tabs the rows' menus make, around one row, from a
   row down or adding a tab, their copies, which keep what was set and are
   their own, each data sources row's sources, the tabs that switch the
   rows shown, their borders and stacked tabs, the rows' bands across them,
   adding, dragging and removing rows in their sequences, the tabs and sets
   that go with their last rows, their Group Settings pages that rename and
   remove them, and the TOML that mirrors the tree, and
   the AI Classifier page's prompts, and the AI analysis page's analyses,
   one to a row, whose box's eye, cog wheel and "…" menu show the Filter
   analysis and AI analysis pages or take the analysis out, and the Filter
   analysis page's articles, shown once a data source feeds the row
   through an AI Classifier, and before that what it lacks: the first
   page, "Load More", the calendar's upload days, the title search,
   the AI Classifiers' answer filters (a select for each prompt that
   allows a list of answers, its answers toggling in a list that stays
   open, its chips' crosses and the cross that clears it, the selects
   following the prompts, and "Save Configuration" making the answers
   picked those the AI filter keeps, which a page opened anew starts on),
   selecting rows, the
   table scrolling sideways, and a split keeping the filters; and in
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
   second and never while the TOML doesn't parse, files that aren't
   layouts refused, and a project keeping the prompt ids and routes the app
   doesn't know), the app folders (in the data directory, `projects/` made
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
2. **Snapshots** (`crates/forska/tests/screenshots/`). Eighty-one states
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
   Source page's "Add Data Source" menu; a 🔬 page showing the TOML
   beside one showing the rows, as it opens and with TOML that doesn't apply;
   the agent panel's empty thread, and a conversation with Markdown answers;
   and "Group Row" and "Group From Here Down" on the first row and on the
   second, a third tab, sets nested in a tab with their tabs stacked, tabs
   switched after a copy was edited, the last row's "…" menu with "Add Row
   Below Outside the Group" and "Group From
   Here Down" disabled, editing rows with a
   row inserted, a group's Group Settings page, the TOML beside them,
   "Group From Here Down" on a data sources row alone in its tab, copying
   the whole tree; the agent panel's empty thread at its narrowest, its
   placeholder wrapped; a group's tab under the pointer with its close
   button; zoomed in three steps, the 🔬 page with its arrows, the
   agent panel answering with a table, and an editor; and the AI analysis
   page, as it opens and with the AI filter on, the AI filter's box with its
   three buttons, its "…" menu, and the AI filter analysis page, as it opens
   and with the dock hidden and its rows scrolled to, saying what it lacks
   with no source on and no prompt, with its calendar open on the upload
   days picked, and with an answer filter's list open on two answers
   picked beside "Save Configuration"; an AI Classifier's page with Range picked, and with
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

(`project` needs `editor`, whose code editor shows the 🔬 page's TOML, but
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
  and its pages beside it: `tree/` (the 🔬 page), `layout/` (its TOML and
  the TOML view), `file/` (the project files that TOML is kept in, the 🔬
  tab built from one, the `FileWriter` that writes them and the prompt
  files, and `convert.rs`, which converts the JSON files from before they
  were TOML), `groups/`, `rows/`, `data_sources/`, `ai_classifiers/` (with the
  prompt library, `library/`, and its files' format, `prompt_file.rs`),
  `analyses/` and `reviews/`. `app_folders.rs` says where the app folders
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
