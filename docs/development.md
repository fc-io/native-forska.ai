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
The levels are data sources, AI Classifiers and Analysis or transformation. An empty
level shows an add box ("Add Data Source", "Add AI Classifier", "Add AI
analysis"). A click opens the level's page in a tab titled without "Add"
("Data Source", "AI Classifier", "Analysis or transformation"), or shows it if it is
already open, in the active pane first. The Data Source page lists the data
sources added to its row, as the web app's project creation page groups them
("Life Sciences Databases": Europe PMC preprints, Europe PMC PubMed Mirror and
OpenAlex; file imports and others), a group's heading shown only while it
holds a source added, in the list's order, under a header with an "Add
Data Source" button top right and no count. With none added, it says "No
data sources yet. Add one with Add Data Source." under the header instead.
Each source listed shows on hover a round remove × at its right, as the 🔬
tree's boxes do (read out as "Remove" and its name); there are no switches,
as a source added is on. The × takes it off the row, and its box off the 🔬
tree, as the box's own remove button does, without opening its form. A
source with a date range is a button itself (read out as "Edit dates of" and
its name), highlighted on hover, whose click opens its date range form. Which are added is kept by the 🔬 tab for each data
sources row, so it outlives the page, and each row's page adds and removes
its own. A Life Sciences Database shows under its name the records it imports
for the row, its date range: "2026-01-01 to today" until the row sets its
own. That is the project's only date range: the web app's project creation
asks for a project timeline as well, which the app leaves out. Hovering the
button opens its menu, its sections parted
by separators: "New…"; the Europe PMC sources and OpenAlex, checked while
added, whose entries open the source's date range form above the page's list
(the empty line stepping aside while it adds a source), in a bordered box:
"Add records from" and the source's
name, then "Date From" and "Date To", each a date picker writing
YYYY-MM-DD (the calendar the reviews page uses), and "Keep adding new
records", checked for a range that runs up to today and leaving "Date To"
out, with a muted line under it: "Forska checks this source regularly and
adds new records as they're published, with no end date." "Add Data Source"
adds the source to the list with the range, unless "Date From" is empty, "Date
To" is empty and "Keep adding new records" is unchecked, or the range ends before it
starts, which the form says in red; "Cancel" changes nothing. A click on an added
source's row, or its entry in the menu, which never adds a source
twice, opens the form again, titled "Records from" and its name, to "Save" a
new range; removing the source closes it. A
source removed keeps its range for when it is added again; the
TOML has the ranges of the sources added that have one set, as the data
sources row's `[[rows.date_ranges]]` tables (`route`, `from`, and `to`,
left out while it runs up to today). Then come two patient records ("Patient Records – Heart
Failure Cohort" and "Patient Records – ECGs") with a closed lock at the
entry's right end; the kinds of source to add (Custom Databases,
APIs, Websites, Local Data); and last "Other Forska Projects". Nothing
handles the kinds or the locked sources yet. The
menu stays open while the pointer is over the button or the menu, and
closes a moment after it leaves both; a click on the button, or enter or
space, keeps it open and focuses it for the keys. Once any are added, the data-sources level shows a box for
each, named after it, its date range under its name ("2020-01-01–2024-12-31"), in place of the add box and its description, with a
small plus button on their right that opens the page too, spaced so that
two boxes and the plus line up with the add box and description below. The
boxes and the plus stay on one line: the boxes that don't fit beside the
plus stack under the last one that does, as one outline showing below it,
and that box says "…and 2 additional data sources" (or classifiers) under its
name. A name too long
for its box wraps onto at most three lines and ends in an ellipsis. Hovering a box
shows a remove button over its top right corner, which removes the source
from the row, as the page's remove × does. The list is a local copy of the server's import routes
(`crates/project/src/data_sources/`), not yet fetched. The AI Classifier page offers the
prompts as the same web page does (`crates/project/src/ai_classifiers/`): a new prompt to
write (a heading, the allowed answers, picked in the select a prompt's page
has and starting at Yes, No or Maybe, and the prompt; "Add Prompt", right
of the "New prompt" heading and dimmed while there is no prompt text,
adds it first among the saved prompts, dated today, switched on in the
row whose page added it, its group opened to show it, writes it to a file
of its own (see [The app folders](projects.md#the-app-folders)), and empties the fields for the next),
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
(see [The app folders](projects.md#the-app-folders)), so every window shows them and a crash
mid-typing loses at most the last half second; the fields stay
as typed (a range's bounds out of order, a repeated answer), and the
prompt's type has them sorted out. A split's clone shows the other
page's edits. A button top right takes the prompt out of the row, keeping
it among the prompts, or puts it back. The
prompts are the app's, one library every window and project shows, kept
in the app folders and first filled from a local copy of the server's
`/api/prompts`; which a row includes is the project's. The Analysis or transformation
page (`crates/project/src/analyses/`) lists the analyses a row can run, as the AI
Classifier page lists its prompts, under "Analyses": the Filter,
Deduplicate, Count records and Compare, each with an icon, what it does and a switch. A row runs one at a time, so
switching one on switches off the one it ran, and switching it off leaves
none. The row's analysis shows on the 🔬 page's Analysis or transformation level as a box
named after it, the arrows running into it, with the remove button, and
under its name three square buttons side by side: an eye ("Show Filter
analysis") that opens an "Filter analysis" tab for the row, or shows the
open one, where the analysis's results show (below); a
cog wheel ("Show Filter settings") that opens an "Filter settings"
tab for the row, or shows the open one (`crates/project/src/analyses/settings_page.rs`); and
a "…" button whose menu has "Show Filter analysis", "Show Filter
settings" and "Remove Analysis". The Filter settings page lists the AI
Classifiers that feed the row, each prompt an AI Classifier row above it
on its way through the tabs includes (those on other tabs, or under it,
never send it records), by its heading, in one list from the top: as
branches never merge, the rows above a row are those of one way through
the tabs. The names of the branches around the filter's row, from the
outermost in ("Branch 1 » Branch 4"), follow its name at the top, while
there are branches besides the default. With no AI Classifier above the
row it says so; the Filter analysis page's answer filters are of the
same AI Classifiers, in the same order. The boxes of Count records and
Deduplicate have no buttons: under their names they show counts of the
records the row receives, as the row's info counts them, and clicking one
opens its settings page ("Count records settings"). Count records' box
shows how many there are; Deduplicate's how many are duplicates and how
many remain once they are removed, one record of each study it finds,
which its row passes on (below). Neither keeps answers, so the analysis
page lists the records with no answer filters. Count records' settings
page has nothing to set yet. "Deduplicate settings" picks, under "Find
duplicates by", how it finds them, laid out as the Analysis or
transformation page lists the analyses, but with no count by the heading:
a row for each way with its icon, its name and a switch, one on, each
saying what it does, but not what it would find, which isn't known until
the tree runs. The page doesn't name Covidence. "Identifiers" (the default), records with the
same DOI, else PMID, else title, year and first author, keyed as
forska.ai's Covidence import keys a study (`getCovidenceStudyKey` in the
web app's `covidenceImportService.ts`); "Title and abstract", the same
text but for case and spacing; and "LLM", an agent that judges which are
the same study, looking past markup, capitals, punctuation and the
section headings one abstract has and another lacks. Nothing asks an LLM
yet: the sample's records come with the verdicts Claude gave, once, on
each pair of them that share a DOI or PMID or most of their titles' words
(`script/sample-records judge`). What is
picked is the row's, kept while it runs another analysis, copied with the
row, and in the TOML as its `match_by` (`"content"` or `"llm"`, left out
for the default, `"identifiers"`).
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
`regex` and `judge`; or `from` and `to`). Once the row no longer runs the analysis, its
analysis and settings pages say it was removed.
Human classification rows (`crates/project/src/human_classifiers/`) hold
decisions made by people rather than a model, where AI Classifiers sit:
their page, "Human classification", offers two kinds of box, one to a
row, each with an icon, what it holds and a switch: "Human screening",
the reviewers' decision on each record, and "Conflict resolution", the
decisions that settle where the judges above it disagree, the AI
Classifier rows and human screenings on its way through the tabs. Both
work on the records the row receives through the rows above it, each
article once, as Compare does. The box has the Filter's three buttons
and, under its name, how many of those records have a decision and by
how many reviewers ("68 of 100 decided · 1 reviewer", the reviewers left
out where the box is too narrow for them, as its page's header has the
whole line) or how many of the conflicts among them it settled ("39 of
39 conflicts settled").
Its cog wheel shows its settings page: where its decisions come from,
the sample's or a file's, which the header's "Import Decisions…" or
"Import Resolutions…" asks for in the system's open dialog (a Covidence,
CSV or RIS export) and "Use Sample" goes back from; for a human
screening, its reviewers, the sample's by name or, for a file, how many
(1 to 4); for a conflict resolution, the judges above it to settle, a
check box card each, and who resolved them (a third reviewer, the
reviewers together, a senior reviewer). Its eye shows its page, a table
of the articles the row receives: each reviewer's decision and, with two
reviewers or more, the screening's, "split" where they disagree, or each
judge's it settles, "conflict" or "agree", and the resolution, a dash
where there is none yet (in "Conflict", where fewer than two judges have
decided), the rows in conflict tinted red; until a data
source feeds the row, the page says what is missing, as an analysis page
does. A "Table" / "At random" switch in its header, and the "…" menu's
"Screen at Random" or "Resolve at Random", show the records at random
instead, after the web app's human assessment page: one at a time, drawn
from those with no decision yet, for a screening those no reviewer has
decided, you included, or for a conflict resolution, those its judges
disagree on that have no resolution, neither the row's nor yours, with
the article's title, authors and abstract, and for a conflict resolution
each judge's verdict; "Yes", "No" and "Maybe" ("Yes" and "No" to
resolve) decide it, "Skip" draws another, Y, N, M and S do the same, the
header says how many are left of those there were ("31 left of 32"), and
once none is, the page shows no card but a notice, "All caught up", that
no records are left to screen or resolve, and how many the row has. Your
screening decisions make you a reviewer more, "You", and your
resolutions settle the conflicts the row has none for. The sample's
decisions are the local server's human screening and conflict
resolutions, but for 32 of the 100 sample articles, the same each time,
which are left to screen, with no decision and so no resolution: screen
one into conflict with the AI, and the seeded "Conflict resolutions"
project has it to resolve. A file isn't read yet, and its decisions are
made up, for every record, the same each time. The TOML holds
the box in the row's `[rows.human]` table (see
`crates/project/src/layout/mod.rs`); your decisions are kept in the
local database instead, by project, row and article (see "Saving"), so
deciding neither pauses the run nor makes a revision, and they go with
the box when it is taken out or made the other kind.
Compare (`crates/project/src/analyses/compare/`) sets the row's answers
beside other forska.ai projects' judgments, after the web app's Compare
Project Judgments page, and passes every record on. Its box has the
Filter's three buttons, for "Compare analysis" and "Compare settings". Its
settings page lists the projects to compare with as cards, the project
files in the app folders' `projects/` but the open one's (see
[Projects](projects.md)), by name, in one list whoever judged, each of
the kind its rows make it: a conflict resolution if it has a conflict
resolution box, a human screening if it has a human screening box, else
an AI project, with its last AI Classifier row's model as a badge; each
with a badge of its kind, what it judged and by whom; a click on a card
picks it, and the list's heading says how many are. The TOML's
`compare_with` lists them by their files' stems, sorted; the ids of the
catalogue in the code that builds before compared with (`cov8-opus`,
`human-screening`, `conflict-resolutions`) pick the projects seeded from
it. "Import Project…" top right asks for files in the system's open
dialog, a forska.ai project export or a table of reviewers' decisions,
and writes each into `projects/` as a project, picked: a forska.ai
project file as it is, any other named for the file, of the kind its
name suggests (conflict resolutions if it says so, a human screening for
a CSV, RIS or XML table, else an AI project), its decisions the file's.
Without app folders, as in tests, the list is the seeded projects', and
an import is kept in the row's TOML, as builds before kept it, its card
with radio buttons for its kind and a Remove button. The row and the
seeded projects answer as on the local server: the row stands for the
project "cov 8 | ai revision 26-10-21" that judged the sample articles
with GPT-6-Astra, and its answer to an article is that project's
decision; "cov 8 | opus 5.5 load test 26-10-23" judged them with Claude
Opus 5.5 on the same six prompts, and "Human screening" and "Conflict
resolutions" hold the human screening and the conflict resolutions that
settled where the AI and the humans disagreed, yes or no, each with an
answer for every sample article. A project's answers are its last
judge's, the sample's where the sample has them (for an AI Classifier
row, by its model) and otherwise made up: they agree with the row's at a
rate of the project's kind, the same each time, and are missing for some
articles. Once a project is picked, the Compare analysis
page shows "Project Stats", a line for each pair, the row against each
project, then each project against each human screening or conflict
resolution picked: the articles both answered, those they answer
differently, the true conflicts (Include against Exclude, yes and maybe
being Include), Cohen's kappa of Include and Exclude, and the sensitivity
and specificity against the second, the reference, "N/A" where there is
nothing to go on. Under it, "Article Judgments": the articles the row
receives, once each, with a column for the row and one for each project,
"–" where one has no answer, those whose judges conflict tinted red and
those two or more agree on green, narrowed by the title search and "All
articles", "Conflicts" or "Agreements". With no project picked, it says
so, with a button to the settings page. What is picked and imported is
the row's, kept as what a Filter keeps is, and in the TOML as the row's
`compare_with` and `[[rows.imported_projects]]` tables (`id`, `name`,
`kind` and `file`). Until a
data source feeds the row, through an AI Classifier for the Filter and Compare (Deduplicate
and Count records take the data sources' records straight, or through
Analysis or transformation rows), the analysis
page says what is missing instead, a line each: a data source to
turn on, an AI Classifier row to add above the Filter's row, and any row between
that passes no records on (an AI Classifier with no prompt, an Analysis or transformation
row running nothing, or an inserted row with no type), by name. Records
flow as the 🔬 page counts them, and with sets of tabs, any way through
them that feeds the row will do. Once it is fed, it lists the records the analysis
judged (`crates/project/src/reviews/`), after the web app's reviews page for those the
LLM assessed (`/projects/:id/reviews-llm`), cut down, on a copy of the
local server's data for now: 100 of the articles on antibiotic stewardship
that the project "cov 8 | ai revision 26-10-21 | v5 missing info passes
through" judged with GPT-6-Astra, each one the human reviewers decided
on, whose conflict with the AI was resolved and that "cov 8 | opus 5.5
load test 26-10-23" judged too, in the shape of the server's
`/api/articles/reviews` rows, and what their article pages show
(`/api/projectsreview`), with the other projects' decisions for Compare.
Their upload days are made up, over September and October 2026, as the
server has none for them. It lists the records of
them its row receives, as the 🔬 page counts them (below): those of the
sources that are on, an article once for each source that holds it until a
Deduplicate row above keeps one, newest first, an article's copies
together. Under the page's header,
the filters, unboxed: the title search (enter or Search; every word in the
title) and a calendar button. The calendar button opens a calendar under it: a day picks the
first upload day and the next the last, which applies them and closes it;
the button then shows them, and "Clear Dates" in the calendar forgets them.
Then how many show of how many, and a bar with
"Add to sub-project" and "Download PDFs for selected" once rows are checked
(they don't act yet), and "Load More", which adds 50, as the web page's
cursor pagination does, until it reads "All Loaded". With every shown row
checked, a note offers every article the filters keep. The table's columns:
a checkbox, whose header is a checkbox that checks every shown row, the title on at most three lines, with a "Duplicate x2" or
"x3" badge on each copy of an article that more sources sent, the source that sent the record, the journal and the day it was uploaded. The
title takes the room the other columns leave; in a pane narrower than
them, the table scrolls sideways, and a sideways scroll over it moves it
alone. A change to the filters starts again from the first page, nothing
checked, and a split's clone starts with the page's filters. A title is a
link to its article's page (`crates/project/src/reviews/article_page.rs`),
after the web app's (`/projects/:id/reviews-llm/:articleId`), which it
opens after the active tab, or shows where it is open; its tab reads the
title, cut short. On the left, the data sources that hold the article,
when two or more do, as duplicate records; the title; its DOI, a link
that opens in the browser; its authors; the metadata the model was
sent; and its abstract. On the right, the LLM assessment, which its
chevron folds: its decision on the whole article beside the human
reviewers', tinted by how they stand, then its answer to each prompt
(the prompt's heading and text, the model, its thinking level, chunking,
what of the article it was sent, the answer coloured by how it stands with
the human reviewers', why and what it quoted), and under it each human
reviewer's answers. The columns stack in a narrow pane. Arrows run from each data source's box down
to each AI Classifier's, as every classifier screens every source's records (the
server's judge queue cross-joins them). From one source, or into one
classifier, they are drawn as React Flow's default edges: a Bézier curve
from the middle of the source's bottom to the middle of the classifier's
top, with a filled arrowhead, leaving the source straight down a little
way before it bends; those that gather into one classifier run together
down a short straight stem into its arrowhead, bending round into it, and
those that fan out from one source down one out of it. Between rows of more than one box each, they
are routed as React Flow's smooth step edges: down from each source, round
a tight corner and across to where the arrows run together, round a wider
one down that together, and the same way out across and down again to
each classifier. They run together halfway between the two rows' middles,
and down the middle of the longest stretch of the gap that no branch's
edge or the top of its tabs crosses. The boxes are laid out
first and the arrows drawn under them from where they ended up, in the same
frame. To the right of
each level's boxes, a description in a narrow, wrapping column says what the
level is for; boxes and description are centred together across the page. At
each row's right end, a "…" button opens the row's menu: "Add Row Above" and
"Add Row Below" insert a row as the insert buttons do (not above the first
row), and "Row Settings" opens the row's Row Settings page
(`crates/project/src/rows/settings_page.rs`), or shows it where it is open: "Row Settings: <name>",
with the row's name to change under "Row Name" and, on every row but the data
sources', a select of its type, AI Classifier, Human classification or Analysis or transformation, which makes it one.
A new row's
three add boxes, "Add AI Classifier", "Add human classification" and "Add analysis or transformation", do that too: a
click makes the row that type and shows its Row Settings page, the type
picked. An AI Classifier
row's page then shows what its AI Classifier page does: the new prompt to write,
with "Add Prompt", and the saved prompts with their switches; a human
classification row's, what its Human classification page does; an AI
analysis row's, what its Analysis or transformation page does. Each AI Classifier row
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
row shows what they hold in all, "Total records:"), from the sample
(`crates/project/src/records/`): the data sources hold the 100 sample
articles the analysis page lists, each sending its own record of an
article, a real one, which `script/sample-records` fetched into
`crates/project/src/records/sample_records.json`: Europe PMC PubMed Mirror
60, the articles' PubMed records from Europe PMC, abstract markup
(`<h4>Background</h4>`) and all; OpenAlex 75, the articles' works, their
abstracts rebuilt from OpenAlex's index of their words, and other works of
five of the studies, preprints and conference abstracts; and Europe PMC
preprints 6, the preprints it has of five of them, one posted twice. Where a
source doesn't have an article it holds (13 PubMed doesn't index, 4
OpenAlex lacks), its record is the sample's own. Together they hold each
article, and 41 of their 141 records are duplicates; other sources hold
none. An
AI Classifier, human classification or Analysis or transformation row forwards all it receives, but Deduplicate
the first record of each study it finds: of the 141, the identifiers find
30, those that share a DOI; the title and abstract 5, those sent word for
word; and the LLM 40, all but a conference abstract it judged a report of
its own. With PubMed Mirror and OpenAlex on, 27, 4 and 34 of 135. The Filter forwards the records
whose articles give, to each AI Classifier with answers picked on its
settings or analysis page, one of them (an article's answer to a prompt is
made up, the same each time, as its analysis page shows it), so a Count
records row under it counts what it keeps. Where a line
would run under the boxes, its label goes first, then its value is cut short
with an ellipsis. Once there is something to run, a play button in the page's
top left corner runs the tree (its state only, for now), and a pause button
pauses it. While it runs, the arrows are dashed and the dashes flow towards the
arrowheads, as React Flow's animated edges do (still, with reduced motion). Any change to the layout pauses it, wherever it is made, and only
the play button starts it again, or the project opening again on a run it
was left on (see [Projects](projects.md)); with nothing to run, or while a TOML page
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

The rows can fork into branches (`crates/project/src/branches/`), tabbed
alternatives, each tab holding rows of its own, which never merge again.
The rows are a tree: a sequence holds rows and
sets of branches, and each branch of a set, a tab, holds a sequence of its
own, so sets nest. The top is the default branch, "Branch 1". In every
sequence a set is the last item: nothing follows a set, so each row is on
one way through the tabs, and the rows above it are that way's alone. A
row's "…" menu, after "Row Settings", has "Branch From Here", which
branches the row and those after it in its sequence, never the rows above
it. If that is all the sequence holds, its branch gets another tab, a copy
of itself, after it: on the first row, it puts every row in a set with tabs
Branch 1 and Branch 2. Where that gives a set of two or more tabs another,
as on a row that starts its tab, the item reads "Add Branch". Otherwise the
rows go into a new set in their place, its first tab holding them and its
second a copy; on the last row of several, that is the row alone, with tabs
Branch 2 and Branch 3. A row alone in its tab takes the tab's set with it,
every tab of it, and on out while that set is all its own tab holds: on the
first row, alone in its tab, it copies the whole tree, every set in it, and
puts it in a set with tabs Branch 1 and the copy. A copy is deep and its
own: new rows, named as new rows are, with their kinds, data sources and
prompts, and new branches. New branches are "Branch 2", "Branch 3" and so
on, a number never used twice, and the page shows the copy, and in it the
copies of the tabs it showed. Every way through the tabs starts with a data
sources row, has no other, and has a row after it; edits that would break
that, or put anything after a set, are refused. A row added next to another
goes in its sequence, as does one from an insert button, under the row
above. On a row that starts a tab, the "…" menu's first item, "Add Row
Above Outside the Branch", adds one above the tab's set instead, in the
sequence that holds it, disabled on a data sources row as "Add Row Above"
is; no item adds one under a set. Every row but the data sources' has a
handle, and a dragged row goes a step at a time: past another row's
middle, next to it, in its sequence; past a set's top edge from above,
into its tab shown, first; up past its own branch's top edge, out of it,
above the set. It never goes under a set, and never leaves a tab empty, so
a row alone in its tab stays. Removing a tab's last row removes the tab,
and a set left with one tab gives way to that tab's rows.

The 🔬 page shows one tab of each set at a time, its first until another is
picked, then the one picked last, and its rows are those of the tabs shown;
arrows run between them, across the sets' edges. Which tabs show is the
page's own, as whether it shows the TOML is, and a split's clone starts with
them. Each set has a
rounded border around its shown tab's rows, in that branch's colour (One
Dark's accents by the branch's number, then hues a golden angle apart), inset
from the page's sides and further for each set that holds it, so that it
stretches with the page. Its tabs stand along its top edge: the one shown
in its colour, joining the border, the others tinted with theirs, and a
click on one shows its rows. As on a pane's tabs, a close button (×) shows
on a tab while the pointer is over it, in room the tab keeps after its name
so that the name stays put; screen readers call it "Remove <name>", as
"Remove Branch 3". A click on it removes the branch, as "Remove Branch" on
its Branch Settings page does, without showing it first, and a set left
with one tab gives way to its rows. A page that showed the branch removed
shows the
tab of its set it showed last, or else the one left of it, or right: Zed's
`activate_on_close: history`, as a pane picks its next tab. The tabs of sets
that start on the same row go
side by side, each a step down on its own border. While editing rows, the
edges in a gap move apart to make room for an insert button on each side
of every edge: the first adds a row under the row above, in its sequence,
and the others inside each set that starts on the row below, from the
outermost in. Sets end on the last row only, and under it one button adds
a row under it, in its sequence, inside every set. A new row's band and a
highlighted row's span the page, under the borders. With one branch there
are no tabs or borders, and the page is as it was. The menu then also has
"Branch Settings", which shows the Branch Settings page
(`crates/project/src/branches/settings_page.rs`) of the branch whose tab the
row is on, Branch 1 for a row in no set: "Branch Settings: <name>", with
the branch's name to change under "Branch Name" and its rows, and while its
set has another tab, a "Remove Branch" button top right, after which the
page says "Branch Settings: removed". The branches belong to the layout: a
split's clone shows the same ones, and a change to them pauses the run.

Left of the button that edits the rows, a `{}` button ("Show TOML") switches
the 🔬 page from the rows to the tree's layout as TOML (`crates/project/src/layout/`),
in a code editor under the page's buttons, and back again when pressed again;
the button that edits the rows also shows them again. No tab opens: each 🔬
page shows the rows or the TOML on its own, and a split's clone shows what its
page did. The TOML lists the rows from the top, a `[[rows]]` table each, with
its id, name and kind (`data_sources`, `ai_classifier`, `ai_analysis`, or no
`kind` for a new row), the routes of the data sources that are on, the ids of
the prompts each AI Classifier row includes and the analysis each Analysis or transformation
row runs (`analysis = "ai_filter"`, `"deduplicate"`, `"count_records"` or `"compare"`, or none). TOML has no null: what is none
is left out. A set of branches is an item among the rows, the last of its
sequence, a `[[rows]]` table with `[[rows.branches]]` tables and nothing
else, each branch with its id, name and its own `[[rows.branches.rows]]`.
The top level is Branch 1's `rows`, or once Branch 1 is in a set of tabs,
or named otherwise, that set's `[[branches]]`, Branch 1 first; so TOML
without sets reads as it did before there were branches. A set needs two
or more branches, a branch rows, the ids their own, and every way through
the tabs its data sources row first and alone, or the TOML doesn't fit the
schema. Files from before branches call them `groups`, which still reads,
and a branch named "Group <its id>" reads as "Branch <its id>"; what is
written is `branches`. Items after a set, in such a file, in the journal or
typed in, aren't refused: they go into every tab of the set, the first
tab's the items themselves and the others' deep copies, new rows and
branches numbered on from the highest ids, a Filter in a copy keeping
of the copies of the AI Classifiers copied with it, and so on into the
sets in the tabs (`crates/project/src/layout/normalize.rs`). Each way
through the tabs then holds the rows it held, but rows of its own. A
change to the rows writes it
anew on every page that shows it, as `toml` writes it, keeping each cursor on
its text. Editing the TOML edits the rows: each edit that leaves a layout
applies at once, and the text stays as typed; one that doesn't, TOML that
doesn't parse or doesn't fit the schema, changes nothing, and the editor says
why under the text, a mistake in the TOML at its line and column, until no
page shows the TOML any more, when it is written anew from the rows. Routes
and ids the app doesn't know, such as a prompt whose file is gone, stay in the
layout, after the others, and a Filter's settings for such a prompt as
they are, though no box shows them. There is nothing to save.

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
   judging any text, and with a regex that isn't one; Count records' box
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
