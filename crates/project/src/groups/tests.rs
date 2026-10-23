use super::*;

/// A row by its id, a data sources row or not.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Row(usize, bool);

impl TreeRow for Row {
    fn row_id(&self) -> usize {
        self.0
    }

    fn is_data_sources(&self) -> bool {
        self.1
    }
}

/// A data sources row 1 and rows 2, 3 and so on to `rows`.
fn tree(rows: usize) -> Tree<Row> {
    Tree::new((1..=rows).map(|id| Row(id, id == 1)).collect())
}

/// A copier that numbers rows on from 101.
fn copier() -> impl FnMut(&Row) -> Row {
    let mut next = 100;
    move |row: &Row| {
        next += 1;
        Row(next, row.1)
    }
}

/// A set of `groups`, as an item.
fn set(groups: Vec<Group<Row>>) -> Item<Row> {
    Item::Set(GroupSet { groups })
}

/// The group `id`, holding the row `row` alone.
fn one(id: usize, row: usize) -> Group<Row> {
    Group::new(id, vec![Item::Row(Row(row, false))])
}

/// The tree written out: rows by id, sets as "{G2: … | G3: …}", and the
/// top set's tabs as "G1: … | G2: …".
fn outline(tree: &Tree<Row>) -> String {
    fn items(items: &[Item<Row>]) -> String {
        let parts: Vec<String> = items
            .iter()
            .map(|item| match item {
                Item::Row(row) => row.0.to_string(),
                Item::Set(set) => format!("{{{}}}", groups(set)),
            })
            .collect();
        parts.join(" ")
    }
    fn groups(set: &GroupSet<Row>) -> String {
        let parts: Vec<String> = set
            .groups
            .iter()
            .map(|group| format!("G{}: {}", group.id, items(&group.items)))
            .collect();
        parts.join(" | ")
    }
    groups(&tree.top)
}

#[test]
fn group_row_on_one_of_several_rows_makes_a_set_of_it_and_a_copy() {
    let mut tree = tree(3);
    let (mut next, mut copy) = (2, copier());
    // "Group Row" on the data sources row: two tabs, each with a data
    // sources row, and no tabs around them.
    assert_eq!(tree.add_group(1, false, &mut next, &mut copy), Some(3));
    assert_eq!(outline(&tree), "G1: {G2: 1 | G3: 101} 2 3");
    assert_eq!(tree.group_by_id(3).unwrap().name.as_ref(), "Group 3");
    assert!(tree.keeps_its_rows_whole());
    assert_eq!(tree.paths().len(), 2);
    // On a row under it, the row alone: the rows above aren't wrapped.
    assert_eq!(tree.add_group(2, false, &mut next, &mut copy), Some(5));
    assert_eq!(outline(&tree), "G1: {G2: 1 | G3: 101} {G4: 2 | G5: 102} 3");
}

#[test]
fn group_from_here_down_on_the_first_row_gives_the_default_group_a_tab() {
    let mut tree = tree(3);
    let (mut next, mut copy) = (2, copier());
    assert_eq!(tree.add_group(1, true, &mut next, &mut copy), Some(2));
    assert_eq!(outline(&tree), "G1: 1 2 3 | G2: 101 102 103");
    // On a tab's top row, another tab, a copy of that one, after it.
    assert_eq!(tree.add_group(1, true, &mut next, &mut copy), Some(3));
    assert_eq!(
        outline(&tree),
        "G1: 1 2 3 | G3: 104 105 106 | G2: 101 102 103"
    );
    // "Group Row" on a tab's only row adds a tab too.
    let mut tree = super::tests::tree(3);
    tree.add_group(2, false, &mut next, &mut copy);
    assert_eq!(outline(&tree), "G1: 1 {G4: 2 | G5: 107} 3");
    assert_eq!(tree.add_group(107, false, &mut next, &mut copy), Some(6));
    assert_eq!(outline(&tree), "G1: 1 {G4: 2 | G5: 107 | G6: 108} 3");
}

