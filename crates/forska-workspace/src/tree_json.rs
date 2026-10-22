//! The 🔬 tab's layout as JSON, which the `{}` button in the 🔬 page's top
//! right corner shows in the page's place, under the strip of buttons: the
//! rows from the top, each with its id, name and kind, and its boxes, the
//! data sources switched on on a data sources row, the prompts an AI
//! Classifier row includes and the analysis an AI analysis row runs; and
//! the sets of groups the rows are in, each where it is, its groups' own
//! rows in it.
//!
//! ```json
//! {
//!   "rows": [
//!     {
//!       "id": 1,
//!       "name": "1 Ascorbic Karolinska",
//!       "kind": "data_sources",
//!       "data_sources": [
//!         "/api/datasources/import/pubmed"
//!       ]
//!     },
//!     {
//!       "groups": [
//!         {
//!           "id": 2,
//!           "name": "Screening",
//!           "rows": [
//!             {
//!               "id": 2,
//!               "name": "2 Retinol Uppsala",
//!               "kind": "ai_classifier",
//!               "prompts": [
//!                 "4530d7df-19f1-42ad-8d60-7d2e6498c29a"
//!               ]
//!             }
//!           ]
//!         },
//!         {
//!           "id": 3,
//!           "name": "Group 3",
//!           "rows": [
//!             {
//!               "id": 4,
//!               "name": "4 Thiamine Sorbonne",
//!               "kind": null
//!             }
//!           ]
//!         }
//!       ]
//!     },
//!     {
//!       "id": 5,
//!       "name": "5 Niacin Oxford",
//!       "kind": "ai_analysis",
//!       "analysis": "ai_filter"
//!     }
//!   ]
//! }
//! ```
//!
//! A row's `"kind"` is `"data_sources"`, `"ai_classifier"`, `"ai_analysis"` or,
//! for a new row that offers both, `null`. A data sources row lists the
//! routes of its sources that are on in `"data_sources"`, an AI Classifier
//! row the ids of the prompts it includes in `"prompts"`, and an AI analysis
//! row the analysis it runs in `"analysis"`, `"ai_filter"` or `null`; no
//! other row has any of them. Each id is its row's own, up to
//! [`MAX_ROW_ID`]. A row whose id is new is a new row, and a row left out is
//! removed. A missing `"name"` is empty, a missing list empty, a missing
//! `"analysis"` none, and a missing `"kind"` none. The lists are sets: the
//! boxes keep their pages' order, whatever the text's, and a route or id
//! that isn't the project's is left out of the layout, though the text
//! keeps it.
//!
//! A set of groups (see [`crate::groups`]) is an item among the rows, in its
//! place: its `"groups"`, two or more, its tabs, each with its id, name and
//! `"rows"`, which hold its rows and the sets in them, and aren't empty.
//! Every way through the tabs, from the top, starts with a data sources row,
//! has no other, and has a row after it. Each group's id is its own among
//! the groups, up to [`MAX_GROUP_ID`]; rows have ids of their own, so a row
//! and a group may share one. A group whose id is new is a new group, and a
//! group left out is removed. The top level is the default group, "Group 1",
//! as its `"rows"`. Once it is in a set of tabs, or named otherwise, the top
//! level is that set instead, its `"groups"`, Group 1 first, as it may be in
//! no other set; so JSON without sets of groups, as it was before there
//! were any, has the default group alone.
//!
//! The rows, the data sources, the prompts and the analyses are the
//! layout's source of truth. A change on the 🔬 page, or on a level's or a row's page, writes
//! the text anew, as one edit of the part that changed, so each view's
//! cursor stays on the same text. Every 🔬 page of the project that shows
//! the JSON shows the one text, as a split editor shows one buffer. An edit
//! that leaves a layout in the text applies at once, to every 🔬 page and
//! level page, and the text stays as typed. One that doesn't, JSON that
//! doesn't parse or doesn't fit the schema, applies nothing, and the view
//! says why under the text; until the text is a layout again, there is
//! nothing to run. Once no 🔬 page in a pane shows the JSON, the text is
//! written anew from the layout. There is nothing to save.

use std::collections::HashSet;

use gpui_kit::component::input::{EditorState, InputEvent, TabSize};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde::{Deserialize, Deserializer, Serialize, Serializer, de};

use crate::{
    ai_classifiers::Prompts,
    analyses::{Analyses, Analysis},
    data_sources::DataSources,
    editor::{self, Buffer, BufferEvent},
    groups::{DEFAULT_GROUP_ID, Group, GroupSet, Item, MAX_GROUP_ID, Tree, TreeRow, group_name},
    theme,
    tree::{LevelKind, Levels},
    workspace::Workspace,
};

/// What screen readers call the JSON's editor.
pub const JSON_LABEL: &str = "Tree JSON";
/// The text's indent: two spaces, as `serde_json` writes it.
pub const JSON_TAB_SIZE: usize = 2;
/// The highest row id, so that the rows inserted after it are numbered on
/// without running out of numbers.
pub const MAX_ROW_ID: usize = u32::MAX as usize;

/// The tree's layout: its rows, in their groups. Its JSON nests the sets of
/// groups in the rows (see [`ItemJson`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layout {
    pub tree: Tree<LayoutRow>,
}

impl Default for Layout {
    /// The default group, with no rows.
    fn default() -> Self {
        Self {
            tree: Tree::new(Vec::new()),
        }
    }
}

impl TreeRow for LayoutRow {
    fn row_id(&self) -> usize {
        self.id
    }

    fn is_data_sources(&self) -> bool {
        self.kind == Some(LevelKind::DataSources)
    }
}

/// The JSON's top level: the default group's `"rows"`, or once it is in a
/// set of tabs or named otherwise, that set's `"groups"`.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct TopJson {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rows: Option<Vec<ItemJson>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    groups: Option<Vec<GroupJson>>,
}

/// A set of groups, as an item of the `"rows"` it is in: its `"groups"`.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SetJson {
    groups: Vec<GroupJson>,
}

/// A group of a set, a tab: its id and name, then its `"rows"`.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct GroupJson {
    id: usize,
    #[serde(default)]
    name: String,
    rows: Vec<ItemJson>,
}

