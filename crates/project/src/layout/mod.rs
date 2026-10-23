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
//!       "analysis": "ai_filter",
//!       "keep": [
//!         {
//!           "row": 2,
//!           "prompt": "4530d7df-19f1-42ad-8d60-7d2e6498c29a",
//!           "answers": [
//!             "yes",
//!             "maybe"
//!           ]
//!         }
//!       ]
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
//! the app doesn't know, such as a prompt whose file is gone or not there
//! yet, stays in the layout, after the others, though no box shows it, so
//! the project file keeps it.
//!
//! A row running the AI filter lists in `"keep"` what it keeps of each AI
//! Classifier it has set (see [`crate::analyses::AnalysisSettingsPage`]):
//! the AI Classifier's row and prompt by their ids, and the answers picked
//! in `"answers"`; for answers that are any text, one of the text they
//! include in `"includes"`, a regex that matches them in `"regex"` or what
//! an LLM judges them against in `"judge"`; or for whole numbers in a
//! range, the numbers kept in `"from"` and `"to"`. A missing `"keep"` keeps
//! every answer, and so does an AI Classifier left out of it. The layout
//! holds only the AI Classifiers the rows have, those of the rows from the
//! top, of their answers only those the prompt offers to pick, in its
//! order, the text ways only for any text, and a range only for a range,
//! within it and narrower; the text keeps the rest. For a prompt the
//! library doesn't have, it holds what is set, as it is.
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
//! level is that set instead, its `"groups"`, Group 1 first. A row added
//! under that set's tabs, outside them, puts the set and the row in a new
//! group, which is then the top level's only one. JSON without sets of
//! groups, as it was before there were any, has the default group alone.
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
//! written anew from the layout. There is nothing to save: in a project
//! window, the layout is the project file's, which each change writes
//! again (see [`crate::file`]).

mod json_view;
mod tree_layout;

use std::collections::HashSet;

use editor::{self, Buffer, BufferEvent};
use gpui_kit::component::input::{EditorState, InputEvent, TabSize};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use ui::theme;
use workspace::Workspace;

use crate::{
    ai_classifiers::Prompts,
    analyses::{Analyses, Analysis},
    data_sources::DataSources,
    groups::{DEFAULT_GROUP_ID, Group, GroupSet, Item, MAX_GROUP_ID, Tree, TreeRow, group_name},
    level::{LevelKind, Levels},
};

pub use json_view::JsonView;
pub(crate) use tree_layout::fresh;
pub use tree_layout::{TreeLayout, TreeLayoutEvent};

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
    /// On a row running the AI filter, the answers it keeps of each AI
    /// Classifier it has any picked for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep: Option<Vec<Kept>>,
}

/// What an AI filter keeps of an AI Classifier: its row's id, its prompt's
/// id, and the answers picked, the text way it keeps them by or the
/// numbers kept.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Kept {
    pub row: usize,
    pub prompt: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub answers: Vec<String>,
    /// For answers that are any text, a text they include, keeping those
    /// that do.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub includes: Option<String>,
    /// For answers that are any text, a regex, keeping those it matches.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub regex: Option<String>,
    /// For answers that are any text, the criteria an LLM judges them
    /// against, keeping those that meet them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub judge: Option<String>,
    /// For answers that are whole numbers in a range, the lowest kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<i64>,
    /// For answers that are whole numbers in a range, the highest kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<i64>,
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

    /// Whether it is an AI analysis row running the AI filter.
    pub fn runs_ai_filter(&self) -> bool {
        self.kind == Some(LevelKind::AiAnalysis) && self.analysis == Some(Some(Analysis::AiFilter))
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
            if row.keep.is_some() && !row.runs_ai_filter() {
                return Err(format!(
                    r#"row {id}: only rows running the AI filter have "keep""#
                ));
            }
            for kept in row.keep.iter().flatten() {
                let ways = [&kept.includes, &kept.regex, &kept.judge];
                if ways.iter().filter(|way| way.is_some()).count() > 1 {
                    return Err(format!(
                        r#"row {id}: keeps prompt {} by one of "includes", "regex" and "judge""#,
                        kept.prompt
                    ));
                }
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

#[cfg(test)]
mod tests;
