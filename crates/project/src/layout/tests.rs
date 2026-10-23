use super::{Kept, Layout, LayoutRow};
use crate::analyses::Analysis;
use crate::groups::{Group, GroupSet, Item, Tree};
use crate::level::LevelKind;

/// A row with `boxes` on it: on an AI analysis row, which runs no
/// analysis, none.
fn row(id: usize, kind: Option<LevelKind>, boxes: &[&str]) -> LayoutRow {
    let boxes = Some(boxes.iter().map(|key| key.to_string()).collect());
    LayoutRow {
        id,
        name: format!("{id} Retinol Uppsala"),
        kind,
        data_sources: (kind == Some(LevelKind::DataSources))
            .then(|| boxes.clone())
            .flatten(),
        prompts: (kind == Some(LevelKind::AiClassifiers))
            .then_some(boxes)
            .flatten(),
        analysis: (kind == Some(LevelKind::AiAnalysis)).then_some(None),
        keep: None,
    }
}

fn rows() -> Vec<LayoutRow> {
    vec![
        row(
            1,
            Some(LevelKind::DataSources),
            &["/api/datasources/import/pubmed"],
        ),
        row(2, Some(LevelKind::AiClassifiers), &["a", "b"]),
        row(4, None, &[]),
        row(3, Some(LevelKind::AiAnalysis), &[]),
    ]
}

fn sample() -> Layout {
    Layout {
        tree: Tree::new(rows()),
    }
}

fn rows_of(layout: &Layout) -> Vec<&LayoutRow> {
    layout.rows()
}

/// [`sample`]'s rows, the AI Classifiers row and the new row under it in a
/// set of two tabs, Group 2 holding them, and Group 3 a copy, rows 5 and
/// 6.
fn grouped() -> Layout {
    let rows = rows();
    let items = |rows: &[LayoutRow]| rows.iter().cloned().map(Item::Row).collect();
    let copies = [
        LayoutRow {
            id: 5,
            ..rows[1].clone()
        },
        LayoutRow {
            id: 6,
            ..rows[2].clone()
        },
    ];
    let set = GroupSet {
        groups: vec![
            Group::new(2, items(&rows[1..3])),
            Group::new(3, items(&copies)),
        ],
    };
    Layout {
        tree: Tree {
            top: GroupSet {
                groups: vec![Group::new(
                    1,
                    vec![
                        Item::Row(rows[0].clone()),
                        Item::Set(set),
                        Item::Row(rows[3].clone()),
                    ],
                )],
            },
        },
    }
}

/// The items of a JSON `"rows"` by their ids, a set's as its groups,
/// "G<id>[…]", in braces: "1 {G2[2 4] G3[5 6]} 3".
fn outline(items: &serde_json::Value) -> String {
    let items = items.as_array().expect("a list of rows");
    let outlined: Vec<String> = items
        .iter()
        .map(|item| match item.get("groups") {
            Some(groups) => format!("{{{}}}", tabs(groups)),
            None => item["id"].to_string(),
        })
        .collect();
    outlined.join(" ")
}

fn tabs(groups: &serde_json::Value) -> String {
    let groups = groups.as_array().expect("a list of groups");
    let outlined: Vec<String> = groups
        .iter()
        .map(|group| format!("G{}[{}]", group["id"], outline(&group["rows"])))
        .collect();
    outlined.join(" ")
}

#[test]
fn a_set_of_groups_is_an_item_among_the_rows() {
    let layout = grouped();
    let json = layout.to_json();
    assert_eq!(Layout::parse(&json), Ok(layout.clone()));
    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(outline(&value["rows"]), "1 {G2[2 4] G3[5 6]} 3");
    let keys = |value: &serde_json::Value| -> Vec<String> {
        value.as_object().unwrap().keys().cloned().collect()
    };
    assert_eq!(keys(&value), ["rows"]);
    assert_eq!(keys(&value["rows"][1]), ["groups"]);
    assert_eq!(keys(&value["rows"][1]["groups"][0]), ["id", "name", "rows"]);
    assert!(
        json.contains(
            "    {\n      \"groups\": [\n        {\n          \"id\": 2,\n          \
             \"name\": \"Group 2\",\n          \"rows\": [\n"
        ),
        "{json}"
    );
    // Every tab's rows, and the rows of the first tabs.
    let ids: Vec<usize> = rows_of(&layout).iter().map(|row| row.id).collect();
    assert_eq!(ids, [1, 2, 4, 5, 6, 3]);
    let first: Vec<usize> = layout.first_tabs().iter().map(|row| row.id).collect();
    assert_eq!(first, [1, 2, 4, 3]);
}

