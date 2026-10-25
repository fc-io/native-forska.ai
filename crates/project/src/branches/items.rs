//! Walking and copying the items of a tree's sequences.

use super::*;

/// Takes the next number from `next`.
pub(super) fn take(next: &mut usize) -> usize {
    let id = *next;
    *next += 1;
    id
}

/// A deep copy of `group`: new groups, numbered from `next_group`, and rows
/// that `copy` makes.
pub(super) fn copy_group<R>(
    group: &Group<R>,
    next_group: &mut usize,
    copy: &mut impl FnMut(&R) -> R,
) -> Group<R> {
    let id = take(next_group);
    let items = group
        .items
        .iter()
        .map(|item| match item {
            Item::Row(row) => Item::Row(copy(row)),
            Item::Set(set) => Item::Set(GroupSet {
                groups: set
                    .groups
                    .iter()
                    .map(|group| copy_group(group, next_group, copy))
                    .collect(),
            }),
        })
        .collect();
    Group::new(id, items)
}

/// The groups in `items` and in their copy `copies`, matched by place.
pub(super) fn pair_groups<R>(
    items: &[Item<R>],
    copies: &[Item<R>],
    pairs: &mut Vec<(usize, usize)>,
) {
    for (item, copy) in items.iter().zip(copies) {
        if let (Item::Set(set), Item::Set(copy)) = (item, copy) {
            for (group, copy) in set.groups.iter().zip(&copy.groups) {
                pairs.push((group.id, copy.id));
                pair_groups(&group.items, &copy.items, pairs);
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
                for (tab, group) in set.groups.iter().enumerate() {
                    steps.push((ix, tab));
                    if let Some(found) = find_row_in(&group.items, id, steps) {
                        return Some(found);
                    }
                    steps.pop();
                }
            }
        }
    }
    None
}

pub(super) fn find_group_in<R>(
    items: &[Item<R>],
    id: usize,
    steps: &mut Vec<(usize, usize)>,
) -> bool {
    for (ix, item) in items.iter().enumerate() {
        if let Item::Set(set) = item {
            for (tab, group) in set.groups.iter().enumerate() {
                steps.push((ix, tab));
                if group.id == id || find_group_in(&group.items, id, steps) {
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
                for group in &set.groups {
                    rows_in(&group.items, rows);
                }
            }
        }
    }
}

pub(super) fn groups_in<'a, R>(group: &'a Group<R>, groups: &mut Vec<&'a Group<R>>) {
    groups.push(group);
    for item in &group.items {
        if let Item::Set(set) = item {
            for group in &set.groups {
                groups_in(group, groups);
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
                    .groups
                    .iter()
                    .flat_map(|group| paths_of(&group.items))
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

pub(super) fn map_set<R, S>(set: &GroupSet<R>, f: &mut impl FnMut(&R) -> S) -> GroupSet<S> {
    GroupSet {
        groups: set
            .groups
            .iter()
            .map(|group| Group {
                id: group.id,
                name: group.name.clone(),
                items: group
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
