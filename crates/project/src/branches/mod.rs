//! The 🔬 page's branches of rows: tabbed alternatives, each tab holding
//! rows of its own, which fork and never merge again.
//!
//! The rows are a tree. A sequence holds items, each a row or a set of
//! branches; a set holds two or more branches, its tabs, and each branch
//! holds a sequence of its own, so sets nest. The tree's top is a set too,
//! of one branch, the default "Branch 1", which holds every row while there
//! is no other branch. A page shows one tab of each set at a time, and its
//! rows are those of the tabs shown, from the top down (see [`Tree::shown`]).
//!
//! In every sequence, a set is the last item: nothing follows a set, so a
//! row is on one way through the tabs, and the rows above it are those of
//! that way alone. Edits that would put an item after a set are refused,
//! and a layout read with items after a set is made into one without (see
//! [`crate::layout`]).
//!
//! A row's "…" menu's "Branch From Here" branches the row and those after it
//! in its sequence, never those above it (see [`Tree::add_branch`]). A row
//! alone in its tab stands for the tab's set, every tab of it, and that
//! set, if alone in its own tab, for the set around it, and so on out. If
//! the items branched are all their sequence holds, its branch gets another
//! tab, a copy of itself, and where that is a tab of a set of two or more,
//! the menu says "Add Branch" (see [`Tree::adds_a_tab`]); at the top, the
//! default branch's set gets a second tab, so that every row is in a set of
//! two. Otherwise the items are replaced by a new set of two branches, the
//! first holding them and the second a copy of them; on the last of several
//! items, that is the item alone. A copy is deep: its rows are new rows
//! with what was set on them, and the branches in it new branches. Each new
//! branch is named "Branch <number>", its number one up from the last branch
//! made, which no other branch has had, even one since removed.
//!
//! Every way through the tabs, from the top, starts with a data sources row,
//! has no other, and has a row after it. Edits that would break that are
//! refused. A row added next to another goes in the same sequence, but one
//! added above the branches a row starts goes above the set that far out, in
//! the sequence that holds it (see [`Tree::insert_beside`]); never below
//! the branches a row ends, where it would follow their set, but one goes
//! under every way through them instead, each tab's its own (see
//! [`Tree::insert_below_branches`]). A row dragged
//! past another goes next to it, in its sequence, into branches, or out of
//! them above their set, but never leaves a tab with nothing in it (see
//! [`Tree::move_row`]). Removing a tab's last row removes the tab, and a
//! set left with one tab is dissolved: that tab's items take the set's
//! place.

mod items;
mod settings_page;
mod shown;

use gpui_kit::SharedString;

use items::{
    branches_in, copy_branch, find_branch_in, find_row_in, map_set, pair_branches, paths_of,
    push_into_every_tab, rows_in, take,
};
pub use settings_page::{
    BRANCH_NAME_FIELD_LABEL, BRANCH_SETTINGS_TITLE, BranchSettingsPage, REMOVE_BRANCH_LABEL,
    open_branch_settings,
};
pub use shown::{Shown, ShownSet};
use shown::{show_items, show_set, stack};

/// The default branch's number, and so its id, in a new project.
pub const DEFAULT_BRANCH_ID: usize = 1;
/// The highest branch id, so that the branches made after it are numbered on
/// without running out of numbers.
pub const MAX_BRANCH_ID: usize = u32::MAX as usize;

/// A new branch's name: "Branch 2".
pub fn branch_name(id: usize) -> SharedString {
    format!("Branch {id}").into()
}

/// What the tree asks of a row.
pub trait TreeRow: Clone {
    /// The row's own id, which no other row has.
    fn row_id(&self) -> usize;
    /// Whether it is a data sources row, which every way through the tabs
    /// starts with.
    fn is_data_sources(&self) -> bool;
}

/// An item of a sequence: a row, or a set of branches.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Item<R> {
    Row(R),
    Set(BranchSet<R>),
}

/// Branches shown as tabs, one at a time: two or more, but at the tree's top,
/// where the default branch alone is a set of one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BranchSet<R> {
    pub branches: Vec<Branch<R>>,
}

/// A branch, a tab of its set, and the items it holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Branch<R> {
    /// Its number in the order the branches were made, which stays its own.
    pub id: usize,
    /// What the user calls it, which they can change on its Branch Settings
    /// page: at first "Branch <id>".
    pub name: SharedString,
    pub items: Vec<Item<R>>,
}

