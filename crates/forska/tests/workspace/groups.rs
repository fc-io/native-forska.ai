//! Groups of rows: grouping, group tabs, nested sets and copies edited apart.

use super::*;

/// The 🔬 rows' tree written out: rows by id, sets as "{G2: … | G3: …}",
/// and the top set's tabs as "G1: … | G2: …".
fn outline(h: &mut Harness) -> String {
    fn items(items: &[Item<Level>]) -> String {
        let parts: Vec<String> = items
            .iter()
            .map(|item| match item {
                Item::Row(row) => row.id.to_string(),
                Item::Set(set) => format!("{{{}}}", groups(set)),
            })
            .collect();
        parts.join(" ")
    }
    fn groups(set: &GroupSet<Level>) -> String {
        let parts: Vec<String> = set
            .groups
            .iter()
            .map(|group| format!("G{}: {}", group.id, items(&group.items)))
            .collect();
        parts.join(" | ")
    }
    let tree = h.tree();
    h.cx.read(|cx| groups(&tree.read(cx).tree(cx).top))
}

/// The borders the 🔬 page last drew, by the id of each set's group shown.
fn group_borders(h: &mut Harness) -> Vec<(usize, Bounds<Pixels>)> {
    let tree = h.tree();
    h.cx.read(|cx| tree.read(cx).group_borders())
}

/// The ids of the groups whose tabs the 🔬 page shows, one for each set.
fn shown_groups(h: &mut Harness) -> Vec<usize> {
    let tree = h.tree();
    h.cx.read(|cx| tree.read(cx).shown_groups(cx))
}

/// Clicks the tab of the group `id`.
fn click_group_tab(h: &mut Harness, id: usize) {
    let tab = h.bounds(format!("tree-group-{id}-tab")).center();
    h.click(tab, MouseButton::Left);
}

/// The 🔬 rows shown laid out, from the top.
fn row_bounds(h: &mut Harness) -> Vec<Bounds<Pixels>> {
    (0..row_ids(h).len())
        .map(|ix| h.bounds(format!("tree-level-{ix}")))
        .collect()
}

#[gpui_kit::test]
fn group_row_on_the_first_row_gives_two_tabs_each_with_a_data_sources_row(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let page = h.bounds("tree-levels".into());
    let ungrouped = row_bounds(&mut h);
    // With the default group alone, no tabs and no borders.
    assert!(group_borders(&mut h).is_empty());
    assert!(!h.drawn("tree-group-tabs".into()));

    // "Group Row", after "Row Settings", on the data sources row: a set of
    // two tabs, Group 2 holding the row and Group 3 a copy, which shows.
    assert_eq!(GROUP_ROW_LABEL, "Group Row");
    row_menu(&mut h, 0, 4);
    assert_eq!(outline(&mut h), "G1: {G2: 1 | G3: 4} 2 3");
    assert_eq!(shown_groups(&mut h), [3]);
    assert_eq!(row_ids(&mut h), [4, 2, 3]);
    // Each tab holds a data sources row with its add box.
    assert!(h.drawn("tree-level-0-add".into()));
    click_group_tab(&mut h, 2);
    assert_eq!(row_ids(&mut h), [1, 2, 3]);
    assert!(h.drawn("tree-level-0-add".into()));

    // One border, around the first row only, in from the page's sides, with
    // the set's two tabs on its top edge, and none for Group 1.
    let rows = row_bounds(&mut h);
    let borders = group_borders(&mut h);
    let [(id, border)] = borders[..] else {
        panic!("one border: {borders:?}");
    };
    assert_eq!(id, 2);
    assert_eq!(border.left(), page.left() + unzoomed(GROUP_INSET));
    assert_eq!(border.right(), page.right() - unzoomed(GROUP_INSET));
    let band = unzoomed(INSERTED_ROW_MARGIN) + unzoomed(GROUP_PADDING);
    assert_eq!(border.top(), rows[0].top() - band);
    assert_eq!(border.bottom(), rows[0].bottom() + band);
    assert!(border.bottom() < rows[1].top());
    assert!(!h.drawn("tree-group-1-tab".into()));
    let (tab2, tab3) = (
        h.bounds("tree-group-2-tab".into()),
        h.bounds("tree-group-3-tab".into()),
    );
    assert_eq!(tab2.left(), border.left() + unzoomed(GROUP_TAB_INSET));
    assert_eq!(tab3.left(), tab2.right() + unzoomed(GROUP_TAB_GAP));
    // The tab shown covers the border's edge; the other stops at it.
    assert_eq!(tab2.bottom(), border.top() + unzoomed(GROUP_BORDER));
    assert_eq!(tab3.bottom(), border.top());
    assert_eq!(
        tab2.top(),
        page.top() + unzoomed(TOP_BAR_HEIGHT) + unzoomed(GROUP_PADDING)
    );
    // The rows are in from the border, and the first lower by the tabs.
    for (ix, row) in rows.iter().enumerate() {
        assert_eq!(
            row.left(),
            border.left() + unzoomed(GROUP_PADDING),
            "row {ix}"
        );
    }
    assert_eq!(
        rows[0].top(),
        ungrouped[0].top() + unzoomed(GROUP_PADDING) * 2. + unzoomed(GROUP_TAB_HEIGHT)
    );
    // The arrows run between the rows shown: from the first tab's sources.
    h.switch_on(&[0]);
    let existing = h.existing_prompts();
    h.include_prompts(&existing[..1]);
    let tree = h.tree();
    assert_eq!(h.cx.read(|cx| tree.read(cx).edges().len()), 1);
    click_group_tab(&mut h, 3);
    assert_eq!(h.cx.read(|cx| tree.read(cx).edges().len()), 0);
}

