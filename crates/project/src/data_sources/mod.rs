//! The data sources a project can draw on, as the web app's project creation
//! page lists them: its import routes, grouped into data source imports,
//! Covidence imports and so on, each switched on or off. The "Add Data
//! Source" menu lists the Europe PMC ones with two locked patient records,
//! and the kinds of source to add.
//!
//! The list is local for now: [`SAMPLE_IMPORT_ROUTES`] mirrors the server's
//! `/api/import-routes`, and the selection lives in a [`DataSources`] entity
//! that the 🔬 tab owns, so it outlives the Data Source page. Each data
//! sources row has its own selection: a tab of a group of rows holds a row of
//! its own (see [`crate::branches`]), and its Data Source page switches its
//! sources.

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

pub use page::{
    ADD_MENU_CLOSE_DELAY, ADD_MENU_LOCK_GAP, ADD_MENU_LOCK_SIZE, DataSourcesPageEvent, render_page,
};

/// A route that data is imported through, with the name it was given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DataSource {
    pub name: Option<SharedString>,
    pub route: SharedString,
    /// The span of records the source covers, such as "2026-01-01 to
    /// today", shown under the name instead of the route.
    pub date_range: Option<SharedString>,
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
        if let Some(range) = &self.date_range {
            return Some(Subtitle::DateRange(range.clone()));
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
    Covidence,
    File,
    Other,
}

impl ImportGroup {
    const ORDER: [Self; 4] = [Self::DataSource, Self::Covidence, Self::File, Self::Other];

    pub fn of(route: &str) -> Self {
        if route.starts_with("/api/datasources/import/") {
            Self::DataSource
        } else if route.starts_with("covidence:") {
            Self::Covidence
        } else if route.starts_with("imported-file:") || route.starts_with("structured-file:") {
            Self::File
        } else {
            Self::Other
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::DataSource => "Life Sciences Databases",
            Self::Covidence => "Covidence imports",
            Self::File => "File imports",
            Self::Other => "Other imports",
        }
    }
}

/// The Europe PMC sources' routes, and the records they cover.
const EUROPE_PMC_ROUTES: [&str; 2] = [
    "/api/datasources/import/europe-pmc-ppr",
    "/api/datasources/import/pubmed",
];
pub const EUROPE_PMC_DATE_RANGE: &str = "2026-01-01 to today";

/// The server's import routes on 2026-10-17, and OpenAlex, which it has no
/// route for yet, as `(name, route)`. The two Europe PMC routes' names are
/// ours; the server names them by their routes.
pub const SAMPLE_IMPORT_ROUTES: &[(&str, &str)] = &[
    (
        "Europe PMC preprints",
        "/api/datasources/import/europe-pmc-ppr",
    ),
    ("Europe PMC PubMed Mirror", "/api/datasources/import/pubmed"),
    ("OpenAlex", "/api/datasources/import/openalex"),
    (
        "cov | GPT 5.5 xhigh | 3",
        "covidence:2f8434fd-0169-432d-b1f8-2430814be9dc",
    ),
    (
        "cov | opus 4.7 max | 1",
        "covidence:305c8ed4-d804-4efe-ab84-3ad856a35fd9",
    ),
    (
        "cov | GPT 5.5 xhigh – observations more okey | 1.5",
        "covidence:3a7583ec-dd76-4f7f-80fc-075d8701eec4",
    ),
    (
        "cov | GPT 5.5 xhigh | 5",
        "covidence:4d2403a2-7732-4f0c-951e-f6f6041969e8",
    ),
    ("cov 6", "covidence:5cc79008-9ea8-4637-b935-4507c0d4b91f"),
    (
        "cov | GPT 5.5 xhigh | 2",
        "covidence:5d82dadc-3770-4c3f-8bc1-5f426f306a18",
    ),
    (
        "cov | GPT 5.5 xhigh | 3.1 – special chinese",
        "covidence:7fced08c-1c3e-4dce-b4fa-1c24f93d6029",
    ),
    ("cov 6", "covidence:8315746a-5241-46c3-b1bb-e2ebd156d473"),
    (
        "cov | GPT ASTRA xhigh | 6",
        "covidence:bab59488-2bb9-4317-85e8-b3b7bacb461a",
    ),
    (
        "cov | GPT 5.5 xhigh | 4",
        "covidence:c761b5fe-67f0-47fd-8d7d-b946e4386a89",
    ),
    (
        "cov 6 | 3",
        "covidence:d3f98728-1aa3-4380-a0cb-279b9e27d2de",
    ),
    (
        "cov 6 | 2",
        "covidence:d41b5f49-a197-4273-9a30-324670995fdd",
    ),
    (
        "cov 6 | original prompt",
        "covidence:dc51585b-ded1-4d78-a2ab-8a3ec16393d4",
    ),
];

/// The data sources, and which of them are on for each data sources row,
/// by row id.
pub struct DataSources {
    sources: Vec<DataSource>,
    enabled: HashMap<usize, HashSet<SharedString>>,
}

impl DataSources {
    pub fn new(sources: Vec<DataSource>) -> Self {
        Self {
            sources,
            enabled: HashMap::default(),
        }
    }

    /// [`SAMPLE_IMPORT_ROUTES`], all off.
    pub fn sample() -> Self {
        Self::new(
            SAMPLE_IMPORT_ROUTES
                .iter()
                .map(|(name, route)| DataSource {
                    name: Some((*name).into()),
                    route: (*route).into(),
                    date_range: EUROPE_PMC_ROUTES
                        .contains(route)
                        .then(|| EUROPE_PMC_DATE_RANGE.into()),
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

    /// Gives the row `to` the sources the row `from` has on, as a copy of
    /// the row does.
    pub fn copy_row(&mut self, from: usize, to: usize, cx: &mut Context<Self>) {
        if let Some(routes) = self.enabled.get(&from).cloned() {
            self.enabled.insert(to, routes);
            cx.notify();
        }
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

    /// Switches a source off for the row `row`.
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
    /// Europe PMC sources in the list and the locked sources, the kinds of
    /// source to add, and last other Forska projects.
    pub fn add_menu_entries(&self) -> Vec<AddMenuEntry> {
        let sources = self
            .sources
            .iter()
            .filter(|source| EUROPE_PMC_ROUTES.contains(&source.route.as_ref()))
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
    Covidence,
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
    pub const KINDS: [Self; 6] = [
        Self::Covidence,
        Self::CustomDatabases,
        Self::Apis,
        Self::Websites,
        Self::LocalData,
        Self::OtherForskaProjects,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Covidence => "Covidence",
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
    /// A source in the list, which the entry switches on and off, checked
    /// while it is on.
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
