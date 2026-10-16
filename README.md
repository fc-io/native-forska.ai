# native-forska.ai

A native desktop client for forska.ai, built on [GPUI Kit](https://gpui-kit.com)
(GPUI from Zed plus the `gpui-component` library). It currently contains one
screen, project review, as a test of GPUI for the next version of the app. It
talks to the existing forska.ai server over HTTP; the server stays as it is.

## Run

Start the forska.ai server (`bun run dev:server` in `../forska.ai`), then:

```bash
cargo run --release -p forska-app
```

The client finds the server through `FORSKA_API_URL`, or by probing the primary
(`http://127.0.0.1:3001`) and secondary (`http://127.0.0.1:3101`) runtime
profiles. There is no auth; the server binds to 127.0.0.1.

| Variable | Effect |
| --- | --- |
| `FORSKA_API_URL` | Server base URL, e.g. `http://127.0.0.1:3001` |
| `FORSKA_PROJECT_ID` | Project to open (defaults to the first project) |
| `FORSKA_DEMO=50000` | Use synthetic data instead of a server |
| `FORSKA_DEMO_LATENCY_MS` | Add latency to every demo request |

## The review screen

The "Assessed by LLM" list, the selected article and its LLM assessment, side
by side in resizable panels. The web app shows the list and each article on
separate pages.

- The list loads 200-row cursor pages as you scroll, with filters for title
  search, LLM status and Covidence duplicates/conflicts.
- The selected article's detail is cached, and the next row's is prefetched,
  so moving down the list usually shows the next article without waiting.
- Clicking a judgment highlights its quotes in the abstract and full text;
  clicking a quote scrolls to it.
- The status bar shows time to first rows, list page and detail latency, and
  peak memory.

| Key | Action |
| --- | --- |
| `j` / `k` (or ↓ / ↑ in the list) | Next / previous article |
| `]` / `[` | Next / previous judgment |
| `q` | Next quote |
| `t` | Toggle summary / full text |
| `⌘F` or `/` | Search |
| `⌘R` | Reload |

Not ported yet: the Human / Both / Unassessed tabs, prompt-answer and date
filters, bulk actions, Article Tools (PDF fetch, upload, convert) and the FHIR
patient timeline view.

## Workspace shell

`forska-workspace` is a separate app that copies Zed's workspace shell: tabbed
panes that split and nest, and a left dock. It has placeholder content only.
Real content plugs in through two traits: `Item` for what a tab shows and
`Panel` for what the dock shows. Behaviour follows Zed's source
(`crates/workspace`) with Zed's default settings, and the look follows One Dark.

```bash
cargo run --release -p forska-workspace
```

| Key | Action |
| --- | --- |
| `⌘B` | Toggle the left dock |
| `⌘N` | New tab |
| `⌘W` | Close the tab |
| `⌥⌘T` | Close the other tabs |
| `⌘K E` / `⌘K T` | Close the tabs to the left / right |
| `⌘K W` | Close all tabs |
| `⌘K ⌘W` | Close all tabs and split panes |
| `⌃⌥⌘W` | Close the other panes and inactive tabs |
| `⇧⌘T` | Reopen the last tab closed in the active pane |
| `⌘{` / `⌘}` (`⌥⌘←` / `⌥⌘→`) | Previous / next tab |
| `⌃1`…`⌃9`, `⌃0` | Go to tab 1–9, last tab |
| `⌃⇧PgUp` / `⌃⇧PgDn` | Move the tab left / right |
| `⌘K ←` `→` `↑` `↓` (`⌘\`) | Split left / right / up / down |
| `⌘K ⌘←` `→` `↑` `↓` | Focus the pane in that direction |
| `⌘K ⇧←` `→` `↑` `↓` | Swap with the pane in that direction |
| `⌘1`…`⌘9` | Focus pane 1–9 |
| `⌃⌥W` | Close the focused dock |

With the mouse:

- Drag a tab to reorder it, onto another pane's tab bar to move it there,
  or onto an edge of a pane to split. Dropping in the middle of a pane moves
  the tab into it, and `⌥`-dragging clones it.
- Middle-click closes a tab, and right-click opens the close and split menu.
- Double-click the empty part of a tab bar for a new tab.
- Drag the dividers or the dock's edge to resize. Double-click them to reset.

Tabs, tab lists, panes, dividers, the dock, its resize handle and the tab bar
buttons have accessibility roles and labels, which the end-to-end tests read.
`--features screenshot` runs a script of keystrokes and clicks against the real
window, like `forska-app`'s (see `crates/forska-workspace/src/screenshot.rs`).

### Tests

The shell is tested in three tiers:

1. **Behaviour** (`tests/workspace.rs`). GPUI tests drive a headless window
   with pointer and key events and check the result against Zed's behaviour:
   reordering, splitting on each edge, nesting, closing, history, reopening,
   the dock and where focus goes, resizing and scrolling. They run on every
   platform.
2. **Snapshots** (`tests/screenshots.rs`). Nine states (default, panel hidden,
   hover, splits, menus, drags) are rendered offscreen with GPUI's Metal
   headless renderer, at 1280×800 and 2× scale with the bundled font, and
   compared with the baselines in `crates/forska-workspace/tests/snapshots/`.
   A pixel counts as changed when a channel differs by more than 4. A render
   fails when more than 0.005% of its pixels change, and the render and a diff
   go to `target/forska-workspace-snapshots/`. macOS only; on other platforms
   they are skipped.
3. **End to end** (`tests/e2e.rs`). These launch the release binary, drive it
   with real mouse and key events (CGEvent), and read tab titles and order,
   panes and the dock from the macOS accessibility tree. They are ignored by
   default: they take over the mouse and keyboard, need an unlocked screen,
   and need the Accessibility permission for the app that runs cargo (System
   Settings → Privacy & Security → Accessibility; Screen Recording too, for
   screenshots of failures). A failure leaves a screenshot and the
   accessibility tree in `target/forska-workspace-e2e/`.

```bash
cargo test -p forska-workspace                                     # behaviour and snapshots
UPDATE_SNAPSHOTS=1 cargo test -p forska-workspace --test screenshots  # rewrite the baselines
cargo test -p forska-workspace --test e2e -- --ignored --test-threads=1
```

## Layout

- `crates/forska-api`: serde models and a blocking HTTP client for the review
  endpoints, plus the synthetic demo backend. No GPUI dependency.
- `crates/forska-app`: the GPUI app. `richtext.rs` converts article HTML to
  Markdown, because GPUI Kit's text view only supports range highlights and
  scroll-to-range on Markdown.
- `crates/forska-workspace`: the Zed-style workspace shell (library and demo
  binary). `pane.rs` holds tabs, closing and tab drag and drop;
  `pane_group.rs` holds the split tree and dividers; `dock.rs` holds the dock;
  and `workspace.rs` ties them together.

## Checks

```bash
cargo fmt --check
cargo clippy --workspace --all-targets
cargo test --workspace
```

## Screenshots

The `screenshot` feature runs a script of keystrokes and saves offscreen
renders, which needs no screen-recording permission:

```bash
FORSKA_DEMO=50000 \
FORSKA_SCREENSHOT_STEPS="wait:2000,shot:/tmp/a.png,key:j,key:q,wait:800,shot:/tmp/b.png,quit" \
cargo run --release -p forska-app --features screenshot
```
