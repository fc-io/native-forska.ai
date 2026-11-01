//! Walking and copying the items of a tree's sequences.

use super::*;

/// Takes the next number from `next`.
pub(super) fn take(next: &mut usize) -> usize {
    let id = *next;
    *next += 1;
    id
}

/// A deep copy of `branch`: new branches, numbered from `next_branch`, and rows
/// that `copy` makes.
pub(super) fn copy_branch<R>(
    branch: &Branch<R>,
    next_branch: &mut usize,
    copy: &mut impl FnMut(&R) -> R,
) -> Branch<R> {
    let id = take(next_branch);
    let items = branch
        .items
        .iter()
        .map(|item| match item {
            Item::Row(row) => Item::Row(copy(row)),
            Item::Set(set) => Item::Set(BranchSet {
                branches: set
                    .branches
                    .iter()
                    .map(|branch| copy_branch(branch, next_branch, copy))
                    .collect(),
            }),
        })
        .collect();
    Branch::new(id, items)
}

/// Puts a row that `new` makes at the end of every tab of `set`, or where a
/// tab ends with a set, of every tab of that set, and so on in, so that every
/// way through it ends with a row of its own: the first tab's first.
pub(super) fn push_into_every_tab<R>(set: &mut BranchSet<R>, new: &mut impl FnMut() -> R) {
    for branch in &mut set.branches {
        match branch.items.last_mut() {
            Some(Item::Set(set)) => push_into_every_tab(set, new),
            _ => branch.items.push(Item::Row(new())),
        }
    }
}

/// The branches in `items` and in their copy `copies`, matched by place.
pub(super) fn pair_branches<R>(
    items: &[Item<R>],
    copies: &[Item<R>],
    pairs: &mut Vec<(usize, usize)>,
) {
    for (item, copy) in items.iter().zip(copies) {
        if let (Item::Set(set), Item::Set(copy)) = (item, copy) {
            for (branch, copy) in set.branches.iter().zip(&copy.branches) {
                pairs.push((branch.id, copy.id));
                pair_branches(&branch.items, &copy.items, pairs);
            }
        }
    }
}

pub(super) fn find_row_in<R: TreeRow>(
    items: &[Item<R>],
    id: usize,
    steps: &mut Vec<(usize, usize)>,
) -> Option<usize> {
    for (ix, item) in items.iter().enumerate() {
        match item {
            Item::Row(row) if row.row_id() == id => return Some(ix),
            Item::Row(_) => {}
            Item::Set(set) => {
                for (tab, branch) in set.branches.iter().enumerate() {
                    steps.push((ix, tab));
                    if let Some(found) = find_row_in(&branch.items, id, steps) {
                        return Some(found);
                    }
                    steps.pop();
                }
            }
        }
    }
    None
}

pub(super) fn find_branch_in<R>(
    items: &[Item<R>],
    id: usize,
    steps: &mut Vec<(usize, usize)>,
) -> bool {
    for (ix, item) in items.iter().enumerate() {
        if let Item::Set(set) = item {
            for (tab, branch) in set.branches.iter().enumerate() {
                steps.push((ix, tab));
                if branch.id == id || find_branch_in(&branch.items, id, steps) {
                    return true;
                }
                steps.pop();
            }
        }
    }
    false
}

pub(super) fn rows_in<'a, R>(items: &'a [Item<R>], rows: &mut Vec<&'a R>) {
    for item in items {
        match item {
            Item::Row(row) => rows.push(row),
            Item::Set(set) => {
                for branch in &set.branches {
                    rows_in(&branch.items, rows);
                }
            }
        }
    }
}

pub(super) fn branches_in<'a, R>(branch: &'a Branch<R>, branches: &mut Vec<&'a Branch<R>>) {
    branches.push(branch);
    for item in &branch.items {
        if let Item::Set(set) = item {
            for branch in &set.branches {
                branches_in(branch, branches);
            }
        }
    }
}

/// The rows of every way through `items`, from the top.
pub(super) fn paths_of<R>(items: &[Item<R>]) -> Vec<Vec<&R>> {
    let mut paths: Vec<Vec<&R>> = vec![Vec::new()];
    for item in items {
        match item {
            Item::Row(row) => paths.iter_mut().for_each(|path| path.push(row)),
            Item::Set(set) => {
                let ways: Vec<Vec<&R>> = set
                    .branches
                    .iter()
                    .flat_map(|branch| paths_of(&branch.items))
                    .collect();
                paths = paths
                    .iter()
                    .flat_map(|path| {
                        ways.iter().map(move |way| {
                            let mut path = path.clone();
                            path.extend(way.iter().copied());
                            path
                        })
                    })
                    .collect();
            }
        }
    }
    paths
}

pub(super) fn map_set<R, S>(set: &BranchSet<R>, f: &mut impl FnMut(&R) -> S) -> BranchSet<S> {
    BranchSet {
        branches: set
            .branches
            .iter()
            .map(|branch| Branch {
                id: branch.id,
                name: branch.name.clone(),
                items: branch
                    .items
                    .iter()
                    .map(|item| match item {
                        Item::Row(row) => Item::Row(f(row)),
                        Item::Set(set) => Item::Set(map_set(set, f)),
                    })
                    .collect(),
            })
            .collect(),
    }
}
