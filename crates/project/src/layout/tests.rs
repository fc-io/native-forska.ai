use super::{Kept, Layout, LayoutRow};
use crate::analyses::compare::{ImportedProject, ProjectKind};
use crate::analyses::{Analysis, MatchBy};
use crate::branches::{Branch, BranchSet, Item, Tree};
use crate::level::LevelKind;

/// A row with `boxes` on it: on an Analysis or transformation row, which runs no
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
        date_ranges: None,
        prompts: (kind == Some(LevelKind::AiClassifiers))
            .then_some(boxes)
            .flatten(),
        analysis: None,
        match_by: None,
        compare_with: None,
        keep: None,
        imported_projects: None,
        model: None,
        human: None,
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
        name: None,
        tree: Tree::new(rows()),
    }
}

fn rows_of(layout: &Layout) -> Vec<&LayoutRow> {
    layout.rows()
}

/// [`sample`]'s rows, the AI Classifiers row and the rows under it in a
/// set of two tabs, Branch 2 holding them, and Branch 3 a copy, rows 5, 6
/// and 7.
fn branched() -> Layout {
    let rows = rows();
    let items = |rows: &[LayoutRow]| rows.iter().cloned().map(Item::Row).collect();
    let copies: Vec<LayoutRow> = rows[1..]
        .iter()
        .zip(5..)
        .map(|(row, id)| LayoutRow { id, ..row.clone() })
        .collect();
    let set = BranchSet {
        branches: vec![
            Branch::new(2, items(&rows[1..])),
            Branch::new(3, items(&copies)),
        ],
    };
    Layout {
        name: None,
        tree: Tree {
            top: BranchSet {
                branches: vec![Branch::new(
                    1,
                    vec![Item::Row(rows[0].clone()), Item::Set(set)],
                )],
            },
        },
    }
}

/// The items of a TOML `rows` by their ids, a set's as its branches,
/// "G<id>[…]", in braces: "1 {B2[2 4 3] B3[5 6 7]}".
fn outline(items: &toml::Value) -> String {
    let items = items.as_array().expect("a list of rows");
    let outlined: Vec<String> = items
        .iter()
        .map(|item| match item.get("branches") {
            Some(branches) => format!("{{{}}}", tabs(branches)),
            None => item["id"].as_integer().unwrap().to_string(),
        })
        .collect();
    outlined.join(" ")
}

fn tabs(branches: &toml::Value) -> String {
    let branches = branches.as_array().expect("a list of branches");
    let outlined: Vec<String> = branches
        .iter()
        .map(|branch| {
            let id = branch["id"].as_integer().unwrap();
            format!("B{id}[{}]", outline(&branch["rows"]))
        })
        .collect();
    outlined.join(" ")
}

/// Asserts that `layout` reads back from its TOML as it is, and that the
/// TOML written from what is read is the same.
#[track_caller]
fn assert_round_trips(layout: &Layout) {
    let toml = layout.to_toml();
    let read = Layout::parse(&toml);
    assert_eq!(read.as_ref(), Ok(layout), "{toml}");
    assert_eq!(read.unwrap().to_toml(), toml);
}

#[test]
fn a_set_of_branches_is_an_item_among_the_rows() {
    let layout = branched();
    assert_round_trips(&layout);
    let toml = layout.to_toml();
    let value: toml::Value = toml::from_str(&toml).unwrap();
    assert_eq!(outline(&value["rows"]), "1 {B2[2 4 3] B3[5 6 7]}");
    let keys = |value: &toml::Value| -> Vec<String> {
        value.as_table().unwrap().keys().cloned().collect()
    };
    assert_eq!(keys(&value), ["rows"]);
    assert_eq!(keys(&value["rows"][1]), ["branches"]);
    assert_eq!(
        keys(&value["rows"][1]["branches"][0]),
        ["id", "name", "rows"]
    );
    assert!(
        toml.contains(
            "\n\n[[rows]]\n\n[[rows.branches]]\nid = 2\nname = \"Branch 2\"\n\n\
             [[rows.branches.rows]]\nid = 2\n"
        ),
        "{toml}"
    );
    assert!(!toml.contains("groups"), "{toml}");
    // Every tab's rows, and the rows of the first tabs.
    let ids: Vec<usize> = rows_of(&layout).iter().map(|row| row.id).collect();
    assert_eq!(ids, [1, 2, 4, 3, 5, 6, 7]);
    let first: Vec<usize> = layout.first_tabs().iter().map(|row| row.id).collect();
    assert_eq!(first, [1, 2, 4, 3]);
}

