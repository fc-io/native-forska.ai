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
//! its own (see [`crate::groups`]), and its Data Source page switches its
//! sources.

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

use crate::{icons, list_page, theme};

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

    pub fn enabled_count(&self, row: usize) -> usize {
        self.enabled.get(&row).map_or(0, HashSet::len)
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

/// What the Data Source page reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DataSourcesPageEvent {
    /// A kind of source was picked from the "Add Data Source" menu. Nothing
    /// handles it yet.
    Add(NewDataSource),
    /// A locked source was picked from the menu. Nothing handles it yet.
    Locked(LockedSource),
}

/// How long the "Add Data Source" menu stays open once the pointer has left
/// both it and the button, so that crossing the gap between them, or
/// overshooting the menu's edge, doesn't close it.
pub const ADD_MENU_CLOSE_DELAY: Duration = Duration::from_millis(150);
/// A locked source's lock, and the least space between it and the name.
pub const ADD_MENU_LOCK_SIZE: Rems = rems(1.);
pub const ADD_MENU_LOCK_GAP: Rems = rems(1.);
/// Between the "Add Data Source" button and its menu.
const ADD_MENU_OFFSET: Rems = rems(0.25);

/// Builds the "Add Data Source" menu as it opens, so its checks are current.
type BuildMenu = Rc<dyn Fn(&mut Window, &mut App) -> Entity<PopupMenu>>;

/// The "Add Data Source" menu's state. Hovering the button opens the menu,
/// which stays open while the pointer is over the button or the menu. A
/// click on the button, or enter or space, keeps it open and focuses it for
/// the keys, until an entry is picked, escape is pressed, or a click lands
/// outside it or on the button again.
#[derive(Default)]
struct AddMenu {
    /// The menu, while it is open.
    menu: Option<Entity<PopupMenu>>,
    /// Whether a click keeps it open.
    pinned: bool,
    over_button: bool,
    over_menu: bool,
    /// Set as the button is pressed while the menu is open. The menu takes
    /// the press for one outside it and dismisses itself before the button
    /// sees it; the button's click decides instead.
    pressed: bool,
    close: Option<Task<()>>,
    _dismissed: Option<Subscription>,
    /// Held while open, as gpui-component's popovers do, so that what steps
    /// aside for an open popup does.
    _popup: Option<DeferredPopover>,
}

impl AddMenu {
    fn is_open(&self) -> bool {
        self.menu.is_some()
    }

    fn open(&mut self, build: &BuildMenu, window: &mut Window, cx: &mut Context<Self>) {
        self.close = None;
        if self.is_open() {
            return;
        }
        let menu = build(window, cx);
        self._dismissed = Some(cx.subscribe(&menu, |this, _, _: &DismissEvent, cx| {
            if !std::mem::take(&mut this.pressed) {
                this.dismiss(cx);
            }
        }));
        self._popup = Some(GlobalState::register_deferred_popover(cx));
        self.menu = Some(menu);
        cx.notify();
    }

    fn dismiss(&mut self, cx: &mut Context<Self>) {
        *self = Self {
            over_button: self.over_button,
            ..Self::default()
        };
        cx.notify();
    }

    fn hover_button(
        &mut self,
        hovered: bool,
        build: &BuildMenu,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.over_button = hovered;
        if hovered {
            self.open(build, window, cx);
        } else {
            self.pressed = false;
            self.close_later(cx);
        }
    }

    fn hover_menu(&mut self, hovered: bool, cx: &mut Context<Self>) {
        self.over_menu = hovered;
        if hovered {
            self.close = None;
        } else {
            self.close_later(cx);
        }
    }

    /// Closes the menu after [`ADD_MENU_CLOSE_DELAY`], unless the pointer
    /// is back over the button or the menu by then.
    fn close_later(&mut self, cx: &mut Context<Self>) {
        if self.pinned || self.over_button || self.over_menu || !self.is_open() {
            return;
        }
        self.close = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(ADD_MENU_CLOSE_DELAY).await;
            this.update(cx, |this, cx| {
                if !this.pinned && !this.over_button && !this.over_menu {
                    this.dismiss(cx);
                }
            })
            .ok();
        }));
    }

    fn click(&mut self, build: &BuildMenu, window: &mut Window, cx: &mut Context<Self>) {
        self.pressed = false;
        if self.pinned {
            self.dismiss(cx);
            return;
        }
        self.open(build, window, cx);
        self.pinned = true;
        if let Some(menu) = &self.menu {
            menu.focus_handle(cx).focus(window, cx);
        }
    }
}

