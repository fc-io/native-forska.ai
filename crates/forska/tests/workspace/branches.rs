//! Branches of rows: branching, branch tabs, nested sets and copies edited apart.

use super::*;

/// The 🔬 rows' tree written out: rows by id, sets as "{B2: … | B3: …}",
/// and the top set's tabs as "B1: … | B2: …".
pub(super) fn outline(h: &mut Harness) -> String {
    fn items(items: &[Item<Level>]) -> String {
        let parts: Vec<String> = items
            .iter()
            .map(|item| match item {
                Item::Row(row) => row.id.to_string(),
                Item::Set(set) => format!("{{{}}}", branches(set)),
            })
            .collect();
        parts.join(" ")
    }
    fn branches(set: &BranchSet<Level>) -> String {
        let parts: Vec<String> = set
            .branches
            .iter()
            .map(|branch| format!("B{}: {}", branch.id, items(&branch.items)))
            .collect();
        parts.join(" | ")
    }
    let tree = h.tree();
    h.cx.read(|cx| branches(&tree.read(cx).tree(cx).top))
}

/// The borders the 🔬 page last drew, by the id of each set's branch shown.
pub(super) fn branch_borders(h: &mut Harness) -> Vec<(usize, Bounds<Pixels>)> {
    let tree = h.tree();
    h.cx.read(|cx| tree.read(cx).branch_borders())
}

/// The bounds of `selector` on the 🔬 page, scrolled up into view first if
/// it reaches under the page's bottom.
pub(super) fn scrolled_into_view(h: &mut Harness, selector: &str) -> Bounds<Pixels> {
    let page = h.bounds("tree-levels".into());
    let under = h.bounds(selector.into()).bottom() - page.bottom();
    if under > px(0.) {
        h.scroll(page.center(), point(px(0.), -under));
    }
    h.bounds(selector.into())
}

/// The ids of the branches whose tabs the 🔬 page shows, one for each set.
fn shown_branches(h: &mut Harness) -> Vec<usize> {
    let tree = h.tree();
    h.cx.read(|cx| tree.read(cx).shown_branches(cx))
}

/// Clicks the tab of the branch `id`.
fn click_branch_tab(h: &mut Harness, id: usize) {
    let tab = h.bounds(format!("tree-branch-{id}-tab")).center();
    h.click(tab, MouseButton::Left);
}

/// The 🔬 rows shown laid out, from the top.
fn row_bounds(h: &mut Harness) -> Vec<Bounds<Pixels>> {
    (0..row_ids(h).len())
        .map(|ix| h.bounds(format!("tree-level-{ix}")))
        .collect()
}

/// What the "…" menu of the row `id` calls its item that branches from it.
fn branch_label(h: &mut Harness, id: usize) -> &'static str {
    let tree = h.tree();
    h.cx.read(|cx| tree.read(cx).branch_label(id, cx))
}

#[gpui_kit::test]
fn branch_from_here_on_the_last_row_gives_it_two_tabs_of_its_own(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let page = h.bounds("tree-levels".into());
    let unbranched = row_bounds(&mut h);
    // With the default branch alone, no tabs and no borders.
    assert!(branch_borders(&mut h).is_empty());
    assert!(!h.drawn("tree-branch-tabs".into()));

    // "Branch From Here", after "Row Settings", on the last row, which has
    // nothing under it: a set of two tabs, Branch 2 holding the row and
    // Branch 3 a copy, which shows.
    assert_eq!(BRANCH_FROM_HERE_LABEL, "Branch From Here");
    assert_eq!(branch_label(&mut h, 3), BRANCH_FROM_HERE_LABEL);
    row_menu(&mut h, 2, 4);
    assert_eq!(outline(&mut h), "B1: 1 2 {B2: 3 | B3: 4}");
    assert_eq!(shown_branches(&mut h), [3]);
    assert_eq!(row_ids(&mut h), [1, 2, 4]);
    click_branch_tab(&mut h, 2);
    assert_eq!(row_ids(&mut h), [1, 2, 3]);

    // One border, around the last row only, in from the page's sides, with
    // the set's two tabs on its top edge, and none for Branch 1.
    let rows = row_bounds(&mut h);
    let borders = branch_borders(&mut h);
    let [(id, border)] = borders[..] else {
        panic!("one border: {borders:?}");
    };
    assert_eq!(id, 2);
    assert_eq!(border.left(), page.left() + unzoomed(BRANCH_INSET));
    assert_eq!(border.right(), page.right() - unzoomed(BRANCH_INSET));
    let band = unzoomed(INSERTED_ROW_MARGIN) + unzoomed(BRANCH_PADDING);
    assert_eq!(border.top(), rows[2].top() - band);
    assert_eq!(border.bottom(), rows[2].bottom() + band);
    assert!(border.top() > rows[1].bottom());
    assert!(!h.drawn("tree-branch-1-tab".into()));
    let (tab2, tab3) = (
        h.bounds("tree-branch-2-tab".into()),
        h.bounds("tree-branch-3-tab".into()),
    );
    assert_eq!(tab2.left(), border.left() + unzoomed(BRANCH_TAB_INSET));
    assert_eq!(tab3.left(), tab2.right() + unzoomed(BRANCH_TAB_GAP));
    // The tab shown covers the border's edge; the other stops at it. They
    // stand over the row, not in a strip over the first.
    assert_eq!(tab2.bottom(), border.top() + unzoomed(BRANCH_BORDER));
    assert_eq!(tab3.bottom(), border.top());
    assert!(tab2.top() > rows[1].bottom());
    assert!(!h.drawn("tree-branch-tabs".into()));
    // Every row is in from the border, and the last lower by the tabs.
    for (ix, row) in rows.iter().enumerate() {
        assert_eq!(
            row.left(),
            border.left() + unzoomed(BRANCH_PADDING),
            "row {ix}"
        );
    }
    assert_eq!(rows[1].top(), unbranched[1].top());
    assert_eq!(
        rows[2].top(),
        unbranched[2].top() + unzoomed(BRANCH_PADDING) * 2. + unzoomed(BRANCH_TAB_HEIGHT)
    );
}