#[test]
fn groups_from_before_branches_read_as_branches() {
    let toml = branched().to_toml().replace("branches", "groups");
    assert!(toml.contains("[[rows.groups]]\nid = 2\n"), "{toml}");
    assert_eq!(Layout::parse(&toml), Ok(branched()));
    // Named as new groups were, they are named as new branches are; named
    // otherwise, they keep their names.
    let toml = toml
        .replace("name = \"Branch 2\"", "name = \"Group 2\"")
        .replace("name = \"Branch 3\"", "name = \"Group 2\"");
    let layout = Layout::parse(&toml).unwrap();
    let names: Vec<_> = layout
        .tree
        .branches()
        .iter()
        .map(|branch| branch.name.to_string())
        .collect();
    assert_eq!(names, ["Branch 1", "Branch 2", "Group 2"]);
    // So is a top level of them, which is written as `branches`.
    let mut layout = sample();
    layout.tree.top.branches[0].name = "Group 1".into();
    let copy = Branch::new(
        2,
        vec![
            Item::Row(row(9, Some(LevelKind::DataSources), &[])),
            Item::Row(row(8, None, &[])),
        ],
    );
    layout.tree.top.branches.push(copy);
    let toml = layout.to_toml();
    assert!(
        toml.starts_with("[[branches]]\nid = 1\nname = \"Group 1\"\n"),
        "{toml}"
    );
    let read = Layout::parse(&toml.replace("branches", "groups")).unwrap();
    assert_eq!(read.tree.top.branches[0].name.as_ref(), "Branch 1");
    assert!(
        read.to_toml()
            .starts_with("[[branches]]\nid = 1\nname = \"Branch 1\"\n")
    );
    // The default branch alone, renamed so, is the default branch alone
    // again, its `rows`.
    let mut layout = sample();
    layout.tree.top.branches[0].name = "Group 1".into();
    let read = Layout::parse(&layout.to_toml().replace("branches", "groups")).unwrap();
    assert_eq!(read, sample());
    assert!(read.to_toml().starts_with("[[rows]]"));
}

#[test]
fn the_top_level_is_the_default_branch_or_its_set() {
    // As it starts, its rows, as before there were branches.
    let toml = sample().to_toml();
    assert!(!toml.contains("branches"), "{toml}");
    let layout =
        Layout::parse("[[rows]]\nid = 1\nkind = \"data_sources\"\n\n[[rows]]\nid = 2\n").unwrap();
    assert_eq!(layout.tree.top.branches.len(), 1);
    assert_eq!(layout.tree.top.branches[0].id, 1);
    assert_eq!(layout.tree.top.branches[0].name.as_ref(), "Branch 1");
    // In a set of tabs, the set, Branch 1 first, its id and name kept.
    let mut layout = sample();
    let copy = Branch::new(2, rows().into_iter().map(Item::Row).collect());
    layout.tree.top.branches.push(copy);
    let toml = layout.to_toml();
    assert!(
        toml.starts_with(
            "[[branches]]\nid = 1\nname = \"Branch 1\"\n\n[[branches.rows]]\nid = 1\n"
        ),
        "{toml}"
    );
    let value: toml::Value = toml::from_str(&toml).unwrap();
    assert_eq!(tabs(&value["branches"]), "B1[1 2 4 3] B2[1 2 4 3]");
    assert!(Layout::parse(&toml).is_err_and(|error| error.contains("two rows have the id 1")));
    // Renamed, alone, likewise.
    let mut layout = sample();
    layout.tree.top.branches[0].name = "Everything".into();
    let toml = layout.to_toml();
    assert!(
        toml.starts_with("[[branches]]\nid = 1\nname = \"Everything\"\n\n"),
        "{toml}"
    );
    assert_round_trips(&layout);
}

#[test]
fn the_module_docs_example_is_a_layout_written_as_it_is() {
    let source = include_str!("mod.rs");
    let start = source.find("//! ```toml\n").expect("an example") + "//! ```toml\n".len();
    let end = start + source[start..].find("//! ```\n").expect("its end");
    let example: String = source[start..end]
        .lines()
        .map(|line| line.strip_prefix("//! ").unwrap_or("").to_string() + "\n")
        .collect();
    let layout = Layout::parse(&example).expect("a layout");
    assert_eq!(layout.to_toml(), example);
    let names: Vec<_> = layout
        .tree
        .branches()
        .iter()
        .map(|branch| branch.name.to_string())
        .collect();
    assert_eq!(names, ["Branch 1", "Screening", "Branch 3"]);
    assert_eq!(layout.tree.paths().len(), 2);
    assert_eq!(layout.name.as_deref(), Some("Vitamins and outcomes"));
}

