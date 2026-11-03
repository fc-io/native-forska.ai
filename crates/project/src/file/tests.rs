use std::{cell::RefCell, path::Path, rc::Rc};

use db::Db;
use gpui_kit::component::input::Rope;
use gpui_kit::{AppContext as _, Entity, TestAppContext};
use workspace::Severity;

use editor::AUTOSAVE_DELAY;

use super::{
    Layout, ProjectKey, ProjectState, ProjectStateEvent, create_project_file, read_project,
    read_project_file,
};
use crate::{
    ai_classifiers::SAMPLE_PROMPTS, analyses::Analysis, data_sources::SAMPLE_IMPORT_ROUTES,
    level::LevelKind, tree::TreeItem,
};

/// The id of the first sample prompt, whose answers are yes, no or maybe.
const PROMPT: &str = "4530d7df-19f1-42ad-8d60-7d2e6498c29a";

/// A layout with everything a project file holds: named rows, a set of
/// two branches, data sources on, a prompt included and a Filter, in
/// the first branch, keeping some of its answers.
fn full_layout() -> Layout {
    let route = |ix: usize| SAMPLE_IMPORT_ROUTES[ix].1;
    assert!(SAMPLE_PROMPTS.contains(PROMPT));
    let text = format!(
        r#"[[rows]]
id = 1
name = "Sources"
kind = "data_sources"
data_sources = ["{}", "{}"]

[[rows]]
[[rows.branches]]
id = 2
name = "Screening"
rows = [
    {{ id = 2, name = "Screen", kind = "ai_classifier", prompts = ["{PROMPT}"] }},
    {{ id = 9, name = "Filter", kind = "ai_analysis", analysis = "ai_filter", keep = [{{ row = 2, prompt = "{PROMPT}", answers = ["yes", "maybe"] }}] }},
]

[[rows.branches]]
id = 3
name = "Branch 3"
rows = [{{ id = 7, name = "Undecided" }}]
"#,
        route(0),
        route(2),
    );
    Layout::parse(&text).expect("a layout")
}

fn file_text(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap()
}

#[test]
fn a_new_project_file_holds_a_fresh_trees_layout_and_reads_back() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("untitled-project.toml");
    let layout = create_project_file(&path).unwrap();
    assert_eq!(file_text(&path), layout.to_toml());
    assert_eq!(read_project_file(&path), Ok(layout.clone()));

    // A fresh 🔬 tab's three rows, numbered from 1, with nothing on them,
    // so nothing to run yet.
    let rows: Vec<_> = layout.rows().iter().map(|row| (row.id, row.kind)).collect();
    assert_eq!(
        rows,
        [
            (1, Some(LevelKind::DataSources)),
            (2, Some(LevelKind::AiClassifiers)),
            (3, Some(LevelKind::AiAnalysis)),
        ]
    );
    for row in layout.rows() {
        assert!(
            row.name.starts_with(&format!("{} ", row.id)),
            "{}",
            row.name
        );
        assert!(
            row.data_sources
                .iter()
                .chain(&row.prompts)
                .all(Vec::is_empty)
        );
        assert!(row.keep.is_none() && row.analysis.is_none());
    }
    assert!(!layout.can_run());

    // Made again, it replaces the file.
    std::fs::write(&path, "old").unwrap();
    let again = create_project_file(&path).unwrap();
    assert_eq!(read_project_file(&path), Ok(again));
}

#[test]
fn a_file_that_isnt_a_layout_opens_nothing_and_says_why() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project.toml");
    let missing = read_project_file(&path).unwrap_err();
    assert!(!missing.is_empty());

    std::fs::write(&path, "[[rows]]\nid = 1\nname = \"Sources").unwrap();
    let broken = read_project_file(&path).unwrap_err();
    assert_eq!(
        broken,
        "invalid basic string, expected `\"` at line 3 column 16"
    );

    std::fs::write(&path, "rows = []").unwrap();
    assert_eq!(
        read_project_file(&path),
        Err("there are no rows".to_string())
    );
    std::fs::write(&path, "panes = []").unwrap();
    assert!(read_project_file(&path).unwrap_err().contains("panes"));
}

/// A 🔬 tab on the project in a file at `path` holding `layout`.
fn open(cx: &mut TestAppContext, path: &Path, layout: Layout) -> Entity<TreeItem> {
    std::fs::write(path, layout.to_toml()).unwrap();
    let source = read_project(ProjectKey::file(path), None).unwrap();
    let item = cx.new(|cx| TreeItem::for_project(source, cx));
    cx.run_until_parked();
    item
}