impl<R> Branch<R> {
    /// The branch `id`, named after it, holding `items`.
    pub fn new(id: usize, items: Vec<Item<R>>) -> Self {
        Self {
            id,
            name: branch_name(id),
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

/// Where a branch is in a tree: its place in the top set, then for each set
/// on the way down, the set's place in its sequence and the branch's in the
/// set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BranchPath {
    top: usize,
    steps: Vec<(usize, usize)>,
}

/// The rows of a tree, in branches.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tree<R> {
    pub top: BranchSet<R>,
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
    /// The default branch alone, holding `rows`.
    pub fn new(rows: Vec<R>) -> Self {
        Self {
            top: BranchSet {
                branches: vec![Branch::new(
                    DEFAULT_BRANCH_ID,
                    rows.into_iter().map(Item::Row).collect(),
                )],
            },
        }
    }

    pub fn branch(&self, path: &BranchPath) -> &Branch<R> {
        let mut branch = &self.top.branches[path.top];
        for &(item, tab) in &path.steps {
            let Item::Set(set) = &branch.items[item] else {
                unreachable!("a path goes through sets")
            };
            branch = &set.branches[tab];
        }
        branch
    }

    fn branch_mut(&mut self, path: &BranchPath) -> &mut Branch<R> {
        let mut branch = &mut self.top.branches[path.top];
        for &(item, tab) in &path.steps {
            let Item::Set(set) = &mut branch.items[item] else {
                unreachable!("a path goes through sets")
            };
            branch = &mut set.branches[tab];
        }
        branch
    }

    /// The set that holds the branch at `path`, and the branch's place in it.
    fn set_mut(&mut self, path: &BranchPath) -> (&mut BranchSet<R>, usize) {
        match path.steps.split_last() {
            None => (&mut self.top, path.top),
            Some((&(item, tab), steps)) => {
                let parent = BranchPath {
                    top: path.top,
                    steps: steps.to_vec(),
                };
                let Item::Set(set) = &mut self.branch_mut(&parent).items[item] else {
                    unreachable!("a path goes through sets")
                };
                (set, tab)
            }
        }
    }

    /// The set that holds the branch at `path`.
    fn set_of(&self, path: &BranchPath) -> &BranchSet<R> {
        match path.steps.split_last() {
            None => &self.top,
            Some((&(item, _), steps)) => {
                let parent = BranchPath {
                    top: path.top,
                    steps: steps.to_vec(),
                };
                let Item::Set(set) = &self.branch(&parent).items[item] else {
                    unreachable!("a path goes through sets")
                };
                set
            }
        }
    }

    /// Where the row `id` is: the branch whose sequence holds it, and its
    /// place there.
    pub fn find_row(&self, id: usize) -> Option<(BranchPath, usize)> {
        self.top
            .branches
            .iter()
            .enumerate()
            .find_map(|(top, branch)| {
                let mut steps = Vec::new();
                let ix = find_row_in(&branch.items, id, &mut steps)?;
                Some((BranchPath { top, steps }, ix))
            })
    }

    /// Where the branch `id` is.
    pub fn find_branch(&self, id: usize) -> Option<BranchPath> {
        for (top, branch) in self.top.branches.iter().enumerate() {
            if branch.id == id {
                return Some(BranchPath {
                    top,
                    steps: Vec::new(),
                });
            }
            let mut steps = Vec::new();
            if find_branch_in(&branch.items, id, &mut steps) {
                return Some(BranchPath { top, steps });
            }
        }
        None
    }

    /// The row `id`, if it is still there.
    pub fn row(&self, id: usize) -> Option<&R> {
        let (path, ix) = self.find_row(id)?;
        match &self.branch(&path).items[ix] {
            Item::Row(row) => Some(row),
            Item::Set(_) => None,
        }
    }

    pub fn row_mut(&mut self, id: usize) -> Option<&mut R> {
        let (path, ix) = self.find_row(id)?;
        match &mut self.branch_mut(&path).items[ix] {
            Item::Row(row) => Some(row),
            Item::Set(_) => None,
        }
    }

    /// The branch whose sequence holds the row `id`, whose tab it is on.
    pub fn branch_of_row(&self, id: usize) -> Option<&Branch<R>> {
        let (path, _) = self.find_row(id)?;
        Some(self.branch(&path))
    }

    /// The branches around the row `id`, from the top set's in to the one
    /// whose sequence holds it: none if there is no such row.
    pub fn branches_around_row(&self, id: usize) -> Vec<&Branch<R>> {
        self.find_row(id)
            .map_or_else(Vec::new, |(path, _)| self.branches_along(&path))
    }

    /// The branch `id` and the branches around it, from the top set's in:
    /// none if there is no such branch.
    pub fn branches_around_branch(&self, id: usize) -> Vec<&Branch<R>> {
        self.find_branch(id)
            .map_or_else(Vec::new, |path| self.branches_along(&path))
    }

    /// The branches `path` goes through, from the top set's in, the one at
    /// its end last.
    fn branches_along(&self, path: &BranchPath) -> Vec<&Branch<R>> {
        let mut branch = &self.top.branches[path.top];
        let mut branches = vec![branch];
        for &(item, tab) in &path.steps {
            let Item::Set(set) = &branch.items[item] else {
                unreachable!("a path goes through sets")
            };
            branch = &set.branches[tab];
            branches.push(branch);
        }
        branches
    }

    /// The branch `id`, if it is still there.
    pub fn branch_by_id(&self, id: usize) -> Option<&Branch<R>> {
        Some(self.branch(&self.find_branch(id)?))
    }

    /// The ids of the branches of the set of the branch `id`, itself among
    /// them, in their order: none if there is no such branch.
    pub fn tabs_of(&self, id: usize) -> Vec<usize> {
        self.find_branch(id).map_or_else(Vec::new, |path| {
            let set = self.set_of(&path);
            set.branches.iter().map(|branch| branch.id).collect()
        })
    }

    /// How many tabs the set of the branch `id` has: one for the default
    /// branch alone, none if there is no such branch.
    pub fn tabs_beside(&self, id: usize) -> usize {
        self.tabs_of(id).len()
    }

    /// Every row, in every tab, from the top.
    pub fn rows(&self) -> Vec<&R> {
        let mut rows = Vec::new();
        for branch in &self.top.branches {
            rows_in(&branch.items, &mut rows);
        }
        rows
    }

    /// Every branch, the top set's first, each before the branches it holds.
    pub fn branches(&self) -> Vec<&Branch<R>> {
        let mut branches = Vec::new();
        for branch in &self.top.branches {
            branches_in(branch, &mut branches);
        }
        branches
    }

    /// The rows of every way through the tabs, from the top.
    pub fn paths(&self) -> Vec<Vec<&R>> {
        self.top
            .branches
            .iter()
            .flat_map(|branch| paths_of(&branch.items))
            .collect()
    }

    /// Whether every way through the tabs starts with a data sources row,
    /// has no other, and has a row after it, and nothing follows a set (see
    /// [`Tree::never_merges`]).
    pub fn keeps_its_rows_whole(&self) -> bool {
        self.never_merges()
            && self.paths().iter().all(|path| {
                path.len() >= 2
                    && path[0].is_data_sources()
                    && path[1..].iter().all(|row| !row.is_data_sources())
            })
    }

    /// Whether in every sequence a set is the last item, so that the ways
    /// through its tabs never come together again under it.
    pub fn never_merges(&self) -> bool {
        self.branches().iter().all(|branch| {
            let before_last = branch.items.iter().rev().skip(1);
            before_last
                .into_iter()
                .all(|item| matches!(item, Item::Row(_)))
        })
    }

    /// What a page shows: in each set, the tab `pick` gives, by its place.
    pub fn shown(&self, pick: &impl Fn(&BranchSet<R>) -> usize) -> Shown<R> {
        let mut shown = Shown {
            rows: Vec::new(),
            sets: Vec::new(),
        };
        if self.top.branches.len() > 1 {
            show_set(&self.top, pick, 0, &mut shown);
        } else if let Some(branch) = self.top.branches.first() {
            show_items(&branch.items, pick, 0, &mut shown);
        }
        stack(&mut shown.sets);
        shown
    }

    /// Branches the row `id` and those after it in its sequence, as its "…"
    /// menu's "Branch From Here" does. A row that is all its tab holds
    /// stands for the set of that tab, and that set, if all its own tab
    /// holds, for the set around it, and so on out, short of the top set:
    /// it is the set that is branched, every tab of it with it. If that is
    /// all the sequence holds, its branch gets a tab after its own, a copy
    /// of it (see [`Tree::adds_a_tab`]); otherwise the items go into a new
    /// set in their place, its first tab holding them and its second a
    /// copy, which on the last of several items is the item alone. Either
    /// way the set is its sequence's last item, and every way through the
    /// tabs a copy makes is as whole as the one it copies. New branches take
    /// their ids from `next_branch`, and `copy` makes each copied row.
    /// Returns the id of the copy, the tab to show.
    pub fn add_branch(
        &mut self,
        id: usize,
        next_branch: &mut usize,
        copy: &mut impl FnMut(&R) -> R,
    ) -> Option<usize> {
        let (path, ix) = self.here_down_start(id)?;
        let branch = self.branch_mut(&path);
        if ix == 0 {
            let copied = copy_branch(branch, next_branch, copy);
            let shown = copied.id;
            let (set, tab) = self.set_mut(&path);
            set.branches.insert(tab + 1, copied);
            return Some(shown);
        }
        let items: Vec<_> = branch.items.drain(ix..).collect();
        let first = Branch::new(take(next_branch), items);
        let second = copy_branch(&first, next_branch, copy);
        let shown = second.id;
        branch.items.push(Item::Set(BranchSet {
            branches: vec![first, second],
        }));
        Some(shown)
    }

    /// Whether "Branch From Here" on the row `id` gives a set of two or
    /// more tabs another, a copy of the tab it starts from, as where the
    /// row starts its tab: then the "…" menu calls it "Add Branch".
    pub fn adds_a_tab(&self, id: usize) -> bool {
        self.here_down_start(id)
            .is_some_and(|(path, ix)| ix == 0 && self.set_of(&path).branches.len() > 1)
    }

    /// Where "Branch From Here" on the row `id` starts: the branch whose
    /// sequence holds the item, and its place there. A row that is all its
    /// tab holds stands for the tab's set, and that set, if all its own tab
    /// holds, for the set around it, and so on out, short of the top set.
    /// None if there is no such row.
    fn here_down_start(&self, id: usize) -> Option<(BranchPath, usize)> {
        let (mut path, mut ix) = self.find_row(id)?;
        while self.branch(&path).items.len() == 1
            && let Some((&(item, _), steps)) = path.steps.split_last()
        {
            path = BranchPath {
                top: path.top,
                steps: steps.to_vec(),
            };
            ix = item;
        }
        Some((path, ix))
    }

    /// The branches in the branch `copy`, as [`Tree::add_branch`] made it, each
    /// with the one it copies in the tab before it, by place, from the top:
    /// none if no tab is before it.
    pub fn branches_copied(&self, copy: usize) -> Vec<(usize, usize)> {
        let mut pairs = Vec::new();
        if let Some(path) = self.find_branch(copy) {
            let tab = path.steps.last().map_or(path.top, |&(_, tab)| tab);
            let branches = &self.set_of(&path).branches;
            if tab > 0 {
                pair_branches(&branches[tab - 1].items, &branches[tab].items, &mut pairs);
            }
        }
        pairs
    }

    /// Puts `row` above or below the row `id`, in its sequence, unless it
    /// would come before a data sources row. Returns whether it did.
    pub fn insert_next_to(&mut self, id: usize, below: bool, row: R) -> bool {
        self.insert_beside(id, below, 0, row)
    }

    /// Whether the row `id` is the first item of its branch, or with `below`
    /// the last, in a branch that is a tab of a set of two or more: where its
    /// "…" menu offers to add a row above the branch, outside it, or with
    /// `below`, one in every branch of its set (see
    /// [`Tree::insert_below_branches`]).
    pub fn at_branch_edge(&self, id: usize, below: bool) -> bool {
        self.find_row(id).is_some_and(|(path, ix)| {
            let last = self.branch(&path).items.len() - 1;
            ix == if below { last } else { 0 } && self.set_of(&path).branches.len() > 1
        })
    }

    /// Whether [`Tree::insert_beside`] puts a row there: never above a data
    /// sources row, and never below a set, as a row below the branches the
    /// row `id` ends would be.
    pub fn can_insert_beside(&self, id: usize, below: bool, out: usize) -> bool {
        let sources = self.row(id).is_some_and(TreeRow::is_data_sources);
        let after_a_set = below && out > 0;
        (below || !sources) && !after_a_set && self.beside(id, below, out).is_some()
    }

    /// Puts `row` above or below the row `id`, in its sequence, or `out`
    /// sets out from it, above the set that far out, in the sequence that
    /// holds that set, where the row starts each branch on the way; with
    /// one, outside its branch, as its "…" menu does, and with more, as the
    /// insert buttons between the edges of sets that start together do.
    /// Never above a data sources row: a set starts every way through it
    /// just where the row `id` is one. Never below a set, out of the branches
    /// the row ends: nothing follows a set. Returns whether it did.
    pub fn insert_beside(&mut self, id: usize, below: bool, out: usize, row: R) -> bool {
        if !self.can_insert_beside(id, below, out) {
            return false;
        }
        let Some((path, ix)) = self.beside(id, below, out) else {
            return false;
        };
        self.branch_mut(&path).items.insert(ix, Item::Row(row));
        true
    }

    /// Puts a row at the end of every way through the set of the branch the
    /// row `id` ends, a tab of a set of two or more, as its "…" menu's "Add
    /// Row Below in Every Branch" does: each tab of the set gets one of its
    /// own, under its last row, or in each tab of the set it ends with, and
    /// so on in, as a row read after a set goes into every tab of it (see
    /// [`crate::layout`]). `new` makes each row, the first tab's first.
    /// Returns whether it did.
    pub fn insert_below_branches(&mut self, id: usize, new: &mut impl FnMut() -> R) -> bool {
        if !self.at_branch_edge(id, true) {
            return false;
        }
        let Some((path, _)) = self.find_row(id) else {
            return false;
        };
        push_into_every_tab(self.set_mut(&path).0, new);
        true
    }

    /// What is next to the row `id` in its sequence, above it or `below`
    /// it, which a row dragged by its handle passes to go a step that way.
    pub fn next_to(&self, id: usize, below: bool) -> Option<Next> {
        let (path, ix) = self.find_row(id)?;
        let items = &self.branch(&path).items;
        let next = if below {
            Some(ix + 1).filter(|&next| next < items.len())
        } else {
            ix.checked_sub(1)
        };
        Some(match next.map(|next| &items[next]) {
            Some(Item::Row(row)) => Next::Row(row.row_id()),
            Some(Item::Set(set)) => {
                Next::Set(set.branches.iter().map(|branch| branch.id).collect())
            }
            None if self.set_of(&path).branches.len() > 1 => Next::Edge,
            None => Next::End,
        })
    }

    /// Moves the row `id` into the branch `branch`, first or `last`, as a row
    /// dragged into a set across its edge goes into its tab shown, unless
    /// that would leave the row's tab empty, break a way through the tabs
    /// or put the row after a set. Returns whether it did.
    pub fn move_row_into(&mut self, id: usize, branch: usize, last: bool) -> bool {
        let mut tree = self.clone();
        let Some(row) = tree.lift_row(id) else {
            return false;
        };
        let Some(path) = tree.find_branch(branch) else {
            return false;
        };
        let items = &mut tree.branch_mut(&path).items;
        items.insert(if last { items.len() } else { 0 }, row);
        self.settle(tree)
    }

    /// Moves the row `id`, which starts its branch, or with `below` ends it,
    /// out of it, next to its set in the sequence that holds the set, as a
    /// row dragged across its set's edge goes. Not where that would leave
    /// its tab empty or break a way through the tabs, nor below the set,
    /// which nothing follows. Returns whether it did.
    pub fn move_row_out(&mut self, id: usize, below: bool) -> bool {
        let Some((path, ix)) = self.beside(id, below, 1) else {
            return false;
        };
        let mut tree = self.clone();
        let Some(row) = tree.lift_row(id) else {
            return false;
        };
        tree.branch_mut(&path).items.insert(ix, row);
        self.settle(tree)
    }

    /// Takes the row `id` out of its sequence, unless it is all its branch
    /// holds.
    fn lift_row(&mut self, id: usize) -> Option<Item<R>> {
        let (path, ix) = self.find_row(id)?;
        let items = &mut self.branch_mut(&path).items;
        (items.len() > 1).then(|| items.remove(ix))
    }

    /// Makes the tree `tree`, edited from it, if every way through its tabs
    /// is whole and nothing follows a set. Returns whether it did.
    fn settle(&mut self, tree: Self) -> bool {
        if !tree.keeps_its_rows_whole() {
            return false;
        }
        *self = tree;
        true
    }

    /// Where [`Tree::insert_beside`] puts a row, if the row `id` starts, or
    /// with `below` ends, each branch on the way `out` sets out: the branch
    /// whose sequence it goes in, and its place there. None out of the top
    /// set, where a row above it would come before a data sources row, and
    /// one below it after a set.
    fn beside(&self, id: usize, below: bool, out: usize) -> Option<(BranchPath, usize)> {
        let (mut path, mut ix) = self.find_row(id)?;
        for _ in 0..out {
            let last = self.branch(&path).items.len() - 1;
            if ix != if below { last } else { 0 } || self.set_of(&path).branches.len() < 2 {
                return None;
            }
            let (&(item, _), steps) = path.steps.split_last()?;
            path = BranchPath {
                top: path.top,
                steps: steps.to_vec(),
            };
            ix = item;
        }
        Some((path, ix + usize::from(below)))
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
        let branch = self.branch_mut(&path);
        branch.items.remove(ix);
        if branch.items.is_empty() {
            let branch = branch.id;
            self.take_branch(branch);
        }
        true
    }

    /// Whether the branch `id` can be removed: its set has another tab.
    pub fn can_remove_branch(&self, id: usize) -> bool {
        self.tabs_beside(id) > 1
    }

    /// Removes the branch `id`, a tab of a set with another, as its Branch
    /// Settings page's "Remove Branch" does; a set left with one tab is
    /// dissolved.
    pub fn remove_branch(&mut self, id: usize) -> bool {
        self.can_remove_branch(id) && self.take_branch(id)
    }

    fn take_branch(&mut self, id: usize) -> bool {
        let Some(path) = self.find_branch(id) else {
            return false;
        };
        let (set, tab) = self.set_mut(&path);
        if set.branches.len() < 2 {
            return false;
        }
        set.branches.remove(tab);
        // A set inside a branch left with one tab gives way to its items.
        if set.branches.len() == 1
            && let Some((&(item, _), steps)) = path.steps.split_last()
        {
            let parent = BranchPath {
                top: path.top,
                steps: steps.to_vec(),
            };
            let items = &mut self.branch_mut(&parent).items;
            if let Item::Set(set) = items.remove(item) {
                let branch = set.branches.into_iter().next().expect("a tab left");
                for (offset, inner) in branch.items.into_iter().enumerate() {
                    items.insert(item + offset, inner);
                }
            }
        }
        true
    }

    /// Moves the row `id` next to the row `target`, above it or with `below`
    /// below it, in the target's sequence, into or out of branches, as a row
    /// dragged past another's middle does, unless that would leave the
    /// row's tab with nothing in it, break a way through the tabs or put an
    /// item after a set. Returns whether it did.
    pub fn move_row(&mut self, id: usize, target: usize, below: bool) -> bool {
        let mut tree = self.clone();
        let Some(row) = tree.lift_row(id).filter(|_| id != target) else {
            return false;
        };
        let Some((path, ix)) = tree.find_row(target) else {
            return false;
        };
        tree.branch_mut(&path)
            .items
            .insert(ix + usize::from(below), row);
        self.settle(tree)
    }

    /// Whether the row `id` has a handle to drag it by: every row but a data
    /// sources row, which stays first.
    pub fn can_move_row(&self, id: usize) -> bool {
        self.row(id).is_some_and(|row| !row.is_data_sources())
    }

    /// Names the branch `id` `name`. Returns whether that changed it.
    pub fn rename_branch(&mut self, id: usize, name: SharedString) -> bool {
        let Some(path) = self.find_branch(id) else {
            return false;
        };
        let branch = self.branch_mut(&path);
        if branch.name == name {
            return false;
        }
        branch.name = name;
        true
    }
}

/// What is next to a row in its sequence, on one side.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Next {
    /// Another row, by its id.
    Row(usize),
    /// A set, by its branches' ids.
    Set(Vec<usize>),
    /// The edge of the row's branch, a tab of a set of two or more.
    Edge,
    /// Nothing: the start or end of the top's only branch.
    End,
}

#[cfg(test)]
mod tests;
