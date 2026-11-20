//! The data sources a project can draw on, as the web app's project creation
//! page lists them: its import routes, grouped into data source imports,
//! file imports and so on. A data sources row's page lists those added to
//! the row, each with its remove button; the "Add Data Source" menu lists
//! the Life Sciences Databases, which it adds, with two locked patient
//! records, and the kinds of source to add.
//!
//! The list is local for now: [`SAMPLE_IMPORT_ROUTES`] mirrors the server's
//! `/api/import-routes`, and the selection lives in a [`DataSources`] entity
//! that the 🔬 tab owns, so it outlives the Data Source page. Each data
//! sources row has its own selection: each branch holds a row of its own
//! (see [`crate::branches`]), and its Data Source page adds and removes its
//! sources. A source added to a row is "on" for it: the 🔬 tree shows its
//! box, and the project file lists its route.
//!
//! A Life Sciences Database also has, on each row, the one date range of
//! the records it imports for the project (see [`DateRange`]); there is no
//! other date range, the project's own as the web app has it. Picking a
//! Life Sciences Database from the "Add Data Source" menu opens the form
//! that sets it (see [`DateRangeForm`]) above the page's list, and adds the
//! source once it is set; picking it again once it is added, or its "Edit
//! Dates", opens the form again.

mod form;
mod page;

use std::{
    collections::{HashMap, HashSet},
    rc::Rc,
    time::Duration,
};

use gpui_kit::base::{DeferredPopover, GlobalState, Popup};
use gpui_kit::component::{
    Icon,
    menu::{PopupMenu, PopupMenuItem},
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use ui::{icons, list_page, theme};

use chrono::NaiveDate;

pub use form::{
    DATE_FORMAT, DateRangeForm, END_BEFORE_START_ERROR, NO_END_ERROR, NO_START_ERROR,
    ONGOING_DESCRIPTION, ONGOING_LABEL,
};
pub use page::{
    ADD_MENU_CLOSE_DELAY, ADD_MENU_LOCK_GAP, ADD_MENU_LOCK_SIZE, DataSourcesPageEvent,
    EDIT_DATES_LABEL, NO_SOURCES_TEXT, REMOVE_SOURCE_LABEL, render_page,
};

/// A route that data is imported through, with the name it was given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DataSource {
    pub name: Option<SharedString>,
    pub route: SharedString,
    /// The span of records the source covers on a row until the row sets
    /// its own, shown under the name instead of the route; none for a
    /// source that has no date range, such as a file.
    pub date_range: Option<DateRange>,
}

/// The records a source imports for a row: those from `from`, up to `to`
/// or, while it has none, up to today, as the source keeps importing new
/// ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DateRange {
    pub from: NaiveDate,
    pub to: Option<NaiveDate>,
}

impl DateRange {
    /// The range the sample's Life Sciences Databases cover until a row
    /// sets its own: [`DATABASE_DATE_RANGE`].
    pub fn databases() -> Self {
        Self {
            from: NaiveDate::from_ymd_opt(2026, 1, 1).expect("a date"),
            to: None,
        }
    }

    /// As the page and the box show it: "2026-01-01 to today", or
    /// "2020-01-01 to 2024-12-31".
    pub fn label(&self) -> SharedString {
        let to = self.to.map_or_else(
            || "today".to_string(),
            |to| to.format(DATE_FORMAT).to_string(),
        );
        format!("{} to {to}", self.from.format(DATE_FORMAT)).into()
    }

    /// As a box shows it, in its width: "2026-01-01–today", or
    /// "2020-01-01–2024-12-31".
    pub fn compact_label(&self) -> SharedString {
        self.label().replacen(" to ", "\u{2013}", 1).into()
    }
}

/// The line under a data source's name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Subtitle {
    /// The records it covers, in the UI font.
    DateRange(SharedString),
    /// Its route, in the buffer font.
    Route(SharedString),
}

impl DataSource {
    /// The name, or the route when it has none, as the web app shows it.
    pub fn display_name(&self) -> SharedString {
        match &self.name {
            Some(name) if !name.trim().is_empty() => name.clone(),
            _ => self.route.clone(),
        }
    }

    /// The line under the name: the date range when there is one, else the
    /// route when the name doesn't already say it and it isn't an imported
    /// file's.
    pub fn subtitle(&self) -> Option<Subtitle> {
        self.subtitle_with(self.date_range)
    }