#[gpui_kit::test]
fn a_project_files_layout_applies_in_full(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("full.toml");
    let layout = full_layout();
    let item = open(cx, &path, layout.clone());

    cx.read(|cx| {
        let item = item.read(cx);
        let setup = item.setup();
        // What the rows hold is the file's layout, every part of it.
        assert_eq!(item.layout().read(cx).layout(), &layout);
        assert_eq!(
            item.layout().read(cx).text().read(cx).text().to_string(),
            layout.to_toml()
        );
        assert!(item.layout().read(cx).can_run());
        // The rows are the ones the project starts with, not new ones.
        let levels = setup.levels.read(cx);
        let rows: Vec<_> = levels
            .rows()
            .iter()
            .map(|level| (level.id, level.name.to_string(), level.inserted))
            .collect();
        assert_eq!(
            rows,
            [
                (1, "Sources".into(), false),
                (2, "Screen".into(), false),
                (9, "Filter".into(), false),
                (7, "Undecided".into(), false),
            ]
        );
        assert_eq!(levels.branch_count(), 3);
        assert_eq!(setup.data_sources.read(cx).enabled_sources(1).count(), 2);
        assert_eq!(setup.ai_classifiers.read(cx).included_prompts(2).count(), 1);
        assert_eq!(
            setup.analyses.read(cx).analysis(9),
            Some(Analysis::AiFilter)
        );
        // Nothing changed, so nothing is written.
        assert!(item.project_state().unwrap().read(cx).is_written(cx));
    });

    // Rows made later are numbered on from the file's.
    let id = item.update(cx, |item, cx| {
        let levels = item.setup().levels.clone();
        levels.update(cx, |levels, cx| levels.insert_next_to(9, true, cx))
    });
    assert_eq!(id, Some(10));
}

#[gpui_kit::test]
fn a_project_file_from_before_branches_opens_with_its_rows_in_branches(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("groups.toml");
    // Its sets are `groups`, a branch named as new groups were, and a row
    // after a set, on every way through its tabs.
    let text = format!(
        r#"[[rows]]
id = 1
name = "Sources"
kind = "data_sources"

[[rows]]
[[rows.groups]]
id = 2
name = "Group 2"
rows = [{{ id = 2, name = "Screen", kind = "ai_classifier", prompts = ["{PROMPT}"] }}]

[[rows.groups]]
id = 3
name = "Undecided"
rows = [{{ id = 3, name = "Unsure" }}]

[[rows]]
id = 9
name = "Filter"
kind = "ai_analysis"
analysis = "ai_filter"
keep = [{{ row = 2, prompt = "{PROMPT}", answers = ["yes"] }}]
"#
    );
    std::fs::write(&path, &text).unwrap();
    let source = read_project(ProjectKey::file(&path), None).unwrap();
    let item = cx.new(|cx| TreeItem::for_project(source, cx));
    cx.run_until_parked();
    cx.read(|cx| {
        let item = item.read(cx);
        let levels = item.setup().levels.read(cx);
        // The filter goes into each branch, the first's itself and the
        // second's a copy, numbered on from the highest id.
        let rows: Vec<_> = levels
            .rows()
            .iter()
            .map(|level| (level.id, level.name.to_string()))
            .collect();
        assert_eq!(
            rows,
            [
                (1, "Sources".into()),
                (2, "Screen".into()),
                (9, "Filter".into()),
                (3, "Unsure".into()),
                (10, "Filter".into()),
            ]
        );
        let names: Vec<String> = levels
            .tree()
            .branches()
            .iter()
            .map(|branch| branch.name.to_string())
            .collect();
        assert_eq!(names, ["Branch 1", "Branch 2", "Undecided"]);
        assert!(levels.tree().never_merges());
        let analyses = item.setup().analyses.read(cx);
        assert_eq!(analyses.analysis(10), Some(Analysis::AiFilter));
        // Its layout is written with `branches`.
        let toml = item.layout().read(cx).layout().to_toml();
        assert!(
            toml.contains("[[rows.branches]]") && !toml.contains("groups"),
            "{toml}"
        );
    });
}

