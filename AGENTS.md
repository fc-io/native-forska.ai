# AGENTS.md

Native forska.ai client in Rust on GPUI (`gpui-kit`). The web app and API server live in `../forska.ai` (Bun, DuckDB). See `README.md` for running and testing.

`crates/forska-workspace` is a Zed-style workspace shell (panes, tabs, left dock). Zed's source (`crates/workspace`, GPL-3) is its spec: check Zed's behaviour before changing it, and re-implement rather than copy code.

Its tests have three tiers (README, "Tests"): rewrite the snapshot baselines with `UPDATE_SNAPSHOTS=1` only for intended visual changes, and keep the accessibility roles and labels, which the end-to-end tests read.

Production bundles come from `script/bundle-{mac,linux,windows}` (`dist` profile, cargo-packager, output in `target/packages/`) and the tag-triggered `.github/workflows/release.yml`; crates with `[package.metadata.packager]` are apps, and app code must build on macOS, Windows and Linux (see README "Production builds").

## Landing changes

Every change goes through a pull request; `main` is protected and rejects direct pushes.

- Work on a branch, rebase it onto `origin/main`, open a PR with `gh pr create`, and enable `gh pr merge --rebase --auto`.
- The PR merges once the Linux CI job is green on a branch that is up to date with `main`. History stays linear: rebase merges only, no squash or merge commits.
- GitHub deletes the branch after the merge; delete the local branch and worktree too.
- Once a change to `forska-workspace` has merged, run `script/run-latest` from the main checkout (not a worktree). It fast-forwards `main`, builds, and quits and reopens the app, so the change can be tried straight away. Say so in your report.

## State and retries (target architecture)

This is the agreed direction. Some of it is not built yet. Build new data flow this way, and move existing code toward it when you touch it.

- No Effect-style runtime in Rust. Map the concepts instead:
  - typed errors: the `ApiError` enum, with an `is_transient()` method;
  - interruption: GPUI `Task`, which cancels when dropped;
  - retry schedules: the `backon` crate;
  - dependency injection: the `Backend` trait, held as a GPUI Global;
  - schemas: serde.
- Retries happen in one place: a `Retrying<B: Backend>` decorator, using exponential backoff with jitter.
  - Retry only `Connect` errors and HTTP 429/502/503/504.
  - Never retry `Decode` errors or other 4xx responses.
  - On `CursorInvalid`, restart the list without a cursor instead of retrying.
  - Views never retry on their own.
- Local DB, in the style of Linear and TanStack DB:
  - A `Store` GPUI entity is the in-memory store. It holds projects, rows by id, details by id, and list windows by query key.
  - Views subscribe to the `Store` and never call the backend directly. The ad-hoc `detail_cache`/LRU and generation counter in `review_screen.rs` move into it.
  - The `Store` is persisted to SQLite (`rusqlite` bundled, WAL mode) through a single background writer.
  - On launch, load the `Store` from SQLite, render immediately, then revalidate in the background (stale-while-revalidate).
- Cache keys:
  - list windows: `(query, snapshotId)`;
  - details: `(article_id, article_updated_at)`.
  - The server tracks `snapshotId` internally in `src/server/reviewServing` but does not return it yet. Add it to the warnings and page responses.
- Cache what is visible, not the whole dataset. Detail full texts are large, and filtering and sorting stay server-side in the review index. Do not add a client-side query engine.
- Mutations such as review decisions:
  - write them to an SQLite outbox table;
  - apply them optimistically to the `Store`;
  - replay them with `backon`;
  - roll them back on a permanent error.
- Later: replace the 5 s/30 s warnings polling with an SSE `/changes?since=<snapshotId>` stream from the server. No SSE endpoint exists yet.
- Off-the-shelf sync engines (Electric, Zero, PowerSync) were rejected because they require Postgres, and the server runs on DuckDB.