/// The Data Source page's content for the data sources row `row`: a header
/// with the "Add Data Source" button top right, then the sources by group,
/// each with a switch.
pub fn render_page<V: EventEmitter<DataSourcesPageEvent>>(
    sources: &Entity<DataSources>,
    row: usize,
    window: &mut Window,
    cx: &mut Context<V>,
) -> impl IntoElement + use<V> {
    let colors = theme::colors(cx);
    let model = sources.read(cx);
    let summary = format!(
        "{} of {} on",
        model.enabled_count(row),
        model.sources().len()
    );
    let groups: Vec<AnyElement> = model
        .groups()
        .into_iter()
        .map(|(group, rows)| {
            render_group(sources, row, model, group, rows, colors).into_any_element()
        })
        .collect();
    let button = render_add_button(sources, row, window, cx);
    list_page::render_page(
        "data-sources",
        "Data sources",
        Some(summary),
        Some(button.into_any_element()),
        groups,
        colors,
    )
}

/// The "Add Data Source" button, with its menu under it, right-aligned.
fn render_add_button<V: EventEmitter<DataSourcesPageEvent>>(
    sources: &Entity<DataSources>,
    row: usize,
    window: &mut Window,
    cx: &mut Context<V>,
) -> impl IntoElement + use<V> {
    let colors = theme::colors(cx);
    let state = window.use_keyed_state("add-data-source-menu", cx, |_, _| AddMenu::default());
    let menu = state.read(cx).menu.clone();
    let build: BuildMenu = {
        let (sources, page) = (sources.downgrade(), cx.weak_entity());
        Rc::new(move |window, cx| {
            let Some(model) = sources.upgrade() else {
                return PopupMenu::build(window, cx, |menu, _, _| menu);
            };
            let entries = model.read(cx).add_menu_entries();
            let items: Vec<_> = entries
                .into_iter()
                .enumerate()
                .map(|(ix, entry)| add_menu_item(ix, entry, &model, row, page.clone(), cx))
                .collect();
            PopupMenu::build(window, cx, move |menu, _, _| {
                // A separator between each two sections.
                let mut section = None;
                items.into_iter().fold(menu, |menu, (entry, item)| {
                    let parted = section.is_some_and(|section| section != entry.section());
                    section = Some(entry.section());
                    menu.when(parted, PopupMenu::separator).item(item)
                })
            })
        })
    };
    let on_hover = {
        let (state, build) = (state.clone(), build.clone());
        move |hovered: &bool, window: &mut Window, cx: &mut App| {
            state.update(cx, |state, cx| {
                state.hover_button(*hovered, &build, window, cx)
            })
        }
    };
    let on_press = {
        let state = state.clone();
        move |_: &MouseDownEvent, _: &mut Window, cx: &mut App| {
            state.update(cx, |state, _| state.pressed = state.is_open())
        }
    };
    let on_click = {
        let state = state.clone();
        move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
            state.update(cx, |state, cx| state.click(&build, window, cx))
        }
    };
    let button = list_page::header_button("add-data-source-button", "Add Data Source", colors)
        .aria_expanded(menu.is_some())
        .when(menu.is_some(), |button| button.bg(colors.element_hover))
        .on_hover(on_hover)
        .capture_any_mouse_down(on_press)
        .on_click(on_click);
    Popup::new("add-data-source-popup", button)
        .anchor(Anchor::TopRight)
        .offset(ADD_MENU_OFFSET.to_pixels(window.rem_size()))
        .when_some(menu, |popup, menu| {
            popup.content(
                div()
                    .debug_selector(|| "add-data-source-menu".into())
                    .relative()
                    .child(menu)
                    // The menu blocks the mouse from what is under it, its
                    // container too: the pointer over it is seen from above,
                    // without blocking it.
                    .child(
                        div()
                            .id("add-data-source-menu-hover")
                            .absolute()
                            .inset_0()
                            .on_hover(move |hovered, _, cx| {
                                state.update(cx, |state, cx| state.hover_menu(*hovered, cx))
                            }),
                    ),
            )
        })
}