#[gpui_kit::test]
fn changes_write_the_file_back_once_they_stop(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("edits.toml");
    let item = open(cx, &path, full_layout());
    let (levels, tree_layout) = item.read_with(cx, |item, _| {
        (item.setup().levels.clone(), item.layout().clone())
    });
    let layout = |cx: &mut TestAppContext| tree_layout.read_with(cx, |l, _| l.layout().clone());
    let rename = |name: &'static str, cx: &mut TestAppContext| {
        levels.update(cx, |levels, cx| levels.rename(1, name.into(), cx));
        cx.run_until_parked();
    };

    // A change is written a moment after changes stop, not while they
    // keep coming.
    rename("First", cx);
    let before = file_text(&path);
    assert!(!before.contains("First"));
    cx.executor().advance_clock(AUTOSAVE_DELAY / 2);
    rename("Second", cx);
    cx.executor().advance_clock(AUTOSAVE_DELAY / 2);
    cx.run_until_parked();
    assert_eq!(file_text(&path), before);
    cx.executor().advance_clock(AUTOSAVE_DELAY / 2);
    cx.run_until_parked();
    assert_eq!(file_text(&path), layout(cx).to_toml());
    assert!(file_text(&path).contains("Second"));
    assert_eq!(Layout::parse(&file_text(&path)), Ok(layout(cx)));

    // While the TOML view's text doesn't parse, nothing is written.
    let text = tree_layout.read_with(cx, |l, _| l.text().clone());
    let origin = item.entity_id();
    let edit = |toml: String, cx: &mut TestAppContext| {
        text.update(cx, |text, cx| {
            text.update_from_editor(&Rope::from_str(&toml), origin, cx)
        });
        cx.run_until_parked();
    };
    let written = file_text(&path);
    edit(written.replace("\"Second\"", "\"Third\""), cx);
    edit(written.replace("\"Second\"", "\"Third"), cx);
    cx.executor().advance_clock(AUTOSAVE_DELAY * 4);
    cx.run_until_parked();
    assert_eq!(file_text(&path), written);

    // Once it parses again, it is written as typed.
    edit(written.replace("\"Second\"", "\"Fourth\""), cx);
    cx.executor().advance_clock(AUTOSAVE_DELAY);
    cx.run_until_parked();
    assert!(file_text(&path).contains("\"Fourth\""));
    assert_eq!(file_text(&path), layout(cx).to_toml());

    // A flush, as the window closes, writes at once.
    rename("Fifth", cx);
    let state = item.read_with(cx, |item, _| item.project_state().unwrap().clone());
    let flush = state.update(cx, |state, cx| state.flush(cx));
    cx.run_until_parked();
    drop(flush);
    assert!(file_text(&path).contains("\"Fifth\""));
    assert!(state.read_with(cx, |state, cx| state.is_written(cx)));
}

/// A database in `dir`, made the app's, as a launch opens it.
fn launch(cx: &mut TestAppContext, dir: &Path) -> Db {
    let db = Db::open(&dir.join("forska.db")).unwrap();
    cx.update(|cx| db.clone().set_global(cx));
    db
}

/// Stops as at a power cut, `item` and all, keeping only what the database
/// committed, and launches again on the same database.
fn relaunch(cx: &mut TestAppContext, item: Entity<TreeItem>, db: Db) -> Db {
    std::thread::sleep(db::COMMIT_INTERVAL * 3);
    let dir = db.path().parent().unwrap().to_path_buf();
    drop(item);
    cx.update(Db::remove_global);
    cx.run_until_parked();
    drop(db);
    launch(cx, &dir)
}

/// A 🔬 tab on the project `key`, as a window opens it, on what the
/// journal and the file hold.
fn open_key(cx: &mut TestAppContext, key: ProjectKey) -> Entity<TreeItem> {
    let db = cx.update(|cx| Db::global(cx));
    let source = read_project(key, db).unwrap();
    let item = cx.new(|cx| TreeItem::for_project(source, cx));
    cx.run_until_parked();
    item
}

/// Whether `layout` is a fresh 🔬 tab's: its three rows, whose names are
/// picked at random, with nothing on them.
fn is_fresh(layout: &Layout) -> bool {
    let shape = |layout: &Layout| -> Vec<_> {
        let rows = layout.rows().into_iter();
        rows.map(|row| (row.kind, row.data_sources.clone(), row.prompts.clone()))
            .collect()
    };
    shape(layout) == shape(&super::new_project_layout())
}

fn state(cx: &mut TestAppContext, item: &Entity<TreeItem>) -> Entity<ProjectState> {
    item.read_with(cx, |item, _| item.project_state().unwrap().clone())
}

fn indicator(cx: &mut TestAppContext, item: &Entity<TreeItem>) -> Option<Severity> {
    let state = state(cx, item);
    state.read_with(cx, |state, cx| state.indicator(cx).map(|dot| dot.severity))
}