    /// [`Self::subtitle`] with `range` for the source's own.
    fn subtitle_with(&self, range: Option<DateRange>) -> Option<Subtitle> {
        if let Some(range) = range {
            return Some(Subtitle::DateRange(range.label()));
        }
        let named = self.display_name() != self.route;
        let file =
            self.route.starts_with("imported-file:") || self.route.starts_with("structured-file:");
        (named && !file).then(|| Subtitle::Route(self.route.clone()))
    }
}

/// The web app's import route groups, in its order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportGroup {
    DataSource,
    File,
    Other,
}

impl ImportGroup {
    const ORDER: [Self; 3] = [Self::DataSource, Self::File, Self::Other];

    pub fn of(route: &str) -> Self {
        if route.starts_with("/api/datasources/import/") {
            Self::DataSource
        } else if route.starts_with("imported-file:") || route.starts_with("structured-file:") {
            Self::File
        } else {
            Self::Other
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::DataSource => "Life Sciences Databases",
            Self::File => "File imports",
            Self::Other => "Other imports",
        }
    }
}

/// The routes of the sources the "Add Data Source" menu adds: the Europe
/// PMC sources and OpenAlex.
const MENU_ROUTES: [&str; 3] = [
    "/api/datasources/import/europe-pmc-ppr",
    "/api/datasources/import/pubmed",
    "/api/datasources/import/openalex",
];
/// The records the sample's Life Sciences Databases cover.
pub const DATABASE_DATE_RANGE: &str = "2026-01-01 to today";

/// The server's Life Sciences Databases on 2026-10-17, and OpenAlex,
/// which it has no route for yet, as `(name, route)`. The two Europe PMC
/// routes' names are ours; the server names them by their routes.
pub const SAMPLE_IMPORT_ROUTES: &[(&str, &str)] = &[
    (
        "Europe PMC preprints",
        "/api/datasources/import/europe-pmc-ppr",
    ),
    ("Europe PMC PubMed Mirror", "/api/datasources/import/pubmed"),
    ("OpenAlex", "/api/datasources/import/openalex"),
];

/// The data sources, and which of them are on for each data sources row,
/// by row id, with the date ranges the rows set, and the date range form
/// while it is open.
pub struct DataSources {
    sources: Vec<DataSource>,
    enabled: HashMap<usize, HashSet<SharedString>>,
    /// The date ranges set, by row and route. A source switched off keeps
    /// its range, for when it is switched on again.
    ranges: HashMap<usize, HashMap<SharedString, DateRange>>,
    form: Option<DateRangeForm>,
}

impl DataSources {
    pub fn new(sources: Vec<DataSource>) -> Self {
        Self {
            sources,
            enabled: HashMap::default(),
            ranges: HashMap::default(),
            form: None,
        }
    }

    /// [`SAMPLE_IMPORT_ROUTES`], all off, the Life Sciences Databases
    /// covering [`DATABASE_DATE_RANGE`].
    pub fn sample() -> Self {
        Self::new(
            SAMPLE_IMPORT_ROUTES
                .iter()
                .map(|(name, route)| DataSource {
                    name: Some((*name).into()),
                    route: (*route).into(),
                    date_range: (ImportGroup::of(route) == ImportGroup::DataSource)
                        .then(DateRange::databases),
                })
                .collect(),
        )
    }

    pub fn sources(&self) -> &[DataSource] {
        &self.sources
    }

    /// The non-empty groups in the web app's order, each with its sources
    /// and their indices.
    pub fn groups(&self) -> Vec<(ImportGroup, Vec<(usize, &DataSource)>)> {
        ImportGroup::ORDER
            .into_iter()
            .filter_map(|group| {
                let sources: Vec<_> = self
                    .sources
                    .iter()
                    .enumerate()
                    .filter(|(_, source)| ImportGroup::of(&source.route) == group)
                    .collect();
                (!sources.is_empty()).then_some((group, sources))
            })
            .collect()
    }

    /// The groups with sources added to the row `row`, in the web app's
    /// order, each with those sources and their indices, as the row's page
    /// lists them.
    pub fn added_groups(&self, row: usize) -> Vec<(ImportGroup, Vec<(usize, &DataSource)>)> {
        self.groups()
            .into_iter()
            .filter_map(|(group, sources)| {
                let added: Vec<_> = sources
                    .into_iter()
                    .filter(|(_, source)| self.is_enabled(row, &source.route))
                    .collect();
                (!added.is_empty()).then_some((group, added))
            })
            .collect()
    }