/// An item of a group's `"rows"`: a row, or a set of groups, which has
/// `"groups"`.
#[derive(Serialize)]
#[serde(untagged)]
enum ItemJson {
    Row(LayoutRow),
    Set(SetJson),
}

impl<'de> Deserialize<'de> for ItemJson {
    /// A set if it has `"groups"`, else a row, so that a mistake in one is
    /// reported as that one's.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = serde_json::Value::deserialize(deserializer)?;
        let item = if value.get("groups").is_some() {
            serde_json::from_value(value).map(Self::Set)
        } else {
            serde_json::from_value(value).map(Self::Row)
        };
        item.map_err(de::Error::custom)
    }
}

fn items_json(items: &[Item<LayoutRow>]) -> Vec<ItemJson> {
    items
        .iter()
        .map(|item| match item {
            Item::Row(row) => ItemJson::Row(row.clone()),
            Item::Set(set) => ItemJson::Set(SetJson {
                groups: groups_json(set),
            }),
        })
        .collect()
}

fn groups_json(set: &GroupSet<LayoutRow>) -> Vec<GroupJson> {
    set.groups
        .iter()
        .map(|group| GroupJson {
            id: group.id,
            name: group.name.to_string(),
            rows: items_json(&group.items),
        })
        .collect()
}

fn items_of(rows: Vec<ItemJson>) -> Vec<Item<LayoutRow>> {
    rows.into_iter()
        .map(|item| match item {
            ItemJson::Row(row) => Item::Row(row),
            ItemJson::Set(set) => Item::Set(set_of(set.groups)),
        })
        .collect()
}

fn set_of(groups: Vec<GroupJson>) -> GroupSet<LayoutRow> {
    GroupSet {
        groups: groups
            .into_iter()
            .map(|group| Group {
                id: group.id,
                name: group.name.into(),
                items: items_of(group.rows),
            })
            .collect(),
    }
}

impl Serialize for Layout {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let top = &self.tree.top;
        let alone = match top.groups.as_slice() {
            [group] if group.id == DEFAULT_GROUP_ID && group.name == group_name(group.id) => {
                Some(group)
            }
            _ => None,
        };
        let json = match alone {
            Some(group) => TopJson {
                rows: Some(items_json(&group.items)),
                groups: None,
            },
            None => TopJson {
                rows: None,
                groups: Some(groups_json(top)),
            },
        };
        json.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Layout {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let top = TopJson::deserialize(deserializer)?;
        let top = match (top.rows, top.groups) {
            (Some(rows), None) => GroupSet {
                groups: vec![Group::new(DEFAULT_GROUP_ID, items_of(rows))],
            },
            (None, Some(groups)) => set_of(groups),
            (Some(_), Some(_)) => {
                return Err(de::Error::custom(
                    r#"the top level has "rows" or "groups", not both"#,
                ));
            }
            (None, None) => return Err(de::Error::missing_field("rows")),
        };
        Ok(Self { tree: Tree { top } })
    }
}

/// A row of the layout, and the boxes on it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LayoutRow {
    pub id: usize,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub kind: Option<LevelKind>,
    /// On the data sources' row, the routes of the sources that are on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data_sources: Option<Vec<String>>,
    /// On an AI Classifier row, the ids of the prompts it includes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompts: Option<Vec<String>>,
    /// On an AI analysis row, the analysis it runs, if any: `null` for
    /// none, which a missing `"analysis"` is too.
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub analysis: Option<Option<Analysis>>,
}

/// A field that is there, if only as `null`, which serde would otherwise
/// read as missing.
fn present<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    deserializer: D,
) -> Result<Option<T>, D::Error> {
    T::deserialize(deserializer).map(Some)
}

impl LayoutRow {
    /// Whether the row has boxes.
    fn has_boxes(&self) -> bool {
        self.data_sources
            .iter()
            .chain(&self.prompts)
            .any(|boxes| !boxes.is_empty())
            || matches!(self.analysis, Some(Some(_)))
    }
}

impl Layout {
    /// The layout in `text`, or why there is none: the JSON doesn't parse,
    /// or doesn't fit the schema.
    pub fn parse(text: &str) -> Result<Self, String> {
        let layout: Self = serde_json::from_str(text).map_err(|error| error.to_string())?;
        layout.check()?;
        Ok(layout)
    }

    /// What the schema asks beyond the types: of the groups what
    /// [`Self::check_groups`] asks, on every way through the tabs a data
    /// sources row first and alone and another row under it, the ids each a
    /// row's own and at most [`MAX_ROW_ID`], and each list on a row of its
    /// kind.
    fn check(&self) -> Result<(), String> {
        self.check_groups()?;
        for path in self.tree.paths() {
            match path.first() {
                None => return Err("there are no rows".into()),
                Some(first) if !first.is_data_sources() => {
                    return Err(
                        r#"the first row is the data sources' ("kind": "data_sources")"#.into(),
                    );
                }
                Some(_) if path.len() < 2 => {
                    return Err("a row must follow the data sources'".into());
                }
                Some(_) => {}
            }
            if let Some(row) = path[1..].iter().find(|row| row.is_data_sources()) {
                return Err(format!(
                    "row {}: only the first row holds data sources",
                    row.id
                ));
            }
        }
        let mut ids = HashSet::new();
        for row in self.tree.rows() {
            let id = row.id;
            if id > MAX_ROW_ID {
                return Err(format!("row {id}: an id is at most {MAX_ROW_ID}"));
            }
            if !ids.insert(id) {
                return Err(format!("two rows have the id {id}"));
            }
            if row.data_sources.is_some() && !row.is_data_sources() {
                return Err(format!(
                    r#"row {id}: only the data sources' row has "data_sources""#
                ));
            }
            if row.prompts.is_some() && row.kind != Some(LevelKind::AiClassifiers) {
                return Err(format!(
                    r#"row {id}: only AI Classifier rows have "prompts""#
                ));
            }
            if row.analysis.is_some() && row.kind != Some(LevelKind::AiAnalysis) {
                return Err(format!(
                    r#"row {id}: only AI analysis rows have "analysis""#
                ));
            }
        }
        Ok(())
    }