#[gpui_kit::test]
fn group_from_here_down_on_the_first_row_outlines_every_row_with_two_tabs(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let page = h.bounds("tree-levels".into());
    // A source on and a prompt included, which the copy takes.
    h.switch_on(&[0]);
    let existing = h.existing_prompts();
    h.include_prompts(&existing[..1]);
    let (sources, classifiers) = (h.data_sources(), h.ai_classifiers());

    assert_eq!(GROUP_FROM_HERE_DOWN_LABEL, "Group From Here Down");
    row_menu(&mut h, 0, 5);
    assert_eq!(outline(&mut h), "G1: 1 2 3 | G2: 4 5 6");
    assert_eq!(shown_groups(&mut h), [2]);
    let tabs = h.bounds("tree-group-tabs".into());
    for id in [1, 2] {
        assert!(tabs.contains(&h.bounds(format!("tree-group-{id}-tab")).center()));
    }
    // One border, around every row.
    let rows = row_bounds(&mut h);
    let borders = group_borders(&mut h);
    let [(2, border)] = borders[..] else {
        panic!("one border, Group 2's: {borders:?}");
    };
    assert_eq!(border.left(), page.left() + unzoomed(GROUP_INSET));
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

    // Copies are their own: a second source on in Group 2's tab leaves
    // Group 1's as it was.
    h.switch_on(&[1]);
    assert!(h.drawn("tree-level-0-node-1".into()));
    click_group_tab(&mut h, 1);
    assert_eq!(row_ids(&mut h), [1, 2, 3]);
    assert!(h.drawn("tree-level-0-node-0".into()));
    assert!(!h.drawn("tree-level-0-node-1".into()));
    assert_eq!(group_borders(&mut h)[0].0, 1);

    // "Group From Here Down" on a tab's top row adds a third tab, a copy of
    // that tab, after it, which shows.
    click_group_tab(&mut h, 2);
    row_menu(&mut h, 0, 5);
    assert_eq!(outline(&mut h), "G1: 1 2 3 | G2: 4 5 6 | G3: 7 8 9");
    assert_eq!(shown_groups(&mut h), [3]);
    assert!(h.drawn("tree-level-0-node-1".into()));
}

#[gpui_kit::test]
fn grouping_the_second_row_leaves_the_rows_above_it(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);

    // "Group Row": a border around the AI Classifiers row alone, the data
    // sources row above it and the AI analysis row under it outside.
    row_menu(&mut h, 1, 4);
    assert_eq!(outline(&mut h), "G1: 1 {G2: 2 | G3: 4} 3");
    let rows = row_bounds(&mut h);
    let [(3, border)] = group_borders(&mut h)[..] else {
        panic!("one border");
    };
    assert!(border.top() > rows[0].bottom() && border.top() < rows[1].top());
    assert!(border.bottom() > rows[1].bottom() && border.bottom() < rows[2].top());
    // Its tabs over its row, not in a strip over the first.
    assert!(!h.drawn("tree-group-tabs".into()));
    assert!(h.bounds("tree-group-2-tab".into()).top() > rows[0].bottom());

    // "Group Row" on the row under it, the AI analysis row: a set around it
    // alone, beside the first.
    row_menu(&mut h, 2, 4);
    assert_eq!(outline(&mut h), "G1: 1 {G2: 2 | G3: 4} {G4: 3 | G5: 5}");
}

