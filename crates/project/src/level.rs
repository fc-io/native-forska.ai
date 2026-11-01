//! The rows of the tree, as a list of levels with their branches: what each row's boxes stand for, its name and its id.

use gpui_kit::*;
use serde::{Deserialize, Serialize};

use crate::{
    branches::{Branch, DEFAULT_BRANCH_ID, Next, Tree, TreeRow},
    rows::names,
};

/// What screen readers call an inserted row.
pub const INSERTED_ROW_LABEL: &str = "New row";

/// What a level's boxes stand for, and in the TOML layout, the row's
/// `kind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LevelKind {
    /// The data sources the tree grows from.
    #[serde(rename = "data_sources")]
    DataSources,
    /// AI Classifiers over the data sources' records.
    #[serde(rename = "ai_classifier")]
    AiClassifiers,
    /// AI analysis of the classified records.
    #[serde(rename = "ai_analysis")]
    AiAnalysis,
}

impl LevelKind {
    /// What screen readers call the level's row.
    pub fn label(self) -> &'static str {
        match self {
            Self::DataSources => "Data sources",
            Self::AiClassifiers => "AI Classifiers",
            Self::AiAnalysis => "AI analysis",
        }
    }

    /// The text of the level's add box, which screen readers read too.
    pub fn add_label(self) -> &'static str {
        match self {
            Self::DataSources => "Add Data Source",
            Self::AiClassifiers => "Add AI Classifier",
            Self::AiAnalysis => "Add AI analysis",
        }
    }

    /// What screen readers call the plus-minus button right of the level's
    /// boxes, which opens the level's page to add more or take some out.
    pub fn edit_label(self) -> &'static str {
        match self {
            Self::DataSources => "Add or remove data sources",
            Self::AiClassifiers => "Add or remove AI Classifiers",
            Self::AiAnalysis => "Add or remove AI analyses",
        }
    }

    /// The title of the level's page, which its add box opens: the add
    /// label without "Add".
    pub fn page_title(self) -> &'static str {
        match self {
            Self::DataSources => "Data Source",
            Self::AiClassifiers => "AI Classifier",
            Self::AiAnalysis => "AI analysis",
        }
    }

    /// What the level is for, shown to the right of its boxes.
    pub fn description(self) -> &'static str {
        match self {
            Self::DataSources => {
                "Records of interest, such as scientific articles from PubMed or preprint \
                 servers. You can also add a plugin to access other types of data records."
            }
            Self::AiClassifiers => "Label records in data sources against your criteria.",
            Self::AiAnalysis => "Analyze, extract, filter and/or summarize content from records.",
        }
    }

    /// What the last box on the level's line says under its name when
    /// `count` boxes don't fit: "…and 1 additional classifier".
    pub fn more_label(self, count: usize) -> String {
        let (one, many) = match self {
            Self::DataSources => ("data source", "data sources"),
            Self::AiClassifiers => ("classifier", "classifiers"),
            Self::AiAnalysis => ("analysis", "analyses"),
        };
        let noun = if count == 1 { one } else { many };
        format!("…and {count} additional {noun}")
    }
}

/// A box on a level.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Node {
    pub label: SharedString,
}

/// A row of the tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Level {
    /// The row's own, which stays with it as rows move.
    pub id: usize,
    /// What its boxes stand for: none yet on an inserted row, which offers
    /// to add an AI Classifier or AI analysis.
    pub kind: Option<LevelKind>,
    pub nodes: Vec<Node>,
    /// Whether it was inserted, rather than one the tree starts with.
    pub inserted: bool,
    /// What the user calls it, which they can change on its Row Settings
    /// page: at first its number, in the order the rows were made, then a
    /// vitamin and a university picked at random (see [`names`]).
    pub name: SharedString,
}

impl Level {
    /// The row's name, which screen readers read.
    pub fn label(&self) -> &'static str {
        self.kind.map_or(INSERTED_ROW_LABEL, LevelKind::label)
    }
}