/// The project's text, as its TOML views show it.
fn typed(cx: &mut TestAppContext, item: &Entity<TreeItem>) -> String {
    item.read_with(cx, |item, cx| {
        item.layout().read(cx).text().read(cx).text().to_string()
    })
}

fn layout_of(cx: &mut TestAppContext, item: &Entity<TreeItem>) -> Layout {
    item.read_with(cx, |item, cx| item.layout().read(cx).layout().clone())
}

/// Types `text` over the project's text, as its TOML view does.
fn type_over(cx: &mut TestAppContext, item: &Entity<TreeItem>, text: &str) {
    let origin = item.entity_id();
    let buffer = item.read_with(cx, |item, cx| item.layout().read(cx).text().clone());
    buffer.update(cx, |buffer, cx| {
        buffer.update_from_editor(&Rope::from_str(text), origin, cx)
    });
    cx.run_until_parked();
}

fn rename_first_row(cx: &mut TestAppContext, item: &Entity<TreeItem>, name: &'static str) {
    let levels = item.read_with(cx, |item, _| item.setup().levels.clone());
    levels.update(cx, |levels, cx| {
        let first = levels.rows()[0].id;
        levels.rename(first, name.into(), cx)
    });
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_untitled_project_comes_back_as_it_was_left(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let db = launch(cx, dir.path());

    // The first time, a fresh 🔬 tab's project, kept in the journal alone:
    // its tab shows Zed's unsaved dot.
    let item = open_key(cx, ProjectKey::Untitled);
    assert!(is_fresh(&layout_of(cx, &item)));
    assert_eq!(typed(cx, &item), layout_of(cx, &item).to_toml());
    assert_eq!(indicator(cx, &item), Some(Severity::Unsaved));

    // A layout run once, so that it has a revision, a row renamed since,
    // and then text typed that isn't a layout.
    let tree_layout = item.read_with(cx, |item, _| item.layout().clone());
    tree_layout.update(cx, |layout, cx| layout.set_layout(full_layout(), cx));
    let run = item.read_with(cx, |item, _| item.run().clone());
    run.update(cx, |run, cx| run.toggle(cx));
    cx.run_until_parked();
    let revision = item.read_with(cx, |item, cx| {
        let revision = item.revision().read(cx);
        (revision.number(), revision.hash().clone())
    });
    rename_first_row(cx, &item, "Kept");
    let kept = layout_of(cx, &item);
    let broken = format!("{}\n[[rows]\n", typed(cx, &item));
    type_over(cx, &item, &broken);
    drop((tree_layout, run));

    // After a relaunch, all of it is back as it was: the text as typed,
    // the layout the rows held, the revision; the run paused, as the
    // rename paused it.
    let _db = relaunch(cx, item, db);
    let item = open_key(cx, ProjectKey::Untitled);
    assert_eq!(typed(cx, &item), broken);
    assert_eq!(layout_of(cx, &item), kept);
    item.read_with(cx, |item, cx| {
        assert!(item.layout().read(cx).error().is_some());
        let restored = item.revision().read(cx);
        assert!(restored.is_shown());
        assert_eq!((restored.number(), restored.hash().clone()), revision);
        assert!(!item.run().read(cx).is_running());
    });
    assert_eq!(indicator(cx, &item), Some(Severity::Unsaved));
}

#[gpui_kit::test]
fn a_project_left_playing_plays_again_as_it_opens(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let mut db = launch(cx, dir.path());
    let path = dir.path().join("playing.toml");
    std::fs::write(&path, full_layout().to_toml()).unwrap();
    let key = ProjectKey::file(&path);
    let run = |cx: &mut TestAppContext, item: &Entity<TreeItem>| {
        item.read_with(cx, |item, _| item.run().clone())
    };
    let playing = |cx: &mut TestAppContext, item: &Entity<TreeItem>| {
        item.read_with(cx, |item, cx| item.run().read(cx).is_running())
    };
    let revision = |cx: &mut TestAppContext, item: &Entity<TreeItem>| {
        item.read_with(cx, |item, cx| {
            let revision = item.revision().read(cx);
            (revision.number(), revision.hash().clone())
        })
    };
    let toggle = |cx: &mut TestAppContext, item: &Entity<TreeItem>| {
        run(cx, item).update(cx, |run, cx| run.toggle(cx));
        cx.run_until_parked();
    };
    let continue_playing = |cx: &mut TestAppContext, on: bool| {
        cx.update(|cx| {
            settings::user_settings(cx).update(cx, |user, cx| user.set_continue_playing(on, cx))
        })
    };

    // Played, then the app stopped: opened again, it plays, on the same
    // revision, which the run didn't move on.
    let item = open_key(cx, key.clone());
    assert!(!playing(cx, &item));
    toggle(cx, &item);
    assert!(playing(cx, &item));
    let played = revision(cx, &item);
    db = relaunch(cx, item, db);
    let item = open_key(cx, key.clone());
    assert!(playing(cx, &item));
    assert_eq!(revision(cx, &item), played);
    item.read_with(cx, |item, cx| {
        assert!(item.run().read(cx).running_since().is_some())
    });

    // Paused, it opens paused.
    toggle(cx, &item);
    assert!(!playing(cx, &item));
    db = relaunch(cx, item, db);
    let item = open_key(cx, key.clone());
    assert!(!playing(cx, &item));

    // With "Continue playing on open" off, a project left playing opens
    // paused.
    toggle(cx, &item);
    continue_playing(cx, false);
    db = relaunch(cx, item, db);
    let item = open_key(cx, key.clone());
    assert!(!playing(cx, &item));

    // Back on, a layout changed meanwhile, as in its file, opens paused, as
    // any change pauses it.
    continue_playing(cx, true);
    toggle(cx, &item);
    assert!(playing(cx, &item));
    db = relaunch(cx, item, db);
    let changed = file_text(&path).replacen("Sources", "Changed", 1);
    std::fs::write(&path, changed).unwrap();
    let item = open_key(cx, key);
    assert!(!playing(cx, &item));
    assert!(layout_of(cx, &item).to_toml().contains("Changed"));
    drop((item, db));
}

#[gpui_kit::test]
fn a_project_opens_on_the_journal_ahead_of_its_file_and_writes_it(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let db = launch(cx, dir.path());
    let path = dir.path().join("ahead.toml");
    std::fs::write(&path, full_layout().to_toml()).unwrap();

    // A change the app stopped before writing: the journal has it, the
    // file doesn't. A project with a file shows no dot meanwhile.
    let item = open_key(cx, ProjectKey::file(&path));
    assert_eq!(indicator(cx, &item), None);
    rename_first_row(cx, &item, "Journaled");
    assert_eq!(indicator(cx, &item), None);
    let journaled = layout_of(cx, &item);
    assert!(!file_text(&path).contains("Journaled"));

    // Opened again, the project shows the journal's state and writes it.
    let _db = relaunch(cx, item, db);
    let item = open_key(cx, ProjectKey::file(&path));
    assert_eq!(layout_of(cx, &item), journaled);
    assert_eq!(file_text(&path), journaled.to_toml());
    assert_eq!(indicator(cx, &item), None);
}

#[gpui_kit::test]
fn a_project_file_changed_under_unwritten_changes_is_a_conflict(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let db = launch(cx, dir.path());
    let path = dir.path().join("conflict.toml");
    std::fs::write(&path, full_layout().to_toml()).unwrap();
    let item = open_key(cx, ProjectKey::file(&path));
    rename_first_row(cx, &item, "Mine");
    let mine = layout_of(cx, &item);

    // While the app was down, something else changed the file.
    let _db = relaunch(cx, item, db);
    let theirs = full_layout().to_toml().replace("Sources", "Theirs, longer");
    std::fs::write(&path, &theirs).unwrap();

    // The project keeps the journal's state and leaves the file alone, its
    // tab showing the conflict dot, until one is picked.
    let item = open_key(cx, ProjectKey::file(&path));
    assert_eq!(layout_of(cx, &item), mine);
    assert_eq!(file_text(&path), theirs);
    assert_eq!(indicator(cx, &item), Some(Severity::Warning));
    let text = state(cx, &item).read_with(cx, |state, cx| state.text(cx).clone());
    text.update(cx, |text, cx| text.overwrite(cx));
    cx.run_until_parked();
    assert_eq!(file_text(&path), mine.to_toml());
    assert_eq!(indicator(cx, &item), None);
}

#[gpui_kit::test]
fn save_as_gives_the_untitled_project_a_file(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let db = launch(cx, dir.path());
    let item = open_key(cx, ProjectKey::Untitled);
    let tree_layout = item.read_with(cx, |item, _| item.layout().clone());
    tree_layout.update(cx, |layout, cx| layout.set_layout(full_layout(), cx));
    cx.run_until_parked();
    drop(tree_layout);
    let state = state(cx, &item);
    let events = Rc::new(RefCell::new(Vec::new()));
    let _events = cx.update(|cx| {
        let events = events.clone();
        cx.subscribe(&state, move |_, event: &ProjectStateEvent, _| {
            events.borrow_mut().push(event.clone())
        })
    });

    // Saved, the project is kept in its file, and under it in the journal.
    let path = dir.path().join("Saved.toml");
    state
        .update(cx, |state, cx| state.save_as(path.clone(), cx))
        .detach();
    cx.run_until_parked();
    let path = workspace::normalize_path(&path);
    assert_eq!(Layout::parse(&file_text(&path)), Ok(full_layout()));
    assert_eq!(
        state.read_with(cx, |state, _| state.key().clone()),
        ProjectKey::File(path.clone())
    );
    assert_eq!(
        *events.borrow(),
        [ProjectStateEvent::Saved {
            from: ProjectKey::Untitled
        }]
    );
    assert_eq!(indicator(cx, &item), None);
    drop(state);

    // The untitled project starts anew; the saved one opens from its file.
    let _db = relaunch(cx, item, db);
    let untitled = open_key(cx, ProjectKey::Untitled);
    assert!(is_fresh(&layout_of(cx, &untitled)));
    let saved = open_key(cx, ProjectKey::File(path));
    assert_eq!(layout_of(cx, &saved), full_layout());
}

#[gpui_kit::test]
fn a_projects_file_follows_its_name(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let dir = std::fs::canonicalize(dir.path()).unwrap();
    let _db = launch(cx, &dir);
    let path = dir.join("trial.toml");
    let named = Layout {
        name: Some("Trial".into()),
        ..full_layout()
    };
    std::fs::write(&path, named.to_toml()).unwrap();
    let item = open_key(cx, ProjectKey::file(&path));
    let state = state(cx, &item);
    let events = Rc::new(RefCell::new(Vec::new()));
    let _events = cx.update(|cx| {
        let events = events.clone();
        cx.subscribe(&state, move |_, event: &ProjectStateEvent, _| {
            events.borrow_mut().push(event.clone())
        })
    });
    let key = |cx: &mut TestAppContext| state.read_with(cx, |state, _| state.key().clone());
    let document = |cx: &mut TestAppContext| {
        state.read_with(cx, |state, cx| state.text(cx).read(cx).id().clone())
    };

    // Renamed, the project says so at once, and its file stays until its
    // next write.
    state.update(cx, |state, cx| state.rename("Vitamin Trial".into(), cx));
    cx.run_until_parked();
    assert_eq!(*events.borrow(), [ProjectStateEvent::Named]);
    assert!(path.exists());

    // Then it moves to the file named for the name: written there, and gone
    // from the old one, its journal id the new file's.
    cx.executor().advance_clock(AUTOSAVE_DELAY);
    cx.run_until_parked();
    let moved = dir.join("vitamin-trial.toml");
    assert!(!path.exists());
    let text = file_text(&moved);
    assert!(text.starts_with("name = \"Vitamin Trial\"\n"), "{text}");
    assert_eq!(key(cx), ProjectKey::File(moved.clone()));
    assert_eq!(document(cx), ProjectKey::File(moved.clone()).document_id());
    assert_eq!(
        events.borrow()[1..],
        [ProjectStateEvent::Saved {
            from: ProjectKey::File(path.clone())
        }]
    );

    // A `name` typed in the TOML moves it too, numbered on while another
    // file has the name, in any case.
    std::fs::write(dir.join("Screening.toml"), "").unwrap();
    let text = typed(cx, &item).replace("\"Vitamin Trial\"", "\"Screening\"");
    type_over(cx, &item, &text);
    cx.executor().advance_clock(AUTOSAVE_DELAY);
    cx.run_until_parked();
    let second = dir.join("screening-2.toml");
    assert!(second.exists() && !moved.exists());
    assert_eq!(key(cx), ProjectKey::File(second.clone()));
    assert_eq!(Layout::parse(&file_text(&second)), Ok(layout_of(cx, &item)));

    // A name of the same slug keeps the file it is in.
    events.borrow_mut().clear();
    state.update(cx, |state, cx| state.rename("SCREENING".into(), cx));
    cx.executor().advance_clock(AUTOSAVE_DELAY);
    cx.run_until_parked();
    assert_eq!(*events.borrow(), [ProjectStateEvent::Named]);
    assert_eq!(key(cx), ProjectKey::File(second.clone()));
    assert!(file_text(&second).starts_with("name = \"SCREENING\"\n"));
}