#[gpui_kit::test]
fn branch_from_here_on_the_first_row_outlines_every_row_with_two_tabs(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let page = h.bounds("tree-levels".into());
    // A source on and a prompt included, which the copy takes.
    h.switch_on(&[0]);
    let existing = h.existing_prompts();
    h.include_prompts(&existing[..1]);
    let (sources, classifiers) = (h.data_sources(), h.ai_classifiers());

    row_menu(&mut h, 0, 4);
    assert_eq!(outline(&mut h), "B1: 1 2 3 | B2: 4 5 6");
    assert_eq!(shown_branches(&mut h), [2]);
    let tabs = h.bounds("tree-branch-tabs".into());
    for id in [1, 2] {
        assert!(tabs.contains(&h.bounds(format!("tree-branch-{id}-tab")).center()));
    }
    // One border, around every row.
    let rows = row_bounds(&mut h);
    let borders = branch_borders(&mut h);
    let [(2, border)] = borders[..] else {
        panic!("one border, Branch 2's: {borders:?}");
    };
    assert_eq!(border.left(), page.left() + unzoomed(BRANCH_INSET));
    assert!(border.top() < rows[0].top() && border.bottom() > rows[2].bottom());
    // The copy has what was set: its source and its prompt.
    assert!(h.drawn("tree-level-0-node-0".into()));
    assert!(h.drawn("tree-level-1-node-0".into()));
    h.cx.read(|cx| {
        let first = sources.read(cx).sources()[0].route.clone();
        assert!(sources.read(cx).is_enabled(4, &first));
        let prompt = classifiers.read(cx).prompts()[existing[0]].id.clone();
        assert!(classifiers.read(cx).is_included(5, &prompt));
    });
    // The arrows run between the rows shown: in each tab, its own.
    let tree = h.tree();
    assert_eq!(h.cx.read(|cx| tree.read(cx).edges().len()), 1);

    // Copies are their own: a second source on in Branch 2's tab leaves
    // Branch 1's as it was.
    h.switch_on(&[1]);
    assert!(h.drawn("tree-level-0-node-1".into()));
    assert_eq!(h.cx.read(|cx| tree.read(cx).edges().len()), 2);
    click_branch_tab(&mut h, 1);
    assert_eq!(row_ids(&mut h), [1, 2, 3]);
    assert!(h.drawn("tree-level-0-node-0".into()));
    assert!(!h.drawn("tree-level-0-node-1".into()));
    assert_eq!(h.cx.read(|cx| tree.read(cx).edges().len()), 1);
    assert_eq!(branch_borders(&mut h)[0].0, 1);

    // On a tab's top row, the item says "Add Branch": it adds a third tab,
    // a copy of that tab, after it, which shows.
    assert_eq!(ADD_BRANCH_LABEL, "Add Branch");
    assert_eq!(branch_label(&mut h, 4), ADD_BRANCH_LABEL);
    assert_eq!(branch_label(&mut h, 1), ADD_BRANCH_LABEL);
    assert_eq!(branch_label(&mut h, 5), BRANCH_FROM_HERE_LABEL);
    click_branch_tab(&mut h, 2);
    row_menu(&mut h, 0, 4);
    assert_eq!(outline(&mut h), "B1: 1 2 3 | B2: 4 5 6 | B3: 7 8 9");
    assert_eq!(shown_branches(&mut h), [3]);
    assert!(h.drawn("tree-level-0-node-1".into()));
}

