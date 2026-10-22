//! The 🔬 page's groups of rows: tabbed alternatives, each tab holding rows
//! of its own.
//!
//! The rows are a tree. A sequence holds items, each a row or a set of
//! groups; a set holds two or more groups, its tabs, and each group holds a
//! sequence of its own, so sets nest. The tree's top is a set too, of one
//! group, the default "Group 1", which holds every row while there is no
//! other group. A page shows one tab of each set at a time, and its rows are
//! those of the tabs shown, from the top down (see [`Tree::shown`]).
//!
//! A row's "…" menu groups rows of the sequence that holds it: "Group Row"
//! the row alone, and "Group From Here Down" the row and those after it in
//! its sequence, never those above it (see [`Tree::add_group`]). From here
//! down, a row alone in its tab stands for the tab's set, every tab of it,
//! and that set, if alone in its own tab, for the set around it, and so on
//! out. Where that leaves the last of several items, there is nothing under
//! it to group, and the menu shows "Group From Here Down" disabled (see
//! [`Tree::can_group_from_here_down`]). If the items grouped are all their
//! sequence holds, its group gets another tab, a copy of itself; at the
//! top, the default group's set gets a second tab, so that every row is in
//! a set of two. Otherwise the items are replaced by a new set of two
//! groups, the first holding them and the second a copy of them. A copy is
//! deep: its rows are new rows with what was set on them, and the groups in
//! it new groups. Each new group is named "Group <number>", its number one
//! up from the last group made, which no other group has had, even one
//! since removed.
//!
//! Every way through the tabs, from the top, starts with a data sources row,
//! has no other, and has a row after it. Edits that would break that are
//! refused. A row added next to another goes in the same sequence, and a
//! row dragged trades places within its sequence. Removing a tab's last
//! row removes the tab, and a set left with one tab is dissolved: that
//! tab's items take the set's place.

use std::ops::Range;

use gpui_kit::SharedString;

/// The default group's number, and so its id, in a new project.
pub const DEFAULT_GROUP_ID: usize = 1;
/// The highest group id, so that the groups made after it are numbered on
/// without running out of numbers.
pub const MAX_GROUP_ID: usize = u32::MAX as usize;

/// A new group's name: "Group 2".
pub fn group_name(id: usize) -> SharedString {
    format!("Group {id}").into()
}

/// What the tree asks of a row.
pub trait TreeRow: Clone {
    /// The row's own id, which no other row has.
    fn row_id(&self) -> usize;
    /// Whether it is a data sources row, which every way through the tabs
    /// starts with.
    fn is_data_sources(&self) -> bool;
}

/// An item of a sequence: a row, or a set of groups.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Item<R> {
    Row(R),
    Set(GroupSet<R>),
}

/// Groups shown as tabs, one at a time: two or more, but at the tree's top,
/// where the default group alone is a set of one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupSet<R> {
    pub groups: Vec<Group<R>>,
}

/// A group, a tab of its set, and the items it holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group<R> {
    /// Its number in the order the groups were made, which stays its own.
    pub id: usize,
    /// What the user calls it, which they can change on its Group Settings
    /// page: at first "Group <id>".
    pub name: SharedString,
    pub items: Vec<Item<R>>,
}

impl<R> Group<R> {
    /// The group `id`, named after it, holding `items`.
    pub fn new(id: usize, items: Vec<Item<R>>) -> Self {
        Self {
            id,
            name: group_name(id),
            items,
        }
    }

    /// Every row it holds, in every tab of the sets in it, from the top.
    pub fn rows(&self) -> Vec<&R> {
        let mut rows = Vec::new();
        rows_in(&self.items, &mut rows);
        rows
    }
}

/// Where a group is in a tree: its place in the top set, then for each set
/// on the way down, the set's place in its sequence and the group's in the
/// set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupPath {
    top: usize,
    steps: Vec<(usize, usize)>,
}

/// The rows of a tree, in groups.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tree<R> {
    pub top: GroupSet<R>,
}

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
    /// Its groups' ids and names, in its order.
    pub tabs: Vec<(usize, SharedString)>,
    /// The id of the group shown.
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

impl<R> Tree<R> {
    /// The tree with each row made by `f`.
    pub fn map<S>(&self, f: &mut impl FnMut(&R) -> S) -> Tree<S> {
        Tree {
            top: map_set(&self.top, f),
        }
    }
}

