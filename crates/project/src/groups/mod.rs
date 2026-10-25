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
//! refused. A row added next to another goes in the same sequence, but one
//! added outside the groups a row starts or ends goes next to the set that
//! far out, in the sequence that holds it (see [`Tree::insert_beside`]). A
//! row dragged past another goes next to it, in its sequence, into or out
//! of groups, but never leaves a tab with nothing in it (see
//! [`Tree::move_row`]). Removing a tab's last
//! row removes the tab, and a set left with one tab is dissolved: that
//! tab's items take the set's place.

mod settings_page;

use std::ops::Range;

use gpui_kit::SharedString;

pub use settings_page::{
    GROUP_NAME_FIELD_LABEL, GROUP_SETTINGS_TITLE, GroupSettingsPage, REMOVE_GROUP_LABEL,
    open_group_settings,
};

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

    /// The groups around the row `id`, from the top set's in to the one
    /// whose sequence holds it: none if there is no such row.
    pub fn groups_around_row(&self, id: usize) -> Vec<&Group<R>> {
        self.find_row(id)
            .map_or_else(Vec::new, |(path, _)| self.groups_along(&path))
    }

    /// The group `id` and the groups around it, from the top set's in:
    /// none if there is no such group.
    pub fn groups_around_group(&self, id: usize) -> Vec<&Group<R>> {
        self.find_group(id)
            .map_or_else(Vec::new, |path| self.groups_along(&path))
    }

    /// The groups `path` goes through, from the top set's in, the one at
    /// its end last.
    fn groups_along(&self, path: &GroupPath) -> Vec<&Group<R>> {
        let mut group = &self.top.groups[path.top];
        let mut groups = vec![group];
        for &(item, tab) in &path.steps {
            let Item::Set(set) = &group.items[item] else {
                unreachable!("a path goes through sets")
            };
            group = &set.groups[tab];
            groups.push(group);
        }
        groups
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
        self.insert_beside(id, below, 0, row, &mut 0)
    }

    /// Whether the row `id` is the first item of its group, or with `below`
    /// the last, in a group that is a tab of a set of two or more: where its
    /// "…" menu offers to add a row above or below the group, outside it.
    pub fn at_group_edge(&self, id: usize, below: bool) -> bool {
        self.beside(id, below, 1).is_some()
    }

    /// Whether [`Tree::insert_beside`] puts a row there.
    pub fn can_insert_beside(&self, id: usize, below: bool, out: usize) -> bool {
        let sources = self.row(id).is_some_and(TreeRow::is_data_sources);
        (below || !sources) && self.beside(id, below, out).is_some()
    }

    /// Puts `row` above or below the row `id`, in its sequence, or `out`
    /// sets out from it, next to the set that far out, in the sequence that
    /// holds that set, where the row starts each group on the way, or with
    /// `below` ends it; with one, outside its group, as its "…" menu does,
    /// and with more, as the insert buttons between the edges of sets that
    /// start or end together do. Out of the top set, the set and the row go
    /// into a new group, the top's only one, its id taken from
    /// `next_group`. Never above a data sources row: a set starts every way
    /// through it just where the row `id` is one. Returns whether it did.
    pub fn insert_beside(
        &mut self,
        id: usize,
        below: bool,
        out: usize,
        row: R,
        next_group: &mut usize,
    ) -> bool {
        if !self.can_insert_beside(id, below, out) {
            return false;
        }
        let Some(place) = self.beside(id, below, out) else {
            return false;
        };
        self.put(place, below, Item::Row(row), next_group);
        true
    }

    /// Puts `item` at `place`: around the top set, above it or `below`, in
    /// a new group whose id is taken from `next_group`.
    fn put(&mut self, place: Beside, below: bool, item: Item<R>, next_group: &mut usize) {
        match place {
            Beside::At(path, ix) => self.group_mut(&path).items.insert(ix, item),
            Beside::AroundTop => {
                let set = std::mem::replace(&mut self.top, GroupSet { groups: Vec::new() });
                let mut items = vec![Item::Set(set)];
                items.insert(usize::from(below), item);
                self.top.groups.push(Group::new(take(next_group), items));
            }
        }
    }

    /// What is next to the row `id` in its sequence, above it or `below`
    /// it, which a row dragged by its handle passes to go a step that way.
    pub fn next_to(&self, id: usize, below: bool) -> Option<Next> {
        let (path, ix) = self.find_row(id)?;
        let items = &self.group(&path).items;
        let next = if below {
            Some(ix + 1).filter(|&next| next < items.len())
        } else {
            ix.checked_sub(1)
        };
        Some(match next.map(|next| &items[next]) {
            Some(Item::Row(row)) => Next::Row(row.row_id()),
            Some(Item::Set(set)) => Next::Set(set.groups.iter().map(|group| group.id).collect()),
            None if self.set_of(&path).groups.len() > 1 => Next::Edge,
            None => Next::End,
        })
    }

    /// Moves the row `id` into the group `group`, first or `last`, as a row
    /// dragged into a set across its edge goes into its tab shown, unless
    /// that would leave the row's tab empty or break a way through the tabs.
    /// Returns whether it did.
    pub fn move_row_into(&mut self, id: usize, group: usize, last: bool) -> bool {
        let mut tree = self.clone();
        let Some(row) = tree.lift_row(id) else {
            return false;
        };
        let Some(path) = tree.find_group(group) else {
            return false;
        };
        let items = &mut tree.group_mut(&path).items;
        items.insert(if last { items.len() } else { 0 }, row);
        self.settle(tree)
    }

    /// Moves the row `id`, which starts its group, or with `below` ends it,
    /// out of it, next to its set in the sequence that holds the set, as a
    /// row dragged across its set's edge goes: around the top set, in a new
    /// group whose id is taken from `next_group`, as [`Tree::insert_beside`]
    /// puts a row. Not where that would leave its tab empty or break a way
    /// through the tabs. Returns whether it did.
    pub fn move_row_out(&mut self, id: usize, below: bool, next_group: &mut usize) -> bool {
        let Some(place) = self.beside(id, below, 1) else {
            return false;
        };
        let mut tree = self.clone();
        let Some(row) = tree.lift_row(id) else {
            return false;
        };
        let mut next = *next_group;
        tree.put(place, below, row, &mut next);
        let moved = self.settle(tree);
        if moved {
            *next_group = next;
        }
        moved
    }

    /// Takes the row `id` out of its sequence, unless it is all its group
    /// holds.
    fn lift_row(&mut self, id: usize) -> Option<Item<R>> {
        let (path, ix) = self.find_row(id)?;
        let items = &mut self.group_mut(&path).items;
        (items.len() > 1).then(|| items.remove(ix))
    }

    /// Makes the tree `tree`, edited from it, if every way through its tabs
    /// is whole, with a group made around the top set giving way to the set
    /// once it holds nothing else. Returns whether it did.
    fn settle(&mut self, mut tree: Self) -> bool {
        if !tree.keeps_its_rows_whole() {
            return false;
        }
        let wraps_alone = matches!(
            tree.top.groups.as_slice(),
            [group] if group.id != DEFAULT_GROUP_ID && matches!(group.items.as_slice(), [Item::Set(_)])
        );
        if wraps_alone
            && let Some(Item::Set(set)) = tree
                .top
                .groups
                .pop()
                .and_then(|group| group.items.into_iter().next())
        {
            tree.top = set;
        }
        *self = tree;
        true
    }

    /// Where [`Tree::insert_beside`] puts a row, if the row `id` starts, or
    /// with `below` ends, each group on the way `out` sets out.
    fn beside(&self, id: usize, below: bool, out: usize) -> Option<Beside> {
        let (mut path, mut ix) = self.find_row(id)?;
        for step in 1..=out {
            let last = self.group(&path).items.len() - 1;
            if ix != if below { last } else { 0 } || self.set_of(&path).groups.len() < 2 {
                return None;
            }
            let Some((&(item, _), steps)) = path.steps.split_last() else {
                return (step == out).then_some(Beside::AroundTop);
            };
            path = GroupPath {
                top: path.top,
                steps: steps.to_vec(),
            };
            ix = item;
        }
        Some(Beside::At(path, ix + usize::from(below)))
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

    /// Moves the row `id` next to the row `target`, above it or with `below`
    /// below it, in the target's sequence, into or out of groups, as a row
    /// dragged past another's middle does, unless that would leave the
    /// row's tab with nothing in it or break a way through the tabs.
    /// Returns whether it did.
    pub fn move_row(&mut self, id: usize, target: usize, below: bool) -> bool {
        let mut tree = self.clone();
        let Some(row) = tree.lift_row(id).filter(|_| id != target) else {
            return false;
        };
        let Some((path, ix)) = tree.find_row(target) else {
            return false;
        };
        tree.group_mut(&path)
            .items
            .insert(ix + usize::from(below), row);
        self.settle(tree)
    }

    /// Whether the row `id` has a handle to drag it by: every row but a data
    /// sources row, which stays first.
    pub fn can_move_row(&self, id: usize) -> bool {
        self.row(id).is_some_and(|row| !row.is_data_sources())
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

/// What is next to a row in its sequence, on one side.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Next {
    /// Another row, by its id.
    Row(usize),
    /// A set, by its groups' ids.
    Set(Vec<usize>),
    /// The edge of the row's group, a tab of a set of two or more.
    Edge,
    /// Nothing: the start or end of the top's only group.
    End,
}

/// Where a row goes next to another, or next to a set it starts or ends.
enum Beside {
    /// In the sequence of the group at the path, at the place.
    At(GroupPath, usize),
    /// Out of the top set: in a new group around it.
    AroundTop,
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
mod tests;