#[gpui_kit::test]
fn branch_from_here_is_on_every_row_and_adds_a_branch_where_a_row_starts_its_tab(
    cx: &mut TestAppContext,
) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    // On every row of the default branch alone, and the last too.
    for id in [1, 2, 3] {
        assert_eq!(branch_label(&mut h, id), BRANCH_FROM_HERE_LABEL);
    }
    row_menu(&mut h, 2, 4);
    assert_eq!(outline(&mut h), "B1: 1 2 {B2: 3 | B3: 4}");

    // A last row alone in its tab stands for its set, the last item too,
    // which it branches whole: "Branch From Here" still. After it, the keys
    // go to "Branch Settings".
    assert_eq!(branch_label(&mut h, 4), BRANCH_FROM_HERE_LABEL);
    row_menu(&mut h, 2, 6);
    assert_eq!(
        h.active_label(&pane).as_deref(),
        Some("Branch Settings: Branch 3")
    );
    assert_eq!(outline(&mut h), "B1: 1 2 {B2: 3 | B3: 4}");
    h.click(tab, MouseButton::Left);
    close_branch_tab(&mut h, 3);
    assert_eq!(outline(&mut h), "B1: 1 2 3");

    // The last row of a tab of several goes alone; the tab's top row takes
    // the whole tab, and gives its set a third tab: "Add Branch".
    row_menu(&mut h, 1, 4);
    assert_eq!(outline(&mut h), "B1: 1 {B4: 2 3 | B5: 5 6}");
    assert_eq!(row_ids(&mut h), [1, 5, 6]);
    assert_eq!(branch_label(&mut h, 5), ADD_BRANCH_LABEL);
    assert_eq!(branch_label(&mut h, 6), BRANCH_FROM_HERE_LABEL);
    row_menu(&mut h, 2, 4);
    assert_eq!(outline(&mut h), "B1: 1 {B4: 2 3 | B5: 5 {B6: 6 | B7: 7}}");
    row_menu(&mut h, 1, 5);
    assert_eq!(
        outline(&mut h),
        "B1: 1 {B4: 2 3 | B5: 5 {B6: 6 | B7: 7} | B8: 8 {B9: 9 | B10: 10}}"
    );
    // The copy shows, and in it the copy of the tab that showed.
    assert_eq!(shown_branches(&mut h), [8, 10]);
}

#[gpui_kit::test]
fn branch_from_here_on_the_second_row_leaves_the_rows_above_it(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    // From the AI Classifiers row down: a set around it and the Analysis or transformation
    // row, the data sources row above outside.
    row_menu(&mut h, 1, 4);
    assert_eq!(outline(&mut h), "B1: 1 {B2: 2 3 | B3: 4 5}");
    let rows = row_bounds(&mut h);
    let [(3, border)] = branch_borders(&mut h)[..] else {
        panic!("one border");
    };
    assert!(border.top() > rows[0].bottom());
    assert!(border.bottom() > rows[2].bottom());
}

#[gpui_kit::test]
fn arrows_meet_clear_of_a_branchs_edge(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    h.switch_on(&[0, 2]);
    let existing = h.existing_prompts();
    h.include_prompts(&existing[..2]);
    // From the AI Classifiers row down: the arrows from two sources to two
    // classifiers run together about halfway down from the sources to the
    // top of the set's tabs, the longest stretch between them that no edge
    // or tab crosses.
    row_menu(&mut h, 1, 4);
    let [(_, border)] = branch_borders(&mut h)[..] else {
        panic!("one border");
    };
    let source = h.bounds("tree-level-0-node-0".into());
    let classifier = h.bounds("tree-level-1-node-0".into());
    assert!(border.top() - source.bottom() > classifier.top() - border.top());
    let tree = h.tree();
    let edges = h.cx.read(|cx| tree.read(cx).edges());
    assert_eq!(edges.len(), 4);
    let tabs = border.top() - unzoomed(BRANCH_TAB_HEIGHT);
    let middle = (source.bottom() + tabs) / 2.;
    let half = unzoomed(JUNCTION_LENGTH) / 2.;
    for edge in edges {
        let Route::Junction(junction) = edge.route else {
            panic!("the arrows run together: {edge:?}");
        };
        assert_eq!(junction.top, middle - half);
        assert_eq!(junction.bottom, middle + half);
        assert!(junction.bottom < h.bounds("tree-branch-3-tab".into()).top());
    }
}