    /// What the schema asks of the groups: at least one at the top, two or
    /// more in every other set, rows in every group, and the ids each a
    /// group's own and at most [`MAX_GROUP_ID`].
    fn check_groups(&self) -> Result<(), String> {
        let top = &self.tree.top.groups;
        if top.is_empty() {
            return Err("there are no groups".into());
        }
        let mut ids = HashSet::new();
        for group in self.tree.groups() {
            let id = group.id;
            if id > MAX_GROUP_ID {
                return Err(format!("group {id}: an id is at most {MAX_GROUP_ID}"));
            }
            if !ids.insert(id) {
                return Err(format!("two groups have the id {id}"));
            }
            // The default group alone holding none is a layout with no
            // rows.
            let alone = top.len() == 1 && std::ptr::eq(group, &top[0]);
            if group.items.is_empty() && !alone {
                return Err(format!("group {id}: holds no rows"));
            }
            for item in &group.items {
                if let Item::Set(set) = item
                    && set.groups.len() < 2
                {
                    let lone = set.groups.first().map_or(id, |group| group.id);
                    return Err(format!(
                        "group {lone}: a set of groups has two or more, as tabs"
                    ));
                }
            }
        }
        Ok(())
    }

    /// Every row, in every tab, from the top.
    pub fn rows(&self) -> Vec<&LayoutRow> {
        self.tree.rows()
    }

    /// The rows of each set's first tab, from the top.
    pub fn first_tabs(&self) -> Vec<LayoutRow> {
        self.tree.shown(&|_| 0).rows
    }

    /// The layout as the JSON view shows it: pretty-printed, two spaces to an
    /// indent, ending in a newline.
    pub fn to_json(&self) -> String {
        let mut json = serde_json::to_string_pretty(self).expect("a layout serializes");
        json.push('\n');
        json
    }

    /// Whether there is something to run: on some way through the tabs, a
    /// data source that is on, and under it, connected by the arrows, boxes
    /// on the next row, AI Classifiers or AI analysis.
    pub fn can_run(&self) -> bool {
        self.tree.paths().iter().any(|path| {
            matches!(
                path.as_slice(),
                [first, second, ..] if first.has_boxes() && second.has_boxes()
            )
        })
    }
}

/// The project's layout and the JSON views' text, which the 🔬 tab owns
/// with the rest of its setup. It reports each change to the layout,
/// however it was made.
pub struct TreeLayout {
    /// What the rows hold now.
    layout: Layout,
    /// The text every JSON view of the project shows.
    text: Entity<Buffer>,
    /// Why the text is not applied, while it isn't a layout.
    error: Option<SharedString>,
    /// The JSON views whose 🔬 pages are in a pane, by entity.
    open_views: HashSet<EntityId>,
    levels: Entity<Levels>,
    data_sources: Entity<DataSources>,
    ai_classifiers: Entity<Prompts>,
    analyses: Entity<Analyses>,
    _subscriptions: [Subscription; 5],
}

/// What a [`TreeLayout`] reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreeLayoutEvent {
    /// The layout changed: the rows, a row's name or kind, or the boxes.
    Changed,
}

impl EventEmitter<TreeLayoutEvent> for TreeLayout {}

impl TreeLayout {
    pub fn new(
        levels: Entity<Levels>,
        data_sources: Entity<DataSources>,
        ai_classifiers: Entity<Prompts>,
        analyses: Entity<Analyses>,
        cx: &mut Context<Self>,
    ) -> Self {
        let layout = read(
            levels.read(cx),
            data_sources.read(cx),
            ai_classifiers.read(cx),
            analyses.read(cx),
        );
        let text = cx.new(|cx| Buffer::new(&layout.to_json(), None, cx));
        let subscriptions = [
            cx.observe(&levels, |this, _, cx| this.refresh(cx)),
            cx.observe(&data_sources, |this, _, cx| this.refresh(cx)),
            cx.observe(&ai_classifiers, |this, _, cx| this.refresh(cx)),
            cx.observe(&analyses, |this, _, cx| this.refresh(cx)),
            // A view's edit, not the text written here.
            cx.subscribe(&text, |this, _, event: &BufferEvent, cx| {
                if let BufferEvent::Edited {
                    origin: Some(_), ..
                } = event
                {
                    this.take_text(cx)
                }
            }),
        ];
        Self {
            layout,
            text,
            error: None,
            open_views: HashSet::new(),
            levels,
            data_sources,
            ai_classifiers,
            analyses,
            _subscriptions: subscriptions,
        }
    }

    /// What the rows hold now.
    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    /// The text the JSON views show.
    pub fn text(&self) -> &Entity<Buffer> {
        &self.text
    }

    /// Why the text is not applied, while it isn't a layout.
    pub fn error(&self) -> Option<&SharedString> {
        self.error.as_ref()
    }

    /// Whether there is something to run: the layout can run, and the
    /// text is that layout, not JSON that doesn't apply.
    pub fn can_run(&self) -> bool {
        self.error.is_none() && self.layout.can_run()
    }