impl<R: TreeRow> Tree<R> {
    /// The default group alone, holding `rows`.
    pub fn new(rows: Vec<R>) -> Self {
        Self {
            top: GroupSet {
                groups: vec![Group::new(
                    DEFAULT_GROUP_ID,
                    rows.into_iter().map(Item::Row).collect(),
                )],
            },
        }
    }

    pub fn group(&self, path: &GroupPath) -> &Group<R> {
        let mut group = &self.top.groups[path.top];
        for &(item, tab) in &path.steps {
            let Item::Set(set) = &group.items[item] else {
                unreachable!("a path goes through sets")
            };
            group = &set.groups[tab];
        }
        group
    }

    fn group_mut(&mut self, path: &GroupPath) -> &mut Group<R> {
        let mut group = &mut self.top.groups[path.top];
        for &(item, tab) in &path.steps {
            let Item::Set(set) = &mut group.items[item] else {
                unreachable!("a path goes through sets")
            };
            group = &mut set.groups[tab];
        }
        group
    }

    /// The set that holds the group at `path`, and the group's place in it.
    fn set_mut(&mut self, path: &GroupPath) -> (&mut GroupSet<R>, usize) {
        match path.steps.split_last() {
            None => (&mut self.top, path.top),
            Some((&(item, tab), steps)) => {
                let parent = GroupPath {
                    top: path.top,
                    steps: steps.to_vec(),
                };
                let Item::Set(set) = &mut self.group_mut(&parent).items[item] else {
                    unreachable!("a path goes through sets")
                };
                (set, tab)
            }
        }
    }

    /// The set that holds the group at `path`.
    fn set_of(&self, path: &GroupPath) -> &GroupSet<R> {
        match path.steps.split_last() {
            None => &self.top,
            Some((&(item, _), steps)) => {
                let parent = GroupPath {
                    top: path.top,
                    steps: steps.to_vec(),
                };
                let Item::Set(set) = &self.group(&parent).items[item] else {
                    unreachable!("a path goes through sets")
                };
                set
            }
        }
    }

    /// Where the row `id` is: the group whose sequence holds it, and its
    /// place there.
    pub fn find_row(&self, id: usize) -> Option<(GroupPath, usize)> {
        self.top.groups.iter().enumerate().find_map(|(top, group)| {
            let mut steps = Vec::new();
            let ix = find_row_in(&group.items, id, &mut steps)?;
            Some((GroupPath { top, steps }, ix))
        })
    }

    /// Where the group `id` is.
    pub fn find_group(&self, id: usize) -> Option<GroupPath> {
        for (top, group) in self.top.groups.iter().enumerate() {
            if group.id == id {
                return Some(GroupPath {
                    top,
                    steps: Vec::new(),
                });
            }
            let mut steps = Vec::new();
            if find_group_in(&group.items, id, &mut steps) {
                return Some(GroupPath { top, steps });
            }
        }
        None
    }

    /// The row `id`, if it is still there.
    pub fn row(&self, id: usize) -> Option<&R> {
        let (path, ix) = self.find_row(id)?;
        match &self.group(&path).items[ix] {
            Item::Row(row) => Some(row),
            Item::Set(_) => None,
        }
    }

    pub fn row_mut(&mut self, id: usize) -> Option<&mut R> {
        let (path, ix) = self.find_row(id)?;
        match &mut self.group_mut(&path).items[ix] {
            Item::Row(row) => Some(row),
            Item::Set(_) => None,
        }
    }

    /// The group whose sequence holds the row `id`, whose tab it is on.
    pub fn group_of_row(&self, id: usize) -> Option<&Group<R>> {
        let (path, _) = self.find_row(id)?;
        Some(self.group(&path))
    }

    /// The group `id`, if it is still there.
    pub fn group_by_id(&self, id: usize) -> Option<&Group<R>> {
        Some(self.group(&self.find_group(id)?))
    }

    /// The ids of the groups of the set of the group `id`, itself among
    /// them, in their order: none if there is no such group.
    pub fn tabs_of(&self, id: usize) -> Vec<usize> {
        self.find_group(id).map_or_else(Vec::new, |path| {
            let set = self.set_of(&path);
            set.groups.iter().map(|group| group.id).collect()
        })
    }

    /// How many tabs the set of the group `id` has: one for the default
    /// group alone, none if there is no such group.
    pub fn tabs_beside(&self, id: usize) -> usize {
        self.tabs_of(id).len()
    }