#[gpui_kit::test]
fn group_from_here_down_is_disabled_with_nothing_under_the_row(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let tree = h.tree();
    let setup = h.cx.read(|cx| tree.read(cx).setup().clone());
    let offered = |h: &mut Harness, id: usize| {
        h.cx.read(|cx| setup.levels.read(cx).can_group_from_here_down(id))
    };
    let pick = |h: &mut Harness, ix: usize, keys: &str| {
        let actions = h.bounds(format!("tree-level-{ix}-actions")).center();
        h.click(actions, MouseButton::Left);
        h.keys(keys);
    };

    // On the page's last row it would group the row alone, as "Group Row"
    // does: it is disabled, and the keys pass over it, as over a disabled
    // "Remove Row". Up from the bottom, past "Remove Row", is "Group Row".
    assert!(offered(&mut h, 1) && offered(&mut h, 2));
    assert!(!offered(&mut h, 3));
    pick(&mut h, 2, "up up enter");
    assert_eq!(outline(&mut h), "G1: 1 2 {G2: 3 | G3: 4}");

    // A bottom row alone in its tab stands for its set, the last item too:
    // down past "Group Row", the keys go to "Group Settings".
    assert!(!offered(&mut h, 3) && !offered(&mut h, 4));
    row_menu(&mut h, 2, 7);
    assert_eq!(
        h.active_label(&pane).as_deref(),
        Some("Group Settings: Group 3")
    );
    assert_eq!(outline(&mut h), "G1: 1 2 {G2: 3 | G3: 4}");
    h.click(tab, MouseButton::Left);
    close_group_tab(&mut h, 3);
    assert_eq!(outline(&mut h), "G1: 1 2 3");

    // The last row of a tab of several, likewise; the tab's top row takes
    // the whole tab, and gives its set a third tab.
    row_menu(&mut h, 1, 5);
    assert_eq!(outline(&mut h), "G1: 1 {G4: 2 3 | G5: 5 6}");
    assert_eq!(row_ids(&mut h), [1, 5, 6]);
    assert!(!offered(&mut h, 6) && !offered(&mut h, 3));
    assert!(offered(&mut h, 5));
    row_menu(&mut h, 1, 6);
    assert_eq!(outline(&mut h), "G1: 1 {G4: 2 3 | G5: 5 6 | G6: 7 8}");
}

#[gpui_kit::test]
fn group_from_here_down_on_the_second_row_leaves_the_rows_above_it(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    // From the AI Classifiers row down: a set around it and the AI analysis
    // row, the data sources row above outside.
    row_menu(&mut h, 1, 5);
    assert_eq!(outline(&mut h), "G1: 1 {G2: 2 3 | G3: 4 5}");
    let rows = row_bounds(&mut h);
    let [(3, border)] = group_borders(&mut h)[..] else {
        panic!("one border");
    };
    assert!(border.top() > rows[0].bottom());
    assert!(border.bottom() > rows[2].bottom());
}

