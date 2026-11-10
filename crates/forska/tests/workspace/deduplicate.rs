//! Deduplicate's settings page: how it finds duplicates.

use project::analyses::MatchBy;
use project::records::{RecordRow, record_counts};
use project::setup::record_rows;

use super::*;

/// How many duplicates the Deduplicate row `row` finds among what it
/// receives, as its box counts them.
fn duplicates(h: &mut Harness, row: usize) -> u64 {
    let tree = h.tree();
    h.cx.read(|cx| {
        let tree = tree.read(cx);
        let levels = tree.levels(cx);
        let rows: Vec<RecordRow> = record_rows(levels.iter(), tree.setup(), cx);
        let at = levels.iter().position(|level| level.id == row).unwrap();
        let counts = record_counts(&rows)[at];
        counts.received.unwrap_or_default() - counts.kept
    })
}

#[gpui_kit::test]
fn deduplicate_settings_pick_how_it_finds_duplicates(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    // All three sample sources: 141 records, 41 of them duplicates.
    h.switch_on(&[0, 1, 2]);
    h.include_prompts(&[0]);
    let tree = h.tree();
    let analyses = h.cx.read(|cx| tree.read(cx).analyses().clone());
    let row = h.cx.read(|cx| tree.read(cx).levels(cx)[2].id);
    h.cx.update(|_, cx| {
        analyses.update(cx, |analyses, cx| {
            analyses.set(row, Some(Analysis::Deduplicate), cx)
        })
    });
    h.draw();
    let by = |h: &mut Harness| h.cx.read(|cx| analyses.read(cx).match_by(row));

    // Its box shows "Deduplicate settings", which lists the three ways as
    // the Analysis or transformation page lists the analyses, each with its
    // icon and a switch, saying what it does but not what it would find,
    // which isn't known until the tree runs. By identifiers at first: the
    // box counts 30 of the 41.
    let node = h.bounds("tree-level-2-node-0".into()).center();
    h.click(node, MouseButton::Left);
    assert_eq!(
        h.active_label(&pane).as_deref(),
        Some(Analysis::Deduplicate.settings_title())
    );
    assert!(h.drawn("analysis-settings-match-by".into()));
    for way in MatchBy::ALL {
        let name = way.name();
        assert!(
            h.drawn(format!("analysis-settings-match-by-{name}")),
            "{name}"
        );
        for part in ["icon", "name", "description", "switch"] {
            let selector = format!("analysis-settings-match-by-{name}-{part}");
            assert!(h.drawn(selector), "{name} {part}");
        }
    }
    assert_eq!(by(&mut h), MatchBy::Identifiers);
    assert_eq!(duplicates(&mut h, row), 30);
    assert_eq!(h.layout().rows()[2].match_by, None);
    // One is always on: clicking the one on leaves it on.
    let identifiers = h
        .bounds("analysis-settings-match-by-identifiers".into())
        .center();
    h.click(identifiers, MouseButton::Left);
    assert_eq!(by(&mut h), MatchBy::Identifiers);

    // Picking "Title and abstract" finds 5, and the TOML says so; the
    // LLM 40.
    let content = h
        .bounds("analysis-settings-match-by-content".into())
        .center();
    h.click(content, MouseButton::Left);
    assert_eq!(by(&mut h), MatchBy::Content);
    assert_eq!(duplicates(&mut h, row), 5);
    assert_eq!(h.layout().rows()[2].match_by, Some(MatchBy::Content));
    let llm = h.bounds("analysis-settings-match-by-llm".into()).center();
    h.click(llm, MouseButton::Left);
    assert_eq!(by(&mut h), MatchBy::Llm);
    assert_eq!(duplicates(&mut h, row), 40);
    assert!(
        h.layout()
            .to_toml()
            .contains("analysis = \"deduplicate\"\nmatch_by = \"llm\"\n")
    );

    // The TOML sets the way, and the switches follow; back on the
    // default, it is left out.
    let mut layout = h.layout();
    edit_rows(&mut layout, |rows| {
        rows[2].match_by = Some(MatchBy::Content)
    });
    let tree_layout = h.tree_layout();
    h.cx.update(|_, cx| {
        tree_layout.update(cx, |tree_layout, cx| tree_layout.set_layout(layout, cx))
    });
    h.draw();
    assert_eq!(by(&mut h), MatchBy::Content);
    let identifiers = h
        .bounds("analysis-settings-match-by-identifiers".into())
        .center();
    h.click(identifiers, MouseButton::Left);
    assert_eq!(by(&mut h), MatchBy::Identifiers);
    assert_eq!(h.layout().rows()[2].match_by, None);
    assert!(!h.layout().to_toml().contains("match_by"));
}
