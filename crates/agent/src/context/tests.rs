// `gpui_kit::*` has a `test` attribute of its own.
use core::prelude::v1::test;

use super::*;
use project::{
    analyses::MatchBy,
    branches::{Branch, Item, Tree},
    layout::{Kept, LayoutRow},
};

const PUBMED: &str = "/api/datasources/import/pubmed";
const PREPRINTS: &str = "/api/datasources/import/europe-pmc-ppr";

fn source(name: &str, route: &str, on: bool) -> SourceSnapshot {
    SourceSnapshot {
        name: name.into(),
        route: route.into(),
        group: ImportGroup::of(route).label().into(),
        date_range: route
            .starts_with("/api/")
            .then(|| "2026-01-01 to today".into()),
        on,
    }
}

fn prompt(id: &str, heading: &str, text: &str) -> PromptSnapshot {
    PromptSnapshot {
        id: id.into(),
        heading: Some(heading.into()),
        group: "Prompts".into(),
        answer_type: Some("'yes' | 'no' | 'maybe'".into()),
        saved: Some("2026-10-10".into()),
        text: text.into(),
    }
}

/// Two sources on, an AI Classifier row that includes one of two prompts,
/// an Analysis or transformation row that runs the Filter, and Welcome.md open.
fn snapshot() -> AppSnapshot {
    AppSnapshot {
        layout: Some(Layout {
            name: None,
            tree: Tree::new(vec![
                LayoutRow {
                    id: 1,
                    name: "1 Ascorbic Karolinska".into(),
                    kind: Some(LevelKind::DataSources),
                    data_sources: Some(vec![PREPRINTS.into(), PUBMED.into()]),
                    date_ranges: None,
                    prompts: None,
                    analysis: None,
                    match_by: None,
                    compare_with: None,
                    imported_projects: None,
                    model: None,
                    human: None,
                    keep: None,
                },
                LayoutRow {
                    id: 2,
                    name: "2 Retinol Uppsala".into(),
                    kind: Some(LevelKind::AiClassifiers),
                    data_sources: None,
                    date_ranges: None,
                    prompts: Some(vec!["p1".into()]),
                    analysis: None,
                    match_by: None,
                    compare_with: None,
                    imported_projects: None,
                    model: None,
                    human: None,
                    keep: None,
                },
                LayoutRow {
                    id: 3,
                    name: "3 Thiamine Sorbonne".into(),
                    kind: Some(LevelKind::AiAnalysis),
                    data_sources: None,
                    date_ranges: None,
                    prompts: None,
                    analysis: Some(Analysis::AiFilter),
                    match_by: None,
                    compare_with: None,
                    imported_projects: None,
                    model: None,
                    human: None,
                    keep: Some(vec![
                        Kept {
                            row: 2,
                            prompt: "p1".into(),
                            answers: vec!["yes".into(), "maybe".into()],
                            includes: None,
                            regex: None,
                            judge: None,
                            from: None,
                            to: None,
                        },
                        Kept {
                            row: 2,
                            prompt: "p2".into(),
                            answers: Vec::new(),
                            includes: None,
                            regex: None,
                            judge: Some("over 18".into()),
                            from: None,
                            to: None,
                        },
                        Kept {
                            row: 2,
                            prompt: "p3".into(),
                            answers: Vec::new(),
                            includes: None,
                            regex: None,
                            judge: None,
                            from: Some(4),
                            to: Some(8),
                        },
                        Kept {
                            row: 2,
                            prompt: "p4".into(),
                            includes: Some("adult".into()),
                            ..Kept::default()
                        },
                    ]),
                },
            ]),
        }),
        layout_error: None,
        running: false,
        revision: Some((2, "1f0c7a2".into())),
        data_sources: vec![
            source("Europe PMC preprints", PREPRINTS, true),
            source("Europe PMC PubMed Mirror", PUBMED, true),
            source("Trials", "imported-file:trials.ris", false),
        ],
        ai_classifier_prompts: vec![
            prompt("p1", "RCTs only", "Is this a randomised controlled trial?"),
            prompt("p2", "Adults", &"Are the participants adults? ".repeat(40)),
        ],
        prompt_draft: None,
        providers: vec![ProviderSnapshot {
            label: "Claude Code".into(),
            kind: "Claude Code".into(),
            on: true,
            details: vec![("Auth".into(), "claude-cli".into())],
            error: None,
        }],
        project_models: vec![
            (
                "AI suggestions".into(),
                Some("Claude Opus 5.5 (effort: high)".into()),
            ),
            ("Default AI Classifier model".into(), None),
        ],
        available_models: vec![(
            "Claude Opus 5.5 (effort: high)".into(),
            Some("claude-code".into()),
        )],
        tabs: vec![
            TabSnapshot {
                title: "🔬".into(),
                active: true,
                focused: true,
            },
            TabSnapshot {
                title: "Welcome.md".into(),
                active: false,
                focused: false,
            },
        ],
        documents: vec![DocumentSnapshot {
            title: "Welcome.md".into(),
            path: Some("/tmp/forska-demo/Welcome.md".into()),
            text: "# Welcome\n\nUse ```code``` here.\n".into(),
        }],
        compare_projects: project::analyses::compare::seeded_projects(),
    }
}

