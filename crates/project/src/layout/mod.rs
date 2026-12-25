//! The 🔬 tab's layout as TOML, which the `{}` button in the 🔬 page's top
//! right corner shows in the page's place, under the strip of buttons, and
//! a project file holds (see [`crate::file`]): the project's name, which
//! its file is named for, then the rows from the top, each
//! with its id, name and kind, and its boxes, the data sources switched on
//! on a data sources row, the prompts an AI Classifier row includes and the
//! analysis an Analysis or transformation row runs; and the sets of branches the rows
//! fork into, each where it is, its branches' own rows in it.
//!
//! ```toml
//! name = "Vitamins and outcomes"
//!
//! [[rows]]
//! id = 1
//! name = "1 Ascorbic Karolinska"
//! kind = "data_sources"
//! data_sources = ["/api/datasources/import/pubmed"]
//!
//! [[rows.date_ranges]]
//! route = "/api/datasources/import/pubmed"
//! from = "2020-01-01"
//!
//! [[rows]]
//!
//! [[rows.branches]]
//! id = 2
//! name = "Screening"
//!
//! [[rows.branches.rows]]
//! id = 2
//! name = "2 Retinol Uppsala"
//! kind = "ai_classifier"
//! prompts = ["4530d7df-19f1-42ad-8d60-7d2e6498c29a"]
//!
//! [[rows.branches.rows]]
//! id = 5
//! name = "5 Niacin Oxford"
//! kind = "ai_analysis"
//! analysis = "ai_filter"
//!
//! [[rows.branches.rows.keep]]
//! row = 2
//! prompt = "4530d7df-19f1-42ad-8d60-7d2e6498c29a"
//! answers = [
//!     "yes",
//!     "maybe",
//! ]
//!
//! [[rows.branches]]
//! id = 3
//! name = "Branch 3"
//!
//! [[rows.branches.rows]]
//! id = 4
//! name = "4 Thiamine Sorbonne"
//! ```
//!
//! The text is as `toml` writes it: `name` first, any text but a blank one,
//! left out for the untitled project, which has none, and in a file from
//! before projects had names; then each row a `[[rows]]` table, in order,
//! its fields first, then its tables; a list of two or more items on a line
//! each, indented four spaces. A row's `kind` is `"data_sources"`,
//! `"ai_classifier"`, `"human_classifier"` or `"ai_analysis"`, or left out
//! for a new row, which offers each. A data sources row lists the routes of its sources that
//! are on in `data_sources`, an AI Classifier row the ids of the prompts it
//! includes in `prompts`, and an Analysis or transformation row the analysis it runs in
//! `analysis`, `"ai_filter"`, `"deduplicate"` or `"count_records"`, left
//! out while it runs none; no other row has
//! any of them. TOML has no null: whatever is none is left out. Each id is
//! its row's own, up to [`MAX_ROW_ID`]. A row whose id is new is a new row,
//! and a row left out is removed. A missing `name` is empty, a missing list
//! empty, a missing `analysis` none, and a missing `kind` none. The lists
//! are sets: the boxes keep their pages' order, whatever the text's, and a
//! route or id the app doesn't know, such as a prompt whose file is gone
//! or not there yet, stays in the layout, after the others, though no box
//! shows it, so the project file keeps it.
//!
//! The data sources row gives the date range of each source on that has
//! one set (see [`crate::data_sources::DateRange`]) in a `[[rows.date_ranges]]`
//! table: the source's `route`, the first date it imports, `from`, and the
//! last, `to`, left out while it imports up to today, each as
//! `"YYYY-MM-DD"`. A source on without one covers its own, such as
//! "2026-01-01 to today". It is the project's only date range. Only the
//! data sources row has `date_ranges`, and only for the routes in its
//! `data_sources`, each once, `from` on or before `to`.
//!
//! A row running the Filter lists in `[[rows.keep]]` tables what it
//! keeps of each AI Classifier it has set (see
//! [`crate::analyses::AnalysisSettingsPage`]): the AI Classifier's `row`
//! and `prompt` by their ids, and the answers picked in `answers`; for
//! answers that are any text, one of the text they include in `includes`,
//! a regex that matches them in `regex` or what an LLM judges them against
//! in `judge`; or for whole numbers in a range, the numbers kept in `from`
//! and `to`. A missing `keep` keeps every answer, and so does an AI
//! Classifier left out of it. The layout holds only the AI Classifiers the
//! rows have, those of the rows from the top, of their answers only those
//! the prompt offers to pick, in its order, the text ways only for any
//! text, and a range only for a range, within it and narrower; the text
//! keeps the rest. For a prompt the library doesn't have, it holds what is
//! set, as it is.
//!
//! A row running Deduplicate says how it finds duplicates in `match_by`
//! (see [`crate::analyses::MatchBy`]): `"content"`, by their titles and
//! abstracts, or `"llm"`, by an LLM agent's judgment; left out for the
//! default, `"identifiers"`, as forska.ai's Covidence import finds them.
//! Only rows running Deduplicate have it.
//!
//! An AI Classifier row may name the `model` that judges with its prompts,
//! such as "Claude Opus 5.5 (effort: high)"; while it names none, the model
//! Project Settings picks does. A human classification row
//! (`"human_classifier"`) holds its box in a `[rows.human]` table (see
//! [`crate::human_classifiers::HumanBox`]): its `kind`, `"screening"` or
//! `"conflict_resolution"`, and for a human screening how many `reviewers`
//! decided, or for a conflict resolution the ids of the rows it `settles`
//! and who it was `resolved_by` (`"third_reviewer"`, `"reviewers_together"`
//! or `"senior_reviewer"`), and the `file` its decisions were imported
//! from. A row has `model` only if it is an AI Classifier row, and `human`
//! only if it is a human classification row.
//!
//! A row running Compare lists the ids of the projects it compares with in
//! `compare_with` (see [`crate::analyses::compare`]): the catalogue's in
//! its order, then those imported, then ids the app doesn't know, which
//! stay. The projects imported on its settings page are its
//! `[[rows.imported_projects]]` tables, each with its `id`, `name`, `kind`
//! (`"ai"`, `"human"` or `"conflict_resolution"`) and the `file` it came
//! from. Either is left out while empty, and only rows running Compare have
//! them.
//!
//! A set of branches (see [`crate::branches`]) is an item among the rows, in
//! its place, which has `branches` and nothing else: its tabs, two or
//! more, `[[rows.branches]]` tables, each with its id, name and `rows`,
//! which hold its rows and the sets in them, and aren't empty. A set is the
//! last item of its `rows`: branches never merge. Every way through the
//! tabs, from the top, starts with a data sources row, has no other, and
//! has a row after it. Each branch's id is its own among the branches, up
//! to [`MAX_BRANCH_ID`]; rows have ids of their own, so a row and a branch
//! may share one. A branch whose id is new is a new branch, and a branch
//! left out is removed. The top level is the default branch, "Branch 1",
//! as its `rows`. Once it is in a set of tabs, or named otherwise, the top
//! level is that set instead, its `[[branches]]`, Branch 1 first. A layout
//! without sets of branches has the default branch alone.
//!
//! Files from before branches call them `groups`, which reads as
//! `branches`, and a branch named "Group <its id>", as new groups were, is
//! "Branch <its id>". In them, and in TOML typed in, items may follow a
//! set; they are not refused but pushed into every tab of the set, those
//! of the first tab the items themselves and those of the others copies,
//! and so on into the sets in the tabs (see [`Layout::parse`]). Each way
//! through the tabs then holds the rows it held, but rows of its own.
//!
//! The rows, the data sources, the prompts and the analyses are the
//! layout's source of truth. A change on the 🔬 page, or on a level's or a row's page, writes
//! the text anew, as one edit of the part that changed, so each view's
//! cursor stays on the same text. Every 🔬 page of the project that shows
//! the TOML shows the one text, as a split editor shows one buffer. An edit
//! that leaves a layout in the text applies at once, to every 🔬 page and
//! level page, and the text stays as typed. One that doesn't, TOML that
//! doesn't parse or doesn't fit the schema, applies nothing, and the view
//! says why under the text, a mistake in the TOML at its line and column;
//! until the text is a layout again, there is nothing to run. Once no 🔬
//! page in a pane shows the TOML, the text is written anew from the layout.
//! There is nothing to save: in a project window, the layout is the project
//! file's, which each change writes again (see [`crate::file`]). Project
//! files from before they were TOML hold the layout as JSON
//! ([`Layout::parse_json`]), and are converted once.

