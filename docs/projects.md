# Projects and the app folders

See [Development](development.md) for the workspace shell they are
part of.

## Projects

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
branches, data sources, prompts, analyses and what the Filters keep the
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
`project:<path>` text, its layout and your human classification
decisions, moving with it. A name of the same
slug keeps the file. At launch, before the windows open again, a file in
`projects/` without a `name` is given its stem, written back, and one whose
stem isn't its name's slug, or the slug numbered on, is renamed to the
slug, if no other file has it; a window kept on it opens on the file it
went to. A file the journal holds edits for that it doesn't is left alone.

A project with a file saves itself. Its text, the TOML, is an editor buffer
on its file (`crates/project/src/file/state.rs`), kept as an editor's text
is (see "Saving" in [Development](development.md#saving)): each change, to the layout on the 🔬 page, a level's or a
row's page, or to the TOML as typed, goes to the journal as it is made, and
the file is written a second after changes stop, as the window goes to the
back or closes, and as the app quits. Only a text that is a layout goes to
the file: while the TOML holds text that doesn't parse, the journal keeps
it as typed and the file keeps the last layout. Beside the text, the
journal keeps the layout the rows hold, the project's revision and whether
it is playing: a project left playing, its window closed or the app quit,
plays again as it opens, on the same revision, while Settings' "Continue
playing on open" is on (it is by default), unless its layout changed
meanwhile, as in its file, which pauses it as any change does. Your
decisions on its human classification rows' records, made at random on a
box's page, are kept beside it in the database, not in the file, so that
deciding neither pauses it nor makes a revision. Each project is kept
under its file's path.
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
forgets that project, your decisions too.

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

## The app folders

The project files and the AI Classifier prompts are the app's state, kept
as files for agents to read and write and for debugging to reproduce, not
documents the user manages. They are in the app folders
(`crates/project/src/app_folders.rs`), beside the database in the app data
directory (see "Saving" in [Development](development.md#saving)): `~/Library/Application Support/forska.ai` on
macOS, `~/.local/share/forska.ai` on Linux, `%LOCALAPPDATA%\forska.ai` on
Windows, or the directory `FORSKA_DATA_DIR` names, as the end-to-end
tests' app does. Two folders, both made at launch: `projects/`, the
project files (see "Projects"), and `classification_prompts/`, the AI
Classifier prompts, a TOML file each. Save on an untitled editor starts in
Documents.

At launch, `projects/` is seeded with the projects a Compare row compared
with in builds before, from a catalogue in the code, now project files of
their own (`crates/project/src/file/seed/`, `crates/project/src/file/seed.rs`),
each answering the sample articles as on the local server: "cov 8 | opus
5.5 load test 26-10-23", the sample's data sources, an AI Classifier row
of the six screening prompts judged with Claude Opus 5.5 (its `model`) and
Deduplicate; "Human screening", the data sources and a human
classification row holding the reviewers' human screening; and "Conflict
resolutions", the data sources, the AI Classifiers the sample's project
judged with (GPT-6-Astra), the human screening, and a conflict resolution
that settles the two. Each is written once, into a `projects/` that is new
or there already, unless a file there has its name, and recorded in
`seeded_projects.toml` beside the folders, so a project the user deletes
doesn't come back. Compare lists every project in `projects/` but the one
open, and its "Import Project…" writes the file picked there as a project.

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
revision, your decisions, its window's session and its place among the
windows open, so it opens again as it was.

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