#[gpui_kit::test]
fn branch_from_here_on_a_row_alone_in_its_tab_branches_its_set_with_every_tab(
    cx: &mut TestAppContext,
) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let page = h.bounds("tree-levels".into());
    // The Analysis or transformation row's copy alone in Branch 3's tab, shown: "Branch
    // From Here" on it branches its set, every tab with it.
    row_menu(&mut h, 2, 4);
    assert_eq!(outline(&mut h), "B1: 1 2 {B2: 3 | B3: 4}");
    row_menu(&mut h, 2, 5);
    assert_eq!(
        outline(&mut h),
        "B1: 1 2 {B4: {B2: 3 | B3: 4} | B5: {B6: 5 | B7: 6}}"
    );
    // The copy shows, and in it the copy of the tab that showed.
    assert_eq!(shown_branches(&mut h), [5, 7]);
    assert_eq!(row_ids(&mut h), [1, 2, 6]);

    // On the first row, the whole tree: Branch 1 given a tab, a copy of it
    // with every set in it.
    h.switch_on(&[0]);
    row_menu(&mut h, 0, 4);
    assert_eq!(
        outline(&mut h),
        "B1: 1 2 {B4: {B2: 3 | B3: 4} | B5: {B6: 5 | B7: 6}} \
         | B8: 7 8 {B9: {B10: 9 | B11: 10} | B12: {B13: 11 | B14: 12}}"
    );
    // The copies of the rows that showed, the source on in its copy.
    assert_eq!(shown_branches(&mut h), [8, 12, 14]);
    assert_eq!(row_ids(&mut h), [7, 8, 12]);
    assert!(h.drawn("tree-level-0-node-0".into()));
    // An outer border with Branch 1's and Branch 8's tabs, around every row,
    // and the sets inside it a step in each.
    let tabs = h.bounds("tree-branch-tabs".into());
    for id in [1, 8] {
        assert!(tabs.contains(&h.bounds(format!("tree-branch-{id}-tab")).center()));
    }
    let rows = row_bounds(&mut h);
    let borders = branch_borders(&mut h);
    let [(8, outer), (12, first), (14, second)] = borders[..] else {
        panic!("three borders: {borders:?}");
    };
    assert_eq!(outer.left(), page.left() + unzoomed(BRANCH_INSET));
    assert!(outer.top() < rows[0].top() && outer.bottom() > rows[2].bottom());
    assert_eq!(first.left(), outer.left() + unzoomed(BRANCH_NEST_INSET));
    assert_eq!(second.left(), first.left() + unzoomed(BRANCH_NEST_INSET));
    // Branch 1's tab shows the original as it was.
    click_branch_tab(&mut h, 1);
    assert_eq!(shown_branches(&mut h), [1, 5, 7]);
    assert_eq!(row_ids(&mut h), [1, 2, 6]);
}

/// Clicks the close button on the tab of the branch `id`, the pointer over
/// the tab first, as it would be.
fn close_branch_tab(h: &mut Harness, id: usize) {
    let tab = h.bounds(format!("tree-branch-{id}-tab")).center();
    h.move_to(tab, None);
    let close = h.bounds(format!("tree-branch-{id}-tab-close")).center();
    h.click(close, MouseButton::Left);
}

/// Presses and releases at `position` without moving the pointer there.
fn press_in_place(h: &mut Harness, position: Point<Pixels>) {
    h.press(position, MouseButton::Left, 1);
    h.release(position, MouseButton::Left, 1);
}

#[gpui_kit::test]
fn a_branch_tabs_close_button_shows_while_the_pointer_is_over_the_tab_and_removes_the_branch(
    cx: &mut TestAppContext,
) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let page = h.bounds("tree-levels".into());
    // Four tabs around every row: "Branch From Here" on the first row,
    // then "Add Branch" on each copy's.
    for _ in 0..3 {
        row_menu(&mut h, 0, 4);
    }
    let four = "B1: 1 2 3 | B2: 4 5 6 | B3: 7 8 9 | B4: 10 11 12";
    assert_eq!(outline(&mut h), four);
    assert_eq!(shown_branches(&mut h), [4]);

    // Each tab keeps room for its close button after its name: a 16px
    // square, two pixels in from the tab's right end, centred on its
    // height.
    let away = point(page.left() + px(4.), page.bottom() - px(4.));
    h.move_to(away, None);
    let (tab3, label3, close3) = (
        h.bounds("tree-branch-3-tab".into()),
        h.bounds("tree-branch-3-tab-label".into()),
        h.bounds("tree-branch-3-tab-close".into()),
    );
    assert_eq!(
        close3.size,
        size(
            unzoomed(BRANCH_TAB_CLOSE_SIZE),
            unzoomed(BRANCH_TAB_CLOSE_SIZE)
        )
    );
    assert_eq!(close3.right(), tab3.right() - px(2.));
    assert_eq!(close3.center().y, tab3.center().y);
    assert!(label3.right() < close3.left());

    // Without the pointer over the tab, its close button doesn't show: a
    // press where it would be is the tab's, and shows it.
    press_in_place(&mut h, close3.center());
    assert_eq!(shown_branches(&mut h), [3]);
    assert_eq!(outline(&mut h), four);
    // With the pointer over the tab, the name stays where it was, and once
    // the pointer leaves, the button goes again.
    h.move_to(away, None);
    let (tab3, label3, close3) = (
        h.bounds("tree-branch-3-tab".into()),
        h.bounds("tree-branch-3-tab-label".into()),
        h.bounds("tree-branch-3-tab-close".into()),
    );
    h.move_to(tab3.center(), None);
    assert_eq!(h.bounds("tree-branch-3-tab-label".into()), label3);
    h.move_to(away, None);
    press_in_place(&mut h, close3.center());
    assert_eq!(outline(&mut h), four);

    // Over a tab not shown, its button shows, and a press on it removes
    // the branch without showing it first: the tab shown stays.
    let (tab2, close2) = (
        h.bounds("tree-branch-2-tab".into()).center(),
        h.bounds("tree-branch-2-tab-close".into()).center(),
    );
    h.move_to(tab2, None);
    press_in_place(&mut h, close2);
    assert_eq!(outline(&mut h), "B1: 1 2 3 | B3: 7 8 9 | B4: 10 11 12");
    assert_eq!(shown_branches(&mut h), [3]);

    // The tab shown goes for the one shown before it, as a pane's active
    // tab goes for the tab active before it: Branch 1, picked after
    // Branch 3, rather than Branch 3 beside it.
    click_branch_tab(&mut h, 1);
    click_branch_tab(&mut h, 4);
    close_branch_tab(&mut h, 4);
    assert_eq!(outline(&mut h), "B1: 1 2 3 | B3: 7 8 9");
    assert_eq!(shown_branches(&mut h), [1]);
    assert_eq!(row_ids(&mut h), [1, 2, 3]);

    // The default branch's set left with one tab shows none.
    close_branch_tab(&mut h, 3);
    assert_eq!(outline(&mut h), "B1: 1 2 3");
    assert!(!h.drawn("tree-branch-tabs".into()));
    assert!(branch_borders(&mut h).is_empty());

    // A set in the rows left with one tab gives way to its rows: the AI
    // Classifiers row branched, and the copy, shown, closed, the original
    // rows show in its place.
    row_menu(&mut h, 1, 4);
    assert_eq!(outline(&mut h), "B1: 1 {B5: 2 3 | B6: 13 14}");
    assert_eq!(shown_branches(&mut h), [6]);
    close_branch_tab(&mut h, 6);
    assert_eq!(outline(&mut h), "B1: 1 2 3");
    assert!(shown_branches(&mut h).is_empty());
    assert_eq!(row_ids(&mut h), [1, 2, 3]);
}