#[test]
fn group_from_here_down_on_a_lower_row_leaves_the_rows_above() {
    let mut tree = tree(4);
    let (mut next, mut copy) = (2, copier());
    assert_eq!(tree.add_group(2, true, &mut next, &mut copy), Some(3));
    assert_eq!(outline(&tree), "G1: 1 {G2: 2 3 4 | G3: 101 102 103}");
    // Inside a tab, from its second row down: a set inside the tab,
    // around a copy of those rows.
    assert_eq!(tree.add_group(3, true, &mut next, &mut copy), Some(5));
    assert_eq!(
        outline(&tree),
        "G1: 1 {G2: 2 {G4: 3 4 | G5: 104 105} | G3: 101 102 103}"
    );
    // A copy is deep: its sets get new groups.
    assert_eq!(tree.add_group(2, true, &mut next, &mut copy), Some(6));
    assert_eq!(
        outline(&tree),
        "G1: 1 {G2: 2 {G4: 3 4 | G5: 104 105} \
         | G6: 106 {G7: 107 108 | G8: 109 110} | G3: 101 102 103}"
    );
    assert!(tree.keeps_its_rows_whole());
}

#[test]
fn group_from_here_down_on_a_row_alone_in_its_tab_groups_the_set_with_every_tab() {
    let mut tree = tree(3);
    let (mut next, mut copy) = (2, copier());
    tree.add_group(1, false, &mut next, &mut copy);
    assert_eq!(outline(&tree), "G1: {G2: 1 | G3: 101} 2 3");
    // On the first row, the whole tree: the default group gets a tab, a
    // copy of it with every tab of its set.
    assert_eq!(tree.add_group(101, true, &mut next, &mut copy), Some(4));
    assert_eq!(
        outline(&tree),
        "G1: {G2: 1 | G3: 101} 2 3 | G4: {G5: 102 | G6: 103} 104 105"
    );
    assert_eq!(tree.groups_copied(4), [(2, 5), (3, 6)]);
    assert!(tree.groups_copied(1).is_empty());
    assert!(tree.keeps_its_rows_whole());
    // Lower down, the set and the items after it, in a new set.
    let mut tree = super::tests::tree(4);
    let (mut next, mut copy) = (2, copier());
    tree.add_group(2, false, &mut next, &mut copy);
    assert_eq!(tree.add_group(101, true, &mut next, &mut copy), Some(5));
    assert_eq!(
        outline(&tree),
        "G1: 1 {G4: {G2: 2 | G3: 101} 3 4 | G5: {G6: 102 | G7: 103} 104 105}"
    );
    // Out of a set alone in its tab too, to the set around it, and the
    // row under that.
    let mut tree = Tree {
        top: GroupSet {
            groups: vec![Group::new(
                1,
                vec![
                    Item::Row(Row(1, true)),
                    set(vec![
                        Group::new(4, vec![set(vec![one(2, 2), one(3, 4)])]),
                        one(5, 5),
                    ]),
                    Item::Row(Row(3, false)),
                ],
            )],
        },
    };
    assert_eq!(outline(&tree), "G1: 1 {G4: {G2: 2 | G3: 4} | G5: 5} 3");
    let (mut next, mut copy) = (6, copier());
    assert_eq!(tree.add_group(2, true, &mut next, &mut copy), Some(7));
    assert_eq!(
        outline(&tree),
        "G1: 1 {G6: {G4: {G2: 2 | G3: 4} | G5: 5} 3 \
         | G7: {G8: {G9: 101 | G10: 102} | G11: 103} 104}"
    );
    assert_eq!(tree.groups_copied(7), [(4, 8), (2, 9), (3, 10), (5, 11)]);
    assert!(tree.keeps_its_rows_whole());
    // "Group Row" there still gives the row's own set a tab.
    assert_eq!(tree.add_group(2, false, &mut next, &mut copy), Some(12));
    assert_eq!(tree.tabs_of(2), [2, 12, 3]);
}