mod normalize;
mod toml_view;
mod tree_layout;

use std::collections::HashSet;

use chrono::NaiveDate;

use editor::{self, Buffer, BufferEvent};
use gpui_kit::component::input::{EditorState, InputEvent, Rope, TabSize};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use ui::theme;
use workspace::Workspace;

use crate::{
    ai_classifiers::Prompts,
    analyses::{
        Analyses, Analysis, Keep, MatchBy,
        compare::{ImportedProject, LEGACY_IDS},
    },
    branches::{
        Branch, BranchSet, DEFAULT_BRANCH_ID, Item, MAX_BRANCH_ID, Tree, TreeRow, branch_name,
    },
    data_sources::{DATE_FORMAT, DataSources, DateRange},
    file::toml_error,
    human_classifiers::{HumanBox, HumanClassifiers},
    level::{LevelKind, Levels},
};

pub use toml_view::TomlView;
pub(crate) use tree_layout::fresh;
pub use tree_layout::{TreeLayout, TreeLayoutEvent};

/// What screen readers call the TOML's editor.
pub const TOML_LABEL: &str = "Tree TOML";
/// The text's indent: four spaces, as `toml` indents a list's items.
pub const TOML_TAB_SIZE: usize = 4;
/// The highest row id, so that the rows inserted after it are numbered on
/// without running out of numbers.
pub const MAX_ROW_ID: usize = u32::MAX as usize;