/// The tree's rows, from the top, and their branches. The project's, so every
/// page showing its tree shows the same rows.
pub struct Levels {
    tree: Tree<Level>,
    next_id: usize,
    /// The number the next branch made gets.
    next_branch: usize,
}

/// A branch gone from its set, removed or with its last row: its id, and
/// the ids of the set's tabs before, so that a page that showed it can show
/// another in its place.
#[derive(Clone, Debug)]
pub struct BranchRemoved {
    pub id: usize,
    pub tabs: Vec<usize>,
}

impl EventEmitter<BranchRemoved> for Levels {}

impl TreeRow for Level {
    fn row_id(&self) -> usize {
        self.id
    }

    fn is_data_sources(&self) -> bool {
        self.kind == Some(LevelKind::DataSources)
    }
}

impl Levels {
    /// The rows the tree starts with, which stay first, in the middle and
    /// last: data sources, AI Classifiers and AI analysis.
    pub fn new() -> Self {
        let mut levels = Self {
            tree: Tree::new(Vec::new()),
            next_id: 0,
            next_branch: DEFAULT_BRANCH_ID + 1,
        };
        let rows = [
            LevelKind::DataSources,
            LevelKind::AiClassifiers,
            LevelKind::AiAnalysis,
        ]
        .map(|kind| levels.level(Some(kind), false));
        levels.tree = Tree::new(rows.to_vec());
        levels
    }

    /// The rows of `tree`, by id, name and kind, as a project file's layout
    /// has them: the rows the tree starts with, none of them inserted. Rows
    /// and branches made later are numbered on from the highest ids.
    pub fn from_tree(tree: &Tree<(usize, SharedString, Option<LevelKind>)>) -> Self {
        let tree = tree.map(&mut |(id, name, kind)| Level {
            id: *id,
            kind: *kind,
            nodes: Vec::new(),
            inserted: false,
            name: name.clone(),
        });
        let next_id = tree.rows().iter().map(|level| level.id).max().unwrap_or(0);
        let next_branch = tree
            .branches()
            .iter()
            .map(|branch| branch.id.saturating_add(1))
            .fold(DEFAULT_BRANCH_ID + 1, usize::max);
        Self {
            tree,
            next_id,
            next_branch,
        }
    }

    /// A new row: its id, which is its number in the order the rows were
    /// made, and a name to go with it.
    fn level(&mut self, kind: Option<LevelKind>, inserted: bool) -> Level {
        self.next_id += 1;
        Level {
            id: self.next_id,
            kind,
            nodes: Vec::new(),
            inserted,
            name: names::generate(self.next_id),
        }
    }

    /// The rows in their branches.
    pub fn tree(&self) -> &Tree<Level> {
        &self.tree
    }

    /// Every row, in every tab, from the top.
    pub fn rows(&self) -> Vec<&Level> {
        self.tree.rows()
    }

    /// The row `id`, if it is still there.
    pub fn level_by_id(&self, id: usize) -> Option<&Level> {
        self.tree.row(id)
    }

    /// How many branches there are, the default among them.
    pub fn branch_count(&self) -> usize {
        self.tree.branches().len()
    }

    /// The branch whose tab the row `id` is on, whose Branch Settings its
    /// "…" menu shows.
    pub fn branch_of_row(&self, id: usize) -> Option<&Branch<Level>> {
        self.tree.branch_of_row(id)
    }

    /// Whether the row `id`'s "Branch From Here" gives a set of two or more
    /// tabs another, so that its "…" menu calls it "Add Branch" (see
    /// [`Tree::adds_a_tab`]).
    pub fn adds_a_tab(&self, id: usize) -> bool {
        self.tree.adds_a_tab(id)
    }