#[test]
fn the_tree_lists_each_row_with_its_boxes_and_records() {
    let context = render_context(&snapshot());
    assert!(context.contains("1. Row \"1 Ascorbic Karolinska\" (id 1, data sources)"));
    assert!(context.contains("   - Data source \"Europe PMC preprints\": 6 records"));
    assert!(context.contains("   - Data source \"Europe PMC PubMed Mirror\": 60 records"));
    assert!(context.contains("   - Total records: 66"));
    assert!(context.contains("2. Row \"2 Retinol Uppsala\" (id 2, AI Classifier)"));
    assert!(context.contains("   - Prompt \"RCTs only\" (id p1)"));
    assert!(context.contains("   - Total records received: 66\n   - Total records forwarded: 66"));
    assert!(context.contains("Europe PMC preprints hold 6 records, Europe PMC PubMed Mirror 60"));
    // The Analysis or transformation row runs the Filter, which takes in what the
    // AI Classifier row forwards.
    assert!(context.contains("3. Row \"3 Thiamine Sorbonne\" (id 3, Analysis or transformation)"));
    assert!(context.contains(
        "   - Analysis \"Filter\": Keep the records that meet your criteria and filter \
         out the rest.\n   - Keeps the answers \"yes\" or \"maybe\" of prompt \"RCTs only\" \
         in row id 2, the answers an LLM judges to meet \"over 18\" of prompt \"Adults\" in \
         row id 2, the answers from 4 to 8 of prompt \"p3\" in row id 2, the answers that \
         include \"adult\" of prompt \"p4\" in row id 2; every answer of the others\n   - Total records received: 66\n"
    ));
    assert!(context.contains("The project's revision is 2 (1f0c7a2)."));
    assert!(context.contains("The tree is not running; the play button would run it."));
    // Running Deduplicate, it says how it finds duplicates and what its box
    // shows. By identifiers, the default, it finds none: a preprint's DOI
    // is its own. The LLM finds the 3 of the preprints' 6 records that are
    // of articles the PubMed Mirror holds too.
    let with = |analysis: Option<Analysis>, by: Option<MatchBy>| {
        let mut snapshot = snapshot();
        if let Some(Item::Row(row)) = snapshot
            .layout
            .as_mut()
            .and_then(|layout| layout.tree.top.branches[0].items.get_mut(2))
        {
            row.analysis = analysis;
            row.match_by = by;
            row.keep = None;
        }
        render_context(&snapshot)
    };
    let context = with(Some(Analysis::Deduplicate), None);
    assert!(context.contains("   - Finds duplicates by Identifiers: Records with the same DOI"));
    assert!(context.contains(
        "   - Its box shows: Duplicates 0, Remaining 66\n   - Total records received: 66\n"
    ));
    let context = with(Some(Analysis::Deduplicate), Some(MatchBy::Llm));
    assert!(context.contains("   - Finds duplicates by LLM: An agent reads"));
    assert!(context.contains(
        "   - Its box shows: Duplicates 3, Remaining 63\n   - Total records received: 66\n"
    ));
    // With no analysis, it takes in nothing.
    let context = with(None, None);
    assert!(context.contains("   - No analysis picked yet.\n   - Total records received: 0\n"));
    assert!(context.contains("- \"Filter\" (no row runs it): "));
}