/// The menu's entry `ix`: a source switches on or off, a locked source or a
/// kind of source is reported to `page`. A locked source's entry has a lock
/// at its right end.
fn add_menu_item<V: EventEmitter<DataSourcesPageEvent>>(
    ix: usize,
    entry: AddMenuEntry,
    sources: &Entity<DataSources>,
    row: usize,
    page: WeakEntity<V>,
    cx: &App,
) -> (AddMenuEntry, PopupMenuItem) {
    let (label, locked) = (entry.label(), matches!(entry, AddMenuEntry::Locked(_)));
    let lock_color = theme::colors(cx).icon_muted;
    let item = PopupMenuItem::element(move |_, _| {
        div()
            .debug_selector(move || format!("add-data-source-menu-{ix}"))
            .flex_1()
            .flex()
            .items_center()
            .gap(ADD_MENU_LOCK_GAP)
            .child(div().flex_1().child(label.clone()))
            .when(locked, |this| {
                this.child(
                    div()
                        .debug_selector(move || format!("add-data-source-menu-{ix}-lock"))
                        .flex_none()
                        .text_color(lock_color)
                        .child(Icon::default().data(icons::LOCK).size(ADD_MENU_LOCK_SIZE)),
                )
            })
    });
    let report = move |event| {
        move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            page.update(cx, |_, cx| cx.emit(event)).ok();
        }
    };
    let item = match &entry {
        AddMenuEntry::Source { route, .. } => {
            let on = sources.read(cx).is_enabled(row, route);
            let (sources, route) = (sources.downgrade(), route.clone());
            item.checked(on).on_click(move |_, _, cx| {
                sources
                    .update(cx, |sources, cx| sources.toggle(row, &route, cx))
                    .ok();
            })
        }
        &AddMenuEntry::Locked(source) => {
            item.on_click(report(DataSourcesPageEvent::Locked(source)))
        }
        &AddMenuEntry::New(kind) => item.on_click(report(DataSourcesPageEvent::Add(kind))),
    };
    (entry, item)
}

fn render_group(
    sources: &Entity<DataSources>,
    row: usize,
    model: &DataSources,
    group: ImportGroup,
    rows: Vec<(usize, &DataSource)>,
    colors: theme::ThemeColors,
) -> impl IntoElement + use<> {
    let on = rows
        .iter()
        .filter(|(_, source)| model.is_enabled(row, &source.route))
        .count();
    let total = rows.len();
    let last = total.saturating_sub(1);
    let rows: Vec<AnyElement> = rows
        .into_iter()
        .enumerate()
        .map(|(position, (ix, source))| {
            let enabled = model.is_enabled(row, &source.route);
            render_row(sources, row, ix, source, enabled, position == last, colors)
                .into_any_element()
        })
        .collect();
    let id = SharedString::from(format!("data-source-group-{}", group.label()));
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(list_page::group_heading(group.label(), on, total, colors))
        .child(list_page::group_rows(id, group.label(), colors).children(rows))
}

fn render_row(
    sources: &Entity<DataSources>,
    row: usize,
    ix: usize,
    source: &DataSource,
    enabled: bool,
    last: bool,
    colors: theme::ThemeColors,
) -> impl IntoElement + use<> {
    let route = source.route.clone();
    let sources = sources.downgrade();
    list_page::switch_row(
        ElementId::NamedInteger("data-source".into(), ix as u64),
        source.display_name(),
        enabled,
        last,
        colors,
    )
    .debug_selector(move || format!("data-source-{ix}"))
    .items_center()
    .on_click(move |_, _, cx| {
        sources
            .update(cx, |sources, cx| sources.toggle(row, &route, cx))
            .ok();
    })
    .child(
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .truncate()
                    .text_color(colors.text)
                    .child(source.display_name()),
            )
            .when_some(source.subtitle(), |text, subtitle| {
                let line = div()
                    .truncate()
                    .text_size(theme::TEXT_UI_SM_SIZE)
                    .text_color(colors.text_muted);
                text.child(match subtitle {
                    Subtitle::DateRange(range) => line.child(range),
                    Subtitle::Route(route) => {
                        line.font_family(theme::BUFFER_FONT_FAMILY).child(route)
                    }
                })
            }),
    )
    .child(list_page::render_switch(
        format!("data-source-{ix}").into(),
        enabled,
        colors,
    ))
}