#[gpui_kit::test]
fn group_from_here_down_on_a_row_alone_in_its_tab_groups_its_set_with_every_tab(
    cx: &mut TestAppContext,
) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let page = h.bounds("tree-levels".into());
    // The AI Classifiers row alone in Group 3's tab, shown: "Group From Here
    // Down" on it groups its set and the row under it, every tab with them.
    row_menu(&mut h, 1, 4);
    assert_eq!(outline(&mut h), "G1: 1 {G2: 2 | G3: 4} 3");
    row_menu(&mut h, 1, 7);
    assert_eq!(
        outline(&mut h),
        "G1: 1 {G4: {G2: 2 | G3: 4} 3 | G5: {G6: 5 | G7: 6} 7}"
    );
    // The copy shows, and in it the copy of the tab that showed.
    assert_eq!(shown_groups(&mut h), [5, 7]);
    assert_eq!(row_ids(&mut h), [1, 6, 7]);

    // The data sources row alone in its tab too: on the first row, the
    // whole tree, Group 1 given a tab, a copy of it with every set in it.
    row_menu(&mut h, 0, 4);
    assert_eq!(shown_groups(&mut h), [9, 5, 7]);
    assert_eq!(row_ids(&mut h), [8, 6, 7]);
    h.switch_on(&[0]);
    row_menu(&mut h, 0, 6);
    assert_eq!(
        outline(&mut h),
        "G1: {G8: 1 | G9: 8} {G4: {G2: 2 | G3: 4} 3 | G5: {G6: 5 | G7: 6} 7} \
         | G10: {G11: 9 | G12: 10} {G13: {G14: 11 | G15: 12} 13 | G16: {G17: 14 | G18: 15} 16}"
    );
    // The copies of the rows that showed, the source on in its copy.
    assert_eq!(shown_groups(&mut h), [10, 12, 16, 18]);
    assert_eq!(row_ids(&mut h), [10, 15, 16]);
    assert!(h.drawn("tree-level-0-node-0".into()));
    // An outer border with Group 1's and Group 10's tabs, around every row,
    // and the sets inside it a step in.
    let tabs = h.bounds("tree-group-tabs".into());
    for id in [1, 10] {
        assert!(tabs.contains(&h.bounds(format!("tree-group-{id}-tab")).center()));
    }
    let rows = row_bounds(&mut h);
    let borders = group_borders(&mut h);
    let [(10, outer), (12, first), (16, second), (18, third)] = borders[..] else {
        panic!("four borders: {borders:?}");
    };
    assert_eq!(outer.left(), page.left() + unzoomed(GROUP_INSET));
    assert!(outer.top() < rows[0].top() && outer.bottom() > rows[2].bottom());
    assert_eq!(first.left(), outer.left() + unzoomed(GROUP_NEST_INSET));
    assert_eq!(second.left(), first.left());
    assert_eq!(third.left(), second.left() + unzoomed(GROUP_NEST_INSET));
    // Group 1's tab shows the original as it was.
    click_group_tab(&mut h, 1);
    assert_eq!(shown_groups(&mut h), [1, 9, 5, 7]);
    assert_eq!(row_ids(&mut h), [8, 6, 7]);

    // "Group Row" on a row alone in its tab still gives its set a tab.
    click_group_tab(&mut h, 10);
    row_menu(&mut h, 0, 5);
    let tree = h.tree();
    assert_eq!(
        h.cx.read(|cx| tree.read(cx).tree(cx).tabs_of(12)),
        [11, 12, 19]
    );
    assert_eq!(shown_groups(&mut h), [10, 19, 16, 18]);
}

/// Clicks the close button on the tab of the group `id`, the pointer over
/// the tab first, as it would be.
fn close_group_tab(h: &mut Harness, id: usize) {
    let tab = h.bounds(format!("tree-group-{id}-tab")).center();
    h.move_to(tab, None);
    let close = h.bounds(format!("tree-group-{id}-tab-close")).center();
    h.click(close, MouseButton::Left);
}

/// Presses and releases at `position` without moving the pointer there.
fn press_in_place(h: &mut Harness, position: Point<Pixels>) {
    h.press(position, MouseButton::Left, 1);
    h.release(position, MouseButton::Left, 1);
}

