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

/// A set of `branches`, as an item.
fn set(branches: Vec<Branch<Row>>) -> Item<Row> {
    Item::Set(BranchSet { branches })
}

/// The branch `id`, holding the row `row` alone.
fn one(id: usize, row: usize) -> Branch<Row> {
    Branch::new(id, vec![Item::Row(Row(row, false))])
}

/// The tree written out: rows by id, sets as "{B2: … | B3: …}", and the
/// top set's tabs as "B1: … | B2: …".
fn outline(tree: &Tree<Row>) -> String {
    fn items(items: &[Item<Row>]) -> String {
        let parts: Vec<String> = items
            .iter()
            .map(|item| match item {
                Item::Row(row) => row.0.to_string(),
                Item::Set(set) => format!("{{{}}}", branches(set)),
            })
            .collect();
        parts.join(" ")
    }
    fn branches(set: &BranchSet<Row>) -> String {
        let parts: Vec<String> = set
            .branches
            .iter()
            .map(|branch| format!("B{}: {}", branch.id, items(&branch.items)))
            .collect();
        parts.join(" | ")
    }
    branches(&tree.top)
}

#[test]
fn branch_from_here_on_the_first_row_gives_the_default_branch_a_tab() {
    let mut tree = tree(3);
    let (mut next, mut copy) = (2, copier());
    // The default branch alone has no set of tabs to add one to.
    assert!(!tree.adds_a_tab(1));
    assert_eq!(tree.add_branch(1, &mut next, &mut copy), Some(2));
    assert_eq!(outline(&tree), "B1: 1 2 3 | B2: 101 102 103");
    assert_eq!(tree.branch_by_id(2).unwrap().name.as_ref(), "Branch 2");
    // On a tab's top row, another tab, a copy of that one, after it: "Add
    // Branch".
    assert!(tree.adds_a_tab(1) && tree.adds_a_tab(101));
    assert!(!tree.adds_a_tab(2) && !tree.adds_a_tab(103));
    assert_eq!(tree.add_branch(1, &mut next, &mut copy), Some(3));
    assert_eq!(
        outline(&tree),
        "B1: 1 2 3 | B3: 104 105 106 | B2: 101 102 103"
    );
    assert!(tree.keeps_its_rows_whole());
}

#[test]
fn branch_from_here_on_a_lower_row_leaves_the_rows_above() {
    let mut tree = tree(4);
    let (mut next, mut copy) = (2, copier());
    assert_eq!(tree.add_branch(2, &mut next, &mut copy), Some(3));
    assert_eq!(outline(&tree), "B1: 1 {B2: 2 3 4 | B3: 101 102 103}");
    // Inside a tab, from its second row down: a set inside the tab,
    // around a copy of those rows.
    assert_eq!(tree.add_branch(3, &mut next, &mut copy), Some(5));
    assert_eq!(
        outline(&tree),
        "B1: 1 {B2: 2 {B4: 3 4 | B5: 104 105} | B3: 101 102 103}"
    );
    // A copy is deep: its sets get new branches.
    assert_eq!(tree.add_branch(2, &mut next, &mut copy), Some(6));
    assert_eq!(
        outline(&tree),
        "B1: 1 {B2: 2 {B4: 3 4 | B5: 104 105} \
         | B6: 106 {B7: 107 108 | B8: 109 110} | B3: 101 102 103}"
    );
    assert!(tree.keeps_its_rows_whole());
}