    /// Every row, in every tab, from the top.
    pub fn rows(&self) -> Vec<&R> {
        let mut rows = Vec::new();
        for group in &self.top.groups {
            rows_in(&group.items, &mut rows);
        }
        rows
    }

    /// Every group, the top set's first, each before the groups it holds.
    pub fn groups(&self) -> Vec<&Group<R>> {
        let mut groups = Vec::new();
        for group in &self.top.groups {
            groups_in(group, &mut groups);
        }
        groups
    }

    /// The rows of every way through the tabs, from the top.
    pub fn paths(&self) -> Vec<Vec<&R>> {
        self.top
            .groups
            .iter()
            .flat_map(|group| paths_of(&group.items))
            .collect()
    }

    /// Whether every way through the tabs starts with a data sources row,
    /// has no other, and has a row after it.
    pub fn keeps_its_rows_whole(&self) -> bool {
        self.paths().iter().all(|path| {
            path.len() >= 2
                && path[0].is_data_sources()
                && path[1..].iter().all(|row| !row.is_data_sources())
        })
    }

    /// What a page shows: in each set, the tab `pick` gives, by its place.
    pub fn shown(&self, pick: &impl Fn(&GroupSet<R>) -> usize) -> Shown<R> {
        let mut shown = Shown {
            rows: Vec::new(),
            sets: Vec::new(),
        };
        if self.top.groups.len() > 1 {
            show_set(&self.top, pick, 0, &mut shown);
        } else if let Some(group) = self.top.groups.first() {
            show_items(&group.items, pick, 0, &mut shown);
        }
        stack(&mut shown.sets);
        shown
    }

    /// Groups rows of the sequence that holds the row `id`, as its "…"
    /// menu does: the row alone, or with `down`, the row and those after it
    /// in its sequence. From here down, a row that is all its tab holds
    /// stands for the set of that tab, and that set, if all its own tab
    /// holds, for the set around it, and so on out, short of the top set:
    /// it is the set and the items after it that are grouped, every tab of
    /// it with them. If that is all the sequence holds, its group gets a tab
    /// after its own, a copy of it; otherwise the items go into a new set
    /// in their place, its first tab holding them and its second a copy.
    /// From here down with nothing under the item, it does nothing (see
    /// [`Tree::can_group_from_here_down`]). New groups take their ids from
    /// `next_group`, and `copy` makes each copied row. Returns the id of the
    /// copy, the tab to show.
    pub fn add_group(
        &mut self,
        id: usize,
        down: bool,
        next_group: &mut usize,
        copy: &mut impl FnMut(&R) -> R,
    ) -> Option<usize> {
        let (path, ix) = if down {
            self.here_down_start(id)?
        } else {
            self.find_row(id)?
        };
        let group = self.group_mut(&path);
        let end = if down { group.items.len() } else { ix + 1 };
        if ix == 0 && end == group.items.len() {
            let copied = copy_group(group, next_group, copy);
            let shown = copied.id;
            let (set, tab) = self.set_mut(&path);
            set.groups.insert(tab + 1, copied);
            return Some(shown);
        }
        let items: Vec<_> = group.items.drain(ix..end).collect();
        let first = Group::new(take(next_group), items);
        let second = copy_group(&first, next_group, copy);
        let shown = second.id;
        group.items.insert(
            ix,
            Item::Set(GroupSet {
                groups: vec![first, second],
            }),
        );
        Some(shown)
    }

    /// Whether "Group From Here Down" on the row `id` has something under
    /// the item it starts from: not where that item, the row or the set it
    /// stands for, is the last of several in its sequence, as on the page's
    /// last row or the last row of a tab of several, where it would group
    /// the item alone, as "Group Row" does a row. Where the item starts its
    /// sequence, the whole of it, its group gets a tab.
    pub fn can_group_from_here_down(&self, id: usize) -> bool {
        self.here_down_start(id).is_some()
    }

    /// Where "Group From Here Down" on the row `id` starts: the group whose
    /// sequence holds the item, and its place there. A row that is all its
    /// tab holds stands for the tab's set, and that set, if all its own tab
    /// holds, for the set around it, and so on out, short of the top set.
    /// None if there is no such row, or the item is the last of several.
    fn here_down_start(&self, id: usize) -> Option<(GroupPath, usize)> {
        let (mut path, mut ix) = self.find_row(id)?;
        while self.group(&path).items.len() == 1
            && let Some((&(item, _), steps)) = path.steps.split_last()
        {
            path = GroupPath {
                top: path.top,
                steps: steps.to_vec(),
            };
            ix = item;
        }
        let len = self.group(&path).items.len();
        (len == 1 || ix + 1 < len).then_some((path, ix))
    }