#[gpui_kit::test]
fn a_group_tabs_close_button_shows_while_the_pointer_is_over_the_tab_and_removes_the_group(
    cx: &mut TestAppContext,
) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let page = h.bounds("tree-levels".into());
    // Four tabs around every row: "Group From Here Down" on the first row,
    // then on each copy's.
    for _ in 0..3 {
        row_menu(&mut h, 0, 5);
    }
    let four = "G1: 1 2 3 | G2: 4 5 6 | G3: 7 8 9 | G4: 10 11 12";
    assert_eq!(outline(&mut h), four);
    assert_eq!(shown_groups(&mut h), [4]);

    // Each tab keeps room for its close button after its name: a 16px
    // square, two pixels in from the tab's right end, centred on its
    // height.
    let away = point(page.left() + px(4.), page.bottom() - px(4.));
    h.move_to(away, None);
    let (tab3, label3, close3) = (
        h.bounds("tree-group-3-tab".into()),
        h.bounds("tree-group-3-tab-label".into()),
        h.bounds("tree-group-3-tab-close".into()),
    );
    assert_eq!(
        close3.size,
        size(
            unzoomed(GROUP_TAB_CLOSE_SIZE),
            unzoomed(GROUP_TAB_CLOSE_SIZE)
        )
    );
    assert_eq!(close3.right(), tab3.right() - px(2.));
    assert_eq!(close3.center().y, tab3.center().y);
    assert!(label3.right() < close3.left());

    // Without the pointer over the tab, its close button doesn't show: a
    // press where it would be is the tab's, and shows it.
    press_in_place(&mut h, close3.center());
    assert_eq!(shown_groups(&mut h), [3]);
    assert_eq!(outline(&mut h), four);
    // With the pointer over the tab, the name stays where it was, and once
    // the pointer leaves, the button goes again.
    h.move_to(away, None);
    let (tab3, label3, close3) = (
        h.bounds("tree-group-3-tab".into()),
        h.bounds("tree-group-3-tab-label".into()),
        h.bounds("tree-group-3-tab-close".into()),
    );
    h.move_to(tab3.center(), None);
    assert_eq!(h.bounds("tree-group-3-tab-label".into()), label3);
    h.move_to(away, None);
    press_in_place(&mut h, close3.center());
    assert_eq!(outline(&mut h), four);

    // Over a tab not shown, its button shows, and a press on it removes
    // the group without showing it first: the tab shown stays.
    let (tab2, close2) = (
        h.bounds("tree-group-2-tab".into()).center(),
        h.bounds("tree-group-2-tab-close".into()).center(),
    );
    h.move_to(tab2, None);
    press_in_place(&mut h, close2);
    assert_eq!(outline(&mut h), "G1: 1 2 3 | G3: 7 8 9 | G4: 10 11 12");
    assert_eq!(shown_groups(&mut h), [3]);

    // The tab shown goes for the one shown before it, as a pane's active
    // tab goes for the tab active before it: Group 1, picked after
    // Group 3, rather than Group 3 beside it.
    click_group_tab(&mut h, 1);
    click_group_tab(&mut h, 4);
    close_group_tab(&mut h, 4);
    assert_eq!(outline(&mut h), "G1: 1 2 3 | G3: 7 8 9");
    assert_eq!(shown_groups(&mut h), [1]);
    assert_eq!(row_ids(&mut h), [1, 2, 3]);

    // The default group's set left with one tab shows none.
    close_group_tab(&mut h, 3);
    assert_eq!(outline(&mut h), "G1: 1 2 3");
    assert!(!h.drawn("tree-group-tabs".into()));
    assert!(group_borders(&mut h).is_empty());

    // A set in the rows left with one tab gives way to its rows: the AI
    // Classifiers row grouped, and the copy, shown, closed, the original row
    // shows in its place.
    row_menu(&mut h, 1, 4);
    assert_eq!(outline(&mut h), "G1: 1 {G5: 2 | G6: 13} 3");
    assert_eq!(shown_groups(&mut h), [6]);
    close_group_tab(&mut h, 6);
    assert_eq!(outline(&mut h), "G1: 1 2 3");
    assert!(shown_groups(&mut h).is_empty());
    assert_eq!(row_ids(&mut h), [1, 2, 3]);
}