    /// Whether the source `route` is on for the row `row`.
    pub fn is_enabled(&self, row: usize, route: &str) -> bool {
        self.enabled
            .get(&row)
            .is_some_and(|routes| routes.contains(route))
    }

    /// Whether the source `route` is on for any row.
    pub fn is_enabled_anywhere(&self, route: &str) -> bool {
        self.enabled.values().any(|routes| routes.contains(route))
    }

    /// How many of the list's sources are on for the row `row`.
    pub fn enabled_count(&self, row: usize) -> usize {
        self.enabled_sources(row).count()
    }

    /// The routes on for the row `row` of sources the list doesn't have, as
    /// a project file may hold them, in order.
    pub fn missing_routes(&self, row: usize) -> Vec<SharedString> {
        let mut routes: Vec<_> = self
            .enabled
            .get(&row)
            .into_iter()
            .flatten()
            .filter(|route| !self.sources.iter().any(|source| source.route == **route))
            .cloned()
            .collect();
        routes.sort();
        routes
    }

    /// Switches the source `route` on or off for the row `row`.
    pub fn toggle(&mut self, row: usize, route: &SharedString, cx: &mut Context<Self>) {
        let routes = self.enabled.entry(row).or_default();
        if !routes.remove(route) {
            routes.insert(route.clone());
        }
        cx.notify();
    }

    /// Gives the row `to` the sources the row `from` has on, and their date
    /// ranges, as a copy of the row does.
    pub fn copy_row(&mut self, from: usize, to: usize, cx: &mut Context<Self>) {
        if let Some(ranges) = self.ranges.get(&from).cloned() {
            self.ranges.insert(to, ranges);
        }
        if let Some(routes) = self.enabled.get(&from).cloned() {
            self.enabled.insert(to, routes);
            cx.notify();
        }
    }

    /// The records the source `route` imports for the row `row`: the range
    /// the row set, else the source's own; none for a source with no date
    /// range.
    pub fn date_range(&self, row: usize, route: &str) -> Option<DateRange> {
        self.set_date_range_of(row, route).or_else(|| {
            self.sources
                .iter()
                .find(|source| source.route == route)
                .and_then(|source| source.date_range)
        })
    }

    /// The date range the row `row` set for the source `route`, if it set
    /// one.
    pub fn set_date_range_of(&self, row: usize, route: &str) -> Option<DateRange> {
        self.ranges.get(&row)?.get(route).copied()
    }

    /// The records the source `route` imports for the first row, by id,
    /// that has it on, else for a row that hasn't set its own range.
    pub fn date_range_anywhere(&self, route: &str) -> Option<DateRange> {
        let row = self
            .enabled
            .iter()
            .filter(|(_, routes)| routes.contains(route))
            .map(|(row, _)| *row)
            .min();
        match row {
            Some(row) => self.date_range(row, route),
            None => self.date_range(usize::MAX, route),
        }
    }

    /// The line under the source's name on the row `row`'s page (see
    /// [`DataSource::subtitle`]), with the row's date range.
    pub fn subtitle(&self, row: usize, source: &DataSource) -> Option<Subtitle> {
        let range = source.date_range.and(self.date_range(row, &source.route));
        source.subtitle_with(range)
    }

    /// Sets the records the source `route` imports for the row `row`.
    pub fn set_date_range(
        &mut self,
        row: usize,
        route: &SharedString,
        range: DateRange,
        cx: &mut Context<Self>,
    ) {
        let ranges = self.ranges.entry(row).or_default();
        if ranges.insert(route.clone(), range) != Some(range) {
            cx.notify();
        }
    }

    /// Gives the sources on for the row `row` the date ranges in `ranges`,
    /// as a project file holds them, and those it leaves out none of their
    /// own. A source that is off keeps its range.
    pub fn set_date_ranges(
        &mut self,
        row: usize,
        ranges: HashMap<SharedString, DateRange>,
        cx: &mut Context<Self>,
    ) {
        let on = self.enabled.get(&row).cloned().unwrap_or_default();
        let kept: HashMap<SharedString, DateRange> = self
            .ranges
            .get(&row)
            .into_iter()
            .flatten()
            .filter(|(route, _)| !on.contains(*route))
            .map(|(route, range)| (route.clone(), *range))
            .chain(ranges.into_iter().filter(|(route, _)| on.contains(route)))
            .collect();
        if self
            .ranges
            .get(&row)
            .map_or(kept.is_empty(), |old| *old == kept)
        {
            return;
        }
        self.ranges.insert(row, kept);
        cx.notify();
    }

