# Pinned tabs and the 🔬 tab

See [Development](development.md) for the workspace shell they are
part of.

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
`regex` and `judge`; or `from` and `to`). Each narrows what the row
forwards, and so the 🔬 page's counts under it, and its analysis page's
list alike: a record is kept when each AI Classifier gives it an answer
kept, one picked, a number from and to, or a text that includes the text
or that the regex matches. A regex that isn't one keeps every answer, as
TOML that doesn't parse changes nothing. The LLM as a judge is faked: its
verdict is made up per article, prompt and criteria, the same each time,
and with no criteria it keeps every answer. Once the row no longer runs the analysis, its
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
local database instead, by project, row and article (see "Saving" in [Development](development.md#saving)), so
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
seeded projects answer as on the local server: the row's answer to an
article is the decision of the AI Classifier row above it, by its model,
as a human classification's judges have it (`crates/project/src/answers/`):
for GPT-6-Astra or no model, that of the project "cov 8 | ai revision
26-10-21" that judged the sample articles with GPT-6-Astra, for Claude
Opus 5.5 that of "cov 8 | opus 5.5 load test 26-10-23", and for another
model one made up, mostly the same; "cov 8 | opus 5.5 load test 26-10-23" judged them with Claude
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
together. Under the page's header, a select for each AI Classifier whose
prompt allows a list of answers, under its heading, and beside them, under
the heading of each of the others, what the Filter keeps of it, in a box
as tall as a select: "Keep answers from 4 to 8", "Includes “adults”",
"Matches regex “^adults”" or "LLM as a judge: “Adults only”", the
criteria cut short. That narrows the list as it does what the row
forwards; the settings page sets it. "Save Configuration" follows while
there are selects. Then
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
whose articles give, to each AI Classifier it keeps less than every
answer of, set on its settings or analysis page, an answer it keeps, so a
Count records row under it counts what it keeps. An article's answer to a
prompt is the same on every page (`crates/project/src/answers/`): for an
AI Classifier row with GPT-6-Astra or no model, the sample's to its
prompt of the same id or heading (Population, Intervention, Comparison,
Outcome, Study Design or Other Criteria), as the article page
shows it, where the prompt's list has the same decision ("unsure" for
"maybe"); otherwise made up, the same each time, of the prompt's type:
one of its list, a whole number from its range's From to its To (ten
from the bound of a range with one), or a short text for any text, and
none for a type the select doesn't offer. Where a line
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
