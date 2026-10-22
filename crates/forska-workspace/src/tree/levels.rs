//! The rows of the tree, as a list of levels with their groups, and the handle that drags one.

use super::*;

/// A row with a kind, as its parts are drawn: where it is, its id and what
/// its boxes stand for.
#[derive(Clone, Copy, Debug)]
pub(super) struct RowRef {
    pub(super) ix: usize,
    pub(super) id: usize,
    pub(super) kind: LevelKind,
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
    /// vitamin and a university picked at random (see [`row_names`]).
    pub name: SharedString,
}

impl Level {
    /// The row's name, which screen readers read.
    pub fn label(&self) -> &'static str {
        self.kind.map_or(INSERTED_ROW_LABEL, LevelKind::label)
    }
}

/// The tree's rows, from the top, and their groups. The project's, so every
/// page showing its tree shows the same rows.
pub struct Levels {
    tree: Tree<Level>,
    next_id: usize,
    /// The number the next group made gets.
    next_group: usize,
}

/// A group gone from its set, removed or with its last row: its id, and
/// the ids of the set's tabs before, so that a page that showed it can show
/// another in its place.
#[derive(Clone, Debug)]
pub struct GroupRemoved {
    pub id: usize,
    pub tabs: Vec<usize>,
}

impl EventEmitter<GroupRemoved> for Levels {}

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
            next_group: DEFAULT_GROUP_ID + 1,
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

    /// A new row: its id, which is its number in the order the rows were
    /// made, and a name to go with it.
    fn level(&mut self, kind: Option<LevelKind>, inserted: bool) -> Level {
        self.next_id += 1;
        Level {
            id: self.next_id,
            kind,
            nodes: Vec::new(),
            inserted,
            name: row_names::generate(self.next_id),
        }
    }

    /// The rows in their groups.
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

    /// How many groups there are, the default among them.
    pub fn group_count(&self) -> usize {
        self.tree.groups().len()
    }

    /// The group whose tab the row `id` is on, whose Group Settings its
    /// "…" menu shows.
    pub fn group_of_row(&self, id: usize) -> Option<&Group<Level>> {
        self.tree.group_of_row(id)
    }

    /// Whether the row `id`'s "Group From Here Down" has rows under it to
    /// group, so that its "…" menu offers it (see
    /// [`Tree::can_group_from_here_down`]).
    pub fn can_group_from_here_down(&self, id: usize) -> bool {
        self.tree.can_group_from_here_down(id)
    }

    /// Groups the row `id` alone, as its "…" menu's "Group Row" does, or
    /// with `down` the row and those after it in its sequence, as "Group
    /// From Here Down" does (see [`Tree::add_group`]). Returns the id of the
    /// new tab, a copy, and the ids of the rows copied with those of their
    /// copies, which take what was set on them.
    pub fn add_group(
        &mut self,
        id: usize,
        down: bool,
        cx: &mut Context<Self>,
    ) -> Option<(usize, Vec<(usize, usize)>)> {
        let mut copies = Vec::new();
        let mut next_id = self.next_id;
        let mut copy = |level: &Level| {
            next_id += 1;
            copies.push((level.id, next_id));
            Level {
                id: next_id,
                name: row_names::generate(next_id),
                ..level.clone()
            }
        };
        let shown = self
            .tree
            .add_group(id, down, &mut self.next_group, &mut copy)?;
        self.next_id = next_id;
        cx.notify();
        Some((shown, copies))
    }

    /// Names the group `id` `name`, as its Group Settings page does.
    pub fn rename_group(&mut self, id: usize, name: SharedString, cx: &mut Context<Self>) {
        if self.tree.rename_group(id, name) {
            cx.notify();
        }
    }

    /// Removes the group `id`, a tab of a set with another, as its tab's
    /// close button and its Group Settings page's "Remove Group" do: a set
    /// left with one tab is dissolved.
    pub fn remove_group(&mut self, id: usize, cx: &mut Context<Self>) {
        let tabs = self.tree.tabs_of(id);
        if self.tree.remove_group(id) {
            cx.emit(GroupRemoved { id, tabs });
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
        let above_sources = !below && self.level_by_id(id)?.is_data_sources();
        if above_sources {
            return None;
        }
        let level = self.level(None, true);
        let new = level.id;
        if !self.tree.insert_next_to(id, below, level) {
            return None;
        }
        cx.notify();
        Some(new)
    }

    /// Whether the row `id` can be removed: every way through the tabs
    /// still starts with a data sources row and has a row after it.
    pub fn can_remove(&self, id: usize) -> bool {
        self.tree.can_remove_row(id)
    }

    /// Removes the row `id`, if it can be, and the tab it was the last row
    /// of.
    pub fn remove(&mut self, id: usize, cx: &mut Context<Self>) {
        let group = self.tree.group_of_row(id).map(|group| group.id);
        let tabs = group.map_or_else(Vec::new, |group| self.tree.tabs_of(group));
        if self.tree.remove_row(id) {
            if let Some(group) = group
                && self.tree.find_group(group).is_none()
            {
                cx.emit(GroupRemoved { id: group, tabs });
            }
            cx.notify();
        }
    }

    /// Makes the rows those of `tree`, by id, name and kind, as the JSON
    /// page does: a row whose id is kept stays the row it was, and one whose
    /// id is new is inserted. Rows and groups made later are numbered on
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
            self.next_group = tree
                .groups()
                .iter()
                .map(|group| group.id.saturating_add(1))
                .fold(self.next_group, usize::max);
            self.tree = tree;
            cx.notify();
        }
    }

    /// Whether the row `id` can be dragged: it can trade places in its
    /// sequence (see [`Tree::can_move_row`]).
    pub fn can_move(&self, id: usize) -> bool {
        self.tree.can_move_row(id)
    }

    /// Moves the row `id` to the place of the row `target`, in the same
    /// sequence, shifting the items between.
    pub fn move_level(&mut self, id: usize, target: usize, cx: &mut Context<Self>) {
        if self.tree.move_row(id, target) {
            cx.notify();
        }
    }
}

impl Default for Levels {
    fn default() -> Self {
        Self::new()
    }
}

/// What a row's handle drags: the row, by its id, on the page it is on.
#[derive(Clone)]
pub struct DraggedRow {
    pub(super) tree: EntityId,
    pub(super) id: usize,
}

impl Render for DraggedRow {
    /// The handle, lifted: where the pointer took it, raised over the page,
    /// at the page's zoom, though the window draws it outside the page.
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme::colors(cx);
        WithRemSize::new(zoom::zoom(cx).page_rem_size()).child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .size(ROW_CONTROL_SIZE)
                .rounded(ROW_CONTROL_RADIUS)
                .border_1()
                .border_color(colors.border)
                .bg(colors.elevated_surface_background)
                .shadow_md()
                .text_color(colors.text)
                .child(
                    Icon::default()
                        .data(icons::DRAG_HANDLE)
                        .size(ROW_CONTROL_ICON_SIZE),
                ),
        )
    }
}
