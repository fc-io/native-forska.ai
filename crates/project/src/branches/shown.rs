//! What a page shows of a tree: the rows of the tabs shown and the sets they are in.

use std::ops::Range;

use gpui_kit::SharedString;

use super::*;

/// What a page shows of a tree: the rows of the tabs shown, from the top,
/// and the sets they are in.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown<R> {
    pub rows: Vec<R>,
    /// The sets of two or more tabs, from the outside in and the top down.
    pub sets: Vec<ShownSet>,
}

/// A set as a page shows it: a border around the rows of its tab shown,
/// further in for each set that holds it, with its tabs on its top edge.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShownSet {
    /// Its branches' ids and names, in its order.
    pub tabs: Vec<(usize, SharedString)>,
    /// The id of the branch shown.
    pub shown: usize,
    /// The places of its rows among those shown.
    pub rows: Range<usize>,
    /// How many of the sets shown hold it.
    pub depth: usize,
    /// Among the sets shown that start on its first row, how many hold it:
    /// its tabs go right of theirs, and its top edge under their tabs.
    pub stair: usize,
    /// How many of the sets shown start on its first row, itself among
    /// them.
    pub starting: usize,
    /// Among the sets shown that end on its last row, how many it holds:
    /// its bottom edge goes under theirs.
    pub closing: usize,
}

pub(super) fn show_set<R: Clone>(
    set: &BranchSet<R>,
    pick: &impl Fn(&BranchSet<R>) -> usize,
    depth: usize,
    shown: &mut Shown<R>,
) {
    let tab = pick(set).min(set.branches.len() - 1);
    let start = shown.rows.len();
    let ix = shown.sets.len();
    shown.sets.push(ShownSet {
        tabs: set
            .branches
            .iter()
            .map(|branch| (branch.id, branch.name.clone()))
            .collect(),
        shown: set.branches[tab].id,
        rows: start..start,
        depth,
        stair: 0,
        starting: 0,
        closing: 0,
    });
    show_items(&set.branches[tab].items, pick, depth + 1, shown);
    shown.sets[ix].rows.end = shown.rows.len();
}

pub(super) fn show_items<R: Clone>(
    items: &[Item<R>],
    pick: &impl Fn(&BranchSet<R>) -> usize,
    depth: usize,
    shown: &mut Shown<R>,
) {
    for item in items {
        match item {
            Item::Row(row) => shown.rows.push(row.clone()),
            Item::Set(set) => show_set(set, pick, depth, shown),
        }
    }
}

/// Works out how the sets shown stack where they start or end on the same
/// row.
pub(super) fn stack(sets: &mut [ShownSet]) {
    let spans: Vec<Range<usize>> = sets.iter().map(|set| set.rows.clone()).collect();
    for (n, set) in sets.iter_mut().enumerate() {
        let starts_with = |other: &&Range<usize>| other.start == set.rows.start;
        let ends_with = |other: &&Range<usize>| other.end == set.rows.end;
        set.stair = spans[..n].iter().filter(starts_with).count();
        set.starting = spans.iter().filter(starts_with).count();
        set.closing = spans[n + 1..].iter().filter(ends_with).count();
    }
}