#[gpui_kit::test]
fn a_page_that_showed_a_removed_tab_shows_the_one_left_of_it_or_else_right(
    cx: &mut TestAppContext,
) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    // Two splits before there are branches: their clones have picked no tab.
    h.keys("cmd-k right");
    h.keys("cmd-k right");
    let pages: Vec<Entity<TreeItem>> = {
        let panes = h.panes();
        h.cx.read(|cx| {
            panes
                .iter()
                .map(|pane| {
                    pane.read(cx)
                        .items()
                        .find_map(|item| item.to_any_view().downcast::<TreeItem>().ok())
                        .expect("a 🔬 page")
                })
                .collect()
        })
    };
    let [first, second, _] = &pages[..] else {
        panic!("three 🔬 pages");
    };
    let shown_on = |h: &mut Harness| -> Vec<Vec<usize>> {
        h.cx.read(|cx| {
            pages
                .iter()
                .map(|page| page.read(cx).shown_branches(cx))
                .collect()
        })
    };
    // Four tabs, made on the first page, which shows the last; the others
    // show the first.
    for id in [1, 4, 7] {
        first.update_in(&mut h.cx, |page, _, cx| page.branch_from_here(id, cx));
    }
    h.draw();
    assert_eq!(shown_on(&mut h), [[4], [1], [1]]);

    // On the second page, Branch 3 shown, then closed: with no other tab
    // shown there before, the one left of it, Branch 2, rather than the
    // first. The other pages keep theirs.
    second.update_in(&mut h.cx, |page, _, cx| page.show_branch(3, cx));
    second.update_in(&mut h.cx, |page, _, cx| page.remove_branch(3, cx));
    h.draw();
    assert_eq!(shown_on(&mut h), [[4], [2], [1]]);

    // Branch 1 removed, as its Branch Settings page does: the third page,
    // which showed it as the first tab, shows the one right of it.
    let setup = h.cx.read(|cx| first.read(cx).setup().clone());
    h.cx.update(|_, cx| {
        setup
            .levels
            .update(cx, |levels, cx| levels.remove_branch(1, cx))
    });
    h.draw();
    assert_eq!(shown_on(&mut h), [[4], [2], [2]]);
}