#[test]
fn a_compare_row_says_what_it_compares_with_and_how_they_agree() {
    use project::analyses::compare::{ImportedProject, ProjectKind};
    let with = |compare_with: Option<Vec<String>>| {
        let mut snapshot = snapshot();
        if let Some(Item::Row(row)) = snapshot
            .layout
            .as_mut()
            .and_then(|layout| layout.tree.top.branches[0].items.get_mut(2))
        {
            row.analysis = Some(Analysis::Compare);
            row.keep = None;
            row.compare_with = compare_with;
            row.imported_projects = Some(vec![ImportedProject {
                id: "imported-1".into(),
                name: "review 412".into(),
                kind: ProjectKind::Human,
                file: Some("review 412.csv".into()),
            }]);
        }
        render_context(&snapshot)
    };
    let context = with(None);
    assert!(context.contains(concat!(
        "   - Imported project \"review 412\" (id imported-1, Human, from review 412.csv)\n",
        "   - Compares with no project yet: its Compare settings page picks them.\n",
    )));
    let context = with(Some(vec!["cov8-opus".into(), "imported-1".into()]));
    assert!(context.contains(
        "   - Compares this row's answers with \"cov 8 | opus 5.5 load test 26-10-23\" (AI, \
         Claude Opus 5.5 (effort: high)), \"review 412\" (Human)\n"
    ));
    // The 66 records are of 63 articles.
    assert!(context.contains("   - Project stats over the 63 articles the row receives"));
    assert!(
        context.contains("     - This row vs \"cov 8 | opus 5.5 load test 26-10-23\": overlap ")
    );
    assert!(context.contains("     - This row vs \"review 412\": overlap "));
    assert!(
        context
            .contains("     - \"cov 8 | opus 5.5 load test 26-10-23\" vs \"review 412\": overlap ")
    );
    assert!(context.contains("- \"Compare\" (run by row \"3 Thiamine Sorbonne\"): "));
}

#[test]
fn the_analyses_say_which_rows_run_them() {
    let context = render_context(&snapshot());
    assert!(context.contains(
        "# Analysis or transformation page: analyses\n\nAn Analysis or transformation row runs one of these at a time.\n\n\
         - \"Filter\" (run by row \"3 Thiamine Sorbonne\"): Keep the records that meet \
         your criteria and filter out the rest.\n"
    ));
    assert!(!context.contains("Analysis or transformation page: saved prompts"));
}

#[test]
fn the_tree_includes_the_layout_toml() {
    let snapshot = snapshot();
    let toml = snapshot.layout.as_ref().unwrap().to_toml();
    assert!(render_context(&snapshot).contains(&format!("```toml\n{toml}```\n")));
}

#[test]
fn the_data_sources_are_grouped_and_say_whether_they_are_on() {
    let context = render_context(&snapshot());
    assert!(context.contains("2 of 3 data sources are on."));
    assert!(context.contains("## Life Sciences Databases"));
    assert!(context.contains(
        "- \"Europe PMC PubMed Mirror\" (on; route /api/datasources/import/pubmed, covers 2026-01-01 to today)"
    ));
    assert!(context.contains("## File imports"));
    assert!(context.contains("- \"Trials\" (off; route imported-file:trials.ris)"));
}

