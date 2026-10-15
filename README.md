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

## Layout

- `crates/forska-api`: serde models and a blocking HTTP client for the review
  endpoints, plus the synthetic demo backend. No GPUI dependency.
- `crates/forska-app`: the GPUI app. `richtext.rs` converts article HTML to
  Markdown, because GPUI Kit's text view only supports range highlights and
  scroll-to-range on Markdown.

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