#[gpui_kit::test]
fn a_page_that_showed_a_removed_tab_shows_the_one_left_of_it_or_else_right(
    cx: &mut TestAppContext,
) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    // Two splits before there are groups: their clones have picked no tab.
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
                .map(|page| page.read(cx).shown_groups(cx))
                .collect()
        })
    };
    // Four tabs, made on the first page, which shows the last; the others
    // show the first.
    for id in [1, 4, 7] {
        first.update_in(&mut h.cx, |page, _, cx| page.group_from_here_down(id, cx));
    }
    h.draw();
    assert_eq!(shown_on(&mut h), [[4], [1], [1]]);

    // On the second page, Group 3 shown, then closed: with no other tab
    // shown there before, the one left of it, Group 2, rather than the
    // first. The other pages keep theirs.
    second.update_in(&mut h.cx, |page, _, cx| page.show_group(3, cx));
    second.update_in(&mut h.cx, |page, _, cx| page.remove_group(3, cx));
    h.draw();
    assert_eq!(shown_on(&mut h), [[4], [2], [1]]);

    // Group 1 removed, as its Group Settings page does: the third page,
    // which showed it as the first tab, shows the one right of it.
    let setup = h.cx.read(|cx| first.read(cx).setup().clone());
    h.cx.update(|_, cx| {
        setup
            .levels
            .update(cx, |levels, cx| levels.remove_group(1, cx))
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
    // Group 1 and Group 2 around every row, then in Group 2's tab, the AI
    // Classifiers row grouped: a set inside the tab.
    row_menu(&mut h, 0, 5);
    row_menu(&mut h, 1, 4);
    assert_eq!(outline(&mut h), "G1: 1 2 3 | G2: 4 {G3: 5 | G4: 7} 6");
    assert_eq!(shown_groups(&mut h), [2, 4]);
    let (outer, inner) = (group_borders(&mut h)[0].1, group_borders(&mut h)[1].1);
    assert_eq!(outer.left(), page.left() + unzoomed(GROUP_INSET));
    assert_eq!(inner.left(), outer.left() + unzoomed(GROUP_NEST_INSET));
    let row = h.bounds("tree-level-1".into());
    assert!(inner.top() < row.top() && inner.bottom() > row.bottom());
    // Every row is a padding in from the innermost border.
    assert_eq!(row.left(), inner.left() + unzoomed(GROUP_PADDING));

    // Grouped again on the tab's first row, a set there starts with
    // Group 2's: its tabs beside the outer set's, a step down, on its own
    // border.
    row_menu(&mut h, 0, 4);
    assert_eq!(
        outline(&mut h),
        "G1: 1 2 3 | G2: {G5: 4 | G6: 8} {G3: 5 | G4: 7} 6"
    );
    let (outer_tabs, inner_tab) = (
        h.bounds("tree-group-set-1".into()),
        h.bounds("tree-group-5-tab".into()),
    );
    assert_eq!(
        inner_tab.left(),
        outer_tabs.right() + unzoomed(GROUP_TAB_GAP)
    );
    assert_eq!(
        inner_tab.top(),
        outer_tabs.top() + unzoomed(GROUP_TAB_HEIGHT) + unzoomed(GROUP_PADDING)
    );
    let first = h.bounds("tree-level-0".into());
    let (_, nested) = group_borders(&mut h)[1];
    assert_eq!(inner_tab.bottom(), nested.top());
    assert!(nested.bottom() < h.bounds("tree-level-1".into()).top());
    assert!(nested.top() < first.top());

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
        |h: &mut Harness, page: &Entity<TreeItem>| h.cx.read(|cx| page.read(cx).shown_groups(cx));
    assert_eq!(shown(&mut h, &right), shown(&mut h, &tree));
    right.update_in(&mut h.cx, |page, _, cx| page.show_group(1, cx));
    h.draw();
    assert_eq!(shown(&mut h, &right), [1]);
    assert_eq!(shown(&mut h, &tree), [2, 6, 4]);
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

    // "Group Row" on the AI Classifiers row: the copy shows, with the prompt.
    row_menu(&mut h, 1, 4);
    assert_eq!(outline(&mut h), "G1: 1 {G2: 2 | G3: 4} 3");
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
    // Made an AI analysis row, the copy shows its add box; Group 2's tab
    // shows the AI Classifiers row with its one prompt.
    let tree = h.tree();
    tree.update_in(&mut h.cx, |tree, _, cx| {
        tree.set_level_kind(copy, LevelKind::AiAnalysis, cx)
    });
    h.draw();
    assert!(h.drawn("tree-level-1-add".into()));
    click_group_tab(&mut h, 2);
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
    // The copy's add box opens its Data Source page, whose switch turns a
    // source on for it alone.
    let add = h.bounds("tree-level-0-add".into()).center();
    h.click(add, MouseButton::Left);
    assert_eq!(h.active_label(&pane).as_deref(), Some("Data Source"));
    let switch = h.bounds("data-source-0".into()).center();
    h.click(switch, MouseButton::Left);
    h.click(tab, MouseButton::Left);
    assert!(h.drawn("tree-level-0-node-0".into()));
    click_group_tab(&mut h, 2);
    assert!(h.drawn("tree-level-0-add".into()));
    // Group 2's row opens a Data Source page of its own, all off.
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
    let ungrouped = row_bounds(&mut h);
    let tree = h.tree();
    // The AI Classifiers row in tabs of three, the third showing.
    row_menu(&mut h, 1, 4);
    row_menu(&mut h, 1, 6);
    assert_eq!(outline(&mut h), "G1: 1 {G2: 2 | G3: 4 | G4: 5} 3");
    assert_eq!(shown_groups(&mut h), [4]);

    // "Group Settings" opens the page of the group whose tab the row is on;
    // for a row in no set, Group 1's, which can't be removed. Its name's
    // field is under "Group Name".
    assert_eq!(GROUP_SETTINGS_TITLE, "Group Settings");
    assert_eq!(GROUP_NAME_FIELD_LABEL, "Group Name");
    row_menu(&mut h, 1, 8);
    assert_eq!(
        h.active_label(&pane).as_deref(),
        Some("Group Settings: Group 4")
    );
    assert!(h.drawn("group-settings-remove".into()));
    h.click(tab, MouseButton::Left);
    row_menu(&mut h, 0, 6);
    assert_eq!(
        h.active_label(&pane).as_deref(),
        Some("Group Settings: Group 1")
    );
    assert!(!h.drawn("group-settings-remove".into()));
    // Renamed there, the tab follows.
    let page = h.cx.read(|cx| {
        pane.read(cx)
            .active_item()
            .and_then(|item| item.to_any_view().downcast::<GroupSettingsPage>().ok())
            .expect("a Group Settings page")
    });
    h.click(tab, MouseButton::Left);
    row_menu(&mut h, 1, 8);
    let page4 = h.cx.read(|cx| {
        pane.read(cx)
            .active_item()
            .and_then(|item| item.to_any_view().downcast::<GroupSettingsPage>().ok())
            .expect("a Group Settings page")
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
        Some("Group Settings: Extraction")
    );
    let _ = page;

    // "Remove Group" removes the tab and its row; the page shows the first
    // tab of the set.
    assert_eq!(REMOVE_GROUP_LABEL, "Remove Group");
    let remove = h.bounds("group-settings-remove".into()).center();
    h.click(remove, MouseButton::Left);
    assert_eq!(
        h.active_label(&pane).as_deref(),
        Some("Group Settings: removed")
    );
    h.click(tab, MouseButton::Left);
    assert_eq!(outline(&mut h), "G1: 1 {G2: 2 | G3: 4} 3");
    // Removing a tab's last row removes the tab, and the set, left with
    // one, gives way to its rows.
    click_group_tab(&mut h, 3);
    let last = h.bounds("tree-level-1-actions".into()).center();
    h.click(last, MouseButton::Left);
    h.keys("up enter");
    assert_eq!(outline(&mut h), "G1: 1 2 3");
    assert!(group_borders(&mut h).is_empty());
    assert!(!h.drawn("tree-group-2-tab".into()));
    assert_eq!(row_bounds(&mut h), ungrouped);
    let _ = tree;
}

#[gpui_kit::test]
fn rows_are_added_and_dragged_within_their_sequence(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    // The AI Classifiers row in a set; "Add Row Below" on it adds to its tab.
    row_menu(&mut h, 1, 4);
    row_menu(&mut h, 1, 3);
    assert_eq!(outline(&mut h), "G1: 1 {G2: 2 | G3: 4 5} 3");
    // In edit mode, the insert button under the tab's last row adds to the
    // tab too, and those under the data sources row to Group 1.
    let edit = h.bounds("tree-edit-rows".into()).center();
    h.click(edit, MouseButton::Left);
    let insert = h.bounds("tree-level-2-insert-below".into()).center();
    h.click(insert, MouseButton::Left);
    assert_eq!(outline(&mut h), "G1: 1 {G2: 2 | G3: 4 5 6} 3");
    let insert = h.bounds("tree-level-0-insert-below".into()).center();
    h.click(insert, MouseButton::Left);
    assert_eq!(outline(&mut h), "G1: 1 7 {G2: 2 | G3: 4 5 6} 3");
    // With another row in the tab, its rows between its first and last
    // trade places, with each other only.
    assert!(!h.drawn("tree-level-3-drag-handle".into()));
    let insert = h.bounds("tree-level-3-insert-below".into()).center();
    h.click(insert, MouseButton::Left);
    assert_eq!(outline(&mut h), "G1: 1 7 {G2: 2 | G3: 4 5 8 6} 3");
    let handle = h.bounds("tree-level-3-drag-handle".into()).center();
    let target = h.bounds("tree-level-4".into()).center().y + px(10.);
    h.drag(handle, point(handle.x, target));
    assert_eq!(outline(&mut h), "G1: 1 7 {G2: 2 | G3: 4 8 5 6} 3");
    // In Group 1, the only row between its first and last is the new one,
    // beside the set: it has no row to trade places with.
    assert!(!h.drawn("tree-level-1-drag-handle".into()));
}

#[gpui_kit::test]
fn a_row_that_starts_or_ends_its_group_adds_a_row_outside_it(cx: &mut TestAppContext) {
    assert_eq!(
        ADD_ROW_ABOVE_OUTSIDE_LABEL,
        "Add Row Above Outside the Group"
    );
    assert_eq!(
        ADD_ROW_BELOW_OUTSIDE_LABEL,
        "Add Row Below Outside the Group"
    );
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    // The AI Classifiers row alone in its tab, which it starts and ends: the
    // menu's first item adds a row above the set, in Group 1, and the one
    // after "Add Row Below" a row below it.
    row_menu(&mut h, 1, 4);
    assert_eq!(outline(&mut h), "G1: 1 {G2: 2 | G3: 4} 3");
    row_menu(&mut h, 1, 1);
    assert_eq!(outline(&mut h), "G1: 1 5 {G2: 2 | G3: 4} 3");
    row_menu(&mut h, 2, 4);
    assert_eq!(outline(&mut h), "G1: 1 5 {G2: 2 | G3: 4} 6 3");
    let tree = h.tree();
    let inserted = h.cx.read(|cx| {
        let levels = tree.read(cx).levels(cx);
        levels
            .iter()
            .map(|level| level.inserted)
            .collect::<Vec<_>>()
    });
    assert_eq!(inserted, [false, true, false, true, false]);
}

#[gpui_kit::test]
fn a_tabs_first_row_adds_a_row_above_it_and_its_last_below(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let row_settings = |h: &mut Harness| {
        let label = h.active_label(&pane).unwrap_or_default();
        assert!(label.starts_with(ROW_SETTINGS_TITLE), "{label}");
        h.click(tab, MouseButton::Left);
    };
    row_menu(&mut h, 1, 5);
    assert_eq!(outline(&mut h), "G1: 1 {G2: 2 3 | G3: 4 5}");
    // The tab's first row starts it only: after "Add Row Below" comes "Row
    // Settings". Its last row ends it only: "Add Row Above" comes first.
    row_menu(&mut h, 1, 4);
    row_settings(&mut h);
    row_menu(&mut h, 2, 4);
    row_settings(&mut h);
    assert_eq!(outline(&mut h), "G1: 1 {G2: 2 3 | G3: 4 5}");
    row_menu(&mut h, 2, 3);
    assert_eq!(outline(&mut h), "G1: 1 {G2: 2 3 | G3: 4 5} 6");
    row_menu(&mut h, 1, 1);
    assert_eq!(outline(&mut h), "G1: 1 7 {G2: 2 3 | G3: 4 5} 6");
    assert_eq!(row_ids(&mut h), [1, 7, 4, 5, 6]);
}

#[gpui_kit::test]
fn a_row_below_the_top_tabs_goes_under_every_tab(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    row_menu(&mut h, 0, 5);
    assert_eq!(outline(&mut h), "G1: 1 2 3 | G2: 4 5 6");
    // Above a tab's data sources row, outside its group, the item is there
    // but disabled, as "Add Row Above" is.
    row_menu(&mut h, 0, 1);
    assert_eq!(outline(&mut h), "G1: 1 2 3 | G2: 4 5 6");
    // Below the last row, the set and the row go into a group of their own,
    // the top's only one: the row shows under every tab, outside the border.
    row_menu(&mut h, 2, 3);
    assert_eq!(outline(&mut h), "G3: {G1: 1 2 3 | G2: 4 5 6} 7");
    assert_eq!(row_ids(&mut h), [4, 5, 6, 7]);
    let rows = row_bounds(&mut h);
    let [(2, border)] = group_borders(&mut h)[..] else {
        panic!("one border");
    };
    assert!(border.bottom() > rows[2].bottom() && border.bottom() < rows[3].top());
    click_group_tab(&mut h, 1);
    assert_eq!(row_ids(&mut h), [1, 2, 3, 7]);
    // The JSON keeps the group around the set, and reads back as it was.
    let layout = h.layout();
    assert_eq!(Layout::parse(&layout.to_json()), Ok(layout));
}

#[gpui_kit::test]
fn a_rows_bands_span_the_page_under_the_borders(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let tree = h.tree();
    let page = h.bounds("tree-levels".into());
    row_menu(&mut h, 1, 4);
    let (_, border) = group_borders(&mut h)[0];

    // Over a grouped row's "…" button, its band spans the page, past the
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