#[test]
fn branch_from_here_on_the_last_row_puts_it_alone_in_a_set_with_a_copy() {
    let mut tree = tree(3);
    let (mut next, mut copy) = (2, copier());
    // The page's last row: it and its copy, each a tab of its own.
    assert!(!tree.adds_a_tab(3));
    assert_eq!(tree.add_branch(3, &mut next, &mut copy), Some(3));
    assert_eq!(outline(&tree), "B1: 1 2 {B2: 3 | B3: 101}");
    assert_eq!(tree.paths().len(), 2);
    assert!(tree.keeps_its_rows_whole());
    // Alone in its tab, it stands for its set, the last of several in its
    // sequence: the set and a copy of it, each a tab.
    assert!(!tree.adds_a_tab(3) && !tree.adds_a_tab(101));
    assert_eq!(tree.add_branch(101, &mut next, &mut copy), Some(5));
    assert_eq!(
        outline(&tree),
        "B1: 1 2 {B4: {B2: 3 | B3: 101} | B5: {B6: 102 | B7: 103}}"
    );
    assert_eq!(tree.branches_copied(5), [(2, 6), (3, 7)]);
    // The last row of a tab of several, alone; the tab's top row gives its
    // set a tab, a copy of it, after it.
    let mut tree = super::tests::tree(4);
    tree.add_branch(2, &mut next, &mut copy);
    assert_eq!(outline(&tree), "B1: 1 {B8: 2 3 4 | B9: 104 105 106}");
    assert!(!tree.adds_a_tab(4) && !tree.adds_a_tab(106));
    assert_eq!(tree.add_branch(106, &mut next, &mut copy), Some(11));
    assert_eq!(
        outline(&tree),
        "B1: 1 {B8: 2 3 4 | B9: 104 105 {B10: 106 | B11: 107}}"
    );
    assert!(tree.adds_a_tab(2) && tree.adds_a_tab(104));
    assert_eq!(tree.add_branch(2, &mut next, &mut copy), Some(12));
    assert_eq!(tree.tabs_of(8), [8, 12, 9]);
    assert!(tree.keeps_its_rows_whole());
}

#[test]
fn branch_from_here_on_a_row_alone_in_its_tab_branches_the_set_with_every_tab() {
    let mut tree = tree(3);
    let (mut next, mut copy) = (2, copier());
    tree.add_branch(3, &mut next, &mut copy);
    assert_eq!(outline(&tree), "B1: 1 2 {B2: 3 | B3: 101}");
    // On the first row, the whole tree: the default branch gets a tab, a
    // copy of it with every tab of its set.
    assert_eq!(tree.add_branch(1, &mut next, &mut copy), Some(4));
    assert_eq!(
        outline(&tree),
        "B1: 1 2 {B2: 3 | B3: 101} | B4: 102 103 {B5: 104 | B6: 105}"
    );
    assert_eq!(tree.branches_copied(4), [(2, 5), (3, 6)]);
    assert!(tree.branches_copied(1).is_empty());
    assert!(tree.keeps_its_rows_whole());
    // Out of a set alone in its tab too, to the set around it.
    let mut tree = Tree {
        top: BranchSet {
            branches: vec![Branch::new(
                1,
                vec![
                    Item::Row(Row(1, true)),
                    set(vec![
                        Branch::new(4, vec![set(vec![one(2, 2), one(3, 4)])]),
                        one(5, 5),
                    ]),
                ],
            )],
        },
    };
    assert_eq!(outline(&tree), "B1: 1 {B4: {B2: 2 | B3: 4} | B5: 5}");
    let (mut next, mut copy) = (6, copier());
    assert!(!tree.adds_a_tab(2));
    assert_eq!(tree.add_branch(2, &mut next, &mut copy), Some(7));
    assert_eq!(
        outline(&tree),
        "B1: 1 {B6: {B4: {B2: 2 | B3: 4} | B5: 5} \
         | B7: {B8: {B9: 101 | B10: 102} | B11: 103}}"
    );
    assert_eq!(tree.branches_copied(7), [(4, 8), (2, 9), (3, 10), (5, 11)]);
    assert!(tree.keeps_its_rows_whole());
}

