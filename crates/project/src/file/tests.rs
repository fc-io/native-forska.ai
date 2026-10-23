use std::path::Path;

use gpui_kit::component::input::Rope;
use gpui_kit::{AppContext as _, Entity, TestAppContext};

use super::{
    Layout, TreeItem, UNTITLED_PROJECT_NAME, WRITE_INTERVAL, create_project_file, read_project_file,
};
use crate::{
    ai_classifiers::SAMPLE_PROMPTS, analyses::Analysis, data_sources::SAMPLE_IMPORT_ROUTES,
    level::LevelKind,
};

/// The id of the first sample prompt, whose answers are yes, no or maybe.
const PROMPT: &str = "4530d7df-19f1-42ad-8d60-7d2e6498c29a";

/// A layout with everything a project file holds: named rows, a set of
/// two tabs, data sources on, a prompt included and an AI filter keeping
/// some of its answers.
fn full_layout() -> Layout {
    let route = |ix: usize| SAMPLE_IMPORT_ROUTES[ix].1;
    assert!(SAMPLE_PROMPTS.contains(PROMPT));
    let text = format!(
        r#"{{
  "rows": [
    {{ "id": 1, "name": "Sources", "kind": "data_sources",
       "data_sources": ["{}", "{}"] }},
    {{ "groups": [
      {{ "id": 2, "name": "Screening", "rows": [
        {{ "id": 2, "name": "Screen", "kind": "ai_classifier", "prompts": ["{PROMPT}"] }}
      ] }},
      {{ "id": 3, "name": "Group 3", "rows": [
        {{ "id": 7, "name": "Undecided", "kind": null }}
      ] }}
    ] }},
    {{ "id": 9, "name": "Filter", "kind": "ai_analysis", "analysis": "ai_filter",
       "keep": [{{ "row": 2, "prompt": "{PROMPT}", "answers": ["yes", "maybe"] }}] }}
  ]
}}"#,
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
    let path = dir.path().join(UNTITLED_PROJECT_NAME);
    let layout = create_project_file(&path).unwrap();
    assert_eq!(file_text(&path), layout.to_json());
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
        assert!(row.keep.is_none() && row.analysis.flatten().is_none());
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
    let path = dir.path().join("project.json");
    let missing = read_project_file(&path).unwrap_err();
    assert!(!missing.is_empty());

    std::fs::write(&path, "{").unwrap();
    let broken = read_project_file(&path).unwrap_err();
    assert!(broken.contains("EOF"), "{broken}");

    std::fs::write(&path, r#"{"rows": []}"#).unwrap();
    assert_eq!(
        read_project_file(&path),
        Err("there are no rows".to_string())
    );
    std::fs::write(&path, r#"{"panes": []}"#).unwrap();
    assert!(read_project_file(&path).unwrap_err().contains("panes"));
}

/// A 🔬 tab on the project in a file at `path` holding `layout`.
fn open(cx: &mut TestAppContext, path: &Path, layout: Layout) -> Entity<TreeItem> {
    std::fs::write(path, layout.to_json()).unwrap();
    let path = path.to_path_buf();
    let item = cx.new(|cx| TreeItem::for_project(path, layout, cx));
    cx.run_until_parked();
    item
}

#[gpui_kit::test]
fn a_project_files_layout_applies_in_full(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("full.json");
    let layout = full_layout();
    let item = open(cx, &path, layout.clone());

    cx.read(|cx| {
        let item = item.read(cx);
        let setup = item.setup();
        // What the rows hold is the file's layout, every part of it.
        assert_eq!(item.layout().read(cx).layout(), &layout);
        assert_eq!(
            item.layout().read(cx).text().read(cx).text().to_string(),
            layout.to_json()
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
                (7, "Undecided".into(), false),
                (9, "Filter".into(), false),
            ]
        );
        assert_eq!(levels.group_count(), 3);
        assert_eq!(setup.data_sources.read(cx).enabled_sources(1).count(), 2);
        assert_eq!(setup.ai_classifiers.read(cx).included_prompts(2).count(), 1);
        assert_eq!(
            setup.analyses.read(cx).analysis(9),
            Some(Analysis::AiFilter)
        );
        // Nothing changed, so nothing is written.
        assert!(item.project_file().unwrap().read(cx).is_written(cx));
    });

    // Rows made later are numbered on from the file's.
    let id = item.update(cx, |item, cx| {
        let levels = item.setup().levels.clone();
        levels.update(cx, |levels, cx| levels.insert_next_to(9, true, cx))
    });
    assert_eq!(id, Some(10));
}

#[gpui_kit::test]
fn changes_write_the_file_back_at_most_every_interval(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("edits.json");
    let item = open(cx, &path, full_layout());
    let (levels, tree_layout) = item.read_with(cx, |item, _| {
        (item.setup().levels.clone(), item.layout().clone())
    });
    let layout = |cx: &mut TestAppContext| tree_layout.read_with(cx, |l, _| l.layout().clone());
    let rename = |name: &'static str, cx: &mut TestAppContext| {
        levels.update(cx, |levels, cx| levels.rename(1, name.into(), cx));
        cx.run_until_parked();
    };

    // A change is written once the interval has passed, not before.
    rename("First", cx);
    let before = file_text(&path);
    assert!(!before.contains("First"));
    cx.executor().advance_clock(WRITE_INTERVAL / 2);
    rename("Second", cx);
    assert_eq!(file_text(&path), before);
    cx.executor().advance_clock(WRITE_INTERVAL / 2);
    cx.run_until_parked();
    assert_eq!(file_text(&path), layout(cx).to_json());
    assert!(file_text(&path).contains("Second"));
    assert_eq!(Layout::parse(&file_text(&path)), Ok(layout(cx)));

    // While the JSON view's text doesn't parse, nothing is written.
    let text = tree_layout.read_with(cx, |l, _| l.text().clone());
    let origin = item.entity_id();
    let edit = |json: String, cx: &mut TestAppContext| {
        text.update(cx, |text, cx| {
            text.update_from_editor(&Rope::from_str(&json), origin, cx)
        });
        cx.run_until_parked();
    };
    let written = file_text(&path);
    edit(written.replace("\"Second\"", "\"Third\""), cx);
    edit(written.replace("\"Second\"", "\"Third"), cx);
    cx.executor().advance_clock(WRITE_INTERVAL * 4);
    cx.run_until_parked();
    assert_eq!(file_text(&path), written);

    // Once it parses again, its layout is written.
    edit(written.replace("\"Second\"", "\"Fourth\""), cx);
    cx.executor().advance_clock(WRITE_INTERVAL);
    cx.run_until_parked();
    assert!(file_text(&path).contains("\"Fourth\""));
    assert_eq!(file_text(&path), layout(cx).to_json());

    // A flush, as the window closes, writes at once.
    rename("Fifth", cx);
    let file = item.read_with(cx, |item, _| item.project_file().unwrap().clone());
    let flush = file.update(cx, |file, cx| file.flush(cx));
    cx.run_until_parked();
    drop(flush);
    assert!(file_text(&path).contains("\"Fifth\""));
    assert!(file.read_with(cx, |file, cx| file.is_written(cx)));
}
