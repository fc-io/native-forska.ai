//! The data sources a project can draw on, as the web app's project creation
//! page lists them: its import routes, grouped into data source imports,
//! Covidence imports and so on, each switched on or off.
//!
//! The list is local for now: [`SAMPLE_IMPORT_ROUTES`] mirrors the server's
//! `/api/import-routes`, and the selection lives in a [`DataSources`] entity
//! that the 🔬 tab owns, so it outlives the Data Source page.

use std::collections::HashSet;

use gpui_kit::component::Icon;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::{icons, theme};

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
            Self::DataSource => "Life sciences research",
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

/// The server's import routes on 2026-10-17, as `(name, route)`. The two
/// Europe PMC routes' names are ours; the server names them by their routes.
pub const SAMPLE_IMPORT_ROUTES: &[(&str, &str)] = &[
    (
        "Europe PMC preprints",
        "/api/datasources/import/europe-pmc-ppr",
    ),
    ("Europe PMC PubMed Mirror", "/api/datasources/import/pubmed"),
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

/// The data sources and which of them are on.
pub struct DataSources {
    sources: Vec<DataSource>,
    enabled: HashSet<SharedString>,
}

impl DataSources {
    pub fn new(sources: Vec<DataSource>) -> Self {
        Self {
            sources,
            enabled: HashSet::default(),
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

    pub fn is_enabled(&self, route: &str) -> bool {
        self.enabled.contains(route)
    }

    pub fn enabled_count(&self) -> usize {
        self.enabled.len()
    }

    pub fn toggle(&mut self, route: &SharedString, cx: &mut Context<Self>) {
        if !self.enabled.remove(route) {
            self.enabled.insert(route.clone());
        }
        cx.notify();
    }

    /// Adds a source at the end of the list, off.
    pub fn add(&mut self, source: DataSource, cx: &mut Context<Self>) {
        self.sources.push(source);
        cx.notify();
    }

    /// Switches a source off.
    pub fn disable(&mut self, route: &str, cx: &mut Context<Self>) {
        if self.enabled.remove(route) {
            cx.notify();
        }
    }

    /// The sources that are on, in the list's order.
    pub fn enabled_sources(&self) -> impl Iterator<Item = &DataSource> {
        self.sources
            .iter()
            .filter(|source| self.is_enabled(&source.route))
    }
}

/// What the Data Source page reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DataSourcesPageEvent {
    /// The "Add Data Source" button was clicked. Nothing handles it yet.
    AddDataSource,
}

/// The header's height, as Zed's toolbars.
const HEADER_HEIGHT: Pixels = px(40.);
/// The list column's widest, centred in wider panes.
const LIST_MAX_WIDTH: Pixels = px(720.);
/// The switch: a track with a thumb that sits right when on.
const SWITCH_WIDTH: Pixels = px(36.);
const SWITCH_HEIGHT: Pixels = px(20.);
const SWITCH_THUMB: Pixels = px(16.);

/// The Data Source page's content: a header with the "Add Data Source"
/// button top right, then the sources by group, each with a switch.
pub fn render_page<V: EventEmitter<DataSourcesPageEvent>>(
    sources: &Entity<DataSources>,
    cx: &mut Context<V>,
) -> impl IntoElement + use<V> {
    let colors = theme::colors(cx);
    let model = sources.read(cx);
    let summary = format!("{} of {} on", model.enabled_count(), model.sources().len());
    let groups: Vec<AnyElement> = model
        .groups()
        .into_iter()
        .map(|(group, rows)| render_group(sources, model, group, rows, colors).into_any_element())
        .collect();
    div()
        .id("data-sources-page")
        .size_full()
        .flex()
        .flex_col()
        .bg(colors.editor_background)
        .text_size(theme::TEXT_UI_SIZE)
        .child(
            div()
                .debug_selector(|| "data-sources-header".into())
                .flex()
                .flex_none()
                .items_center()
                .justify_between()
                .h(HEADER_HEIGHT)
                .px_4()
                .border_b_1()
                .border_color(colors.border_variant)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(div().text_color(colors.text).child("Data sources"))
                        .child(
                            div()
                                .debug_selector(|| "data-sources-summary".into())
                                .text_size(theme::TEXT_UI_SM_SIZE)
                                .text_color(colors.text_muted)
                                .child(summary),
                        ),
                )
                .child(
                    div()
                        .id("add-data-source-button")
                        .debug_selector(|| "add-data-source-button".into())
                        .role(Role::Button)
                        .aria_label("Add Data Source")
                        .focusable()
                        .flex()
                        .items_center()
                        .gap_1()
                        .h(px(24.))
                        .px_2()
                        .rounded(px(6.))
                        .border_1()
                        .border_color(colors.border)
                        .bg(colors.element_background)
                        .text_color(colors.text)
                        .cursor_pointer()
                        .hover(|style| style.bg(colors.element_hover))
                        .active(|style| style.bg(colors.element_active))
                        .focus_visible(|style| style.border_color(colors.border_focused))
                        .on_click(cx.listener(|_, _: &ClickEvent, _, cx| {
                            cx.emit(DataSourcesPageEvent::AddDataSource)
                        }))
                        .child(
                            Icon::default()
                                .data(icons::PLUS)
                                .size(px(14.))
                                .text_color(colors.icon),
                        )
                        .child("Add Data Source"),
                ),
        )
        .child(
            div()
                .id("data-sources-list")
                .flex_1()
                .overflow_y_scroll()
                .child(
                    div()
                        .mx_auto()
                        .w_full()
                        .max_w(LIST_MAX_WIDTH)
                        .p_4()
                        .flex()
                        .flex_col()
                        .gap_5()
                        .children(groups),
                ),
        )
}

fn render_group(
    sources: &Entity<DataSources>,
    model: &DataSources,
    group: ImportGroup,
    rows: Vec<(usize, &DataSource)>,
    colors: theme::ThemeColors,
) -> impl IntoElement + use<> {
    let on = rows
        .iter()
        .filter(|(_, source)| model.is_enabled(&source.route))
        .count();
    let count = format!("{on} / {}", rows.len());
    let last = rows.len().saturating_sub(1);
    let rows: Vec<AnyElement> = rows
        .into_iter()
        .enumerate()
        .map(|(position, (ix, source))| {
            let enabled = model.is_enabled(&source.route);
            render_row(sources, ix, source, enabled, position == last, colors).into_any_element()
        })
        .collect();
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .px_1()
                .text_size(theme::TEXT_UI_SM_SIZE)
                .text_color(colors.text_muted)
                .child(div().font_weight(FontWeight::SEMIBOLD).child(group.label()))
                .child(count),
        )
        .child(
            div()
                .id(SharedString::from(format!(
                    "data-source-group-{}",
                    group.label()
                )))
                .role(Role::List)
                .aria_label(group.label())
                .flex()
                .flex_col()
                .rounded(px(6.))
                .border_1()
                .border_color(colors.border_variant)
                .overflow_hidden()
                .children(rows),
        )
}