#[test]
fn nothing_follows_a_set() {
    let mut tree = tree(4);
    let (mut next, mut copy) = (2, copier());
    tree.add_branch(3, &mut next, &mut copy);
    assert_eq!(outline(&tree), "B1: 1 2 {B2: 3 4 | B3: 101 102}");
    assert!(tree.never_merges() && tree.keeps_its_rows_whole());
    // A row after a set: every way through the tabs is whole, but they
    // merge again under it.
    let mut merged = tree.clone();
    merged.top.branches[0].items.push(Item::Row(Row(9, false)));
    assert!(!merged.never_merges() && !merged.keeps_its_rows_whole());
    // No row goes under the set, out of the tab a row ends, but one goes
    // under the row in its tab, and above the set out of the tab it starts.
    assert!(tree.at_branch_edge(4, true));
    assert!(!tree.can_insert_beside(4, true, 1));
    assert!(!tree.insert_beside(102, true, 1, Row(9, false)));
    assert!(tree.insert_beside(4, true, 0, Row(9, false)));
    assert!(tree.insert_beside(101, false, 1, Row(10, false)));
    assert_eq!(outline(&tree), "B1: 1 2 10 {B2: 3 4 9 | B3: 101 102}");
    // Nor is a row dragged under it, out across its bottom edge or into
    // the end of the sequence that holds it.
    assert!(!tree.move_row_out(9, true));
    assert!(!tree.move_row_into(10, 1, true));
    assert!(!tree.move_row_into(9, 1, true));
    assert_eq!(outline(&tree), "B1: 1 2 10 {B2: 3 4 9 | B3: 101 102}");
    // Within a tab, into one and up out of one, above the set, it goes.
    assert!(tree.move_row(9, 3, false));
    assert!(tree.move_row_into(10, 3, false));
    assert!(tree.move_row_out(9, false));
    assert_eq!(outline(&tree), "B1: 1 2 9 {B2: 3 4 | B3: 10 101 102}");
    assert!(tree.keeps_its_rows_whole());
}

#[test]
fn removing_a_tabs_last_row_removes_the_tab_and_a_lone_tab_dissolves() {
    let mut tree = tree(4);
    let (mut next, mut copy) = (2, copier());
    tree.add_branch(3, &mut next, &mut copy);
    tree.add_branch(101, &mut next, &mut copy);
    assert_eq!(
        outline(&tree),
        "B1: 1 2 {B2: 3 4 | B3: 101 102 | B4: 103 104}"
    );
    assert!(tree.remove_row(103) && tree.remove_row(104));
    assert_eq!(outline(&tree), "B1: 1 2 {B2: 3 4 | B3: 101 102}");
    assert!(tree.remove_row(3) && tree.remove_row(4));
    assert_eq!(outline(&tree), "B1: 1 2 101 102");
    // A tab removed whole, as "Remove Branch" does, likewise.
    tree.add_branch(1, &mut next, &mut copy);
    assert_eq!(tree.branches().len(), 2);
    assert!(tree.remove_branch(1));
    assert_eq!(outline(&tree), "B5: 105 106 107 108");
    // The set of the default branch alone keeps its tab.
    assert!(!tree.remove_branch(5));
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
    // In each tab of the top set, likewise; a tab goes whole.
    tree.add_branch(1, &mut next, &mut copy);
    assert_eq!(outline(&tree), "B1: 1 9 2 | B2: 101 102 103");
    assert!(!tree.can_remove_row(101));
    assert!(tree.remove_row(103) && !tree.can_remove_row(102));
    assert!(tree.remove_branch(2));
    assert_eq!(outline(&tree), "B1: 1 9 2");
}