    /// Takes in a change to the rows, the data sources, the prompts or the
    /// analyses: if the layout changed, writes the text anew and reports
    /// it.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        let layout = read(
            self.levels.read(cx),
            self.data_sources.read(cx),
            self.ai_classifiers.read(cx),
            self.analyses.read(cx),
        );
        if layout != self.layout {
            self.layout = layout;
            self.write_text(cx);
            cx.emit(TreeLayoutEvent::Changed);
            cx.notify();
        }
    }

    /// Writes the layout into the text, which applies.
    fn write_text(&mut self, cx: &mut Context<Self>) {
        let json = self.layout.to_json();
        self.text.update(cx, |text, cx| text.set_text(&json, cx));
        self.error = None;
    }

    /// Takes in a view's edit to the text: applies the layout in it, if it
    /// is one, and otherwise says why not.
    fn take_text(&mut self, cx: &mut Context<Self>) {
        let text = self.text.read(cx).text().to_string();
        self.error = match Layout::parse(&text) {
            Ok(layout) => {
                let layout = self.resolve(layout, cx);
                if layout != self.layout {
                    // Set first: the rows' changes are then no change.
                    self.layout = layout;
                    self.apply(cx);
                    cx.emit(TreeLayoutEvent::Changed);
                }
                None
            }
            Err(error) => Some(error.into()),
        };
        cx.notify();
    }

    /// `layout` as the rows can hold it: each row's boxes those of the
    /// project's data sources or prompts that it lists, in their pages'
    /// order, and the analysis it names.
    fn resolve(&self, layout: Layout, cx: &App) -> Layout {
        let (sources, classifiers) = (self.data_sources.read(cx), self.ai_classifiers.read(cx));
        Layout {
            tree: layout.tree.map(&mut |row: &LayoutRow| {
                let listed: HashSet<&String> = row
                    .data_sources
                    .iter()
                    .chain(&row.prompts)
                    .flatten()
                    .collect();
                layout_row(
                    row.id,
                    row.name.clone(),
                    row.kind,
                    sources,
                    classifiers,
                    |_, key| listed.iter().any(|listed| listed.as_str() == key),
                    row.analysis.flatten(),
                )
            }),
        }
    }

    /// Gives the rows, their groups, the data sources, the prompts and the
    /// analyses the layout.
    fn apply(&self, cx: &mut App) {
        let tree = self
            .layout
            .tree
            .map(&mut |row: &LayoutRow| (row.id, SharedString::from(row.name.clone()), row.kind));
        self.levels
            .update(cx, |levels, cx| levels.set_tree(&tree, cx));
        for row in self.layout.rows() {
            let keys = || {
                row.data_sources
                    .iter()
                    .chain(&row.prompts)
                    .flatten()
                    .map(|key| SharedString::from(key.clone()))
                    .collect::<HashSet<_>>()
            };
            match row.kind {
                Some(LevelKind::DataSources) => self
                    .data_sources
                    .update(cx, |sources, cx| sources.set_enabled(row.id, keys(), cx)),
                Some(LevelKind::AiClassifiers) => self
                    .ai_classifiers
                    .update(cx, |prompts, cx| prompts.set_included(row.id, keys(), cx)),
                Some(LevelKind::AiAnalysis) => self.analyses.update(cx, |analyses, cx| {
                    analyses.set(row.id, row.analysis.flatten(), cx)
                }),
                None => {}
            }
        }
    }

    /// Takes in whether the JSON view `view` is on a 🔬 page in a pane.
    /// Once none is, the text is written anew from the layout.
    pub(crate) fn set_view_open(&mut self, view: EntityId, open: bool, cx: &mut Context<Self>) {
        let changed = if open {
            self.open_views.insert(view)
        } else {
            self.open_views.remove(&view)
        };
        if changed
            && self.open_views.is_empty()
            && *self.text.read(cx).text() != self.layout.to_json()
        {
            self.write_text(cx);
            cx.notify();
        }
    }
}

/// What `levels` hold, in their groups, with the data sources each data
/// sources row has on, the prompts each AI Classifier row includes and the
/// analysis each AI analysis row runs.
fn read(
    levels: &Levels,
    sources: &DataSources,
    classifiers: &Prompts,
    analyses: &Analyses,
) -> Layout {
    Layout {
        tree: levels.tree().map(&mut |level| {
            let row = level.id;
            layout_row(
                row,
                level.name.to_string(),
                level.kind,
                sources,
                classifiers,
                |kind, key| match kind {
                    LevelKind::DataSources => sources.is_enabled(row, key),
                    _ => classifiers.is_included(row, key),
                },
                analyses.analysis(row),
            )
        }),
    }
}

/// A row of a layout: its boxes those of its kind's data sources or
/// prompts that are `chosen`, in their pages' order, or on an AI analysis
/// row, `analysis`.
fn layout_row(
    id: usize,
    name: String,
    kind: Option<LevelKind>,
    sources: &DataSources,
    classifiers: &Prompts,
    chosen: impl Fn(LevelKind, &str) -> bool,
    analysis: Option<Analysis>,
) -> LayoutRow {
    let mut row = LayoutRow {
        id,
        name,
        kind,
        data_sources: None,
        prompts: None,
        analysis: None,
    };
    match kind {
        Some(LevelKind::DataSources) => {
            row.data_sources = Some(
                sources
                    .sources()
                    .iter()
                    .filter(|source| chosen(LevelKind::DataSources, &source.route))
                    .map(|source| source.route.to_string())
                    .collect(),
            )
        }
        Some(LevelKind::AiClassifiers) => {
            row.prompts = Some(
                classifiers
                    .in_page_order()
                    .filter(|prompt| chosen(LevelKind::AiClassifiers, &prompt.id))
                    .map(|prompt| prompt.id.to_string())
                    .collect(),
            )
        }
        Some(LevelKind::AiAnalysis) => row.analysis = Some(analysis),
        None => {}
    }
    row
}

/// A 🔬 page's layout as JSON, in a code editor, which the page shows in
/// its levels' place while its `{}` button is pressed.
pub struct JsonView {
    layout: Entity<TreeLayout>,
    state: Entity<EditorState>,
    /// The 🔬 page showing the view, which is open while the page is in a
    /// pane.
    page: EntityId,
    /// The workspace whose panes are watched for whether the page is in
    /// one.
    workspace: Option<WeakEntity<Workspace>>,
    _observe_workspace: Option<Subscription>,
    _subscriptions: [Subscription; 3],
}