    /// Branches the row `id` and those after it in its sequence, as its "…"
    /// menu's "Branch From Here" does (see [`Tree::add_branch`]). Returns the
    /// id of the new tab, a copy, and the ids of the rows copied with those
    /// of their copies, which take what was set on them.
    pub fn add_branch(
        &mut self,
        id: usize,
        cx: &mut Context<Self>,
    ) -> Option<(usize, Vec<(usize, usize)>)> {
        let mut copies = Vec::new();
        let mut next_id = self.next_id;
        let mut copy = |level: &Level| {
            next_id += 1;
            copies.push((level.id, next_id));
            Level {
                id: next_id,
                name: names::generate(next_id),
                ..level.clone()
            }
        };
        let shown = self.tree.add_branch(id, &mut self.next_branch, &mut copy)?;
        self.next_id = next_id;
        cx.notify();
        Some((shown, copies))
    }

    /// Names the branch `id` `name`, as its Branch Settings page does.
    pub fn rename_branch(&mut self, id: usize, name: SharedString, cx: &mut Context<Self>) {
        if self.tree.rename_branch(id, name) {
            cx.notify();
        }
    }

    /// Removes the branch `id`, a tab of a set with another, as its tab's
    /// close button and its Branch Settings page's "Remove Branch" do: a set
    /// left with one tab is dissolved.
    pub fn remove_branch(&mut self, id: usize, cx: &mut Context<Self>) {
        let tabs = self.tree.tabs_of(id);
        if self.tree.remove_branch(id) {
            cx.emit(BranchRemoved { id, tabs });
            cx.notify();
        }
    }

    /// Makes the row `id` an AI Classifier or an AI analysis row, as its
    /// Row Settings page does. A data sources row stays one.
    pub fn set_kind(&mut self, id: usize, kind: LevelKind, cx: &mut Context<Self>) {
        if kind != LevelKind::DataSources
            && let Some(level) = self.tree.row_mut(id)
            && level.kind != Some(LevelKind::DataSources)
            && level.kind != Some(kind)
        {
            level.kind = Some(kind);
            cx.notify();
        }
    }

    /// Names the row `id` `name`.
    pub fn rename(&mut self, id: usize, name: SharedString, cx: &mut Context<Self>) {
        if let Some(level) = self.tree.row_mut(id)
            && level.name != name
        {
            level.name = name;
            cx.notify();
        }
    }

    /// Inserts a row, with no kind yet, above or below the row `id`, in its
    /// sequence, as its "…" menu does, or below it as the insert button
    /// under it does: anywhere but above a data sources row. Returns its id.
    pub fn insert_next_to(
        &mut self,
        id: usize,
        below: bool,
        cx: &mut Context<Self>,
    ) -> Option<usize> {
        self.insert_beside(id, below, 0, cx)
    }

    /// Whether the row `id` starts its branch, or with `below` ends it, in a
    /// set of tabs, so that its "…" menu offers to add a row above the
    /// branch, outside it, or below it in every branch of its set (see
    /// [`Tree::at_branch_edge`]).
    pub fn at_branch_edge(&self, id: usize, below: bool) -> bool {
        self.tree.at_branch_edge(id, below)
    }

    /// Inserts a row, with no kind yet, above or below the row `id`, or `out`
    /// sets out from it, above the branches it starts, as its "…" menu and the
    /// insert buttons do: anywhere but above a data sources row or below a
    /// set (see [`Tree::insert_beside`]). Returns its id.
    pub fn insert_beside(
        &mut self,
        id: usize,
        below: bool,
        out: usize,
        cx: &mut Context<Self>,
    ) -> Option<usize> {
        if !self.tree.can_insert_beside(id, below, out) {
            return None;
        }
        let level = self.level(None, true);
        let new = level.id;
        if !self.tree.insert_beside(id, below, out, level) {
            return None;
        }
        cx.notify();
        Some(new)
    }