#[test]
fn a_row_goes_above_the_branch_its_row_starts() {
    let mut tree = tree(4);
    let (mut next, mut copy) = (2, copier());
    // Not in the default branch alone, which shows no tabs.
    assert!(!tree.at_branch_edge(2, false) && !tree.at_branch_edge(4, true));
    assert!(!tree.insert_beside(2, false, 1, Row(9, false)));
    tree.add_branch(2, &mut next, &mut copy);
    tree.add_branch(4, &mut next, &mut copy);
    assert_eq!(
        outline(&tree),
        "B1: 1 {B2: 2 3 {B4: 4 | B5: 104} | B3: 101 102 103}"
    );
    // Only a row that starts or ends its branch: 2 starts B2, 4 B4.
    assert!(tree.at_branch_edge(2, false) && !tree.at_branch_edge(2, true));
    assert!(tree.at_branch_edge(4, false) && tree.at_branch_edge(4, true));
    assert!(!tree.at_branch_edge(3, false) && !tree.at_branch_edge(3, true));
    assert!(!tree.insert_beside(3, false, 1, Row(9, false)));
    // Outside the branch the row is in, not those around it: above the
    // inner set, in B2.
    assert!(tree.insert_beside(4, false, 1, Row(9, false)));
    assert_eq!(
        outline(&tree),
        "B1: 1 {B2: 2 3 9 {B4: 4 | B5: 104} | B3: 101 102 103}"
    );
    assert!(tree.insert_beside(2, false, 1, Row(12, false)));
    assert_eq!(
        outline(&tree),
        "B1: 1 12 {B2: 2 3 9 {B4: 4 | B5: 104} | B3: 101 102 103}"
    );
    assert!(tree.keeps_its_rows_whole());
    assert_eq!(next, 6, "no branch made");
}

#[test]
fn a_row_goes_below_the_branch_its_row_ends_in_every_branch() {
    let mut tree = tree(4);
    let (mut next, mut copy) = (2, copier());
    let mut id = 8;
    let mut new = || {
        id += 1;
        Row(id, false)
    };
    // Not in the default branch alone, which shows no tabs.
    assert!(!tree.insert_below_branches(4, &mut new));
    tree.add_branch(2, &mut next, &mut copy);
    tree.add_branch(4, &mut next, &mut copy);
    assert_eq!(
        outline(&tree),
        "B1: 1 {B2: 2 3 {B4: 4 | B5: 104} | B3: 101 102 103}"
    );
    // Only on a row that ends its branch: 3 has B4's set under it.
    assert!(!tree.insert_below_branches(3, &mut new));
    assert!(!tree.insert_below_branches(2, &mut new));
    // Every tab of the set of the branch the row ends gets one of its own,
    // the row's under it.
    assert!(tree.insert_below_branches(104, &mut new));
    assert_eq!(
        outline(&tree),
        "B1: 1 {B2: 2 3 {B4: 4 9 | B5: 104 10} | B3: 101 102 103}"
    );
    // A tab that ends with a set gets one in every tab of it, so that every
    // way through the set ends with one, and none follows a set.
    assert!(tree.insert_below_branches(103, &mut new));
    assert_eq!(
        outline(&tree),
        "B1: 1 {B2: 2 3 {B4: 4 9 11 | B5: 104 10 12} | B3: 101 102 103 13}"
    );
    assert!(tree.keeps_its_rows_whole());
    assert_eq!(next, 6, "no branch made");
    // The top set's tabs too, every way through the tree.
    let mut tree = self::tree(3);
    tree.add_branch(1, &mut next, &mut copy);
    assert!(tree.insert_below_branches(3, &mut new));
    assert_eq!(outline(&tree), "B1: 1 2 3 14 | B6: 105 106 107 15");
    assert!(tree.keeps_its_rows_whole());
}

#[test]
fn a_row_goes_above_a_branch_only_after_the_data_sources_row() {
    let mut tree = tree(3);
    let (mut next, mut copy) = (2, copier());
    // The top set's tabs start with data sources rows, and nothing goes
    // around the top set.
    tree.add_branch(1, &mut next, &mut copy);
    assert_eq!(outline(&tree), "B1: 1 2 3 | B2: 101 102 103");
    assert!(tree.at_branch_edge(1, false) && tree.at_branch_edge(103, true));
    assert!(!tree.insert_beside(1, false, 1, Row(9, false)));
    assert!(!tree.insert_beside(103, true, 1, Row(9, false)));
    assert_eq!(outline(&tree), "B1: 1 2 3 | B2: 101 102 103");
    assert_eq!(next, 3);
}