    /// The groups in the group `copy`, as [`Tree::add_group`] made it, each
    /// with the one it copies in the tab before it, by place, from the top:
    /// none if no tab is before it.
    pub fn groups_copied(&self, copy: usize) -> Vec<(usize, usize)> {
        let mut pairs = Vec::new();
        if let Some(path) = self.find_group(copy) {
            let tab = path.steps.last().map_or(path.top, |&(_, tab)| tab);
            let groups = &self.set_of(&path).groups;
            if tab > 0 {
                pair_groups(&groups[tab - 1].items, &groups[tab].items, &mut pairs);
            }
        }
        pairs
    }

    /// Puts `row` above or below the row `id`, in its sequence, unless it
    /// would come before a data sources row. Returns whether it did.
    pub fn insert_next_to(&mut self, id: usize, below: bool, row: R) -> bool {
        let Some((path, ix)) = self.find_row(id) else {
            return false;
        };
        if !below && self.row(id).is_some_and(TreeRow::is_data_sources) {
            return false;
        }
        let items = &mut self.group_mut(&path).items;
        items.insert(ix + usize::from(below), Item::Row(row));
        true
    }

    /// Whether the row `id` can be removed: every way through the tabs is
    /// still whole without it.
    pub fn can_remove_row(&self, id: usize) -> bool {
        let mut tree = self.clone();
        tree.take_row(id) && tree.keeps_its_rows_whole()
    }

    /// Removes the row `id`, if it can be: a tab it was the last row of
    /// goes, and a set left with one tab is dissolved.
    pub fn remove_row(&mut self, id: usize) -> bool {
        self.can_remove_row(id) && self.take_row(id)
    }

    fn take_row(&mut self, id: usize) -> bool {
        let Some((path, ix)) = self.find_row(id) else {
            return false;
        };
        let group = self.group_mut(&path);
        group.items.remove(ix);
        if group.items.is_empty() {
            let group = group.id;
            self.take_group(group);
        }
        true
    }

    /// Whether the group `id` can be removed: its set has another tab.
    pub fn can_remove_group(&self, id: usize) -> bool {
        self.tabs_beside(id) > 1
    }

    /// Removes the group `id`, a tab of a set with another, as its Group
    /// Settings page's "Remove Group" does; a set left with one tab is
    /// dissolved.
    pub fn remove_group(&mut self, id: usize) -> bool {
        self.can_remove_group(id) && self.take_group(id)
    }

    fn take_group(&mut self, id: usize) -> bool {
        let Some(path) = self.find_group(id) else {
            return false;
        };
        let (set, tab) = self.set_mut(&path);
        if set.groups.len() < 2 {
            return false;
        }
        set.groups.remove(tab);
        // A set inside a group left with one tab gives way to its items.
        if set.groups.len() == 1
            && let Some((&(item, _), steps)) = path.steps.split_last()
        {
            let parent = GroupPath {
                top: path.top,
                steps: steps.to_vec(),
            };
            let items = &mut self.group_mut(&parent).items;
            if let Item::Set(set) = items.remove(item) {
                let group = set.groups.into_iter().next().expect("a tab left");
                for (offset, inner) in group.items.into_iter().enumerate() {
                    items.insert(item + offset, inner);
                }
            }
        }
        true
    }

    /// Moves the row `id` to the place of the row `target`, shifting the
    /// items between, if both are in the same sequence and neither is its
    /// first or its last. Returns whether it did.
    pub fn move_row(&mut self, id: usize, target: usize) -> bool {
        let (Some((path, from)), Some((target_path, to))) =
            (self.find_row(id), self.find_row(target))
        else {
            return false;
        };
        let items = &mut self.group_mut(&path).items;
        let middle = 1..items.len().saturating_sub(1);
        if path != target_path || from == to || !middle.contains(&from) || !middle.contains(&to) {
            return false;
        }
        let row = items.remove(from);
        items.insert(to, row);
        true
    }