#[test]
fn group_from_here_down_is_refused_with_nothing_under_the_row() {
    let mut tree = tree(3);
    let (mut next, mut copy) = (2, copier());
    // The page's last row: it would group the row alone.
    assert!(tree.can_group_from_here_down(1) && tree.can_group_from_here_down(2));
    assert!(!tree.can_group_from_here_down(3));
    assert_eq!(tree.add_group(3, true, &mut next, &mut copy), None);
    assert_eq!(outline(&tree), "G1: 1 2 3");
    assert_eq!(next, 2);
    // Alone in its tab of a set at the bottom, it stands for the set,
    // and nothing is under that either; "Group Row" still gives the set
    // a tab.
    assert_eq!(tree.add_group(3, false, &mut next, &mut copy), Some(3));
    assert_eq!(outline(&tree), "G1: 1 2 {G2: 3 | G3: 101}");
    assert!(!tree.can_group_from_here_down(3) && !tree.can_group_from_here_down(101));
    assert_eq!(tree.add_group(101, true, &mut next, &mut copy), None);
    assert_eq!(tree.add_group(101, false, &mut next, &mut copy), Some(4));
    assert_eq!(outline(&tree), "G1: 1 2 {G2: 3 | G3: 101 | G4: 102}");
    // Alone in its tab with a row under the set, it groups both.
    let mut tree = super::tests::tree(3);
    tree.add_group(2, false, &mut next, &mut copy);
    assert_eq!(outline(&tree), "G1: 1 {G5: 2 | G6: 103} 3");
    assert!(tree.can_group_from_here_down(2) && tree.can_group_from_here_down(103));
    assert!(!tree.can_group_from_here_down(3));
    // The last row of a tab of several: refused. Its top row's takes the
    // whole tab, and gives its set a tab.
    let mut tree = super::tests::tree(4);
    tree.add_group(2, true, &mut next, &mut copy);
    assert_eq!(outline(&tree), "G1: 1 {G7: 2 3 4 | G8: 104 105 106}");
    assert!(!tree.can_group_from_here_down(4) && !tree.can_group_from_here_down(106));
    assert_eq!(tree.add_group(106, true, &mut next, &mut copy), None);
    assert!(tree.can_group_from_here_down(3) && tree.can_group_from_here_down(104));
    assert_eq!(tree.add_group(104, true, &mut next, &mut copy), Some(9));
    assert_eq!(tree.tabs_of(7), [7, 8, 9]);
    // A set alone in its tab, at the bottom of the tab around it, is the
    // last of several too.
    let tree = Tree {
        top: GroupSet {
            groups: vec![Group::new(
                1,
                vec![
                    Item::Row(Row(1, true)),
                    set(vec![
                        Group::new(
                            4,
                            vec![Item::Row(Row(2, false)), set(vec![one(2, 3), one(3, 4)])],
                        ),
                        one(5, 5),
                    ]),
                ],
            )],
        },
    };
    assert_eq!(outline(&tree), "G1: 1 {G4: 2 {G2: 3 | G3: 4} | G5: 5}");
    assert!(!tree.can_group_from_here_down(3) && !tree.can_group_from_here_down(4));
    assert!(
        !tree.can_group_from_here_down(5),
        "alone in its tab, the set last"
    );
    assert!(tree.can_group_from_here_down(2), "the whole tab");
}