#[test]
fn included_prompts_go_in_whole_and_the_others_cut_short() {
    let snapshot = snapshot();
    let context = render_context(&snapshot);
    assert!(context.contains(
        "### \"RCTs only\" (id p1; saved 2026-10-10; answers 'yes' | 'no' | 'maybe'; \
         38 characters; included in row \"2 Retinol Uppsala\")"
    ));
    assert!(context.contains("Is this a randomised controlled trial?"));
    assert!(context.contains("not included in any row"));
    let long = &snapshot.ai_classifier_prompts[1].text;
    assert!(!context.contains(long.as_str()));
    assert!(context.contains(&excerpt(long, PROMPT_EXCERPT_CHARS)));
}

#[test]
fn settings_tabs_and_documents_are_listed() {
    let context = render_context(&snapshot());
    assert!(context.contains("- \"Claude Code\" (Claude Code, on)\n  - Auth: claude-cli"));
    assert!(context.contains("- AI suggestions: using model \"Claude Opus 5.5 (effort: high)\""));
    assert!(context.contains("- Default AI Classifier model: using model \"none picked\""));
    assert!(context.contains("- 🔬 (the project's tree) (active, shown in the focused pane)"));
    assert!(context.contains("- Welcome.md\n"));
    assert!(context.contains("## Welcome.md, /tmp/forska-demo/Welcome.md\n"));
    // The document's own backticks don't close its block.
    assert!(context.contains("````markdown\n# Welcome\n\nUse ```code``` here.\n````\n"));
}

#[test]
fn without_a_tree_tab_the_snapshot_says_so() {
    let snapshot = AppSnapshot::default();
    let context = render_context(&snapshot);
    assert!(context.contains("There is no 🔬 tab."));
    assert!(context.contains("0 of 0 data sources are on."));
    assert!(context.contains("# Open documents (editor tabs)\n\nNone."));
}

#[test]
fn the_system_prompt_frames_the_snapshot() {
    let snapshot = snapshot();
    let prompt = system_prompt(&snapshot);
    assert!(prompt.starts_with("You are Forska's assistant, inside the forska.ai desktop app."));
    assert!(prompt.contains(
        "Answer questions about the project and its data from the snapshot only. When it \
         doesn't hold the answer, say so"
    ));
    // The guide to how the app works, for the example questions about the
    // AI Classifier and Compare, and the steps asked to set a project up.
    let guide = prompt
        .split_once("<guide>\n")
        .and_then(|(_, rest)| rest.split_once("</guide>"))
        .expect("the guide")
        .0;
    for term in [
        "File > Create New Project…",
        "Default AI Classifier model",
        "Cohen's kappa",
        "Import Project…",
    ] {
        assert!(guide.contains(term), "the guide mentions {term}");
    }
    assert!(prompt.find("</guide>") < prompt.find("<app_state>"));
    assert!(prompt.contains(&format!(
        "<app_state>\n{}</app_state>\n",
        render_context(&snapshot)
    )));
}

#[test]
fn excerpts_cut_on_characters() {
    assert_eq!(excerpt("short", 10), "short");
    assert_eq!(excerpt("åäö and more", 3), "åäö…");
    assert_eq!(excerpt("two words", 4), "two…");
}

#[test]
fn with_branches_the_tree_says_they_fork_and_never_merge() {
    assert!(!render_context(&snapshot()).contains("into branches"));
    let mut snapshot = snapshot();
    let layout = snapshot.layout.as_mut().unwrap();
    let copy = Branch::new(2, layout.tree.top.branches[0].items.clone());
    layout.tree.top.branches.push(copy);
    let context = render_context(&snapshot);
    assert!(context.contains(
        "The rows fork into branches, shown as tabs on the 🔬 page, one at a time; each \
         branch has rows of its own, and branches never merge again."
    ));
    // The first branch's rows, and every branch in the TOML.
    assert!(context.contains("1. Row \"1 Ascorbic Karolinska\" (id 1, data sources)"));
    assert!(context.contains("[[branches]]\nid = 2\nname = \"Branch 2\"\n"));
}