#[test]
fn a_row_goes_above_sets_that_start_together() {
    let mut tree = tree(2);
    let (mut next, mut copy) = (2, copier());
    tree.add_branch(2, &mut next, &mut copy);
    tree.add_branch(2, &mut next, &mut copy);
    assert_eq!(
        outline(&tree),
        "B1: 1 {B4: {B2: 2 | B3: 101} | B5: {B6: 102 | B7: 103}}"
    );
    // Row 2 starts B2 and, with its set, B4: two sets out is Branch 1, and
    // there is nothing further out, Branch 1 the top's only branch.
    assert!(tree.can_insert_beside(2, false, 2));
    assert!(!tree.can_insert_beside(2, false, 3));
    // Below it, only in its tab: the sets it ends are last.
    assert!(tree.can_insert_beside(2, true, 0));
    assert!(!tree.can_insert_beside(2, true, 1) && !tree.can_insert_beside(2, true, 2));
    assert!(tree.insert_beside(2, false, 2, Row(9, false)));
    assert!(tree.insert_beside(2, false, 1, Row(10, false)));
    assert_eq!(
        outline(&tree),
        "B1: 1 9 {B4: 10 {B2: 2 | B3: 101} | B5: {B6: 102 | B7: 103}}"
    );
    assert!(!tree.can_insert_beside(2, false, 2), "no longer B4's first");
    assert!(tree.keeps_its_rows_whole());
}

#[test]
fn a_dragged_row_goes_next_to_another_into_or_out_of_branches() {
    let mut tree = tree(5);
    let (mut next, mut copy) = (2, copier());
    // Every row but the data sources' drags, the last too.
    assert!(!tree.can_move_row(1));
    assert!((2..=5).all(|id| tree.can_move_row(id)));
    // Down past another, it goes below it; up past one, above it.
    assert!(tree.move_row(2, 4, true));
    assert_eq!(outline(&tree), "B1: 1 3 4 2 5");
    assert!(tree.move_row(5, 3, false));
    assert_eq!(outline(&tree), "B1: 1 5 3 4 2");
    // Never above the data sources row.
    assert!(!tree.move_row(5, 1, false));
    tree.add_branch(4, &mut next, &mut copy);
    assert_eq!(outline(&tree), "B1: 1 5 3 {B2: 4 2 | B3: 101 102}");
    // Into a tab and out of it, above its set, but never leaving a tab
    // empty.
    assert!(tree.move_row(5, 101, true));
    assert_eq!(outline(&tree), "B1: 1 3 {B2: 4 2 | B3: 101 5 102}");
    assert!(tree.move_row(2, 3, false));
    assert_eq!(outline(&tree), "B1: 1 2 3 {B2: 4 | B3: 101 5 102}");
    assert!(tree.can_move_row(4));
    assert!(!tree.move_row(4, 3, true), "alone in its tab");
    assert!(tree.keeps_its_rows_whole());
}

#[test]
fn a_dragged_row_crosses_a_sets_top_edge_into_and_out_of_it() {
    let mut tree = tree(3);
    let (mut next, mut copy) = (2, copier());
    tree.add_branch(2, &mut next, &mut copy);
    assert_eq!(outline(&tree), "B1: 1 {B2: 2 3 | B3: 101 102}");
    // Next to a row: another row, a set, its branch's edge, or the end of
    // the top's only branch.
    assert_eq!(tree.next_to(1, false), Some(Next::End));
    assert_eq!(tree.next_to(1, true), Some(Next::Set(vec![2, 3])));
    assert_eq!(tree.next_to(2, true), Some(Next::Row(3)));
    assert_eq!(tree.next_to(3, true), Some(Next::Edge));
    assert_eq!(tree.next_to(2, false), Some(Next::Edge));
    // Never out across its bottom edge, under the set.
    assert!(!tree.move_row_out(3, true));
    // Out across its top edge, under the data sources row; not a row
    // alone in its tab, nor one that doesn't start its tab.
    assert!(tree.move_row_out(101, false));
    assert_eq!(outline(&tree), "B1: 1 101 {B2: 2 3 | B3: 102}");
    assert!(!tree.move_row_out(102, false), "alone in its tab");
    assert!(!tree.move_row_out(3, false));
    // Into a set across its top edge, first.
    assert!(tree.move_row_into(101, 2, false));
    assert_eq!(outline(&tree), "B1: 1 {B2: 101 2 3 | B3: 102}");
    assert_eq!(next, 4, "no branch made");
}