/// The tree's layout: the project's name, and its rows, in their branches.
/// Its TOML nests the sets of branches in the rows (see [`ItemToml`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layout {
    /// What the user calls the project, which its file is named for (see
    /// [`crate::file`]): none for the untitled project, and in a file from
    /// before projects had names.
    pub name: Option<String>,
    pub tree: Tree<LayoutRow>,
}

impl Default for Layout {
    /// The default branch, with no rows, and no name.
    fn default() -> Self {
        Self {
            name: None,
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

/// The TOML's top level: the project's `name`, then the default branch's
/// `rows`, or once it is in a set of tabs or named otherwise, that set's
/// `branches`, which files from before branches call `groups`.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct TopToml {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rows: Option<Vec<ItemToml>>,
    #[serde(default, alias = "groups", skip_serializing_if = "Option::is_none")]
    branches: Option<Vec<BranchToml>>,
}

/// A set of branches, as an item of the `rows` it is in: its `branches`.
#[derive(Serialize)]
struct SetToml {
    branches: Vec<BranchToml>,
}

/// A branch of a set, a tab: its id and name, then its `rows`.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct BranchToml {
    id: usize,
    #[serde(default)]
    name: String,
    rows: Vec<ItemToml>,
}

/// An item of a branch's `rows`: a row, or a set of branches, which has
/// `branches`.
// Read and written once each, as the TOML is, a row isn't worth a box.
#[allow(clippy::large_enum_variant)]
#[derive(Serialize)]
#[serde(untagged)]
enum ItemToml {
    Row(LayoutRow),
    Set(SetToml),
}

/// What an item of a branch's `rows` may have: a row's fields, or a set's
/// `branches`, which files from before branches call `groups`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ItemFields {
    id: Option<usize>,
    name: Option<String>,
    kind: Option<LevelKind>,
    data_sources: Option<Vec<String>>,
    date_ranges: Option<Vec<SourceDates>>,
    prompts: Option<Vec<String>>,
    model: Option<String>,
    analysis: Option<Analysis>,
    match_by: Option<MatchBy>,
    compare_with: Option<Vec<String>>,
    keep: Option<Vec<Kept>>,
    imported_projects: Option<Vec<ImportedProject>>,
    human: Option<HumanBox>,
    #[serde(alias = "groups")]
    branches: Option<Vec<BranchToml>>,
}