#[gpui_kit::test]
fn a_set_nests_inside_a_tab_and_its_tabs_stack(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let page = h.bounds("tree-levels".into());
    // Branch 1 and Branch 2 around every row, then in Branch 2's tab, the
    // Analysis or transformation row branched: a set inside the tab.
    row_menu(&mut h, 0, 4);
    row_menu(&mut h, 2, 4);
    assert_eq!(outline(&mut h), "B1: 1 2 3 | B2: 4 5 {B3: 6 | B4: 7}");
    assert_eq!(shown_branches(&mut h), [2, 4]);
    let (outer, inner) = (branch_borders(&mut h)[0].1, branch_borders(&mut h)[1].1);
    assert_eq!(outer.left(), page.left() + unzoomed(BRANCH_INSET));
    assert_eq!(inner.left(), outer.left() + unzoomed(BRANCH_NEST_INSET));
    let row = h.bounds("tree-level-2".into());
    assert!(inner.top() < row.top() && inner.bottom() > row.bottom());
    // Every row is a padding in from the innermost border.
    assert_eq!(row.left(), inner.left() + unzoomed(BRANCH_PADDING));

    // Branched again on the inner tab's row, alone in it, the inner set
    // goes into a set of its own: two sets start on the row, the inner's
    // tabs beside the outer's, a step down, on its own border.
    row_menu(&mut h, 2, 5);
    assert_eq!(
        outline(&mut h),
        "B1: 1 2 3 | B2: 4 5 {B5: {B3: 6 | B4: 7} | B6: {B7: 8 | B8: 9}}"
    );
    assert_eq!(shown_branches(&mut h), [2, 6, 8]);
    let (outer_tabs, inner_tab) = (
        h.bounds("tree-branch-set-5".into()),
        h.bounds("tree-branch-7-tab".into()),
    );
    assert_eq!(
        inner_tab.left(),
        outer_tabs.right() + unzoomed(BRANCH_TAB_GAP)
    );
    assert_eq!(
        inner_tab.top(),
        outer_tabs.top() + unzoomed(BRANCH_TAB_HEIGHT) + unzoomed(BRANCH_PADDING)
    );
    let row = h.bounds("tree-level-2".into());
    let (_, nested) = branch_borders(&mut h)[2];
    assert_eq!(inner_tab.bottom(), nested.top());
    assert!(nested.top() < row.top() && nested.bottom() > row.bottom());

    // A split's clone shows the same tabs, then each page its own.
    h.click(tab, MouseButton::Left);
    h.keys("cmd-k right");
    let right = {
        let panes = h.panes();
        h.cx.read(|cx| {
            panes[1]
                .read(cx)
                .active_item()
                .and_then(|item| item.to_any_view().downcast::<TreeItem>().ok())
                .expect("the 🔬 page's clone")
        })
    };
    let tree = h.tree();
    let shown =
        |h: &mut Harness, page: &Entity<TreeItem>| h.cx.read(|cx| page.read(cx).shown_branches(cx));
    assert_eq!(shown(&mut h, &right), shown(&mut h, &tree));
    right.update_in(&mut h.cx, |page, _, cx| page.show_branch(1, cx));
    h.draw();
    assert_eq!(shown(&mut h, &right), [1]);
    assert_eq!(shown(&mut h, &tree), [2, 6, 8]);
}

#[gpui_kit::test]
fn tabs_switch_between_copies_edited_apart(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let pane = h.active_pane();
    let existing = h.existing_prompts();
    h.switch_on(&[0]);
    h.include_prompts(&existing[..1]);
    let classifiers = h.ai_classifiers();

    // "Branch From Here" on the AI Classifiers row: the copy shows, with the
    // prompt.
    row_menu(&mut h, 1, 4);
    assert_eq!(outline(&mut h), "B1: 1 {B2: 2 3 | B3: 4 5}");
    assert!(h.drawn("tree-level-1-node-0".into()));
    // Another prompt in the copy, by its row's AI Classifier page.
    let copy = row_ids(&mut h)[1];
    h.cx.update(|_, cx| {
        classifiers.update(cx, |classifiers, cx| {
            let id = classifiers.prompts()[existing[1]].id.clone();
            classifiers.toggle(copy, &id, cx)
        })
    });
    h.draw();
    assert!(h.drawn("tree-level-1-node-1".into()));
    // Made an Analysis or transformation row, the copy shows its add box; Branch 2's tab
    // shows the AI Classifiers row with its one prompt.
    let tree = h.tree();
    tree.update_in(&mut h.cx, |tree, _, cx| {
        tree.set_level_kind(copy, LevelKind::AiAnalysis, cx)
    });
    h.draw();
    assert!(h.drawn("tree-level-1-add".into()));
    click_branch_tab(&mut h, 2);
    assert!(h.drawn("tree-level-1-node-0".into()));
    assert!(!h.drawn("tree-level-1-node-1".into()));
    assert_eq!(h.active_label(&pane).as_deref(), Some(TREE_TITLE));
    // The page keeps the focus as the rows change.
    assert!(h.pane_focused(&pane));
}

#[gpui_kit::test]
fn each_data_sources_row_has_its_own_sources(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    // Two tabs, each with a data sources row.
    row_menu(&mut h, 0, 4);
    assert_eq!(row_ids(&mut h)[0], 4);
    // The copy's add box opens its Data Source page, whose menu adds a
    // source to it alone.
    let add = h.bounds("tree-level-0-add".into()).center();
    h.click(add, MouseButton::Left);
    assert_eq!(h.active_label(&pane).as_deref(), Some("Data Source"));
    let button = h.bounds("add-data-source-button".into()).center();
    h.move_to(button, None);
    h.click_selector("add-data-source-menu-1");
    h.click_selector("data-source-form-confirm");
    h.click(tab, MouseButton::Left);
    assert!(h.drawn("tree-level-0-node-0".into()));
    click_branch_tab(&mut h, 1);
    assert!(h.drawn("tree-level-0-add".into()));
    // Branch 1's row opens a Data Source page of its own, all off.
    let add = h.bounds("tree-level-0-add".into()).center();
    h.click(add, MouseButton::Left);
    let pages = h.labels(&pane);
    assert_eq!(
        pages.iter().filter(|label| *label == "Data Source").count(),
        2
    );
    let sources = h.data_sources();
    h.cx.read(|cx| {
        let sources = sources.read(cx);
        assert_eq!(sources.enabled_count(1), 0);
        assert_eq!(sources.enabled_count(4), 1);
        let first = sources.sources()[0].route.clone();
        assert!(sources.is_enabled_anywhere(&first));
    });
}