#[test]
fn removing_a_tabs_last_row_removes_the_tab_and_a_lone_tab_dissolves() {
    let mut tree = tree(4);
    let (mut next, mut copy) = (2, copier());
    tree.add_group(3, false, &mut next, &mut copy);
    tree.add_group(101, false, &mut next, &mut copy);
    assert_eq!(outline(&tree), "G1: 1 2 {G2: 3 | G3: 101 | G4: 102} 4");
    assert!(tree.remove_row(101));
    assert_eq!(outline(&tree), "G1: 1 2 {G2: 3 | G4: 102} 4");
    assert!(tree.remove_row(3));
    assert_eq!(outline(&tree), "G1: 1 2 102 4");
    // A tab removed whole, as "Remove Group" does, likewise.
    tree.add_group(1, true, &mut next, &mut copy);
    assert_eq!(tree.groups().len(), 2);
    assert!(tree.remove_group(1));
    assert_eq!(outline(&tree), "G5: 103 104 105 106");
    // The set of the default group alone keeps its tab.
    assert!(!tree.remove_group(5));
}

#[test]
fn edits_that_would_break_a_way_through_the_tabs_are_refused() {
    let mut tree = tree(2);
    let (mut next, mut copy) = (2, copier());
    // The data sources row stays, and so does the only row under it.
    assert!(!tree.can_remove_row(1));
    assert!(!tree.can_remove_row(2));
    // No row goes above it.
    assert!(!tree.insert_next_to(1, false, Row(9, false)));
    assert!(tree.insert_next_to(1, true, Row(9, false)));
    assert!(tree.can_remove_row(2));
    // In a set of tabs each holding a data sources row alone, one goes
    // with its tab, but not the last.
    tree.add_group(1, false, &mut next, &mut copy);
    assert_eq!(outline(&tree), "G1: {G2: 1 | G3: 101} 9 2");
    assert!(tree.remove_row(1));
    assert_eq!(outline(&tree), "G1: 101 9 2");
    assert!(!tree.can_remove_row(101));
}

#[test]
fn a_row_goes_outside_the_group_its_row_starts_or_ends() {
    let mut tree = tree(4);
    let (mut next, mut copy) = (2, copier());
    // Not in the default group alone, which shows no tabs.
    assert!(!tree.at_group_edge(2, false) && !tree.at_group_edge(4, true));
    assert!(!tree.insert_beside(4, true, 1, Row(9, false), &mut next));
    tree.add_group(2, true, &mut next, &mut copy);
    tree.add_group(3, false, &mut next, &mut copy);
    assert_eq!(
        outline(&tree),
        "G1: 1 {G2: 2 {G4: 3 | G5: 104} 4 | G3: 101 102 103}"
    );
    // Only a row that starts or ends its group: 2 starts G2, 4 ends it.
    assert!(tree.at_group_edge(2, false) && !tree.at_group_edge(2, true));
    assert!(tree.at_group_edge(3, false) && tree.at_group_edge(3, true));
    assert!(!tree.at_group_edge(4, false) && tree.at_group_edge(4, true));
    assert!(!tree.insert_beside(4, false, 1, Row(9, false), &mut next));
    // Outside the group the row is in, not those around it: above the
    // inner set, in G2.
    assert!(tree.insert_beside(3, false, 1, Row(9, false), &mut next));
    assert_eq!(
        outline(&tree),
        "G1: 1 {G2: 2 9 {G4: 3 | G5: 104} 4 | G3: 101 102 103}"
    );
    assert!(tree.insert_beside(104, true, 1, Row(10, false), &mut next));
    assert!(tree.insert_beside(103, true, 1, Row(11, false), &mut next));
    assert!(tree.insert_beside(2, false, 1, Row(12, false), &mut next));
    assert_eq!(
        outline(&tree),
        "G1: 1 12 {G2: 2 9 {G4: 3 | G5: 104} 10 4 | G3: 101 102 103} 11"
    );
    assert!(tree.keeps_its_rows_whole());
    assert_eq!(next, 6, "no group made");
}