impl<'de> Deserialize<'de> for ItemToml {
    /// A set if it has `branches`, and nothing else, else a row. Read as
    /// the map it is, so that `toml` tells a mistake at its line and column.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_map(ItemVisitor)
    }
}

struct ItemVisitor;

impl<'de> de::Visitor<'de> for ItemVisitor {
    type Value = ItemToml;

    fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        formatter.write_str("a row or a set of branches")
    }

    fn visit_map<A: de::MapAccess<'de>>(self, map: A) -> Result<ItemToml, A::Error> {
        let fields = ItemFields::deserialize(de::value::MapAccessDeserializer::new(map))?;
        if let Some(branches) = fields.branches {
            let row_fields = [
                ("id", fields.id.is_some()),
                ("name", fields.name.is_some()),
                ("kind", fields.kind.is_some()),
                ("data_sources", fields.data_sources.is_some()),
                ("date_ranges", fields.date_ranges.is_some()),
                ("prompts", fields.prompts.is_some()),
                ("model", fields.model.is_some()),
                ("analysis", fields.analysis.is_some()),
                ("match_by", fields.match_by.is_some()),
                ("compare_with", fields.compare_with.is_some()),
                ("keep", fields.keep.is_some()),
                ("imported_projects", fields.imported_projects.is_some()),
                ("human", fields.human.is_some()),
            ];
            return match row_fields.into_iter().find(|(_, set)| *set) {
                Some((field, _)) => Err(de::Error::unknown_field(field, &["branches"])),
                None => Ok(ItemToml::Set(SetToml { branches })),
            };
        }
        Ok(ItemToml::Row(LayoutRow {
            id: fields.id.ok_or_else(|| de::Error::missing_field("id"))?,
            name: fields.name.unwrap_or_default(),
            kind: fields.kind,
            data_sources: fields.data_sources,
            date_ranges: fields.date_ranges,
            prompts: fields.prompts,
            model: fields.model,
            analysis: fields.analysis,
            match_by: fields.match_by,
            compare_with: fields.compare_with,
            keep: fields.keep,
            imported_projects: fields.imported_projects,
            human: fields.human,
        }))
    }
}

fn items_toml(items: &[Item<LayoutRow>]) -> Vec<ItemToml> {
    items
        .iter()
        .map(|item| match item {
            Item::Row(row) => ItemToml::Row(row.clone()),
            Item::Set(set) => ItemToml::Set(SetToml {
                branches: branches_toml(set),
            }),
        })
        .collect()
}

fn branches_toml(set: &BranchSet<LayoutRow>) -> Vec<BranchToml> {
    set.branches
        .iter()
        .map(|branch| BranchToml {
            id: branch.id,
            name: branch.name.to_string(),
            rows: items_toml(&branch.items),
        })
        .collect()
}

fn items_of(rows: Vec<ItemToml>) -> Vec<Item<LayoutRow>> {
    rows.into_iter()
        .map(|item| match item {
            ItemToml::Row(row) => Item::Row(row),
            ItemToml::Set(set) => Item::Set(set_of(set.branches)),
        })
        .collect()
}

/// The set of `branches`, each named as it is, but one named as new groups
/// were, "Group <its id>", which is "Branch <its id>".
fn set_of(branches: Vec<BranchToml>) -> BranchSet<LayoutRow> {
    BranchSet {
        branches: branches
            .into_iter()
            .map(|branch| Branch {
                id: branch.id,
                name: if branch.name == format!("Group {}", branch.id) {
                    branch_name(branch.id)
                } else {
                    branch.name.into()
                },
                items: items_of(branch.rows),
            })
            .collect(),
    }
}

