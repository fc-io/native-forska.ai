//! Compare: its box's pages, the projects its settings page picks and
//! imports, and its page's statistics and articles.

use std::path::PathBuf;

use project::analyses::compare::{
    CONFLICT_RESOLUTIONS, ComparePage, CompareSettingsPage, Difference, HUMAN_SCREENING, Judge,
    OPUS_PROJECT, ProjectKind, seeded_projects,
};
use project::analyses::{Analyses, open_analysis_page, open_analysis_settings};

use super::*;

/// A tree with a data source on and a prompt included, its Analysis or
/// transformation row running Compare: the analyses and the row's id.
fn compare_row(h: &mut Harness) -> (Entity<Analyses>, usize) {
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    h.switch_on(&[0]);
    h.include_prompts(&[0]);
    let tree = h.tree();
    let analyses = h.cx.read(|cx| tree.read(cx).analyses().clone());
    let row = h.cx.read(|cx| tree.read(cx).levels(cx)[2].id);
    h.cx.update(|_, cx| {
        analyses.update(cx, |analyses, cx| {
            analyses.set(row, Some(Analysis::Compare), cx)
        })
    });
    h.draw();
    (analyses, row)
}

/// The active item of `pane`, as a `T`.
fn active<T: 'static>(h: &mut Harness, pane: &Entity<Pane>) -> Entity<T> {
    h.cx.read(|cx| {
        pane.read(cx)
            .active_item()
            .and_then(|item| item.to_any_view().downcast::<T>().ok())
            .expect("the page")
    })
}

/// The ids of the projects the row's Compare compares with.
fn compared(h: &mut Harness, analyses: &Entity<Analyses>, row: usize) -> Vec<String> {
    h.cx.read(|cx| {
        analyses
            .read(cx)
            .compared_projects(row, seeded_projects())
            .iter()
            .map(|project| project.id.to_string())
            .collect()
    })
}