#[gpui_kit::test]
fn removing_a_tabs_last_row_removes_it_and_a_lone_tab_dissolves(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let unbranched = row_bounds(&mut h);
    // The AI Classifiers row and the row under it in tabs of three, the
    // third showing.
    row_menu(&mut h, 1, 4);
    row_menu(&mut h, 1, 5);
    assert_eq!(outline(&mut h), "B1: 1 {B2: 2 3 | B3: 4 5 | B4: 6 7}");
    assert_eq!(shown_branches(&mut h), [4]);

    // "Branch Settings" opens the page of the branch whose tab the row is
    // on; for a row in no set, Branch 1's, which can't be removed. Its
    // name's field is under "Branch Name".
    assert_eq!(BRANCH_SETTINGS_TITLE, "Branch Settings");
    assert_eq!(BRANCH_NAME_FIELD_LABEL, "Branch Name");
    row_menu(&mut h, 1, 6);
    assert_eq!(
        h.active_label(&pane).as_deref(),
        Some("Branch Settings: Branch 4")
    );
    assert!(h.drawn("branch-settings-remove".into()));
    h.click(tab, MouseButton::Left);
    row_menu(&mut h, 0, 5);
    assert_eq!(
        h.active_label(&pane).as_deref(),
        Some("Branch Settings: Branch 1")
    );
    assert!(!h.drawn("branch-settings-remove".into()));
    // Renamed there, the tab follows.
    h.click(tab, MouseButton::Left);
    row_menu(&mut h, 1, 6);
    let page4 = h.cx.read(|cx| {
        pane.read(cx)
            .active_item()
            .and_then(|item| item.to_any_view().downcast::<BranchSettingsPage>().ok())
            .expect("a Branch Settings page")
    });
    let input = h.cx.read(|cx| page4.read(cx).name().clone());
    h.cx.update(|window, cx| {
        input.update(cx, |input, cx| input.set_value("", window, cx));
        window.focus(&input.read(cx).focus_handle(cx), cx);
    });
    h.draw();
    h.cx.simulate_input("Extraction");
    h.draw();
    assert_eq!(
        h.active_label(&pane).as_deref(),
        Some("Branch Settings: Extraction")
    );

    // "Remove Branch" removes the tab and its rows; the page shows the
    // first tab of the set.
    assert_eq!(REMOVE_BRANCH_LABEL, "Remove Branch");
    let remove = h.bounds("branch-settings-remove".into()).center();
    h.click(remove, MouseButton::Left);
    assert_eq!(
        h.active_label(&pane).as_deref(),
        Some("Branch Settings: removed")
    );
    h.click(tab, MouseButton::Left);
    assert_eq!(outline(&mut h), "B1: 1 {B2: 2 3 | B3: 4 5}");
    // Removing a tab's last row removes the tab, and the set, left with
    // one, gives way to its rows.
    click_branch_tab(&mut h, 3);
    for ix in [2, 1] {
        let actions = h.bounds(format!("tree-level-{ix}-actions")).center();
        h.click(actions, MouseButton::Left);
        h.keys("up enter");
    }
    assert_eq!(outline(&mut h), "B1: 1 2 3");
    assert!(branch_borders(&mut h).is_empty());
    assert!(!h.drawn("tree-branch-2-tab".into()));
    assert_eq!(row_bounds(&mut h), unbranched);
}

#[gpui_kit::test]
fn rows_are_added_and_dragged_within_their_sequence(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    // The AI Classifiers row in a set; "Add Row Below" on its copy adds to
    // its tab.
    row_menu(&mut h, 1, 4);
    row_menu(&mut h, 1, 3);
    assert_eq!(outline(&mut h), "B1: 1 {B2: 2 3 | B3: 4 6 5}");
    // In edit mode, the insert button under the tab's last row adds to the
    // tab too.
    let edit = h.bounds("tree-edit-rows".into()).center();
    h.click(edit, MouseButton::Left);
    let insert = scrolled_into_view(&mut h, "tree-level-3-insert-below").center();
    h.click(insert, MouseButton::Left);
    assert_eq!(outline(&mut h), "B1: 1 {B2: 2 3 | B3: 4 6 5 7}");
    // A row dragged past another in its tab trades places with it.
    let handle = h.bounds("tree-level-1-drag-handle".into()).center();
    let target = h.bounds("tree-level-2".into()).center().y + px(10.);
    h.drag(handle, point(handle.x, target));
    assert_eq!(outline(&mut h), "B1: 1 {B2: 2 3 | B3: 6 4 5 7}");
    // The first under the data sources row adds to Branch 1.
    let insert = h.bounds("tree-level-0-insert-below".into()).center();
    h.click(insert, MouseButton::Left);
    assert_eq!(outline(&mut h), "B1: 1 8 {B2: 2 3 | B3: 6 4 5 7}");
}

