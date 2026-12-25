# The editor

See [Development](development.md) for the workspace shell it is
part of.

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
- A file saves itself, and is never unsaved (see "Saving" in
  [Development](development.md)): there is no dot for edits not yet
  written and no prompt on closing a tab, the window or the app. The file is written as it is, without Zed's on-save
  trailing-whitespace and final-newline edits, which would change the text
  under the cursor while typing. CRLF files keep their line endings.
- File > Save and Save As… (`⌘S`, `⇧⌘S`) apply only to an untitled
  buffer, and do the same: the save dialog, starting in Documents,
  gives it its first file, and the tab is that file's, saving itself, from
  then on. On an editor with a file they are greyed out and their keys do
  nothing. On the untitled 🔬 tab they save the project (see [Projects](projects.md)).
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
| `⌘M` | | Minimize the window (Window > Minimize) |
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
| | `F10` | Open the title bar's menus, forska.ai first |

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
each opening its page or showing the open one, then, after a separator,
Open Settings Folder, which opens the folder of the project files
(`projects/` in the app data directory) in Finder, File Explorer or the
Linux desktop's file manager, with or without a window open; File, with Create New
Project… (`⌘N`) and Open Project… (`⌘O`), Zed's New File and Open… keys
(see [Projects](projects.md)), then Save (`⌘S`) and Save As… (`⇧⌘S`), on only while
the active tab of the window in front has never been saved to a file,
Rename Project…, on only in a project window, and Close Window, and no New File or Open…: a new untitled editor comes
from a double-click on a pane's tab bar, as in Zed, and no button makes one; and
View, which
starts as Zed's does with Zoom In (`⌘+`), Zoom Out (`⌘-`), Reset Zoom
(`⌘0`) and Reset All Zoom, and for now then holds only Toggle Left Dock
(`⌘B`). The menu bar shows an action's first binding, where the app's own
menus show the last, so `⌘+` is bound before `⌘=`; Zed binds `⌘=` first,
and its Zoom In reads `⌘=`. `forska::app_menus()` builds it.

Edit, between File and View, holds what of Zed's Edit applies here: Undo
(`⌘Z`) and Redo (`⇧⌘Z`), Cut (`⌘X`), Copy (`⌘C`) and Paste (`⌘V`), then
Select All (`⌘A`), from Zed's Selection menu, and Find (`⌘F`), and not
Copy and Trim, Find in Project or Toggle Line Comment. Each is
gpui-component's text input action, so it applies to the text field with
the focus, whichever it is: an editor tab, the TOML view, the agent
panel's composer, a prompt's fields or the name dialog. Where none has
the focus they are greyed out, but for Copy, which gpui-component's root
takes for text selected on a page; Cut, Paste, Undo and Redo also need a
field that can be edited. Find opens an editor's find bar; a single-line
field takes it too and does nothing with it. As in Zed, Undo, Redo, Cut,
Copy, Paste and Select All are the system's edit items as well, so the
save panel's own fields take them.

Window, last, has Zed's Minimize (`⌘M`) and Zoom, which zooms the window
the platform's way, then the open windows macOS lists. A window's
workspace handles them, so they are greyed out with no window open.

Linux and Windows have no menu bar, so the title bar draws the same menus,
as Zed's does (`crates/workspace/src/application_menu.rs`): a button left
of the title opens forska.ai and puts the menus' names in its place until
the menu closes. While one is open, pointing at another name opens it, and
`←` and `→` step through them; `F10` opens the first, and `F10` or `Esc`
closes it. A menu lists the Settings submenu's items in its place, as
Zed's does, each with its key where the focus was, and greys out what
doesn't apply there, as the macOS menu bar does. Its items apply where
the focus was, so Edit's act on the text field that had it, which has the
focus back as the menu closes, and Window's on the window.

The Settings page (`crates/settings/`) starts with a Projects section: a
switch for "Continue playing on open", on by default, with which a project
left playing plays again as it opens (see [Projects](projects.md)),
kept in the database's session table under `settings:user`, as JSON. Under
it, it lists the providers as the web app's
`/providers` page does: each with its kind, a switch to turn it on or off,
its details (base URL, auth, the prompts in progress limit, secret, worker
URLs, last check and, for SGLang and vLLM, the worker mode) and its Open,
Test, Sync Models and Remove buttons, under a Providers heading with "Add
Provider" on its right. The Project Settings page has three sections, AI
suggestions, Default AI Classifier model and Default Analysis or transformation model,
each "Using model:" and a select of the models, in the order of the web app's project creation page. The providers and models are local copies of the server's
`/api/provider-connections` and `/api/models`; what is picked outlives the
pages, and the buttons don't act yet.

In the editor, Zed's editing keys apply per platform where gpui-component's
editor has the action, the Edit menu's included: undo and redo (`⌘Z`, `⇧⌘Z`; `Ctrl+Z`, `Ctrl+Y` and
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
window (see "Screenshots" in [Development](development.md)).