#[test]
fn a_projects_name_comes_first_and_reads_back() {
    let layout = Layout {
        name: Some("Åsa's \"Ögon\" study".into()),
        ..sample()
    };
    assert_round_trips(&layout);
    let plain = Layout {
        name: Some("Vitamin trial".into()),
        ..sample()
    };
    let toml = plain.to_toml();
    assert!(
        toml.starts_with("name = \"Vitamin trial\"\n\n[[rows]]\nid = 1\n"),
        "{toml}"
    );
    // Written the same again, the name stays first.
    let again = Layout::parse(&toml).unwrap().to_toml();
    assert_eq!(again, toml);

    // Without a name, as the untitled project and files from before names
    // are, there is none.
    assert_eq!(Layout::parse(&sample().to_toml()).unwrap().name, None);
    assert!(sample().to_toml().starts_with("[[rows]]"));

    // Branched, the name comes before the branches.
    let branched = Layout {
        name: Some("Branched".into()),
        ..branched()
    };
    assert_round_trips(&branched);

    // Any text but a blank one.
    for blank in ["", "   "] {
        let text = format!("name = \"{blank}\"\n{}", sample().to_toml());
        let err = Layout::parse(&text).unwrap_err();
        assert!(err.contains("`name` is empty"), "{err}");
    }
    let text = format!("name = 3\n{}", sample().to_toml());
    assert!(Layout::parse(&text).is_err());
}

#[test]
fn every_row_kind_and_setting_reads_back_and_writes_the_same_again() {
    let kept = |prompt: &str| Kept {
        row: 2,
        prompt: prompt.into(),
        ..Kept::default()
    };
    let mut rows = rows();
    // The sources' row with none on, the AI Classifier row with one
    // prompt, a new row, and an Analysis or transformation row with none, as before.
    rows[0].data_sources = Some(Vec::new());
    rows[1].prompts = Some(vec!["a".into()]);
    let filter = LayoutRow {
        id: 7,
        name: String::new(),
        analysis: Some(Analysis::AiFilter),
        keep: Some(vec![
            Kept {
                answers: vec!["yes".into()],
                ..kept("a")
            },
            Kept {
                answers: vec!["include".into(), "exclude".into()],
                ..kept("b")
            },
            Kept {
                includes: Some("adults".into()),
                ..kept("c")
            },
            Kept {
                regex: Some(r"^\d+ (years|yrs)$".into()),
                ..kept("d")
            },
            Kept {
                judge: Some("Says \"adults\",\nor 'grown-ups'".into()),
                ..kept("e")
            },
            Kept {
                from: Some(-3),
                to: Some(8),
                ..kept("f")
            },
            Kept {
                from: Some(2),
                ..kept("g")
            },
            Kept {
                to: Some(5),
                ..kept("h")
            },
        ]),
        ..row(7, Some(LevelKind::AiAnalysis), &[])
    };
    let mut layout = Layout {
        name: None,
        tree: Tree::new([rows, vec![filter]].concat()),
    };
    assert_round_trips(&layout);
    let toml = layout.to_toml();
    for written in [
        "kind = \"data_sources\"\ndata_sources = []\n",
        "kind = \"ai_classifier\"\nprompts = [\"a\"]\n",
        "[[rows]]\nid = 4\nname = \"4 Retinol Uppsala\"\n\n",
        "[[rows]]\nid = 3\nname = \"3 Retinol Uppsala\"\nkind = \"ai_analysis\"\n\n",
        "[[rows]]\nid = 7\nname = \"\"\nkind = \"ai_analysis\"\nanalysis = \"ai_filter\"\n\n",
        "prompt = \"a\"\nanswers = [\"yes\"]\n",
        "prompt = \"b\"\nanswers = [\n    \"include\",\n    \"exclude\",\n]\n",
        "prompt = \"c\"\nincludes = \"adults\"\n",
        "prompt = \"d\"\nregex = '^\\d+ (years|yrs)$'\n",
        "prompt = \"e\"\njudge = \"\"\"\nSays \"adults\",\nor 'grown-ups'\"\"\"\n",
        "prompt = \"f\"\nfrom = -3\nto = 8\n",
        "prompt = \"g\"\nfrom = 2\n\n",
    ] {
        assert!(toml.contains(written), "{written:?} in {toml}");
    }
    assert!(toml.ends_with("prompt = \"h\"\nto = 5\n"), "{toml}");
    // What is none is left out: TOML has no null.
    assert!(!toml.contains("null"), "{toml}");

    // Absent lists stay absent, empty ones empty.
    for item in &mut layout.tree.top.branches[0].items {
        if let Item::Row(row) = item {
            (row.data_sources, row.prompts) = (None, None);
        }
    }
    assert_round_trips(&layout);
    assert!(!layout.to_toml().contains("data_sources ="));

    // So does every set of branches, nested, and named branches.
    let mut layout = branched();
    if let Item::Set(set) = &mut layout.tree.top.branches[0].items[1] {
        set.branches[0].name = "Screening".into();
        let inner = BranchSet {
            branches: vec![
                Branch::new(4, vec![Item::Row(row(8, None, &[]))]),
                Branch::new(5, vec![Item::Row(row(9, None, &[]))]),
            ],
        };
        set.branches[1].items.push(Item::Set(inner));
    }
    assert_round_trips(&layout);
    let toml = layout.to_toml();
    assert!(
        toml.contains("[[rows.branches.rows]]\n\n[[rows.branches.rows.branches]]\nid = 4\n"),
        "{toml}"
    );
}