fn render_row(
    sources: &Entity<DataSources>,
    ix: usize,
    source: &DataSource,
    enabled: bool,
    last: bool,
    colors: theme::ThemeColors,
) -> impl IntoElement + use<> {
    let route = source.route.clone();
    let sources = sources.downgrade();
    div()
        .id(ElementId::NamedInteger("data-source".into(), ix as u64))
        .debug_selector(move || format!("data-source-{ix}"))
        .role(Role::Switch)
        .aria_label(source.display_name())
        .aria_toggled(if enabled {
            Toggled::True
        } else {
            Toggled::False
        })
        .focusable()
        .flex()
        .items_center()
        .gap_3()
        .px_3()
        .py_2()
        .cursor_pointer()
        .when(!last, |row| {
            row.border_b_1().border_color(colors.border_variant)
        })
        .hover(|style| style.bg(colors.ghost_element_hover))
        .focus_visible(|style| style.bg(colors.ghost_element_hover))
        .on_click(move |_, _, cx| {
            sources
                .update(cx, |sources, cx| sources.toggle(&route, cx))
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
        .child(render_switch(ix, enabled, colors))
}

/// A switch in Zed's manner, larger and with the track filled in the accent
/// colour when on, so the state reads at a glance.
fn render_switch(ix: usize, on: bool, colors: theme::ThemeColors) -> impl IntoElement + use<> {
    div()
        .debug_selector(move || format!("data-source-{ix}-switch"))
        .flex()
        .flex_none()
        .items_center()
        .w(SWITCH_WIDTH)
        .h(SWITCH_HEIGHT)
        .px(px(2.))
        .rounded_full()
        .map(|track| {
            if on {
                track.justify_end().bg(colors.switch_on_background)
            } else {
                track.justify_start().bg(colors.switch_off_background)
            }
        })
        .child(
            div()
                .debug_selector(move || format!("data-source-{ix}-thumb"))
                .size(SWITCH_THUMB)
                .rounded_full()
                .bg(if on {
                    colors.switch_on_thumb
                } else {
                    colors.switch_off_thumb
                }),
        )
}