impl Serialize for Layout {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let top = &self.tree.top;
        let alone = match top.branches.as_slice() {
            [branch] if branch.id == DEFAULT_BRANCH_ID && branch.name == branch_name(branch.id) => {
                Some(branch)
            }
            _ => None,
        };
        let toml = match alone {
            Some(branch) => TopToml {
                name: self.name.clone(),
                rows: Some(items_toml(&branch.items)),
                branches: None,
            },
            None => TopToml {
                name: self.name.clone(),
                rows: None,
                branches: Some(branches_toml(top)),
            },
        };
        toml.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Layout {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let top = TopToml::deserialize(deserializer)?;
        let top_name = top.name;
        let top = match (top.rows, top.branches) {
            (Some(rows), None) => BranchSet {
                branches: vec![Branch::new(DEFAULT_BRANCH_ID, items_of(rows))],
            },
            (None, Some(branches)) => set_of(branches),
            (Some(_), Some(_)) => {
                return Err(de::Error::custom(
                    "the top level has `rows` or `branches`, not both",
                ));
            }
            (None, None) => return Err(de::Error::missing_field("rows")),
        };
        Ok(Self {
            name: top_name,
            tree: Tree { top },
        })
    }
}

/// A row of the layout, and the boxes on it, read as an item of the rows
/// (see [`ItemFields`]).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LayoutRow {
    pub id: usize,
    pub name: String,
    /// None for a new row, which offers each kind.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<LevelKind>,
    /// On the data sources' row, the routes of the sources that are on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data_sources: Option<Vec<String>>,
    /// On the data sources' row, the date ranges set of the sources on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date_ranges: Option<Vec<SourceDates>>,
    /// On an AI Classifier row, the ids of the prompts it includes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prompts: Option<Vec<String>>,
    /// On an AI Classifier row, the model that judges with its prompts, if
    /// not the one Project Settings picks.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// On an Analysis or transformation row, the analysis it runs; none while it runs
    /// none, and on every other row.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub analysis: Option<Analysis>,
    /// On a row running Deduplicate, how it finds duplicates, while not the
    /// default.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub match_by: Option<MatchBy>,
    /// On a row running Compare, the ids of the projects it compares with.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compare_with: Option<Vec<String>>,
    /// On a row running the Filter, the answers it keeps of each AI
    /// Classifier it has any picked for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keep: Option<Vec<Kept>>,
    /// On a row running Compare, the projects imported on its settings
    /// page.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub imported_projects: Option<Vec<ImportedProject>>,
    /// On a human classification row, its box.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub human: Option<HumanBox>,
}

/// The date range of a data source on the data sources row: its route,
/// the first date it imports and the last, none while it imports up to
/// today, as `"YYYY-MM-DD"`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceDates {
    pub route: String,
    pub from: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
}

impl SourceDates {
    /// The dates as a range, or why they aren't one.
    pub fn range(&self) -> Result<DateRange, String> {
        let date = |text: &str| {
            NaiveDate::parse_from_str(text, DATE_FORMAT)
                .ok()
                .filter(|date| date.format(DATE_FORMAT).to_string() == text)
                .ok_or_else(|| format!("\"{text}\" is not a date as YYYY-MM-DD"))
        };
        let from = date(&self.from)?;
        let to = self.to.as_deref().map(date).transpose()?;
        if to.is_some_and(|to| to < from) {
            return Err(format!("{}: `from` is after `to`", self.route));
        }
        Ok(DateRange { from, to })
    }

    /// The dates of `range`, for the source `route`.
    pub fn of(route: &str, range: DateRange) -> Self {
        Self {
            route: route.to_string(),
            from: range.from.format(DATE_FORMAT).to_string(),
            to: range.to.map(|to| to.format(DATE_FORMAT).to_string()),
        }
    }
}

/// What a Filter keeps of an AI Classifier: its row's id, its prompt's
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

impl Kept {
    /// What it says to keep: its answers, its text way and its range, a
    /// missing end of which is open.
    pub fn keep(&self) -> Keep {
        tree_layout::keep_of(self)
    }
}