#[test]
fn a_row_goes_above_a_group_only_after_the_data_sources_row() {
    let mut tree = tree(3);
    let (mut next, mut copy) = (2, copier());
    tree.add_group(1, false, &mut next, &mut copy);
    assert_eq!(outline(&tree), "G1: {G2: 1 | G3: 101} 2 3");
    assert!(tree.at_group_edge(1, false));
    assert!(!tree.insert_beside(1, false, 1, Row(9, false), &mut next));
    assert!(tree.insert_beside(101, true, 1, Row(9, false), &mut next));
    assert_eq!(outline(&tree), "G1: {G2: 1 | G3: 101} 9 2 3");
    // Under the top set's tabs, the set and the row go into a new group,
    // the top's only one; above them a row would come first.
    let mut tree = super::tests::tree(3);
    tree.add_group(1, true, &mut next, &mut copy);
    assert_eq!(outline(&tree), "G1: 1 2 3 | G4: 102 103 104");
    assert!(!tree.insert_beside(1, false, 1, Row(9, false), &mut next));
    assert!(tree.insert_beside(104, true, 1, Row(9, false), &mut next));
    assert_eq!(outline(&tree), "G5: {G1: 1 2 3 | G4: 102 103 104} 9");
    assert_eq!(next, 6);
    assert!(tree.keeps_its_rows_whole());
    let ids: Vec<usize> = tree.shown(&|_| 1).rows.iter().map(|row| row.0).collect();
    assert_eq!(ids, [102, 103, 104, 9]);
    // Its row, in the top's only group, starts or ends no group of tabs.
    assert!(!tree.at_group_edge(9, true));
}

#[test]
fn a_row_goes_beside_sets_that_start_or_end_together() {
    let mut tree = tree(4);
    let (mut next, mut copy) = (2, copier());
    tree.add_group(2, true, &mut next, &mut copy);
    tree.add_group(4, false, &mut next, &mut copy);
    assert_eq!(
        outline(&tree),
        "G1: 1 {G2: 2 3 {G4: 4 | G5: 104} | G3: 101 102 103}"
    );
    // Row 4 ends G4 and, with its set, G2: two sets out is Group 1, and
    // there is nothing further out, Group 1 the top's only group.
    assert!(tree.can_insert_beside(4, true, 2));
    assert!(!tree.can_insert_beside(4, true, 3));
    assert!(tree.insert_beside(4, true, 2, Row(9, false), &mut next));
    assert!(tree.insert_beside(104, true, 1, Row(10, false), &mut next));
    assert_eq!(
        outline(&tree),
        "G1: 1 {G2: 2 3 {G4: 4 | G5: 104} 10 | G3: 101 102 103} 9"
    );
    assert!(!tree.can_insert_beside(4, true, 2), "no longer G2's last");
    // Above a row that starts two sets: in Group 1, then in G6 before the
    // inner set.
    let mut tree = super::tests::tree(3);
    tree.add_group(2, true, &mut next, &mut copy);
    tree.add_group(2, false, &mut next, &mut copy);
    assert_eq!(
        outline(&tree),
        "G1: 1 {G6: {G8: 2 | G9: 107} 3 | G7: 105 106}"
    );
    assert!(tree.insert_beside(2, false, 2, Row(9, false), &mut next));
    assert!(tree.insert_beside(2, false, 1, Row(10, false), &mut next));
    assert_eq!(
        outline(&tree),
        "G1: 1 9 {G6: 10 {G8: 2 | G9: 107} 3 | G7: 105 106}"
    );
    // Two sets out from a row at the bottom of the top set's tab: around
    // the top set.
    let mut tree = super::tests::tree(3);
    tree.add_group(1, true, &mut next, &mut copy);
    tree.add_group(110, false, &mut next, &mut copy);
    assert_eq!(
        outline(&tree),
        "G1: 1 2 3 | G10: 108 109 {G11: 110 | G12: 111}"
    );
    assert!(tree.insert_beside(110, true, 2, Row(9, false), &mut next));
    assert_eq!(
        outline(&tree),
        "G13: {G1: 1 2 3 | G10: 108 109 {G11: 110 | G12: 111}} 9"
    );
    assert!(tree.keeps_its_rows_whole());
}