    /// Inserts a row, with no kind yet, at the end of every way through the
    /// set of the branch the row `id` ends, as its "…" menu's "Add Row Below
    /// in Every Branch" does (see [`Tree::insert_below_branches`]). Returns
    /// their ids, the first tab's first: none where the row ends no branch.
    pub fn insert_below_branches(&mut self, id: usize, cx: &mut Context<Self>) -> Vec<usize> {
        let (mut next_id, mut new) = (self.next_id, Vec::new());
        let mut level = || {
            next_id += 1;
            new.push(next_id);
            Level {
                id: next_id,
                kind: None,
                nodes: Vec::new(),
                inserted: true,
                name: names::generate(next_id),
            }
        };
        if self.tree.insert_below_branches(id, &mut level) {
            self.next_id = next_id;
            cx.notify();
        }
        new
    }

    /// Whether the row `id` can be removed: every way through the tabs
    /// still starts with a data sources row and has a row after it.
    pub fn can_remove(&self, id: usize) -> bool {
        self.tree.can_remove_row(id)
    }

    /// Removes the row `id`, if it can be, and the tab it was the last row
    /// of.
    pub fn remove(&mut self, id: usize, cx: &mut Context<Self>) {
        let branch = self.tree.branch_of_row(id).map(|branch| branch.id);
        let tabs = branch.map_or_else(Vec::new, |branch| self.tree.tabs_of(branch));
        if self.tree.remove_row(id) {
            if let Some(branch) = branch
                && self.tree.find_branch(branch).is_none()
            {
                cx.emit(BranchRemoved { id: branch, tabs });
            }
            cx.notify();
        }
    }

    /// Makes the rows those of `tree`, by id, name and kind, as the TOML
    /// page does: a row whose id is kept stays the row it was, and one whose
    /// id is new is inserted. Rows and branches made later are numbered on
    /// from the highest ids.
    pub fn set_tree(
        &mut self,
        tree: &Tree<(usize, SharedString, Option<LevelKind>)>,
        cx: &mut Context<Self>,
    ) {
        let tree = tree.map(&mut |(id, name, kind)| match self.level_by_id(*id) {
            Some(level) => Level {
                kind: *kind,
                name: name.clone(),
                ..level.clone()
            },
            None => Level {
                id: *id,
                kind: *kind,
                nodes: Vec::new(),
                inserted: true,
                name: name.clone(),
            },
        });
        if tree != self.tree {
            self.next_id = tree
                .rows()
                .iter()
                .map(|level| level.id)
                .fold(self.next_id, usize::max);
            self.next_branch = tree
                .branches()
                .iter()
                .map(|branch| branch.id.saturating_add(1))
                .fold(self.next_branch, usize::max);
            self.tree = tree;
            cx.notify();
        }
    }

    /// Whether the row `id` can be dragged: any but a data sources row (see
    /// [`Tree::can_move_row`]).
    pub fn can_move(&self, id: usize) -> bool {
        self.tree.can_move_row(id)
    }

    /// Moves the row `id` next to the row `target`, above it or with `below`
    /// below it, in the target's sequence (see [`Tree::move_row`]).
    pub fn move_level(&mut self, id: usize, target: usize, below: bool, cx: &mut Context<Self>) {
        if self.tree.move_row(id, target, below) {
            cx.notify();
        }
    }

    /// What is next to the row `id` in its sequence, above it or `below` it
    /// (see [`Tree::next_to`]).
    pub fn next_to(&self, id: usize, below: bool) -> Option<Next> {
        self.tree.next_to(id, below)
    }

    /// Moves the row `id` into the branch `branch`, first or `last` (see
    /// [`Tree::move_row_into`]).
    pub fn move_into(&mut self, id: usize, branch: usize, last: bool, cx: &mut Context<Self>) {
        if self.tree.move_row_into(id, branch, last) {
            cx.notify();
        }
    }

    /// Moves the row `id` out of its branch, above its set (see
    /// [`Tree::move_row_out`]); never below it, which nothing follows.
    pub fn move_out(&mut self, id: usize, below: bool, cx: &mut Context<Self>) {
        if self.tree.move_row_out(id, below) {
            cx.notify();
        }
    }
}

impl Default for Levels {
    fn default() -> Self {
        Self::new()
    }
}