impl LayoutRow {
    /// Whether the row has boxes.
    fn has_boxes(&self) -> bool {
        self.data_sources
            .iter()
            .chain(&self.prompts)
            .any(|boxes| !boxes.is_empty())
            || self.analysis.is_some()
            || self.human.is_some()
    }

    /// Whether it is an Analysis or transformation row running the Filter.
    pub fn runs_ai_filter(&self) -> bool {
        self.kind == Some(LevelKind::AiAnalysis) && self.analysis == Some(Analysis::AiFilter)
    }

    /// Whether it is an Analysis or transformation row running Deduplicate.
    pub fn runs_deduplicate(&self) -> bool {
        self.kind == Some(LevelKind::AiAnalysis) && self.analysis == Some(Analysis::Deduplicate)
    }

    /// Whether it is an Analysis or transformation row running Compare.
    pub fn runs_compare(&self) -> bool {
        self.kind == Some(LevelKind::AiAnalysis) && self.analysis == Some(Analysis::Compare)
    }
}

impl Layout {
    /// The layout in `text`, or why there is none: the TOML doesn't parse,
    /// or doesn't fit the schema. A mistake in the TOML is told at its line
    /// and column. Items after a set go into its tabs (see
    /// [`Layout::normalized`]).
    pub fn parse(text: &str) -> Result<Self, String> {
        let layout: Self = toml::from_str(text).map_err(|error| toml_error(text, &error))?;
        layout.check()?;
        layout.normalized()
    }

    /// The layout in the JSON of a project file from before they were
    /// TOML, in which `null` is none, as a missing field is; or why there
    /// is none, as [`Self::parse`] says it.
    pub fn parse_json(text: &str) -> Result<Self, String> {
        let mut json: serde_json::Value =
            serde_json::from_str(text).map_err(|error| error.to_string())?;
        drop_nulls(&mut json);
        let layout = Self::deserialize(json).map_err(|error| error.to_string())?;
        layout.check()?;
        layout.normalized()
    }

    /// What the schema asks beyond the types: a name that isn't blank, of
    /// the branches what [`Self::check_branches`] asks, on every way through the tabs a data
    /// sources row first and alone and another row under it, the ids each a
    /// row's own and at most [`MAX_ROW_ID`], and each list on a row of its
    /// kind.
    fn check(&self) -> Result<(), String> {
        if self
            .name
            .as_deref()
            .is_some_and(|name| name.trim().is_empty())
        {
            return Err("the project's `name` is empty".into());
        }
        self.check_branches()?;
        for path in self.tree.paths() {
            match path.first() {
                None => return Err("there are no rows".into()),
                Some(first) if !first.is_data_sources() => {
                    return Err(
                        r#"the first row is the data sources' (kind = "data_sources")"#.into(),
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
                    "row {id}: only the data sources' row has `data_sources`"
                ));
            }
            if row.date_ranges.is_some() && !row.is_data_sources() {
                return Err(format!(
                    "row {id}: only the data sources' row has `date_ranges`"
                ));
            }
            let mut dated = HashSet::new();
            for dates in row.date_ranges.iter().flatten() {
                let on = row
                    .data_sources
                    .iter()
                    .flatten()
                    .any(|route| *route == dates.route);
                if !on || !dated.insert(&dates.route) {
                    return Err(format!(
                        "row {id}: `date_ranges` has each route in `data_sources` once, not \"{}\"",
                        dates.route
                    ));
                }
                dates
                    .range()
                    .map_err(|error| format!("row {id}: {error}"))?;
            }
            if row.prompts.is_some() && row.kind != Some(LevelKind::AiClassifiers) {
                return Err(format!("row {id}: only AI Classifier rows have `prompts`"));
            }
            if row.model.is_some() && row.kind != Some(LevelKind::AiClassifiers) {
                return Err(format!("row {id}: only AI Classifier rows have `model`"));
            }
            if let Some(human) = &row.human {
                if row.kind != Some(LevelKind::HumanClassifiers) {
                    return Err(format!(
                        "row {id}: only human classification rows have `human`"
                    ));
                }
                human
                    .check()
                    .map_err(|error| format!("row {id}: {error}"))?;
            }
            if row.analysis.is_some() && row.kind != Some(LevelKind::AiAnalysis) {
                return Err(format!(
                    "row {id}: only Analysis or transformation rows have `analysis`"
                ));
            }
            if row.match_by.is_some() && !row.runs_deduplicate() {
                return Err(format!(
                    "row {id}: only rows running Deduplicate have `match_by`"
                ));
            }
            if row.keep.is_some() && !row.runs_ai_filter() {
                return Err(format!(
                    "row {id}: only rows running the Filter have `keep`"
                ));
            }
            if (row.compare_with.is_some() || row.imported_projects.is_some())
                && !row.runs_compare()
            {
                return Err(format!(
                    "row {id}: only rows running Compare have `compare_with` and \
                     `imported_projects`"
                ));
            }
            let mut imported = HashSet::new();
            for project in row.imported_projects.iter().flatten() {
                let known = LEGACY_IDS.iter().any(|(known, _)| *known == project.id);
                if project.id.trim().is_empty() || known || !imported.insert(&project.id) {
                    return Err(format!(
                        "row {id}: an imported project's id is its own, not \"{}\"",
                        project.id
                    ));
                }
            }
            for kept in row.keep.iter().flatten() {
                let ways = [&kept.includes, &kept.regex, &kept.judge];
                if ways.iter().filter(|way| way.is_some()).count() > 1 {
                    return Err(format!(
                        "row {id}: keeps prompt {} by one of `includes`, `regex` and `judge`",
                        kept.prompt
                    ));
                }
            }
        }
        Ok(())
    }