#[gpui_kit::test]
fn compare_box_shows_its_pages_and_its_settings_pick_the_projects(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    h.switch_on(&[0]);
    h.include_prompts(&[0]);
    let tree = h.tree();
    let analyses = h.cx.read(|cx| tree.read(cx).analyses().clone());
    let row = h.cx.read(|cx| tree.read(cx).levels(cx)[2].id);

    // The Analysis or transformation page offers Compare last; its switch
    // makes the row run it, as the TOML says.
    let add = h.bounds("tree-level-2-add".into()).center();
    h.click(add, MouseButton::Left);
    let compare = h.bounds("analysis-3".into()).center();
    h.click(compare, MouseButton::Left);
    assert_eq!(
        h.cx.read(|cx| analyses.read(cx).analysis(row)),
        Some(Analysis::Compare)
    );
    assert!(h.layout().to_toml().contains(r#"analysis = "compare""#));

    // Its box has the Filter's buttons: an eye, a cog wheel and "…".
    h.click(tab, MouseButton::Left);
    let buttons =
        ["show", "settings", "actions"].map(|name| h.bounds(format!("tree-level-2-node-0-{name}")));
    assert!(!h.drawn("tree-level-2-node-0-count".into()));
    for button in &buttons {
        assert_eq!(button.size.width, unzoomed(NODE_BUTTON_SIZE));
    }

    // The eye shows "Compare analysis", which with no project picked says
    // so, with a button to the settings page.
    h.click(buttons[0].center(), MouseButton::Left);
    assert_eq!(h.active_label(&pane).as_deref(), Some("Compare analysis"));
    let page = active::<ComparePage>(&mut h, &pane);
    assert_eq!(h.cx.read(|cx| page.read(cx).row()), row);
    assert!(h.drawn("compare-page-summary".into()));
    assert!(h.drawn("compare-empty".into()));
    assert!(!h.drawn("compare-stats".into()));
    let open = h.bounds("compare-open-settings".into()).center();
    h.click(open, MouseButton::Left);
    assert_eq!(h.active_label(&pane).as_deref(), Some("Compare settings"));
    assert!(h.pane_focused(&pane));
    let settings = active::<CompareSettingsPage>(&mut h, &pane);
    assert_eq!(h.cx.read(|cx| settings.read(cx).row()), row);

    // It lists the other projects, here the seeded ones, by name, AI, human
    // and conflict resolution alike, none picked; a click on a card picks
    // it, and again unpicks it.
    assert!(h.drawn("compare-settings-summary".into()));
    assert!(h.drawn("compare-settings-import".into()));
    let listed = seeded_projects().len();
    for ix in 0..listed {
        assert!(h.drawn(format!("compare-project-{ix}-kind")), "{ix}");
    }
    assert!(!h.drawn(format!("compare-project-{listed}")));
    assert!(compared(&mut h, &analyses, row).is_empty());
    for ix in [0, 1, 0, 2, 0] {
        let card = h.bounds(format!("compare-project-{ix}-name")).center();
        h.click(card, MouseButton::Left);
    }
    assert_eq!(
        compared(&mut h, &analyses, row),
        [CONFLICT_RESOLUTIONS, OPUS_PROJECT, HUMAN_SCREENING]
    );
    // The TOML lists them by their files' stems, sorted.
    assert_eq!(
        h.layout().rows()[2].compare_with,
        Some(vec![
            CONFLICT_RESOLUTIONS.into(),
            OPUS_PROJECT.into(),
            HUMAN_SCREENING.into(),
        ])
    );

    // The cog wheel shows the settings page again rather than another; the
    // eye shows the page, now with the statistics of each pair: the row
    // against each project, the AI project and the human screening against
    // the resolutions, and the AI project against the human screening.
    h.click(tab, MouseButton::Left);
    h.click(buttons[1].center(), MouseButton::Left);
    assert_eq!(h.active_label(&pane).as_deref(), Some("Compare settings"));
    let tabs = h.labels(&pane).len();
    h.click(tab, MouseButton::Left);
    h.click(buttons[0].center(), MouseButton::Left);
    assert_eq!(h.labels(&pane).len(), tabs);
    assert_eq!(h.active_label(&pane).as_deref(), Some("Compare analysis"));
    assert!(!h.drawn("compare-empty".into()));
    assert!(h.drawn("compare-stats".into()));
    for ix in 0..6 {
        assert!(h.drawn(format!("compare-stats-row-{ix}")), "{ix}");
    }
    assert!(!h.drawn("compare-stats-row-6".into()));
    assert!(h.drawn("compare-judgments".into()));
    // A column for the row and each project.
    for ix in 0..4 {
        assert!(h.drawn(format!("compare-judgments-column-{ix}")), "{ix}");
    }
    assert!(!h.drawn("compare-judgments-column-4".into()));

    // The "…" menu shows the pages too, and last takes Compare out of the
    // row; both pages then say so.
    let menu = |h: &mut Harness, downs: usize| {
        let tab = h.tab(TREE_TITLE).center();
        h.click(tab, MouseButton::Left);
        let actions = h.bounds("tree-level-2-node-0-actions".into()).center();
        h.click(actions, MouseButton::Left);
        let page = h.bounds("tree-levels".into());
        h.move_to(page.origin + point(px(4.), px(4.)), None);
        let downs = vec!["down"; downs].join(" ");
        h.keys(&format!("{downs} enter"));
    };
    menu(&mut h, 2);
    assert_eq!(h.active_label(&pane).as_deref(), Some("Compare settings"));
    menu(&mut h, 1);
    assert_eq!(h.active_label(&pane).as_deref(), Some("Compare analysis"));
    menu(&mut h, 3);
    assert_eq!(h.cx.read(|cx| analyses.read(cx).analysis(row)), None);
    assert!(h.drawn("tree-level-2-add".into()));
    // Nor does the TOML keep what it compared with, once it no longer runs.
    assert_eq!(h.layout().rows()[2].compare_with, None);
    let page_tab = h.tab("Compare analysis").center();
    h.click(page_tab, MouseButton::Left);
    assert!(!h.drawn("compare-page-summary".into()));
    assert!(h.drawn("analysis-page-notice".into()));
    let settings_tab = h.tab("Compare settings").center();
    h.click(settings_tab, MouseButton::Left);
    assert!(h.drawn("compare-settings-removed".into()));
    assert!(!h.drawn("compare-settings-projects".into()));

    // Run again, it compares with what it did; and a copy of the row with
    // the same.
    h.cx.update(|_, cx| {
        analyses.update(cx, |analyses, cx| {
            analyses.set(row, Some(Analysis::Compare), cx);
            analyses.copy_row(row, 99, cx);
        })
    });
    h.draw();
    assert_eq!(compared(&mut h, &analyses, row).len(), 3);
    assert_eq!(
        compared(&mut h, &analyses, 99),
        compared(&mut h, &analyses, row)
    );
    assert!(h.drawn("compare-settings-projects".into()));
}

#[gpui_kit::test]
fn compare_settings_import_projects_from_files_picked(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let (analyses, row) = compare_row(&mut h);
    let tree = h.tree();
    let (workspace, setup) = (
        h.workspace.clone(),
        h.cx.read(|cx| tree.read(cx).setup().clone()),
    );
    h.cx.update(|window, cx| {
        workspace.update(cx, |workspace, cx| {
            open_analysis_settings(workspace, setup, row, Analysis::Compare, window, cx)
        })
    });
    h.draw();
    assert_eq!(h.active_label(&pane).as_deref(), Some("Compare settings"));

    // "Import Project…" asks for files in the system's open dialog; the
    // project in one is added after the projects listed, picked, named for the
    // file, of the kind its name suggests.
    let import = h.bounds("compare-settings-import".into()).center();
    h.click(import, MouseButton::Left);
    assert!(h.cx.did_prompt_for_paths());
    h.cx.simulate_path_prompt_response(|options| {
        assert!(options.files && !options.directories);
        Some(vec![PathBuf::from("/tmp/exports/review_412_decisions.csv")])
    });
    h.draw();
    let last = seeded_projects().len();
    assert!(h.drawn(format!("compare-project-{last}")));
    assert!(h.drawn(format!("compare-project-{last}-file")));
    assert_eq!(compared(&mut h, &analyses, row), ["imported-1"]);
    let imported = |h: &mut Harness| {
        h.cx.read(|cx| {
            analyses
                .read(cx)
                .compare_settings(row)
                .map(|settings| settings.imported.clone())
                .unwrap_or_default()
        })
    };
    let projects = imported(&mut h);
    assert_eq!(projects.len(), 1);
    assert_eq!(projects[0].name, "review_412_decisions");
    assert_eq!(projects[0].kind, ProjectKind::Human);
    assert_eq!(
        projects[0].file.as_deref(),
        Some("review_412_decisions.csv")
    );

    // Its card, scrolled to, offers its kind: picking another keeps it
    // picked.
    let list = h.bounds("compare-settings-list".into()).center();
    h.scroll(list, point(px(0.), px(-2000.)));
    let resolution = h.bounds(format!("compare-project-{last}-kind-2")).center();
    h.click(resolution, MouseButton::Left);
    assert_eq!(imported(&mut h)[0].kind, ProjectKind::ConflictResolution);
    assert_eq!(compared(&mut h, &analyses, row), ["imported-1"]);
    // The TOML holds it.
    let layout = h.layout();
    let compare_row = &layout.rows()[2];
    assert_eq!(compare_row.compare_with, Some(vec!["imported-1".into()]));
    assert_eq!(compare_row.imported_projects, Some(imported(&mut h)));
    assert!(
        layout
            .to_toml()
            .contains("[[rows.imported_projects]]\nid = \"imported-1\"\n")
    );

    // Unpicked, and the same file imported again, it is picked again, not
    // added twice; a cancelled dialog changes nothing.
    let card = h.bounds(format!("compare-project-{last}-name")).center();
    h.click(card, MouseButton::Left);
    assert!(compared(&mut h, &analyses, row).is_empty());
    let import = h.bounds("compare-settings-import".into()).center();
    h.click(import, MouseButton::Left);
    h.cx.simulate_path_prompt_response(|_| {
        Some(vec![PathBuf::from("/elsewhere/review_412_decisions.csv")])
    });
    h.draw();
    assert_eq!(compared(&mut h, &analyses, row), ["imported-1"]);
    assert_eq!(imported(&mut h).len(), 1);
    h.click(import, MouseButton::Left);
    h.cx.simulate_path_prompt_response(|_| None);
    h.draw();
    assert_eq!(imported(&mut h).len(), 1);

    // Two more at once, an AI project's export among them.
    h.click(import, MouseButton::Left);
    h.cx.simulate_path_prompt_response(|_| {
        Some(vec![
            PathBuf::from("/tmp/stewardship-haiku.json"),
            PathBuf::from("/tmp/Conflict resolutions 2026.csv"),
        ])
    });
    h.draw();
    let kinds: Vec<ProjectKind> = imported(&mut h)
        .iter()
        .map(|project| project.kind)
        .collect();
    assert_eq!(
        kinds,
        [
            ProjectKind::ConflictResolution,
            ProjectKind::Ai,
            ProjectKind::ConflictResolution
        ]
    );
    assert_eq!(
        compared(&mut h, &analyses, row),
        ["imported-1", "imported-2", "imported-3"]
    );

    // Its remove button takes the first out, unpicked.
    let list = h.bounds("compare-settings-list".into()).center();
    h.scroll(list, point(px(0.), px(-2000.)));
    let remove = h.bounds(format!("compare-project-{last}-remove")).center();
    h.click(remove, MouseButton::Left);
    assert_eq!(imported(&mut h).len(), 2);
    assert_eq!(
        compared(&mut h, &analyses, row),
        ["imported-2", "imported-3"]
    );
}

#[gpui_kit::test]
fn compare_settings_follow_the_toml(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let (analyses, row) = compare_row(&mut h);
    let mut layout = h.layout();
    edit_rows(&mut layout, |rows| {
        rows[2].compare_with = Some(vec![
            "imported-4".into(),
            "conflict-resolutions".into(),
            "cov8-opus".into(),
            "gone".into(),
        ]);
        rows[2].imported_projects = Some(vec![project::analyses::compare::ImportedProject {
            id: "imported-4".into(),
            name: "Haiku pilot".into(),
            kind: ProjectKind::Ai,
            file: None,
        }]);
    });
    let tree_layout = h.tree_layout();
    h.cx.update(|_, cx| {
        tree_layout.update(cx, |tree_layout, cx| tree_layout.set_layout(layout, cx))
    });
    h.draw();
    // The projects it knows, in the page's order, the catalogue's id of
    // builds before picking the seeded file's; the id it doesn't know stays
    // in the TOML, which lists them sorted.
    assert_eq!(
        compared(&mut h, &analyses, row),
        [CONFLICT_RESOLUTIONS, OPUS_PROJECT, "imported-4"]
    );
    assert_eq!(
        h.layout().rows()[2].compare_with,
        Some(vec![
            CONFLICT_RESOLUTIONS.into(),
            OPUS_PROJECT.into(),
            "gone".into(),
            "imported-4".into(),
        ])
    );
}

#[gpui_kit::test]
fn compare_page_lists_the_articles_by_title_and_whether_their_judges_agree(
    cx: &mut TestAppContext,
) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let (analyses, row) = compare_row(&mut h);
    h.cx.update(|_, cx| {
        analyses.update(cx, |analyses, cx| {
            for id in [OPUS_PROJECT, HUMAN_SCREENING] {
                analyses.toggle_compared(row, &id.into(), cx);
            }
        })
    });
    let tree = h.tree();
    let (workspace, setup) = (
        h.workspace.clone(),
        h.cx.read(|cx| tree.read(cx).setup().clone()),
    );
    h.cx.update(|window, cx| {
        workspace.update(cx, |workspace, cx| {
            open_analysis_page(workspace, setup, row, Analysis::Compare, window, cx)
        })
    });
    h.draw();
    let page = active::<ComparePage>(&mut h, &pane);

    // The articles the row receives, once each, with the row's answers
    // and both projects'.
    let judgments = h.cx.read(|cx| page.read(cx).judgments(cx));
    let total = judgments.articles.len();
    assert!(total > 10, "{total}");
    assert_eq!(judgments.projects.len(), 2);
    assert!(
        judgments
            .articles
            .iter()
            .any(|article| article.row.is_some())
    );
    let shown = |h: &mut Harness| {
        h.cx.read(|cx| {
            let page = page.read(cx);
            let judgments = page.judgments(cx);
            page.shown(&judgments)
                .into_iter()
                .cloned()
                .collect::<Vec<_>>()
        })
    };
    assert_eq!(shown(&mut h).len(), total);
    assert!(h.drawn("compare-judgment-0".into()));

    // "Conflicts" lists those two judges answer differently, tinted red;
    // "Agreements" those they all agree on, green.
    let conflicts = h.bounds("compare-difference-conflicts".into()).center();
    h.click(conflicts, MouseButton::Left);
    assert_eq!(
        h.cx.read(|cx| page.read(cx).difference()),
        Difference::Conflicts
    );
    let listed = shown(&mut h);
    assert!(!listed.is_empty() && listed.len() < total);
    assert!(listed.iter().all(|article| {
        let answers =
            [Judge::Row, Judge::Project(0), Judge::Project(1)].map(|judge| article.answer(judge));
        let given: Vec<_> = answers.iter().flatten().collect();
        given.windows(2).any(|pair| pair[0] != pair[1])
    }));
    assert!(h.drawn("compare-judgment-0-conflict".into()));
    let agreements = h.bounds("compare-difference-agreements".into()).center();
    h.click(agreements, MouseButton::Left);
    let agreed = shown(&mut h);
    assert!(!agreed.is_empty());
    assert!(agreed.len() + listed.len() <= total);
    assert!(h.drawn("compare-judgment-0-agree".into()));
    assert!(!h.drawn("compare-judgment-0-conflict".into()));

    // The title search narrows them, with every word in the title.
    let all = h.bounds("compare-difference-all".into()).center();
    h.click(all, MouseButton::Left);
    let sample = &project::reviews::Reviews::sample().articles;
    let word = sample[judgments.articles[0].article]
        .title()
        .split_whitespace()
        .find(|word| word.len() > 6 && word.chars().all(char::is_alphabetic))
        .expect("a long word in the first title")
        .to_lowercase();
    let search = h.cx.read(|cx| page.read(cx).search().clone());
    h.cx.update(|window, cx| window.focus(&search.read(cx).focus_handle(cx), cx));
    h.draw();
    h.cx.simulate_input(&word);
    assert_eq!(shown(&mut h).len(), total);
    h.keys("enter");
    let found = shown(&mut h);
    assert!(!found.is_empty() && found.len() <= total, "{}", found.len());
    assert!(found.iter().all(|article| {
        sample[article.article]
            .title()
            .to_lowercase()
            .contains(&word)
    }));
    h.cx.simulate_input(" zebra");
    let button = h.bounds("compare-search-button".into()).center();
    h.click(button, MouseButton::Left);
    assert!(shown(&mut h).is_empty());
    assert!(h.drawn("compare-articles-empty".into()));
}

#[gpui_kit::test]
fn compare_page_says_what_the_row_lacks(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    h.switch_on(&[0]);
    let tree = h.tree();
    let analyses = h.cx.read(|cx| tree.read(cx).analyses().clone());
    let row = h.cx.read(|cx| tree.read(cx).levels(cx)[2].id);
    h.cx.update(|_, cx| {
        analyses.update(cx, |analyses, cx| {
            analyses.set(row, Some(Analysis::Compare), cx);
            analyses.toggle_compared(row, &OPUS_PROJECT.into(), cx);
        })
    });
    let (workspace, setup) = (
        h.workspace.clone(),
        h.cx.read(|cx| tree.read(cx).setup().clone()),
    );
    h.cx.update(|window, cx| {
        workspace.update(cx, |workspace, cx| {
            open_analysis_page(workspace, setup, row, Analysis::Compare, window, cx)
        })
    });
    h.draw();
    assert_eq!(h.active_label(&pane).as_deref(), Some("Compare analysis"));
    // With no prompt in the AI Classifier row above, there are no answers
    // to compare.
    assert!(h.drawn("analysis-page-notice".into()));
    assert!(h.drawn("analysis-page-missing-0".into()));
    assert!(!h.drawn("compare-stats".into()));
    h.include_prompts(&[0]);
    assert!(!h.drawn("analysis-page-notice".into()));
    assert!(h.drawn("compare-stats".into()));
}