#[gpui_kit::test]
fn a_row_that_starts_its_branch_adds_a_row_above_it_outside_and_none_adds_one_below(
    cx: &mut TestAppContext,
) {
    assert_eq!(
        ADD_ROW_ABOVE_OUTSIDE_LABEL,
        "Add Row Above Outside the Branch"
    );
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let row_settings = |h: &mut Harness| {
        let label = h.active_label(&pane).unwrap_or_default();
        assert!(label.starts_with(ROW_SETTINGS_TITLE), "{label}");
        h.click(tab, MouseButton::Left);
    };
    row_menu(&mut h, 1, 4);
    assert_eq!(outline(&mut h), "B1: 1 {B2: 2 3 | B3: 4 5}");
    // The tab's first row starts it: the menu's first item adds a row above
    // the set, in Branch 1, and after "Add Row Below" comes "Row Settings".
    row_menu(&mut h, 1, 4);
    row_settings(&mut h);
    row_menu(&mut h, 1, 1);
    assert_eq!(outline(&mut h), "B1: 1 6 {B2: 2 3 | B3: 4 5}");
    // Its last row ends it, but no item adds a row under the set: after
    // "Add Row Below", which adds one in the tab, comes "Row Settings".
    row_menu(&mut h, 3, 3);
    row_settings(&mut h);
    assert_eq!(outline(&mut h), "B1: 1 6 {B2: 2 3 | B3: 4 5}");
    row_menu(&mut h, 3, 2);
    assert_eq!(outline(&mut h), "B1: 1 6 {B2: 2 3 | B3: 4 5 7}");
    assert_eq!(row_ids(&mut h), [1, 6, 4, 5, 7]);
    let tree = h.tree();
    let inserted = h.cx.read(|cx| {
        let levels = tree.read(cx).levels(cx);
        levels
            .iter()
            .map(|level| level.inserted)
            .collect::<Vec<_>>()
    });
    assert_eq!(inserted, [false, true, false, false, true]);
}

#[gpui_kit::test]
fn no_row_goes_under_the_top_tabs(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    row_menu(&mut h, 0, 4);
    assert_eq!(outline(&mut h), "B1: 1 2 3 | B2: 4 5 6");
    // Above a tab's data sources row, outside its branch, the item is there
    // but disabled, as "Add Row Above" is.
    row_menu(&mut h, 0, 1);
    assert_eq!(outline(&mut h), "B1: 1 2 3 | B2: 4 5 6");
    // Below the last row, a row goes in its tab only, from the menu and
    // from the one insert button under it.
    row_menu(&mut h, 2, 2);
    assert_eq!(outline(&mut h), "B1: 1 2 3 | B2: 4 5 6 7");
    let edit = h.bounds("tree-edit-rows".into()).center();
    h.click(edit, MouseButton::Left);
    assert!(!h.drawn("tree-level-3-insert-below-1".into()));
    let insert = scrolled_into_view(&mut h, "tree-level-3-insert-below").center();
    h.click(insert, MouseButton::Left);
    assert_eq!(outline(&mut h), "B1: 1 2 3 | B2: 4 5 6 7 8");
    // The TOML reads back as it was.
    let layout = h.layout();
    assert_eq!(Layout::parse(&layout.to_toml()), Ok(layout));
}

#[gpui_kit::test]
fn a_rows_bands_span_the_page_under_the_borders(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let tree = h.tree();
    let page = h.bounds("tree-levels".into());
    row_menu(&mut h, 1, 4);
    let (_, border) = branch_borders(&mut h)[0];

    // Over a branched row's "…" button, its band spans the page, past the
    // border, from as far above its boxes to as far below.
    let actions = h.bounds("tree-level-1-actions".into()).center();
    h.move_to(actions, None);
    let row = h.bounds("tree-level-1".into());
    let band =
        h.cx.read(|cx| tree.read(cx).row_highlight())
            .expect("a band");
    assert_eq!((band.left(), band.right()), (page.left(), page.right()));
    assert!(band.left() < border.left() && border.right() < band.right());
    assert_eq!(row.top() - band.top(), unzoomed(INSERTED_ROW_MARGIN));
    assert!(band.top() > border.top() && band.bottom() < border.bottom());

    // So does the band of a row inserted while it is new.
    let edit = h.bounds("tree-edit-rows".into()).center();
    h.click(edit, MouseButton::Left);
    let insert = h.bounds("tree-level-1-insert-below".into()).center();
    h.click(insert, MouseButton::Left);
    let new = row_ids(&mut h)[2];
    let row = h.bounds("tree-level-2".into());
    let bands = h.cx.read(|cx| tree.read(cx).new_row_bands());
    let [(id, band)] = bands[..] else {
        panic!("one new row's band: {bands:?}");
    };
    assert_eq!(id, new);
    assert_eq!((band.left(), band.right()), (page.left(), page.right()));
    assert_eq!((band.top(), band.bottom()), (row.top(), row.bottom()));
    h.click(edit, MouseButton::Left);
    h.cx.executor().advance_clock(NEW_ROW_FADE);
    h.draw();
    assert!(h.cx.read(|cx| tree.read(cx).new_row_bands()).is_empty());
}