    /// Adds a source at the end of the list, off.
    pub fn add(&mut self, source: DataSource, cx: &mut Context<Self>) {
        self.sources.push(source);
        cx.notify();
    }

    /// Switches on, for the row `row`, the sources whose routes are
    /// `routes`, and the others off.
    pub fn set_enabled(
        &mut self,
        row: usize,
        routes: HashSet<SharedString>,
        cx: &mut Context<Self>,
    ) {
        if self
            .enabled
            .get(&row)
            .map_or(routes.is_empty(), |on| *on == routes)
        {
            return;
        }
        self.enabled.insert(row, routes);
        cx.notify();
    }

    /// Switches a source off for the row `row`: removes it from the row's
    /// page, and its box from the 🔬 tree.
    pub fn disable(&mut self, row: usize, route: &str, cx: &mut Context<Self>) {
        if self
            .enabled
            .get_mut(&row)
            .is_some_and(|routes| routes.remove(route))
        {
            cx.notify();
        }
    }

    /// The sources that are on for the row `row`, in the list's order.
    pub fn enabled_sources(&self, row: usize) -> impl Iterator<Item = &DataSource> {
        self.sources
            .iter()
            .filter(move |source| self.is_enabled(row, &source.route))
    }

    /// The "Add Data Source" menu's entries, in its order: "New…", the
    /// Europe PMC sources and OpenAlex in the list and the locked sources,
    /// the kinds of source to add, and last other Forska projects.
    pub fn add_menu_entries(&self) -> Vec<AddMenuEntry> {
        let sources = self
            .sources
            .iter()
            .filter(|source| MENU_ROUTES.contains(&source.route.as_ref()))
            .map(|source| AddMenuEntry::Source {
                name: source.display_name(),
                route: source.route.clone(),
            });
        std::iter::once(AddMenuEntry::New(NewDataSource::Other))
            .chain(sources)
            .chain(LockedSource::ALL.map(AddMenuEntry::Locked))
            .chain(NewDataSource::KINDS.map(AddMenuEntry::New))
            .collect()
    }
}

/// The kinds of data source the "Add Data Source" menu offers to add.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NewDataSource {
    CustomDatabases,
    Apis,
    Websites,
    LocalData,
    OtherForskaProjects,
    /// "New…", a kind of its own.
    Other,
}

impl NewDataSource {
    /// The kinds after the sources, in the menu's order: "New…" goes first,
    /// above the sources.
    pub const KINDS: [Self; 5] = [
        Self::CustomDatabases,
        Self::Apis,
        Self::Websites,
        Self::LocalData,
        Self::OtherForskaProjects,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::CustomDatabases => "Custom Databases",
            Self::Apis => "APIs",
            Self::Websites => "Websites",
            Self::LocalData => "Local Data",
            Self::OtherForskaProjects => "Other Forska Projects",
            Self::Other => "New…",
        }
    }
}

/// The sources the "Add Data Source" menu lists, after the Europe PMC
/// sources, with a lock: patient records, which the project has no access
/// to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LockedSource {
    HeartFailureCohort,
    Ecgs,
}

impl LockedSource {
    pub const ALL: [Self; 2] = [Self::HeartFailureCohort, Self::Ecgs];

    pub fn label(self) -> &'static str {
        match self {
            Self::HeartFailureCohort => "Patient Records – Heart Failure Cohort",
            Self::Ecgs => "Patient Records – ECGs",
        }
    }
}

/// An entry of the "Add Data Source" menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AddMenuEntry {
    /// A source in the list, checked while it is added: the entry opens the
    /// form that sets its date range, which adds it, or saves the range of
    /// one added.
    Source {
        name: SharedString,
        route: SharedString,
    },
    /// A locked source, with a lock at the entry's right end.
    Locked(LockedSource),
    /// A kind of source to add.
    New(NewDataSource),
}

impl AddMenuEntry {
    pub fn label(&self) -> SharedString {
        match self {
            Self::Source { name, .. } => name.clone(),
            Self::Locked(source) => source.label().into(),
            Self::New(kind) => kind.label().into(),
        }
    }

    /// The menu's section the entry is in, which separators part: "New…",
    /// the sources, the locked sources, the kinds of source, and other
    /// Forska projects.
    pub fn section(&self) -> usize {
        match self {
            Self::New(NewDataSource::Other) => 0,
            Self::Source { .. } => 1,
            Self::Locked(_) => 2,
            Self::New(NewDataSource::OtherForskaProjects) => 4,
            Self::New(_) => 3,
        }
    }
}