#[test]
fn a_dragged_row_goes_next_to_another_into_or_out_of_groups() {
    let mut tree = tree(5);
    let (mut next, mut copy) = (2, copier());
    // Every row but the data sources' drags, the last too.
    assert!(!tree.can_move_row(1));
    assert!((2..=5).all(|id| tree.can_move_row(id)));
    // Down past another, it goes below it; up past one, above it.
    assert!(tree.move_row(2, 4, true));
    assert_eq!(outline(&tree), "G1: 1 3 4 2 5");
    assert!(tree.move_row(5, 3, false));
    assert_eq!(outline(&tree), "G1: 1 5 3 4 2");
    // Never above the data sources row.
    assert!(!tree.move_row(5, 1, false));
    tree.add_group(3, false, &mut next, &mut copy);
    assert_eq!(outline(&tree), "G1: 1 5 {G2: 3 | G3: 101} 4 2");
    // Into a tab and out of it, but never leaving a tab empty.
    assert!(tree.move_row(5, 101, true));
    assert_eq!(outline(&tree), "G1: 1 {G2: 3 | G3: 101 5} 4 2");
    assert!(tree.move_row(4, 101, false));
    assert_eq!(outline(&tree), "G1: 1 {G2: 3 | G3: 4 101 5} 2");
    assert!(tree.move_row(5, 2, true));
    assert_eq!(outline(&tree), "G1: 1 {G2: 3 | G3: 4 101} 2 5");
    assert!(tree.can_move_row(3));
    assert!(!tree.move_row(3, 2, true), "alone in its tab");
    assert!(tree.keeps_its_rows_whole());
}

#[test]
fn a_dragged_row_crosses_a_sets_edges_into_and_out_of_it() {
    let mut tree = tree(3);
    let (mut next, mut copy) = (2, copier());
    tree.add_group(2, true, &mut next, &mut copy);
    assert_eq!(outline(&tree), "G1: 1 {G2: 2 3 | G3: 101 102}");
    // Next to a row: another row, a set, its group's edge, or the end of
    // the top's only group.
    assert_eq!(tree.next_to(1, false), Some(Next::End));
    assert_eq!(tree.next_to(1, true), Some(Next::Set(vec![2, 3])));
    assert_eq!(tree.next_to(2, true), Some(Next::Row(3)));
    assert_eq!(tree.next_to(3, true), Some(Next::Edge));
    assert_eq!(tree.next_to(2, false), Some(Next::Edge));
    // With no row under the set, out across its bottom edge, and back in.
    assert!(tree.move_row_out(3, true, &mut next));
    assert_eq!(outline(&tree), "G1: 1 {G2: 2 | G3: 101 102} 3");
    assert_eq!(tree.next_to(3, false), Some(Next::Set(vec![2, 3])));
    assert!(tree.move_row_into(3, 3, true));
    assert_eq!(outline(&tree), "G1: 1 {G2: 2 | G3: 101 102 3}");
    // Out across its top edge, under the data sources row; not a row
    // alone in its tab, nor one that doesn't end its tab.
    assert!(tree.move_row_out(101, false, &mut next));
    assert_eq!(outline(&tree), "G1: 1 101 {G2: 2 | G3: 102 3}");
    assert!(!tree.move_row_out(2, false, &mut next), "alone in its tab");
    assert!(!tree.move_row_out(102, true, &mut next));
    // Into a set across its top edge, first.
    assert!(tree.move_row_into(101, 2, false));
    assert_eq!(outline(&tree), "G1: 1 {G2: 101 2 | G3: 102 3}");
    assert_eq!(next, 4, "no group made");
}