    /// What the schema asks of the branches: at least one at the top, two or
    /// more in every other set, rows in every branch, and the ids each a
    /// branch's own and at most [`MAX_BRANCH_ID`].
    fn check_branches(&self) -> Result<(), String> {
        let top = &self.tree.top.branches;
        if top.is_empty() {
            return Err("there are no branches".into());
        }
        let mut ids = HashSet::new();
        for branch in self.tree.branches() {
            let id = branch.id;
            if id > MAX_BRANCH_ID {
                return Err(format!("branch {id}: an id is at most {MAX_BRANCH_ID}"));
            }
            if !ids.insert(id) {
                return Err(format!("two branches have the id {id}"));
            }
            // The default branch alone holding none is a layout with no
            // rows.
            let alone = top.len() == 1 && std::ptr::eq(branch, &top[0]);
            if branch.items.is_empty() && !alone {
                return Err(format!("branch {id}: holds no rows"));
            }
            for item in &branch.items {
                if let Item::Set(set) = item
                    && set.branches.len() < 2
                {
                    let lone = set.branches.first().map_or(id, |branch| branch.id);
                    return Err(format!(
                        "branch {lone}: a set of branches has two or more, as tabs"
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

    /// The layout as the TOML view shows it and a project file holds it,
    /// as `toml` writes it: a list of two or more items on a line each,
    /// indented four spaces.
    pub fn to_toml(&self) -> String {
        toml::to_string_pretty(self).expect("a layout serializes")
    }

    /// Whether there is something to run: on some way through the tabs, a
    /// data source that is on, and under it, connected by the arrows, boxes
    /// on the next row, AI Classifiers or Analysis or transformation.
    pub fn can_run(&self) -> bool {
        self.tree.paths().iter().any(|path| {
            matches!(
                path.as_slice(),
                [first, second, ..] if first.has_boxes() && second.has_boxes()
            )
        })
    }
}

/// `json` without its objects' `null` fields, which TOML has no way to
/// write: a field that is none is left out.
fn drop_nulls(json: &mut serde_json::Value) {
    match json {
        serde_json::Value::Object(fields) => {
            fields.retain(|_, value| !value.is_null());
            fields.values_mut().for_each(drop_nulls);
        }
        serde_json::Value::Array(items) => items.iter_mut().for_each(drop_nulls),
        _ => {}
    }
}

#[cfg(test)]
mod date_range_tests;
#[cfg(test)]
mod tests;