    /// Whether the row `id` can trade places in its sequence: it is neither
    /// the first nor the last, and another row is neither.
    pub fn can_move_row(&self, id: usize) -> bool {
        let Some((path, ix)) = self.find_row(id) else {
            return false;
        };
        let items = &self.group(&path).items;
        let middle = 1..items.len().saturating_sub(1);
        middle.contains(&ix)
            && items[middle]
                .iter()
                .filter(|item| matches!(item, Item::Row(_)))
                .count()
                > 1
    }

    /// Names the group `id` `name`. Returns whether that changed it.
    pub fn rename_group(&mut self, id: usize, name: SharedString) -> bool {
        let Some(path) = self.find_group(id) else {
            return false;
        };
        let group = self.group_mut(&path);
        if group.name == name {
            return false;
        }
        group.name = name;
        true
    }
}

/// Takes the next number from `next`.
fn take(next: &mut usize) -> usize {
    let id = *next;
    *next += 1;
    id
}

/// A deep copy of `group`: new groups, numbered from `next_group`, and rows
/// that `copy` makes.
fn copy_group<R>(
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
fn pair_groups<R>(items: &[Item<R>], copies: &[Item<R>], pairs: &mut Vec<(usize, usize)>) {
    for (item, copy) in items.iter().zip(copies) {
        if let (Item::Set(set), Item::Set(copy)) = (item, copy) {
            for (group, copy) in set.groups.iter().zip(&copy.groups) {
                pairs.push((group.id, copy.id));
                pair_groups(&group.items, &copy.items, pairs);
            }
        }
    }
}

fn find_row_in<R: TreeRow>(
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

fn find_group_in<R>(items: &[Item<R>], id: usize, steps: &mut Vec<(usize, usize)>) -> bool {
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

fn rows_in<'a, R>(items: &'a [Item<R>], rows: &mut Vec<&'a R>) {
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

fn groups_in<'a, R>(group: &'a Group<R>, groups: &mut Vec<&'a Group<R>>) {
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
fn paths_of<R>(items: &[Item<R>]) -> Vec<Vec<&R>> {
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

fn map_set<R, S>(set: &GroupSet<R>, f: &mut impl FnMut(&R) -> S) -> GroupSet<S> {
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

fn show_set<R: Clone>(
    set: &GroupSet<R>,
    pick: &impl Fn(&GroupSet<R>) -> usize,
    depth: usize,
    shown: &mut Shown<R>,
) {
    let tab = pick(set).min(set.groups.len() - 1);
    let start = shown.rows.len();
    let ix = shown.sets.len();
    shown.sets.push(ShownSet {
        tabs: set
            .groups
            .iter()
            .map(|group| (group.id, group.name.clone()))
            .collect(),
        shown: set.groups[tab].id,
        rows: start..start,
        depth,
        stair: 0,
        starting: 0,
        closing: 0,
    });
    show_items(&set.groups[tab].items, pick, depth + 1, shown);
    shown.sets[ix].rows.end = shown.rows.len();
}

fn show_items<R: Clone>(
    items: &[Item<R>],
    pick: &impl Fn(&GroupSet<R>) -> usize,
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
fn stack(sets: &mut [ShownSet]) {
    let spans: Vec<Range<usize>> = sets.iter().map(|set| set.rows.clone()).collect();
    for (n, set) in sets.iter_mut().enumerate() {
        let starts_with = |other: &&Range<usize>| other.start == set.rows.start;
        let ends_with = |other: &&Range<usize>| other.end == set.rows.end;
        set.stair = spans[..n].iter().filter(starts_with).count();
        set.starting = spans.iter().filter(starts_with).count();
        set.closing = spans[n + 1..].iter().filter(ends_with).count();
    }
}

#[cfg(test)]
mod tests {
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
    fn a_row_trades_places_only_in_its_own_sequence() {
        let mut tree = tree(5);
        let (mut next, mut copy) = (2, copier());
        assert!(tree.can_move_row(2) && tree.can_move_row(3));
        assert!(!tree.can_move_row(1) && !tree.can_move_row(5));
        assert!(tree.move_row(2, 4));
        assert_eq!(outline(&tree), "G1: 1 3 4 2 5");
        tree.add_group(3, false, &mut next, &mut copy);
        assert_eq!(outline(&tree), "G1: 1 {G2: 3 | G3: 101} 4 2 5");
        assert!(!tree.move_row(4, 3), "not into a tab");
        assert!(tree.move_row(4, 2));
        assert!(!tree.can_move_row(3), "alone in its tab");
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
}