#[test]
fn sets_of_branches_that_dont_fit_the_schema_are_no_layout() {
    let first = r#"{ id = 1, kind = "data_sources" }"#;
    let tab = |id: usize, rows: &str| format!("{{ id = {id}, rows = [{rows}] }}");
    let set = |tabs: &[String]| format!("{{ branches = [{}] }}", tabs.join(", "));
    let cases = [
        (
            format!("rows = [{first}, {}]", set(&[tab(2, "{ id = 2 }")])),
            "branch 2: a set of branches has two or more",
        ),
        (
            format!(
                "rows = [{first}, {}]",
                set(&[tab(2, "{ id = 2 }"), tab(3, "")])
            ),
            "branch 3: holds no rows",
        ),
        (
            format!(
                "rows = [{first}, {}]",
                set(&[tab(2, "{ id = 2 }"), tab(2, "{ id = 3 }")])
            ),
            "two branches have the id 2",
        ),
        (
            format!(
                "rows = [{first}, {}]",
                set(&[tab(1, "{ id = 2 }"), tab(3, "{ id = 3 }")])
            ),
            "two branches have the id 1",
        ),
        (
            format!(
                "rows = [{first}, {}]",
                set(&[tab(4294967296, "{ id = 2 }"), tab(3, "{ id = 3 }")])
            ),
            "branch 4294967296: an id is at most 4294967295",
        ),
        // On every way through the tabs, a data sources row first,
        // alone, and a row after it.
        (
            format!(
                "rows = [{}, {{ id = 9 }}]",
                set(&[tab(2, first), tab(3, "{ id = 3 }")])
            ),
            "the first row is the data sources'",
        ),
        (
            format!(
                "rows = [{first}, {}]",
                set(&[
                    tab(2, "{ id = 2 }"),
                    tab(3, r#"{ id = 3, kind = "data_sources" }"#)
                ])
            ),
            "row 3: only the first row holds data sources",
        ),
        (
            format!(
                "rows = [{}]",
                set(&[
                    tab(2, &format!("{first}, {{ id = 2 }}")),
                    tab(3, r#"{ id = 3, kind = "data_sources" }"#)
                ])
            ),
            "a row must follow the data sources'",
        ),
        (
            format!(
                "rows = [{first}, {}]",
                set(&[tab(2, "{ id = 2 }"), tab(3, "{ id = 2 }")])
            ),
            "two rows have the id 2",
        ),
        (
            format!("rows = [{first}, {{ branches = [{{ id = 2 }}] }}]"),
            "missing field `rows` at line 1 column",
        ),
        (
            format!("rows = [{first}, {{ branches = [{{ id = 2, rows = [], colour = 1 }}] }}]"),
            "unknown field `colour`",
        ),
        // A set has its branches alone, by either name, but not both.
        (
            format!(
                "rows = [{first}, {{ id = 5, branches = [{}, {}] }}]",
                tab(2, "{ id = 2 }"),
                tab(3, "{ id = 3 }")
            ),
            "unknown field `id`, expected `branches`",
        ),
        (
            format!(
                "rows = [{first}, {{ groups = [{}, {}], branches = [] }}]",
                tab(2, "{ id = 2 }"),
                tab(3, "{ id = 3 }")
            ),
            "duplicate field `branches`",
        ),
        (
            format!("rows = [{first}, {{ id = 2 }}]\nbranches = []"),
            "the top level has `rows` or `branches`, not both",
        ),
        (
            format!("rows = [{first}, {{ id = 2 }}]\ngroups = []"),
            "the top level has `rows` or `branches`, not both",
        ),
        ("branches = []".into(), "there are no branches"),
        ("groups = []".into(), "there are no branches"),
        (
            format!("branches = [{}, {}]", tab(1, first), tab(2, "")),
            "branch 2: holds no rows",
        ),
    ];
    for (toml, error) in cases {
        let parsed = Layout::parse(&toml);
        assert!(
            parsed.as_ref().is_err_and(|got| got.contains(error)),
            "{toml}: {parsed:?}, expected {error:?}"
        );
    }
    // A set whose tabs each start with a data sources row, at the top
    // or not, and a branch and a row with the same id, are a layout.
    for toml in [
        format!(
            "rows = [{}, {{ id = 9 }}]",
            set(&[
                tab(2, first),
                tab(3, r#"{ id = 3, kind = "data_sources" }"#)
            ])
        ),
        format!(
            "branches = [{}, {}]",
            tab(1, &format!("{first}, {{ id = 2 }}")),
            tab(7, r#"{ id = 3, kind = "data_sources" }, { id = 4 }"#)
        ),
    ] {
        assert!(Layout::parse(&toml).is_ok(), "{toml}");
    }
}

#[test]
fn a_layout_round_trips_through_its_toml() {
    let layout = sample();
    assert_round_trips(&layout);
    let toml = layout.to_toml();
    assert!(
        toml.starts_with("[[rows]]\nid = 1\nname = \"1 Retinol Uppsala\"\n"),
        "{toml}"
    );
    for kind in [
        r#"kind = "data_sources""#,
        r#"kind = "ai_classifier""#,
        r#"kind = "ai_analysis""#,
    ] {
        assert!(toml.contains(kind), "{kind} in {toml}");
    }
    // A new row has no kind and no list, and an Analysis or transformation row with no
    // analysis no `analysis`.
    let new_row = &toml[toml.find("id = 4").unwrap()..toml.find("id = 3").unwrap()];
    assert_eq!(
        new_row,
        "id = 4\nname = \"4 Retinol Uppsala\"\n\n[[rows]]\n"
    );
    assert!(
        toml.ends_with("id = 3\nname = \"3 Retinol Uppsala\"\nkind = \"ai_analysis\"\n"),
        "{toml}"
    );
}

#[test]
fn an_ai_analysis_row_runs_its_analysis_or_none() {
    let first = r#"{ id = 1, kind = "data_sources", data_sources = ["a"] }"#;
    let analysis = |row: &str| {
        let layout = Layout::parse(&format!("rows = [{first}, {row}]")).unwrap();
        (layout.rows()[1].analysis, layout.can_run())
    };
    // Its analysis is a box, under the sources' boxes.
    assert_eq!(
        analysis(r#"{ id = 2, kind = "ai_analysis", analysis = "ai_filter" }"#),
        (Some(Analysis::AiFilter), true)
    );
    assert_eq!(
        analysis(r#"{ id = 2, kind = "ai_analysis", analysis = "deduplicate" }"#),
        (Some(Analysis::Deduplicate), true)
    );
    assert_eq!(
        analysis(r#"{ id = 2, kind = "ai_analysis", analysis = "count_records" }"#),
        (Some(Analysis::CountRecords), true)
    );
    // A missing `analysis` is none, and leaves no box.
    assert_eq!(
        analysis(r#"{ id = 2, kind = "ai_analysis" }"#),
        (None, false)
    );
    let mut layout = sample();
    if let Item::Row(row) = &mut layout.tree.top.branches[0].items[3] {
        row.analysis = Some(Analysis::AiFilter);
    }
    let toml = layout.to_toml();
    assert!(toml.ends_with("analysis = \"ai_filter\"\n"), "{toml}");
    assert!(!toml.contains("keep"), "{toml}");
    assert_round_trips(&layout);

    // Running the Filter, it lists the answers it keeps.
    if let Item::Row(row) = &mut layout.tree.top.branches[0].items[3] {
        row.keep = Some(vec![
            Kept {
                row: 2,
                prompt: "a".into(),
                answers: vec!["yes".into(), "maybe".into()],
                ..Kept::default()
            },
            Kept {
                row: 2,
                prompt: "b".into(),
                judge: Some("adults".into()),
                ..Kept::default()
            },
            Kept {
                row: 2,
                prompt: "c".into(),
                from: Some(3),
                to: Some(8),
                ..Kept::default()
            },
        ]);
    }
    let toml = layout.to_toml();
    assert!(
        toml.ends_with(
            "analysis = \"ai_filter\"\n\n[[rows.keep]]\nrow = 2\nprompt = \"a\"\nanswers = [\n    \
             \"yes\",\n    \"maybe\",\n]\n\n[[rows.keep]]\nrow = 2\nprompt = \"b\"\n\
             judge = \"adults\"\n\n[[rows.keep]]\nrow = 2\nprompt = \"c\"\nfrom = 3\nto = 8\n"
        ),
        "{toml}"
    );
    assert_round_trips(&layout);
}

#[test]
fn a_deduplicate_row_says_how_it_finds_duplicates_unless_by_identifiers() {
    let first = r#"{ id = 1, kind = "data_sources", data_sources = ["a"] }"#;
    let parse = |fields: &str| {
        Layout::parse(&format!(
            r#"rows = [{first}, {{ id = 2, kind = "ai_analysis", {fields} }}]"#
        ))
    };
    for (field, by) in [
        ("", None),
        (r#", match_by = "identifiers""#, Some(MatchBy::Identifiers)),
        (r#", match_by = "content""#, Some(MatchBy::Content)),
        (r#", match_by = "llm""#, Some(MatchBy::Llm)),
    ] {
        let layout = parse(&format!(r#"analysis = "deduplicate"{field}"#)).unwrap();
        assert_eq!(layout.rows()[1].match_by, by, "{field}");
    }
    let mut layout = sample();
    if let Item::Row(row) = &mut layout.tree.top.branches[0].items[3] {
        row.analysis = Some(Analysis::Deduplicate);
        row.match_by = Some(MatchBy::Llm);
    }
    let toml = layout.to_toml();
    assert!(
        toml.ends_with("analysis = \"deduplicate\"\nmatch_by = \"llm\"\n"),
        "{toml}"
    );
    assert_round_trips(&layout);
    // Only rows running Deduplicate have it, and it is one of the three.
    let error = parse(r#"analysis = "count_records", match_by = "llm""#).unwrap_err();
    assert!(error.contains("only rows running Deduplicate"), "{error}");
    let error = parse(r#"analysis = "deduplicate", match_by = "doi""#).unwrap_err();
    assert!(error.contains("unknown variant `doi`"), "{error}");
}

#[test]
fn a_compare_row_lists_the_projects_it_compares_with_and_those_imported() {
    let first = r#"{ id = 1, kind = "data_sources", data_sources = ["a"] }"#;
    let layout = Layout::parse(&format!(
        r#"rows = [{first}, {{ id = 2, kind = "ai_analysis", analysis = "compare" }}]"#
    ))
    .unwrap();
    assert_eq!(layout.rows()[1].analysis, Some(Analysis::Compare));
    assert!(layout.can_run());
    let mut layout = sample();
    if let Item::Row(row) = &mut layout.tree.top.branches[0].items[3] {
        row.analysis = Some(Analysis::Compare);
        row.compare_with = Some(vec!["cov8-opus".into(), "imported-1".into()]);
        row.imported_projects = Some(vec![ImportedProject {
            id: "imported-1".into(),
            name: "review_412".into(),
            kind: ProjectKind::Human,
            file: Some("review_412.csv".into()),
        }]);
    }
    let toml = layout.to_toml();
    assert!(
        toml.ends_with(
            "analysis = \"compare\"\ncompare_with = [\n    \"cov8-opus\",\n    \
             \"imported-1\",\n]\n\n[[rows.imported_projects]]\nid = \"imported-1\"\n\
             name = \"review_412\"\nkind = \"human\"\nfile = \"review_412.csv\"\n"
        ),
        "{toml}"
    );
    assert_round_trips(&layout);

    // Only rows running Compare have them, and an imported project's id
    // is its own.
    let compare = |fields: &str| {
        Layout::parse(&format!(
            r#"rows = [{first}, {{ id = 2, kind = "ai_analysis", {fields} }}]"#
        ))
    };
    let error = compare(r#"analysis = "ai_filter", compare_with = ["x"]"#).unwrap_err();
    assert!(error.contains("only rows running Compare"), "{error}");
    let imported = |id: &str| {
        format!(
            r#"analysis = "compare", imported_projects = [{{ id = "{id}", name = "a", kind = "ai" }}, {{ id = "imported-1", name = "b", kind = "conflict_resolution" }}]"#
        )
    };
    assert!(compare(&imported("imported-2")).is_ok());
    for id in ["imported-1", "human-screening", " "] {
        let error = compare(&imported(id)).unwrap_err();
        assert!(
            error.contains("an imported project's id is its own"),
            "{error}"
        );
    }
    let error = compare(
        r#"analysis = "compare", imported_projects = [{ id = "i", name = "a", kind = "robot" }]"#,
    )
    .unwrap_err();
    assert!(error.contains("robot"), "{error}");
}

#[test]
fn a_missing_name_list_or_kind_is_empty() {
    let layout = Layout::parse("rows = [{ id = 1, kind = \"data_sources\" }, { id = 2 }]").unwrap();
    let rows = rows_of(&layout);
    assert_eq!(rows[0].name, "");
    assert_eq!(rows[0].data_sources, None);
    assert_eq!(rows[1].kind, None);
}

#[test]
fn toml_that_doesnt_fit_the_schema_is_no_layout() {
    let first = r#"{ id = 1, kind = "data_sources" }"#;
    let cases = [
        (String::new(), "missing field `rows`"),
        (
            "rows = [ ".into(),
            "unclosed array, expected `]` at line 1 column 9",
        ),
        ("rows = []".into(), "there are no rows"),
        (
            r#"rows = [{ id = 1, kind = "ai_classifier" }, { id = 2 }]"#.into(),
            "the first row is the data sources'",
        ),
        (
            format!("rows = [{first}]"),
            "a row must follow the data sources'",
        ),
        (
            format!("rows = [{first}, {{ id = 1 }}]"),
            "two rows have the id 1",
        ),
        (
            format!(r#"rows = [{first}, {{ id = 2, kind = "data_sources" }}]"#),
            "row 2: only the first row holds data sources",
        ),
        (
            format!("rows = [{first}, {{ id = 2, data_sources = [] }}]"),
            "row 2: only the data sources' row has `data_sources`",
        ),
        (
            r#"rows = [{ id = 1, kind = "data_sources", prompts = [] }, { id = 2 }]"#.into(),
            "row 1: only AI Classifier rows have `prompts`",
        ),
        (
            format!(r#"rows = [{first}, {{ id = 2, kind = "ai_analysis", prompts = [] }}]"#),
            "row 2: only AI Classifier rows have `prompts`",
        ),
        (
            format!(
                r#"rows = [{first}, {{ id = 2, kind = "ai_classifier", analysis = "ai_filter" }}]"#
            ),
            "row 2: only Analysis or transformation rows have `analysis`",
        ),
        (
            format!(r#"rows = [{first}, {{ id = 2, kind = "ai_analysis", keep = [] }}]"#),
            "row 2: only rows running the Filter have `keep`",
        ),
        (
            format!(
                r#"rows = [{first}, {{ id = 2, kind = "ai_analysis", analysis = "deduplicate", keep = [] }}]"#
            ),
            "row 2: only rows running the Filter have `keep`",
        ),
        (
            format!(
                r#"rows = [{first}, {{ id = 2, kind = "ai_analysis", analysis = "ai_filter", keep = [{{ row = 3, prompt = "a", includes = "x", regex = "x" }}] }}]"#
            ),
            "row 2: keeps prompt a by one of `includes`, `regex` and `judge`",
        ),
        (
            format!(
                r#"rows = [{first}, {{ id = 2, kind = "ai_analysis", analysis = "ai_filter", keep = [{{ row = 3, answers = [] }}] }}]"#
            ),
            "missing field `prompt`",
        ),
        (
            format!(
                r#"rows = [{first}, {{ id = 2, kind = "ai_analysis", analysis = "summary" }}]"#
            ),
            "unknown variant `summary`",
        ),
        (
            format!(r#"rows = [{first}, {{ id = 2, kind = "ai_classifiers" }}]"#),
            "unknown variant `ai_classifiers`",
        ),
        (
            format!(r#"rows = [{first}, {{ id = 2, colour = "red" }}]"#),
            "unknown field `colour`",
        ),
        (
            format!("rows = [{first}, {{ name = \"No id\" }}]"),
            "missing field `id`",
        ),
        (format!("rows = [{first}, {{ id = -2 }}]"), "invalid value"),
        (
            format!("rows = [{first}, {{ id = 4294967296 }}]"),
            "row 4294967296: an id is at most 4294967295",
        ),
        (
            format!("rows = [{first}, {{ id = 2 }}]\nedges = []"),
            "unknown field `edges`",
        ),
    ];
    for (toml, error) in cases {
        let parsed = Layout::parse(&toml);
        assert!(
            parsed.as_ref().is_err_and(|got| got.contains(error)),
            "{toml}: {parsed:?}, expected {error:?}"
        );
    }
}

#[test]
fn a_mistake_in_the_toml_is_told_at_its_line_and_column() {
    let sources = "[[rows]]\nid = 1\nkind = \"data_sources\"\n\n[[rows]]\n";
    let cases = [
        (
            format!("{sources}id = 2\nname = 5\n"),
            "invalid type: integer `5`, expected a string at line 7 column 8",
        ),
        (
            format!("{sources}id = 2\nkind = ai_classifier\n"),
            "at line 7 column 8",
        ),
        (
            format!("{sources}id = 2\ncolour = \"red\"\n"),
            "unknown field `colour`, expected one of `id`, `name`, `kind`, `data_sources`, `date_ranges`, \
             `prompts`, `model`, `analysis`, `match_by`, `compare_with`, `keep`, \
             `imported_projects`, `human`, `branches`, `groups` at line 7 column 1",
        ),
        (
            format!("{sources}id = 2\n\n[[rows.keep]]\nrow = 1\n"),
            "missing field `prompt` at line 8 column 1",
        ),
        (
            format!("{sources}id = 2\nname = \"Open\n"),
            "at line 7 column 13",
        ),
    ];
    for (toml, error) in cases {
        let parsed = Layout::parse(&toml);
        assert!(
            parsed.as_ref().is_err_and(|got| got.ends_with(error)),
            "{toml}: {parsed:?}, expected {error:?}"
        );
    }
}

#[test]
fn a_json_layout_from_before_toml_reads_as_it_did() {
    let json = r#"{ "rows": [
        { "id": 1, "name": "Sources", "kind": "data_sources", "data_sources": ["a"] },
        { "groups": [
            { "id": 2, "name": "Screening", "rows": [{ "id": 2, "kind": null }] },
            { "id": 3, "rows": [{ "id": 3, "kind": "ai_analysis", "analysis": null }] }
        ] }
    ] }"#;
    let layout = Layout::parse_json(json).unwrap();
    let rows = rows_of(&layout);
    assert_eq!((rows[1].kind, rows[2].analysis), (None, None));
    assert_eq!(rows[0].data_sources, Some(vec!["a".to_string()]));
    assert_round_trips(&layout);
    assert!(
        Layout::parse_json(r#"{ "rows": [{ "id": 1, "kind": "ai_classifier" }, { "id": 2 }] }"#)
            .is_err_and(|error| error.contains("the first row is the data sources'"))
    );
    assert!(Layout::parse_json("{").is_err_and(|error| error.contains("EOF")));
}

#[test]
fn a_layout_runs_with_boxes_on_its_first_two_rows_on_some_way() {
    let layout = sample();
    assert!(layout.can_run());
    let mut rows = rows();
    rows.swap(1, 2);
    let mut layout = Layout {
        name: None,
        tree: Tree::new(rows.clone()),
    };
    assert!(!layout.can_run(), "a row without boxes under the sources");
    // A tab with the AI Classifiers row under the sources runs.
    let tab = Branch::new(
        2,
        vec![Item::Row(LayoutRow {
            id: 9,
            ..rows[2].clone()
        })],
    );
    let lone = Branch::new(3, vec![Item::Row(rows.remove(1))]);
    let branch = &mut layout.tree.top.branches[0];
    branch.items[1] = Item::Set(BranchSet {
        branches: vec![lone, tab],
    });
    assert!(layout.can_run(), "{}", layout.to_toml());
    let mut layout = sample();
    if let Item::Row(sources) = &mut layout.tree.top.branches[0].items[0] {
        sources.data_sources = Some(Vec::new());
    }
    assert!(!layout.can_run(), "no source on");
}