#[test]
fn a_row_stays_in_the_top_sets_tabs() {
    let mut tree = tree(3);
    let (mut next, mut copy) = (2, copier());
    tree.add_branch(1, &mut next, &mut copy);
    assert_eq!(outline(&tree), "B1: 1 2 3 | B2: 101 102 103");
    assert_eq!(tree.next_to(103, true), Some(Next::Edge));
    // Not out under the tabs, nor out above them, which start with data
    // sources rows.
    assert!(!tree.move_row_out(103, true));
    assert!(!tree.move_row_out(1, false));
    assert_eq!(outline(&tree), "B1: 1 2 3 | B2: 101 102 103");
}

#[test]
fn a_page_shows_the_rows_of_the_tabs_picked() {
    let mut tree = tree(4);
    let (mut next, mut copy) = (2, copier());
    tree.add_branch(1, &mut next, &mut copy);
    tree.add_branch(3, &mut next, &mut copy);
    assert_eq!(
        outline(&tree),
        "B1: 1 2 {B3: 3 4 | B4: 105 106} | B2: 101 102 103 104"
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
    assert_eq!(sets, [(1, 0..4, 0, 1), (3, 2..4, 1, 0)]);
    assert_eq!(shown.sets[0].tabs.len(), 2);
    // The second of each.
    let shown = tree.shown(&|_| 1);
    let ids: Vec<usize> = shown.rows.iter().map(|row| row.0).collect();
    assert_eq!(ids, [101, 102, 103, 104]);
    assert_eq!(shown.sets.len(), 1);
    // With the default branch alone, no sets.
    assert!(super::tests::tree(3).shown(&|_| 0).sets.is_empty());
}

#[test]
fn sets_that_start_together_stack() {
    let mut tree = tree(2);
    let (mut next, mut copy) = (2, copier());
    tree.add_branch(2, &mut next, &mut copy);
    tree.add_branch(2, &mut next, &mut copy);
    assert_eq!(
        outline(&tree),
        "B1: 1 {B4: {B2: 2 | B3: 101} | B5: {B6: 102 | B7: 103}}"
    );
    let shown = tree.shown(&|_| 0);
    let stacks: Vec<_> = shown
        .sets
        .iter()
        .map(|set| (set.depth, set.stair, set.starting, set.closing))
        .collect();
    assert_eq!(stacks, [(0, 0, 2, 1), (1, 1, 2, 0)]);
}

#[test]
fn branches_are_found_renamed_and_listed() {
    let mut tree = tree(3);
    let (mut next, mut copy) = (2, copier());
    tree.add_branch(3, &mut next, &mut copy);
    assert_eq!(tree.branch_of_row(101).map(|branch| branch.id), Some(3));
    assert_eq!(tree.branch_of_row(2).map(|branch| branch.id), Some(1));
    assert_eq!(tree.branch_by_id(3).unwrap().name.as_ref(), "Branch 3");
    assert!(tree.rename_branch(3, "Screening".into()));
    assert!(!tree.rename_branch(3, "Screening".into()));
    assert_eq!(tree.branch_by_id(3).unwrap().name.as_ref(), "Screening");
    let ids: Vec<usize> = tree.branches().iter().map(|branch| branch.id).collect();
    assert_eq!(ids, [1, 2, 3]);
    assert_eq!(tree.tabs_beside(2), 2);
    assert_eq!(tree.tabs_beside(1), 1);
    let rows: Vec<usize> = tree.rows().iter().map(|row| row.0).collect();
    assert_eq!(rows, [1, 2, 3, 101]);
}