impl JsonView {
    /// A view on `layout`'s text for the 🔬 page `page`, with its cursor at
    /// the start. The page is in one of `workspace`'s panes, if it is
    /// given; otherwise, the view is open once the page is added to one
    /// (see [`Self::added_to_workspace`]).
    pub fn new(
        layout: Entity<TreeLayout>,
        page: EntityId,
        workspace: Option<WeakEntity<Workspace>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let text = layout.read(cx).text().clone();
        let value = text.read(cx).text().to_string();
        let state = cx.new(|cx| {
            EditorState::new(window, cx)
                .language("json")
                .tab_size(TabSize {
                    tab_size: JSON_TAB_SIZE,
                    hard_tabs: false,
                })
                .soft_wrap(false)
                .line_number(true)
                .default_value(value)
        });
        let subscriptions = [
            // Typed here: to the text, which the layout takes in.
            cx.subscribe_in(&state, window, |this, state, event: &InputEvent, _, cx| {
                if let InputEvent::Change = event {
                    let (value, origin) = (state.read(cx).text().clone(), state.entity_id());
                    let text = this.layout.read(cx).text().clone();
                    text.update(cx, |text, cx| text.update_from_editor(&value, origin, cx));
                }
            }),
            // Written elsewhere: in another view, or from the layout.
            cx.subscribe_in(
                &text,
                window,
                |this, text, event: &BufferEvent, window, cx| {
                    if let BufferEvent::Edited { origin, edits } = event
                        && *origin != Some(this.state.entity_id())
                    {
                        let value = text.read(cx).text().clone();
                        this.state.update(cx, |state, cx| {
                            editor::apply_buffer_edits(state, &value, edits, window, cx)
                        });
                    }
                },
            ),
            // Whether the text applies.
            cx.observe(&layout, |_, _, cx| cx.notify()),
        ];
        let id = cx.entity_id();
        cx.on_release(move |this, cx| {
            this.layout
                .update(cx, |layout, cx| layout.set_view_open(id, false, cx))
        })
        .detach();
        let mut view = Self {
            layout,
            state,
            page,
            workspace: None,
            _observe_workspace: None,
            _subscriptions: subscriptions,
        };
        if let Some(workspace) = workspace {
            view.watch(workspace, cx);
        }
        view
    }

    /// A second view on the same text for the 🔬 page `page`, a split's
    /// clone, at the same selection and scroll position, as a split editor
    /// is.
    pub fn split(&self, page: EntityId, window: &mut Window, cx: &mut App) -> Entity<Self> {
        let (selection, scroll) = {
            let state = self.state.read(cx);
            (state.selected_range(), state.scroll_offset())
        };
        let layout = self.layout.clone();
        cx.new(|cx| {
            let view = Self::new(layout, page, None, window, cx);
            view.state.update(cx, |state, cx| {
                state.set_selected_range(selection, cx);
                state.set_scroll_offset(scroll, cx);
            });
            view
        })
    }

    /// The layout the view shows.
    pub fn layout(&self) -> &Entity<TreeLayout> {
        &self.layout
    }

    /// gpui-component's state for the view's editor: its text, cursor and
    /// scroll.
    pub fn state(&self) -> &Entity<EditorState> {
        &self.state
    }

    /// The text the view shows.
    pub fn text(&self, cx: &App) -> String {
        self.state.read(cx).text().to_string()
    }

    /// Takes in that the view's 🔬 page was added to one of `workspace`'s
    /// panes.
    pub fn added_to_workspace(&mut self, workspace: &Workspace, cx: &mut Context<Self>) {
        self.watch(workspace.weak_handle(), cx);
    }

    /// Watches `workspace`'s panes, which notify it as tabs come and go,
    /// for whether the page is still in one, which it is now: a tab moved
    /// to another pane stays open, and a closed one is kept to reopen.
    fn watch(&mut self, workspace: WeakEntity<Workspace>, cx: &mut Context<Self>) {
        if self.workspace.is_none() {
            self._observe_workspace = workspace
                .upgrade()
                .map(|entity| cx.observe(&entity, |this, _, cx| this.update_open(cx)));
            self.workspace = Some(workspace);
        }
        let id = cx.entity_id();
        self.layout
            .update(cx, |layout, cx| layout.set_view_open(id, true, cx));
    }

    /// Tells the layout whether the page is in one of the workspace's panes.
    fn update_open(&mut self, cx: &mut Context<Self>) {
        let (id, page) = (cx.entity_id(), self.page);
        let open = self
            .workspace
            .as_ref()
            .and_then(WeakEntity::upgrade)
            .is_some_and(|workspace| {
                workspace
                    .read(cx)
                    .panes()
                    .iter()
                    .any(|pane| pane.read(cx).items().any(|item| item.item_id() == page))
            });
        self.layout
            .update(cx, |layout, cx| layout.set_view_open(id, open, cx));
    }
}

impl Focusable for JsonView {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.state.read(cx).focus_handle(cx)
    }
}