#[test]
fn a_row_dragged_under_the_top_sets_tabs_goes_around_them_and_back() {
    let mut tree = tree(3);
    let (mut next, mut copy) = (2, copier());
    tree.add_group(1, true, &mut next, &mut copy);
    assert_eq!(outline(&tree), "G1: 1 2 3 | G2: 101 102 103");
    assert_eq!(tree.next_to(103, true), Some(Next::Edge));
    assert!(tree.move_row_out(103, true, &mut next));
    assert_eq!(outline(&tree), "G3: {G1: 1 2 3 | G2: 101 102} 103");
    // Back in, the group around the set gives way to it.
    assert!(tree.move_row_into(103, 2, true));
    assert_eq!(outline(&tree), "G1: 1 2 3 | G2: 101 102 103");
    // Never out above the tabs, which start with data sources rows.
    assert!(!tree.move_row_out(1, false, &mut next));
}

#[test]
fn a_page_shows_the_rows_of_the_tabs_picked() {
    let mut tree = tree(4);
    let (mut next, mut copy) = (2, copier());
    tree.add_group(1, true, &mut next, &mut copy);
    tree.add_group(3, false, &mut next, &mut copy);
    assert_eq!(
        outline(&tree),
        "G1: 1 2 {G3: 3 | G4: 105} 4 | G2: 101 102 103 104"
    );
    // The first tab of each set.
    let shown = tree.shown(&|_| 0);
    let ids: Vec<usize> = shown.rows.iter().map(|row| row.0).collect();
    assert_eq!(ids, [1, 2, 3, 4]);
    let sets: Vec<_> = shown
        .sets
        .iter()
        .map(|set| (set.shown, set.rows.clone(), set.depth, set.closing))
        .collect();
    assert_eq!(sets, [(1, 0..4, 0, 0), (3, 2..3, 1, 0)]);
    assert_eq!(shown.sets[0].tabs.len(), 2);
    // The second of each.
    let shown = tree.shown(&|_| 1);
    let ids: Vec<usize> = shown.rows.iter().map(|row| row.0).collect();
    assert_eq!(ids, [101, 102, 103, 104]);
    assert_eq!(shown.sets.len(), 1);
    // With the default group alone, no sets.
    assert!(super::tests::tree(3).shown(&|_| 0).sets.is_empty());
}

#[test]
fn sets_that_start_together_stack() {
    let mut tree = tree(3);
    let (mut next, mut copy) = (2, copier());
    tree.add_group(1, true, &mut next, &mut copy);
    tree.add_group(1, false, &mut next, &mut copy);
    assert_eq!(
        outline(&tree),
        "G1: {G3: 1 | G4: 104} 2 3 | G2: 101 102 103"
    );
    let shown = tree.shown(&|_| 0);
    let stacks: Vec<_> = shown
        .sets
        .iter()
        .map(|set| (set.depth, set.stair, set.starting, set.closing))
        .collect();
    assert_eq!(stacks, [(0, 0, 2, 0), (1, 1, 2, 0)]);
}

#[test]
fn groups_are_found_renamed_and_listed() {
    let mut tree = tree(3);
    let (mut next, mut copy) = (2, copier());
    tree.add_group(2, false, &mut next, &mut copy);
    assert_eq!(tree.group_of_row(101).map(|group| group.id), Some(3));
    assert_eq!(tree.group_of_row(3).map(|group| group.id), Some(1));
    assert!(tree.rename_group(3, "Screening".into()));
    assert!(!tree.rename_group(3, "Screening".into()));
    assert_eq!(tree.group_by_id(3).unwrap().name.as_ref(), "Screening");
    let ids: Vec<usize> = tree.groups().iter().map(|group| group.id).collect();
    assert_eq!(ids, [1, 2, 3]);
    assert_eq!(tree.tabs_beside(2), 2);
    assert_eq!(tree.tabs_beside(1), 1);
    let rows: Vec<usize> = tree.rows().iter().map(|row| row.0).collect();
    assert_eq!(rows, [1, 2, 101, 3]);
}