#[test]
fn the_top_level_is_the_default_group_or_its_set() {
    // As it starts, its rows, as before there were groups.
    let json = sample().to_json();
    assert!(!json.contains("groups"), "{json}");
    let layout =
        Layout::parse(r#"{ "rows": [{ "id": 1, "kind": "data_sources" }, { "id": 2 }] }"#).unwrap();
    assert_eq!(layout.tree.top.groups.len(), 1);
    assert_eq!(layout.tree.top.groups[0].id, 1);
    assert_eq!(layout.tree.top.groups[0].name.as_ref(), "Group 1");
    // In a set of tabs, the set, Group 1 first, its id and name kept.
    let mut layout = sample();
    let copy = Group::new(2, rows().into_iter().map(Item::Row).collect());
    layout.tree.top.groups.push(copy);
    let json = layout.to_json();
    assert!(
        json.starts_with(
            "{\n  \"groups\": [\n    {\n      \"id\": 1,\n      \"name\": \"Group 1\",\n      \
             \"rows\": ["
        ),
        "{json}"
    );
    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(tabs(&value["groups"]), "G1[1 2 4 3] G2[1 2 4 3]");
    assert!(Layout::parse(&json).is_err_and(|error| error.contains("two rows have the id 1")));
    // Renamed, alone, likewise.
    let mut layout = sample();
    layout.tree.top.groups[0].name = "Everything".into();
    let json = layout.to_json();
    assert!(json.starts_with("{\n  \"groups\": ["), "{json}");
    assert_eq!(Layout::parse(&json), Ok(layout));
}

#[test]
fn the_module_docs_example_is_a_layout_written_as_it_is() {
    let source = include_str!("mod.rs");
    let start = source.find("//! ```json\n").expect("an example") + "//! ```json\n".len();
    let end = start + source[start..].find("//! ```\n").expect("its end");
    let example: String = source[start..end]
        .lines()
        .map(|line| line.strip_prefix("//! ").unwrap_or("").to_string() + "\n")
        .collect();
    let layout = Layout::parse(&example).expect("a layout");
    assert_eq!(layout.to_json(), example);
    let names: Vec<_> = layout
        .tree
        .groups()
        .iter()
        .map(|group| group.name.to_string())
        .collect();
    assert_eq!(names, ["Group 1", "Screening", "Group 3"]);
    assert_eq!(layout.tree.paths().len(), 2);
}

#[test]
fn sets_of_groups_that_dont_fit_the_schema_are_no_layout() {
    let first = r#"{ "id": 1, "kind": "data_sources" }"#;
    let tab = |id: usize, rows: &str| format!(r#"{{ "id": {id}, "rows": [{rows}] }}"#);
    let set = |tabs: &[String]| format!(r#"{{ "groups": [{}] }}"#, tabs.join(", "));
    let cases = [
        (
            format!(
                r#"{{ "rows": [{first}, {}] }}"#,
                set(&[tab(2, r#"{ "id": 2 }"#)])
            ),
            "group 2: a set of groups has two or more",
        ),
        (
            format!(
                r#"{{ "rows": [{first}, {}] }}"#,
                set(&[tab(2, r#"{ "id": 2 }"#), tab(3, "")])
            ),
            "group 3: holds no rows",
        ),
        (
            format!(
                r#"{{ "rows": [{first}, {}] }}"#,
                set(&[tab(2, r#"{ "id": 2 }"#), tab(2, r#"{ "id": 3 }"#)])
            ),
            "two groups have the id 2",
        ),
        (
            format!(
                r#"{{ "rows": [{first}, {}] }}"#,
                set(&[tab(1, r#"{ "id": 2 }"#), tab(3, r#"{ "id": 3 }"#)])
            ),
            "two groups have the id 1",
        ),
        (
            format!(
                r#"{{ "rows": [{first}, {}] }}"#,
                set(&[tab(4294967296, r#"{ "id": 2 }"#), tab(3, r#"{ "id": 3 }"#)])
            ),
            "group 4294967296: an id is at most 4294967295",
        ),
        // On every way through the tabs, a data sources row first,
        // alone, and a row after it.
        (
            format!(
                r#"{{ "rows": [{}, {{ "id": 9 }}] }}"#,
                set(&[tab(2, first), tab(3, r#"{ "id": 3 }"#)])
            ),
            "the first row is the data sources'",
        ),
        (
            format!(
                r#"{{ "rows": [{first}, {}] }}"#,
                set(&[
                    tab(2, r#"{ "id": 2 }"#),
                    tab(3, r#"{ "id": 3, "kind": "data_sources" }"#)
                ])
            ),
            "row 3: only the first row holds data sources",
        ),
        (
            format!(
                r#"{{ "rows": [{}] }}"#,
                set(&[
                    tab(2, &format!(r#"{first}, {{ "id": 2 }}"#)),
                    tab(3, r#"{ "id": 3, "kind": "data_sources" }"#)
                ])
            ),
            "a row must follow the data sources'",
        ),
        (
            format!(
                r#"{{ "rows": [{first}, {}] }}"#,
                set(&[tab(2, r#"{ "id": 2 }"#), tab(3, r#"{ "id": 2 }"#)])
            ),
            "two rows have the id 2",
        ),
        (
            format!(r#"{{ "rows": [{first}, {{ "groups": [{{ "id": 2 }}] }}] }}"#),
            "missing field `rows`",
        ),
        (
            format!(
                r#"{{ "rows": [{first}, {{ "groups": [{{ "id": 2, "rows": [], "colour": 1 }}] }}] }}"#
            ),
            "unknown field `colour`",
        ),
        (
            format!(r#"{{ "rows": [{first}, {{ "id": 2 }}], "groups": [] }}"#),
            r#"the top level has "rows" or "groups", not both"#,
        ),
        (r#"{ "groups": [] }"#.into(), "there are no groups"),
        (
            format!(r#"{{ "groups": [{}, {}] }}"#, tab(1, first), tab(2, "")),
            "group 2: holds no rows",
        ),
    ];
    for (json, error) in cases {
        let parsed = Layout::parse(&json);
        assert!(
            parsed.as_ref().is_err_and(|got| got.contains(error)),
            "{json}: {parsed:?}, expected {error:?}"
        );
    }
    // A set whose tabs each start with a data sources row, at the top
    // or not, and a group and a row with the same id, are a layout.
    for json in [
        format!(
            r#"{{ "rows": [{}, {{ "id": 9 }}] }}"#,
            set(&[
                tab(2, first),
                tab(3, r#"{ "id": 3, "kind": "data_sources" }"#)
            ])
        ),
        format!(
            r#"{{ "groups": [{}, {}] }}"#,
            tab(1, &format!(r#"{first}, {{ "id": 2 }}"#)),
            tab(7, r#"{ "id": 3, "kind": "data_sources" }, { "id": 4 }"#)
        ),
    ] {
        assert!(Layout::parse(&json).is_ok(), "{json}");
    }
}

#[test]
fn a_layout_round_trips_through_its_json() {
    let layout = sample();
    let json = layout.to_json();
    assert_eq!(Layout::parse(&json), Ok(layout));
    assert!(
        json.starts_with("{\n  \"rows\": [\n    {\n      \"id\": 1,\n      \"name\": "),
        "{json}"
    );
    assert!(json.ends_with("]\n}\n"), "{json}");
    for kind in [
        r#""kind": "data_sources""#,
        r#""kind": "ai_classifier""#,
        r#""kind": "ai_analysis""#,
        r#""kind": null"#,
    ] {
        assert!(json.contains(kind), "{kind} in {json}");
    }
    // A new row has no list, and an AI analysis row with no analysis a
    // null one.
    let new_row = &json[json.find(r#""id": 4"#).unwrap()..json.find(r#""id": 3"#).unwrap()];
    assert!(!new_row.contains("prompts"), "{new_row}");
    assert!(!new_row.contains("analysis\""), "{new_row}");
    assert!(
        json.ends_with("\"analysis\": null\n    }\n  ]\n}\n"),
        "{json}"
    );
}

#[test]
fn an_ai_analysis_row_runs_its_analysis_or_none() {
    let first = r#"{ "id": 1, "kind": "data_sources", "data_sources": ["a"] }"#;
    let analysis = |row: &str| {
        let layout = Layout::parse(&format!(r#"{{ "rows": [{first}, {row}] }}"#)).unwrap();
        (layout.rows()[1].analysis, layout.can_run())
    };
    // Its analysis is a box, under the sources' boxes.
    assert_eq!(
        analysis(r#"{ "id": 2, "kind": "ai_analysis", "analysis": "ai_filter" }"#),
        (Some(Some(Analysis::AiFilter)), true)
    );
    // `null` is none, as a missing "analysis" is, and leaves no box.
    assert_eq!(
        analysis(r#"{ "id": 2, "kind": "ai_analysis", "analysis": null }"#),
        (Some(None), false)
    );
    assert_eq!(
        analysis(r#"{ "id": 2, "kind": "ai_analysis" }"#),
        (None, false)
    );
    let mut layout = sample();
    if let Item::Row(row) = &mut layout.tree.top.groups[0].items[3] {
        row.analysis = Some(Some(Analysis::AiFilter));
    }
    let json = layout.to_json();
    assert!(json.contains(r#""analysis": "ai_filter""#), "{json}");
    assert!(!json.contains("keep"), "{json}");
    assert_eq!(Layout::parse(&json), Ok(layout.clone()));

    // Running the AI filter, it lists the answers it keeps.
    if let Item::Row(row) = &mut layout.tree.top.groups[0].items[3] {
        row.keep = Some(vec![
            Kept {
                row: 2,
                prompt: "a".into(),
                answers: vec!["yes".into(), "maybe".into()],
                includes: None,
                regex: None,
                judge: None,
                from: None,
                to: None,
            },
            Kept {
                row: 2,
                prompt: "b".into(),
                answers: Vec::new(),
                includes: None,
                regex: None,
                judge: Some("adults".into()),
                from: None,
                to: None,
            },
            Kept {
                row: 2,
                prompt: "c".into(),
                answers: Vec::new(),
                includes: None,
                regex: None,
                judge: None,
                from: Some(3),
                to: Some(8),
            },
        ]);
    }
    let json = layout.to_json();
    assert!(
        json.contains(
            "\"keep\": [\n        {\n          \"row\": 2,\n          \"prompt\": \"a\",\n          \
             \"answers\": [\n            \"yes\",\n            \"maybe\"\n          ]\n        },\n        \
             {\n          \"row\": 2,\n          \"prompt\": \"b\",\n          \"judge\": \"adults\"\n        },\n        \
             {\n          \"row\": 2,\n          \"prompt\": \"c\",\n          \"from\": 3,\n          \"to\": 8\n        }\n      ]"
        ),
        "{json}"
    );
    assert_eq!(Layout::parse(&json), Ok(layout));
}

#[test]
fn a_missing_name_list_or_kind_is_empty() {
    let layout =
        Layout::parse(r#"{ "rows": [{ "id": 1, "kind": "data_sources" }, { "id": 2 }] }"#).unwrap();
    let rows = rows_of(&layout);
    assert_eq!(rows[0].name, "");
    assert_eq!(rows[0].data_sources, None);
    assert_eq!(rows[1].kind, None);
}

#[test]
fn json_that_doesnt_fit_the_schema_is_no_layout() {
    let first = r#"{ "id": 1, "kind": "data_sources" }"#;
    let cases = [
        (String::new(), "EOF while parsing"),
        (r#"{ "rows": [ "#.into(), "EOF while parsing"),
        (r#"{ "rows": [] }"#.into(), "there are no rows"),
        (
            r#"{ "rows": [{ "id": 1, "kind": "ai_classifier" }, { "id": 2 }] }"#.into(),
            "the first row is the data sources'",
        ),
        (
            format!(r#"{{ "rows": [{first}] }}"#),
            "a row must follow the data sources'",
        ),
        (
            format!(r#"{{ "rows": [{first}, {{ "id": 1 }}] }}"#),
            "two rows have the id 1",
        ),
        (
            format!(r#"{{ "rows": [{first}, {{ "id": 2, "kind": "data_sources" }}] }}"#),
            "row 2: only the first row holds data sources",
        ),
        (
            format!(r#"{{ "rows": [{first}, {{ "id": 2, "data_sources": [] }}] }}"#),
            r#"row 2: only the data sources' row has "data_sources""#,
        ),
        (
            r#"{ "rows": [{ "id": 1, "kind": "data_sources", "prompts": [] }, { "id": 2 }] }"#
                .into(),
            r#"row 1: only AI Classifier rows have "prompts""#,
        ),
        (
            format!(
                r#"{{ "rows": [{first}, {{ "id": 2, "kind": "ai_analysis", "prompts": [] }}] }}"#
            ),
            r#"row 2: only AI Classifier rows have "prompts""#,
        ),
        (
            format!(
                r#"{{ "rows": [{first}, {{ "id": 2, "kind": "ai_classifier", "analysis": null }}] }}"#
            ),
            r#"row 2: only AI analysis rows have "analysis""#,
        ),
        (
            format!(
                r#"{{ "rows": [{first}, {{ "id": 2, "kind": "ai_analysis", "analysis": null, "keep": [] }}] }}"#
            ),
            r#"row 2: only rows running the AI filter have "keep""#,
        ),
        (
            format!(
                r#"{{ "rows": [{first}, {{ "id": 2, "kind": "ai_analysis", "analysis": "ai_filter", "keep": [{{ "row": 3, "prompt": "a", "includes": "x", "regex": "x" }}] }}] }}"#
            ),
            r#"row 2: keeps prompt a by one of "includes", "regex" and "judge""#,
        ),
        (
            format!(
                r#"{{ "rows": [{first}, {{ "id": 2, "kind": "ai_analysis", "analysis": "ai_filter", "keep": [{{ "row": 3, "answers": [] }}] }}] }}"#
            ),
            "missing field `prompt`",
        ),
        (
            format!(
                r#"{{ "rows": [{first}, {{ "id": 2, "kind": "ai_analysis", "analysis": "summary" }}] }}"#
            ),
            "unknown variant `summary`",
        ),
        (
            format!(r#"{{ "rows": [{first}, {{ "id": 2, "kind": "ai_classifiers" }}] }}"#),
            "unknown variant `ai_classifiers`",
        ),
        (
            format!(r#"{{ "rows": [{first}, {{ "id": 2, "colour": "red" }}] }}"#),
            "unknown field `colour`",
        ),
        (
            format!(r#"{{ "rows": [{first}, {{ "id": -2 }}] }}"#),
            "invalid value",
        ),
        (
            format!(r#"{{ "rows": [{first}, {{ "id": 4294967296 }}] }}"#),
            "row 4294967296: an id is at most 4294967295",
        ),
        (
            format!(r#"{{ "rows": [{first}, {{ "id": 2 }}], "edges": [] }}"#),
            "unknown field `edges`",
        ),
    ];
    for (json, error) in cases {
        let parsed = Layout::parse(&json);
        assert!(
            parsed.as_ref().is_err_and(|got| got.contains(error)),
            "{json}: {parsed:?}, expected {error:?}"
        );
    }
}

#[test]
fn a_layout_runs_with_boxes_on_its_first_two_rows_on_some_way() {
    let layout = sample();
    assert!(layout.can_run());
    let mut rows = rows();
    rows.swap(1, 2);
    let mut layout = Layout {
        tree: Tree::new(rows.clone()),
    };
    assert!(!layout.can_run(), "a row without boxes under the sources");
    // A tab with the AI Classifiers row under the sources runs.
    let tab = Group::new(
        2,
        vec![Item::Row(LayoutRow {
            id: 9,
            ..rows[2].clone()
        })],
    );
    let lone = Group::new(3, vec![Item::Row(rows.remove(1))]);
    let group = &mut layout.tree.top.groups[0];
    group.items[1] = Item::Set(GroupSet {
        groups: vec![lone, tab],
    });
    assert!(layout.can_run(), "{}", layout.to_json());
    let mut layout = sample();
    if let Item::Row(sources) = &mut layout.tree.top.groups[0].items[0] {
        sources.data_sources = Some(Vec::new());
    }
    assert!(!layout.can_run(), "no source on");
}
