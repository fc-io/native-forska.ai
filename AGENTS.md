# AGENTS.md

Native forska.ai client in Rust on GPUI (`gpui-kit`). The web app and API server live in `../forska.ai` (Bun, DuckDB). See `README.md` for installing and `docs/development.md` for running and testing.

The app (`crates/forska`) is built on a Zed-style workspace shell, `crates/workspace` (panes, tabs, left dock). Zed's source (its `crates/workspace`, GPL-3) is the spec: check Zed's behaviour before changing it, and re-implement rather than copy code.

The tests have three tiers (`docs/development.md`, "Tests"): rewrite the snapshot baselines with `UPDATE_SNAPSHOTS=1` only for intended visual changes, and keep the accessibility roles and labels, which the end-to-end tests read.

Production bundles come from `script/bundle-{mac,linux,windows}` (`dist` profile, cargo-packager, output in `target/packages/`) and the tag-triggered `.github/workflows/release.yml`; crates with `[package.metadata.packager]` are apps, and app code must build on macOS, Windows and Linux (see `docs/production-builds.md`).

## Where code goes

The crates depend one way: `db`, `ui` ← `workspace` ← `editor`, `settings` ← `project` ← `agent` ← `forska` ("Architecture" in `docs/development.md`). Never add a dependency on a later crate: a crate the shell must reach plugs in from its `init` instead, through `Workspace::register_action` or `register_path_opener`. Put code in the crate of the feature it serves, and a project feature in its folder under `crates/project/src/` (its model in `mod.rs`, its pages beside it); a new row kind is a `LevelKind` variant and a folder of its own. Put a test in the lowest crate whose dependencies cover it.

## File length

Keep files under 1,000 lines (about 40 KB). An edit costs about the size of its file: the agent has to read the file, often in several parts, and Claude Code echoes the whole file back after every Edit. Under OpenClaw those echoes count toward an 8 MiB limit on a turn's output, and a turn that passes it loses its reply (openclaw/openclaw#159929).

- If a change would take a file past 1,000 lines, split the file first, in a commit of its own. Move whole items, unchanged, into child modules (`foo/mod.rs` and `foo/<part>.rs`, as in `crates/project/src/tree/`), make what the new files share `pub(super)`, and re-export public items from `mod.rs`, so paths outside the module stay the same.
- Split a test file the same way, into `tests/<name>/main.rs` and its modules, so `cargo test --test <name>` still runs it.
- Some files are already past the limit. Split one, in its own commit, before the next change that edits it.
- Data files are exempt: the JSON fixtures in the crates' `src/` and the snapshot PNGs.

## Landing changes

Every change goes through a pull request; `main` is protected and rejects direct pushes.

- Work on a branch, rebase it onto `origin/main`, open a PR with `gh pr create`, and enable `gh pr merge --rebase --auto`.
- The PR merges once the Linux CI job is green on a branch that is up to date with `main`. History stays linear: rebase merges only, no squash or merge commits.
- GitHub deletes the branch after the merge; delete the local branch and worktree too.
- Don't wait for CI to show a change: once the PR is open and the local tests pass, run `script/run-preview` (from your worktree or the main checkout). It builds `main` with every open PR merged in, in a worktree of its own, and quits and reopens the app, so Fredrik can try all open changes together straight away. Say so in your report, and name any PR it left out for conflicts. Run it again after pushing a fix.
- CI and auto-merge carry on in the background. If CI fails, fix it on the same branch and push; the PR still merges itself once it is green.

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
  - Views subscribe to the `Store` and never call the backend directly.
  - The `Store` is persisted to SQLite (`rusqlite` bundled, WAL mode) through a single background writer: `crates/db`, which already holds the document journal and the outbox.
  - On launch, load the `Store` from SQLite, render immediately, then revalidate in the background (stale-while-revalidate).
- Cache keys:
  - list windows: `(query, snapshotId)`;
  - details: `(article_id, article_updated_at)`.
  - The server tracks `snapshotId` internally in `src/server/reviewServing` but does not return it yet. Add it to the warnings and page responses.
- Cache what is visible, not the whole dataset. Detail full texts are large, and filtering and sorting stay server-side in the review index. Do not add a client-side query engine.
- Content saves itself (the journal, files written by themselves; "Saving" in `docs/development.md`). Save and Save As only give what has never been saved to a file its first; don't add save prompts, dirty state, or saving by hand for what has a file.
- Mutations such as review decisions:
  - write them to the SQLite outbox table (`db::outbox`, as prompt edits do);
  - apply them optimistically to the `Store`;
  - replay them with `backon`;
  - roll them back on a permanent error.
- Later: replace the 5 s/30 s warnings polling with an SSE `/changes?since=<snapshotId>` stream from the server. No SSE endpoint exists yet.
- Off-the-shelf sync engines (Electric, Zero, PowerSync) were rejected because they require Postgres, and the server runs on DuckDB.