impl Render for JsonView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme::colors(cx);
        let error = self.layout.read(cx).error().cloned();
        div()
            .id("tree-json")
            .debug_selector(|| "tree-json".into())
            .size_full()
            .flex()
            .flex_col()
            .bg(colors.editor_background)
            .child(
                editor::render_code_editor(&self.state, JSON_LABEL.into(), cx)
                    .flex_1()
                    .min_h_0(),
            )
            .when_some(error, |view, error| {
                let message = SharedString::from(format!("Not applied: {error}"));
                view.child(
                    div()
                        .id("tree-json-error")
                        .debug_selector(|| "tree-json-error".into())
                        .role(Role::Status)
                        .aria_label(message.clone())
                        .flex_none()
                        .px_3()
                        .py_1()
                        .border_t_1()
                        .border_color(colors.border)
                        .text_size(theme::TEXT_UI_SM_SIZE)
                        .text_color(colors.error)
                        .child(message),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::{Layout, LayoutRow};
    use crate::analyses::Analysis;
    use crate::groups::{Group, GroupSet, Item, Tree};
    use crate::tree::LevelKind;

    /// A row with `boxes` on it: on an AI analysis row, which runs no
    /// analysis, none.
    fn row(id: usize, kind: Option<LevelKind>, boxes: &[&str]) -> LayoutRow {
        let boxes = Some(boxes.iter().map(|key| key.to_string()).collect());
        LayoutRow {
            id,
            name: format!("{id} Retinol Uppsala"),
            kind,
            data_sources: (kind == Some(LevelKind::DataSources))
                .then(|| boxes.clone())
                .flatten(),
            prompts: (kind == Some(LevelKind::AiClassifiers))
                .then_some(boxes)
                .flatten(),
            analysis: (kind == Some(LevelKind::AiAnalysis)).then_some(None),
        }
    }

    fn rows() -> Vec<LayoutRow> {
        vec![
            row(
                1,
                Some(LevelKind::DataSources),
                &["/api/datasources/import/pubmed"],
            ),
            row(2, Some(LevelKind::AiClassifiers), &["a", "b"]),
            row(4, None, &[]),
            row(3, Some(LevelKind::AiAnalysis), &[]),
        ]
    }

    fn sample() -> Layout {
        Layout {
            tree: Tree::new(rows()),
        }
    }

    fn rows_of(layout: &Layout) -> Vec<&LayoutRow> {
        layout.rows()
    }

    /// [`sample`]'s rows, the AI Classifiers row and the new row under it in a
    /// set of two tabs, Group 2 holding them, and Group 3 a copy, rows 5 and
    /// 6.
    fn grouped() -> Layout {
        let rows = rows();
        let items = |rows: &[LayoutRow]| rows.iter().cloned().map(Item::Row).collect();
        let copies = [
            LayoutRow {
                id: 5,
                ..rows[1].clone()
            },
            LayoutRow {
                id: 6,
                ..rows[2].clone()
            },
        ];
        let set = GroupSet {
            groups: vec![
                Group::new(2, items(&rows[1..3])),
                Group::new(3, items(&copies)),
            ],
        };
        Layout {
            tree: Tree {
                top: GroupSet {
                    groups: vec![Group::new(
                        1,
                        vec![
                            Item::Row(rows[0].clone()),
                            Item::Set(set),
                            Item::Row(rows[3].clone()),
                        ],
                    )],
                },
            },
        }
    }

    /// The items of a JSON `"rows"` by their ids, a set's as its groups,
    /// "G<id>[…]", in braces: "1 {G2[2 4] G3[5 6]} 3".
    fn outline(items: &serde_json::Value) -> String {
        let items = items.as_array().expect("a list of rows");
        let outlined: Vec<String> = items
            .iter()
            .map(|item| match item.get("groups") {
                Some(groups) => format!("{{{}}}", tabs(groups)),
                None => item["id"].to_string(),
            })
            .collect();
        outlined.join(" ")
    }

    fn tabs(groups: &serde_json::Value) -> String {
        let groups = groups.as_array().expect("a list of groups");
        let outlined: Vec<String> = groups
            .iter()
            .map(|group| format!("G{}[{}]", group["id"], outline(&group["rows"])))
            .collect();
        outlined.join(" ")
    }

    #[test]
    fn a_set_of_groups_is_an_item_among_the_rows() {
        let layout = grouped();
        let json = layout.to_json();
        assert_eq!(Layout::parse(&json), Ok(layout.clone()));
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(outline(&value["rows"]), "1 {G2[2 4] G3[5 6]} 3");
        let keys = |value: &serde_json::Value| -> Vec<String> {
            value.as_object().unwrap().keys().cloned().collect()
        };
        assert_eq!(keys(&value), ["rows"]);
        assert_eq!(keys(&value["rows"][1]), ["groups"]);
        assert_eq!(keys(&value["rows"][1]["groups"][0]), ["id", "name", "rows"]);
        assert!(
            json.contains(
                "    {\n      \"groups\": [\n        {\n          \"id\": 2,\n          \
                 \"name\": \"Group 2\",\n          \"rows\": [\n"
            ),
            "{json}"
        );
        // Every tab's rows, and the rows of the first tabs.
        let ids: Vec<usize> = rows_of(&layout).iter().map(|row| row.id).collect();
        assert_eq!(ids, [1, 2, 4, 5, 6, 3]);
        let first: Vec<usize> = layout.first_tabs().iter().map(|row| row.id).collect();
        assert_eq!(first, [1, 2, 4, 3]);
    }

    #[test]
    fn the_top_level_is_the_default_group_or_its_set() {
        // As it starts, its rows, as before there were groups.
        let json = sample().to_json();
        assert!(!json.contains("groups"), "{json}");
        let layout =
            Layout::parse(r#"{ "rows": [{ "id": 1, "kind": "data_sources" }, { "id": 2 }] }"#)
                .unwrap();
        assert_eq!(layout.tree.top.groups.len(), 1);
        assert_eq!(layout.tree.top.groups[0].id, 1);
        assert_eq!(layout.tree.top.groups[0].name.as_ref(), "Group 1");
        // In a set of tabs, the set, Group 1 first, its id and name kept.
        let mut layout = sample();
        let copy = Group::new(2, rows().into_iter().map(Item::Row).collect());
        layout.tree.top.groups.push(copy);
        let json = layout.to_json();
        assert!(
            json.starts_with(
                "{\n  \"groups\": [\n    {\n      \"id\": 1,\n      \"name\": \"Group 1\",\n      \
                 \"rows\": ["
            ),
            "{json}"
        );
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(tabs(&value["groups"]), "G1[1 2 4 3] G2[1 2 4 3]");
        assert!(Layout::parse(&json).is_err_and(|error| error.contains("two rows have the id 1")));
        // Renamed, alone, likewise.
        let mut layout = sample();
        layout.tree.top.groups[0].name = "Everything".into();
        let json = layout.to_json();
        assert!(json.starts_with("{\n  \"groups\": ["), "{json}");
        assert_eq!(Layout::parse(&json), Ok(layout));
    }

    #[test]
    fn the_module_docs_example_is_a_layout_written_as_it_is() {
        let source = include_str!("tree_json.rs");
        let start = source.find("//! ```json\n").expect("an example") + "//! ```json\n".len();
        let end = start + source[start..].find("//! ```\n").expect("its end");
        let example: String = source[start..end]
            .lines()
            .map(|line| line.strip_prefix("//! ").unwrap_or("").to_string() + "\n")
            .collect();
        let layout = Layout::parse(&example).expect("a layout");
        assert_eq!(layout.to_json(), example);
        let names: Vec<_> = layout
            .tree
            .groups()
            .iter()
            .map(|group| group.name.to_string())
            .collect();
        assert_eq!(names, ["Group 1", "Screening", "Group 3"]);
        assert_eq!(layout.tree.paths().len(), 2);
    }

    #[test]
    fn the_welcome_example_is_a_layout_of_the_projects_boxes_that_runs() {
        let welcome = include_str!("../assets/demo/Welcome.md");
        let start = welcome.find("```json\n").expect("an example") + "```json\n".len();
        let example = &welcome[start..start + welcome[start..].find("```\n").expect("its end")];
        let layout = Layout::parse(example).expect("a layout");
        assert_eq!(layout.to_json(), example);
        assert!(layout.can_run());
        // Its boxes are the sample project's, which the rows keep.
        for row in layout.rows() {
            for route in row.data_sources.iter().flatten() {
                let sources = crate::data_sources::SAMPLE_IMPORT_ROUTES;
                assert!(sources.iter().any(|(_, sample)| sample == route), "{route}");
            }
            for id in row.prompts.iter().flatten() {
                let prompts = crate::ai_classifiers::SAMPLE_PROMPTS;
                assert!(prompts.contains(&format!(r#""id": "{id}""#)), "{id}");
            }
        }
    }

    #[test]
    fn sets_of_groups_that_dont_fit_the_schema_are_no_layout() {
        let first = r#"{ "id": 1, "kind": "data_sources" }"#;
        let tab = |id: usize, rows: &str| format!(r#"{{ "id": {id}, "rows": [{rows}] }}"#);
        let set = |tabs: &[String]| format!(r#"{{ "groups": [{}] }}"#, tabs.join(", "));
        let cases = [
            (
                format!(
                    r#"{{ "rows": [{first}, {}] }}"#,
                    set(&[tab(2, r#"{ "id": 2 }"#)])
                ),
                "group 2: a set of groups has two or more",
            ),
            (
                format!(
                    r#"{{ "rows": [{first}, {}] }}"#,
                    set(&[tab(2, r#"{ "id": 2 }"#), tab(3, "")])
                ),
                "group 3: holds no rows",
            ),
            (
                format!(
                    r#"{{ "rows": [{first}, {}] }}"#,
                    set(&[tab(2, r#"{ "id": 2 }"#), tab(2, r#"{ "id": 3 }"#)])
                ),
                "two groups have the id 2",
            ),
            (
                format!(
                    r#"{{ "rows": [{first}, {}] }}"#,
                    set(&[tab(1, r#"{ "id": 2 }"#), tab(3, r#"{ "id": 3 }"#)])
                ),
                "two groups have the id 1",
            ),
            (
                format!(
                    r#"{{ "rows": [{first}, {}] }}"#,
                    set(&[tab(4294967296, r#"{ "id": 2 }"#), tab(3, r#"{ "id": 3 }"#)])
                ),
                "group 4294967296: an id is at most 4294967295",
            ),
            // On every way through the tabs, a data sources row first,
            // alone, and a row after it.
            (
                format!(
                    r#"{{ "rows": [{}, {{ "id": 9 }}] }}"#,
                    set(&[tab(2, first), tab(3, r#"{ "id": 3 }"#)])
                ),
                "the first row is the data sources'",
            ),
            (
                format!(
                    r#"{{ "rows": [{first}, {}] }}"#,
                    set(&[
                        tab(2, r#"{ "id": 2 }"#),
                        tab(3, r#"{ "id": 3, "kind": "data_sources" }"#)
                    ])
                ),
                "row 3: only the first row holds data sources",
            ),
            (
                format!(
                    r#"{{ "rows": [{}] }}"#,
                    set(&[
                        tab(2, &format!(r#"{first}, {{ "id": 2 }}"#)),
                        tab(3, r#"{ "id": 3, "kind": "data_sources" }"#)
                    ])
                ),
                "a row must follow the data sources'",
            ),
            (
                format!(
                    r#"{{ "rows": [{first}, {}] }}"#,
                    set(&[tab(2, r#"{ "id": 2 }"#), tab(3, r#"{ "id": 2 }"#)])
                ),
                "two rows have the id 2",
            ),
            (
                format!(r#"{{ "rows": [{first}, {{ "groups": [{{ "id": 2 }}] }}] }}"#),
                "missing field `rows`",
            ),
            (
                format!(
                    r#"{{ "rows": [{first}, {{ "groups": [{{ "id": 2, "rows": [], "colour": 1 }}] }}] }}"#
                ),
                "unknown field `colour`",
            ),
            (
                format!(r#"{{ "rows": [{first}, {{ "id": 2 }}], "groups": [] }}"#),
                r#"the top level has "rows" or "groups", not both"#,
            ),
            (r#"{ "groups": [] }"#.into(), "there are no groups"),
            (
                format!(r#"{{ "groups": [{}, {}] }}"#, tab(1, first), tab(2, "")),
                "group 2: holds no rows",
            ),
        ];
        for (json, error) in cases {
            let parsed = Layout::parse(&json);
            assert!(
                parsed.as_ref().is_err_and(|got| got.contains(error)),
                "{json}: {parsed:?}, expected {error:?}"
            );
        }
        // A set whose tabs each start with a data sources row, at the top
        // or not, and a group and a row with the same id, are a layout.
        for json in [
            format!(
                r#"{{ "rows": [{}, {{ "id": 9 }}] }}"#,
                set(&[
                    tab(2, first),
                    tab(3, r#"{ "id": 3, "kind": "data_sources" }"#)
                ])
            ),
            format!(
                r#"{{ "groups": [{}, {}] }}"#,
                tab(1, &format!(r#"{first}, {{ "id": 2 }}"#)),
                tab(7, r#"{ "id": 3, "kind": "data_sources" }, { "id": 4 }"#)
            ),
        ] {
            assert!(Layout::parse(&json).is_ok(), "{json}");
        }
    }

    #[test]
    fn a_layout_round_trips_through_its_json() {
        let layout = sample();
        let json = layout.to_json();
        assert_eq!(Layout::parse(&json), Ok(layout));
        assert!(
            json.starts_with("{\n  \"rows\": [\n    {\n      \"id\": 1,\n      \"name\": "),
            "{json}"
        );
        assert!(json.ends_with("]\n}\n"), "{json}");
        for kind in [
            r#""kind": "data_sources""#,
            r#""kind": "ai_classifier""#,
            r#""kind": "ai_analysis""#,
            r#""kind": null"#,
        ] {
            assert!(json.contains(kind), "{kind} in {json}");
        }
        // A new row has no list, and an AI analysis row with no analysis a
        // null one.
        let new_row = &json[json.find(r#""id": 4"#).unwrap()..json.find(r#""id": 3"#).unwrap()];
        assert!(!new_row.contains("prompts"), "{new_row}");
        assert!(!new_row.contains("analysis\""), "{new_row}");
        assert!(
            json.ends_with("\"analysis\": null\n    }\n  ]\n}\n"),
            "{json}"
        );
    }

    #[test]
    fn an_ai_analysis_row_runs_its_analysis_or_none() {
        let first = r#"{ "id": 1, "kind": "data_sources", "data_sources": ["a"] }"#;
        let analysis = |row: &str| {
            let layout = Layout::parse(&format!(r#"{{ "rows": [{first}, {row}] }}"#)).unwrap();
            (layout.rows()[1].analysis, layout.can_run())
        };
        // Its analysis is a box, under the sources' boxes.
        assert_eq!(
            analysis(r#"{ "id": 2, "kind": "ai_analysis", "analysis": "ai_filter" }"#),
            (Some(Some(Analysis::AiFilter)), true)
        );
        // `null` is none, as a missing "analysis" is, and leaves no box.
        assert_eq!(
            analysis(r#"{ "id": 2, "kind": "ai_analysis", "analysis": null }"#),
            (Some(None), false)
        );
        assert_eq!(
            analysis(r#"{ "id": 2, "kind": "ai_analysis" }"#),
            (None, false)
        );
        let mut layout = sample();
        if let Item::Row(row) = &mut layout.tree.top.groups[0].items[3] {
            row.analysis = Some(Some(Analysis::AiFilter));
        }
        let json = layout.to_json();
        assert!(json.contains(r#""analysis": "ai_filter""#), "{json}");
        assert_eq!(Layout::parse(&json), Ok(layout));
    }

    #[test]
    fn a_missing_name_list_or_kind_is_empty() {
        let layout =
            Layout::parse(r#"{ "rows": [{ "id": 1, "kind": "data_sources" }, { "id": 2 }] }"#)
                .unwrap();
        let rows = rows_of(&layout);
        assert_eq!(rows[0].name, "");
        assert_eq!(rows[0].data_sources, None);
        assert_eq!(rows[1].kind, None);
    }

    #[test]
    fn json_that_doesnt_fit_the_schema_is_no_layout() {
        let first = r#"{ "id": 1, "kind": "data_sources" }"#;
        let cases = [
            (String::new(), "EOF while parsing"),
            (r#"{ "rows": [ "#.into(), "EOF while parsing"),
            (r#"{ "rows": [] }"#.into(), "there are no rows"),
            (
                r#"{ "rows": [{ "id": 1, "kind": "ai_classifier" }, { "id": 2 }] }"#.into(),
                "the first row is the data sources'",
            ),
            (
                format!(r#"{{ "rows": [{first}] }}"#),
                "a row must follow the data sources'",
            ),
            (
                format!(r#"{{ "rows": [{first}, {{ "id": 1 }}] }}"#),
                "two rows have the id 1",
            ),
            (
                format!(r#"{{ "rows": [{first}, {{ "id": 2, "kind": "data_sources" }}] }}"#),
                "row 2: only the first row holds data sources",
            ),
            (
                format!(r#"{{ "rows": [{first}, {{ "id": 2, "data_sources": [] }}] }}"#),
                r#"row 2: only the data sources' row has "data_sources""#,
            ),
            (
                r#"{ "rows": [{ "id": 1, "kind": "data_sources", "prompts": [] }, { "id": 2 }] }"#
                    .into(),
                r#"row 1: only AI Classifier rows have "prompts""#,
            ),
            (
                format!(
                    r#"{{ "rows": [{first}, {{ "id": 2, "kind": "ai_analysis", "prompts": [] }}] }}"#
                ),
                r#"row 2: only AI Classifier rows have "prompts""#,
            ),
            (
                format!(
                    r#"{{ "rows": [{first}, {{ "id": 2, "kind": "ai_classifier", "analysis": null }}] }}"#
                ),
                r#"row 2: only AI analysis rows have "analysis""#,
            ),
            (
                format!(
                    r#"{{ "rows": [{first}, {{ "id": 2, "kind": "ai_analysis", "analysis": "summary" }}] }}"#
                ),
                "unknown variant `summary`",
            ),
            (
                format!(r#"{{ "rows": [{first}, {{ "id": 2, "kind": "ai_classifiers" }}] }}"#),
                "unknown variant `ai_classifiers`",
            ),
            (
                format!(r#"{{ "rows": [{first}, {{ "id": 2, "colour": "red" }}] }}"#),
                "unknown field `colour`",
            ),
            (
                format!(r#"{{ "rows": [{first}, {{ "id": -2 }}] }}"#),
                "invalid value",
            ),
            (
                format!(r#"{{ "rows": [{first}, {{ "id": 4294967296 }}] }}"#),
                "row 4294967296: an id is at most 4294967295",
            ),
            (
                format!(r#"{{ "rows": [{first}, {{ "id": 2 }}], "edges": [] }}"#),
                "unknown field `edges`",
            ),
        ];
        for (json, error) in cases {
            let parsed = Layout::parse(&json);
            assert!(
                parsed.as_ref().is_err_and(|got| got.contains(error)),
                "{json}: {parsed:?}, expected {error:?}"
            );
        }
    }

    #[test]
    fn a_layout_runs_with_boxes_on_its_first_two_rows_on_some_way() {
        let layout = sample();
        assert!(layout.can_run());
        let mut rows = rows();
        rows.swap(1, 2);
        let mut layout = Layout {
            tree: Tree::new(rows.clone()),
        };
        assert!(!layout.can_run(), "a row without boxes under the sources");
        // A tab with the AI Classifiers row under the sources runs.
        let tab = Group::new(
            2,
            vec![Item::Row(LayoutRow {
                id: 9,
                ..rows[2].clone()
            })],
        );
        let lone = Group::new(3, vec![Item::Row(rows.remove(1))]);
        let group = &mut layout.tree.top.groups[0];
        group.items[1] = Item::Set(GroupSet {
            groups: vec![lone, tab],
        });
        assert!(layout.can_run(), "{}", layout.to_json());
        let mut layout = sample();
        if let Item::Row(sources) = &mut layout.tree.top.groups[0].items[0] {
            sources.data_sources = Some(Vec::new());
        }
        assert!(!layout.can_run(), "no source on");
    }
}
