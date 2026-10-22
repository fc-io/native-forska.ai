//! The settings pages that the app menu's Settings submenu opens, as Zed's
//! Open Settings and Open Project Settings do: a tab for each, shown again
//! rather than opened twice.
//!
//! Settings holds the providers, as the web app's `/providers` page lists
//! them, each switched on or off. Project Settings holds the models that
//! make AI suggestions and that AI Classifiers and AI analysis use by
//! default, picked from the models the web app's project creation page
//! offers. Both are local for now: [`SAMPLE_PROVIDERS`] and
//! [`SAMPLE_MODELS`] are copies of the server's `/api/provider-connections`
//! and `/api/models`, and what is picked lives in entities that outlive the
//! pages. Nothing here talks to the API.

use gpui_kit::component::IndexPath;
use gpui_kit::component::select::{SearchableVec, Select, SelectEvent, SelectItem, SelectState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde::Deserialize;

use crate::{
    actions::app::{OpenProjectSettings, OpenSettings},
    item::Item,
    list_page, theme,
    workspace::Workspace,
};

/// The server's `/api/provider-connections` on 2026-10-17, with only the
/// fields the page shows.
pub const SAMPLE_PROVIDERS: &str = include_str!("sample_providers.json");
/// The server's `/api/models` on 2026-10-17, with only the fields the page
/// shows.
pub const SAMPLE_MODELS: &str = include_str!("sample_models.json");

/// Whose settings a page holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsScope {
    /// The user's, for every project.
    User,
    /// The open project's.
    Project,
}

impl SettingsScope {
    /// The page's tab title.
    pub fn title(self) -> &'static str {
        match self {
            Self::User => "Settings",
            Self::Project => "Project Settings",
        }
    }

    /// The line beside the title, saying where the settings apply.
    fn summary(self) -> &'static str {
        match self {
            Self::User => "for every project",
            Self::Project => "for this project",
        }
    }
}

// MARK: Providers

#[derive(Deserialize)]
struct ApiProviders {
    data: ApiProviderData,
}

#[derive(Deserialize)]
struct ApiProviderData {
    catalog: Vec<ApiCatalogEntry>,
    connections: Vec<ApiConnection>,
}

#[derive(Deserialize)]
struct ApiCatalogEntry {
    kind: String,
    label: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApiConnection {
    id: String,
    label: String,
    provider_kind: String,
    enabled: bool,
    auth_mode: Option<String>,
    #[serde(default)]
    has_secret: bool,
    #[serde(rename = "baseURL")]
    base_url: Option<String>,
    max_inflight_requests: Option<u32>,
    effective_max_inflight_requests: u32,
    last_checked_at: Option<String>,
    last_error: Option<String>,
    config: ApiProviderConfig,
    worker_state: ApiWorkerState,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApiProviderConfig {
    worker_url_mode: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApiWorkerState {
    effective_worker_urls: Vec<String>,
    worker_source: Option<String>,
}

/// A provider connection, its facts worded as the web app's page words
/// them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Provider {
    pub id: SharedString,
    pub label: SharedString,
    /// The kind's name, such as "Anthropic" or "Codex App".
    pub kind: SharedString,
    pub enabled: bool,
    /// What the web app lists under it, in its order: base URL, auth, the
    /// prompts in progress limit, secret, worker URLs, last check and, for
    /// SGLang and vLLM, the worker mode.
    pub details: Vec<(&'static str, SharedString)>,
    pub error: Option<SharedString>,
}

impl Provider {
    fn from_api(connection: ApiConnection, catalog: &[ApiCatalogEntry]) -> Self {
        let kind = catalog
            .iter()
            .find(|entry| entry.kind == connection.provider_kind)
            .map_or(connection.provider_kind.clone(), |entry| {
                entry.label.clone()
            });
        let limit_source = if connection.max_inflight_requests.is_some() {
            "saved provider setting"
        } else {
            match connection.provider_kind.as_str() {
                "codex" => "CODEX_MAX_INFLIGHT default",
                "claude-code" => "FORSKA_CLAUDE_CODE_MAX_INFLIGHT default",
                _ => "runtime/global default",
            }
        };
        let secret = match connection.auth_mode.as_deref() {
            Some("codex-cli" | "claude-cli") => "CLI auth",
            Some("api-key") if connection.has_secret => "Key stored",
            Some("api-key") => "Key missing",
            _ => "No secret required",
        };
        let workers = &connection.worker_state.effective_worker_urls;
        let worker_source = match connection.worker_state.worker_source.as_deref() {
            Some("runtime") => "Runtime-discovered",
            Some("manual") => "Saved manual",
            _ => "None",
        };
        let workers = if workers.is_empty() {
            format!("- ({worker_source})")
        } else {
            format!("{} ({worker_source})", workers.join(", "))
        };
        let mut details = vec![
            ("Base URL", dash(connection.base_url)),
            ("Auth", dash(connection.auth_mode)),
            (
                "Prompts in progress limit",
                format!(
                    "{} ({limit_source})",
                    connection.effective_max_inflight_requests
                )
                .into(),
            ),
            ("Secret", secret.into()),
            ("Worker URLs", workers.into()),
            (
                "Last check",
                connection
                    .last_checked_at
                    .as_deref()
                    .map_or("-".into(), utc_minute),
            ),
        ];
        if matches!(connection.provider_kind.as_str(), "sglang" | "vllm") {
            let mode = if connection.config.worker_url_mode.as_deref() == Some("runtime") {
                "Runtime-only"
            } else {
                "Saved manual"
            };
            details.push(("Worker mode", mode.into()));
        }
        Self {
            id: connection.id.into(),
            label: connection.label.into(),
            kind: kind.into(),
            enabled: connection.enabled,
            details,
            error: connection.last_error.map(Into::into),
        }
    }
}

/// A value, or "-" when there is none, as the web app shows it.
fn dash(value: Option<String>) -> SharedString {
    value
        .filter(|value| !value.is_empty())
        .map_or("-".into(), Into::into)
}

/// An ISO 8601 time, such as "2026-10-17T11:40:55.226Z", to the minute:
/// "2026-10-17 11:40 UTC".
fn utc_minute(at: &str) -> SharedString {
    match (at.get(..10), at.get(11..16)) {
        (Some(day), Some(time)) => format!("{day} {time} UTC").into(),
        _ => at.to_string().into(),
    }
}

/// The provider connections, each switched on or off.
pub struct Providers {
    providers: Vec<Provider>,
}

impl Providers {
    /// [`SAMPLE_PROVIDERS`].
    pub fn sample() -> Self {
        let api: ApiProviders =
            serde_json::from_str(SAMPLE_PROVIDERS).expect("the sample providers parse");
        let catalog = api.data.catalog;
        Self {
            providers: api
                .data
                .connections
                .into_iter()
                .map(|connection| Provider::from_api(connection, &catalog))
                .collect(),
        }
    }

    pub fn providers(&self) -> &[Provider] {
        &self.providers
    }

    pub fn toggle(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(provider) = self.providers.iter_mut().find(|provider| provider.id == id) {
            provider.enabled = !provider.enabled;
            cx.notify();
        }
    }
}

// MARK: Models

#[derive(Deserialize)]
struct ApiModels {
    data: Vec<ApiModel>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApiModel {
    id: String,
    label: String,
    name: String,
    provider: Option<String>,
    model_name: Option<String>,
    version: Option<String>,
}

/// A model to pick, named as the web app's model select names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Model {
    pub id: SharedString,
    pub label: SharedString,
    /// The provider's kind, such as "claude-code" or "codex".
    pub provider: Option<SharedString>,
    /// The name the provider knows it by, such as "claude-sonnet-5-5".
    pub model_name: Option<SharedString>,
    /// The provider's variant of it, such as an effort ("high").
    pub version: Option<SharedString>,
}

impl SelectItem for Model {
    type Value = SharedString;

    fn title(&self) -> SharedString {
        self.label.clone()
    }

    fn value(&self) -> &SharedString {
        &self.id
    }
}

/// What a project picks a model for, each in its own section of Project
/// Settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModelRole {
    /// Making AI suggestions.
    AiSuggestions,
    /// The AI Classifiers, by default.
    DefaultAiClassifier,
    /// AI analysis, by default.
    DefaultAiAnalysis,
}

impl ModelRole {
    /// In the page's order.
    pub const ALL: [Self; 3] = [
        Self::AiSuggestions,
        Self::DefaultAiClassifier,
        Self::DefaultAiAnalysis,
    ];

    /// The heading of its section.
    pub fn title(self) -> &'static str {
        match self {
            Self::AiSuggestions => "AI suggestions",
            Self::DefaultAiClassifier => "Default AI Classifier model",
            Self::DefaultAiAnalysis => "Default AI analysis model",
        }
    }

    /// The prefix of its section's selectors.
    fn name(self) -> &'static str {
        match self {
            Self::AiSuggestions => "ai-suggestions",
            Self::DefaultAiClassifier => "default-ai-classifier",
            Self::DefaultAiAnalysis => "default-ai-analysis",
        }
    }
}

/// The project's settings: the model for each [`ModelRole`], and the models
/// to pick them from.
pub struct ProjectSettings {
    models: Vec<Model>,
    picked: [Option<SharedString>; ModelRole::ALL.len()],
}

impl ProjectSettings {
    /// [`SAMPLE_MODELS`] in the web app's order, all but Codex's by name and
    /// then Codex's as listed, with the first picked, as the web app picks
    /// it.
    pub fn sample() -> Self {
        let api: ApiModels = serde_json::from_str(SAMPLE_MODELS).expect("the sample models parse");
        let (codex, mut others): (Vec<_>, Vec<_>) = api
            .data
            .into_iter()
            .partition(|model| model.provider.as_deref() == Some("codex"));
        others.sort_by_cached_key(|model| model.name.to_lowercase());
        let models: Vec<Model> = others
            .into_iter()
            .chain(codex)
            .map(|model| Model {
                id: model.id.into(),
                label: model.label.into(),
                provider: model.provider.map(Into::into),
                model_name: model.model_name.map(Into::into),
                version: model.version.map(Into::into),
            })
            .collect();
        let first = models.first().map(|model| model.id.clone());
        Self {
            picked: ModelRole::ALL.map(|_| first.clone()),
            models,
        }
    }

    pub fn models(&self) -> &[Model] {
        &self.models
    }

    /// The id of the model picked for `role`.
    pub fn model(&self, role: ModelRole) -> Option<&SharedString> {
        self.picked[role as usize].as_ref()
    }

    pub fn set_model(&mut self, role: ModelRole, id: SharedString, cx: &mut Context<Self>) {
        let picked = &mut self.picked[role as usize];
        if picked.as_ref() != Some(&id) {
            *picked = Some(id);
            cx.notify();
        }
    }
}

// MARK: Store

/// The settings the pages edit, one of each for the app, so they outlive
/// the pages: a stand-in until settings are saved.
#[derive(Clone)]
struct SettingsStore {
    providers: Entity<Providers>,
    project: Entity<ProjectSettings>,
}

impl Global for SettingsStore {}

/// The app's providers and project settings, which the settings pages edit
/// and the agent panel reads.
pub fn settings_store(cx: &mut App) -> (Entity<Providers>, Entity<ProjectSettings>) {
    let SettingsStore { providers, project } = SettingsStore::get(cx);
    (providers, project)
}

impl SettingsStore {
    fn get(cx: &mut App) -> Self {
        if !cx.has_global::<Self>() {
            let store = Self {
                providers: cx.new(|_| Providers::sample()),
                project: cx.new(|_| ProjectSettings::sample()),
            };
            cx.set_global(store);
        }
        cx.global::<Self>().clone()
    }
}

// MARK: Page

/// Handles Open Settings and Open Project Settings on every workspace.
pub fn init(cx: &mut App) {
    cx.observe_new(|workspace: &mut Workspace, _, _| {
        workspace
            .register_action(|workspace, _: &OpenSettings, window, cx| {
                open_settings(workspace, SettingsScope::User, window, cx)
            })
            .register_action(|workspace, _: &OpenProjectSettings, window, cx| {
                open_settings(workspace, SettingsScope::Project, window, cx)
            });
    })
    .detach();
}

/// Zed's Open Settings and Open Project Settings: the page for `scope`,
/// opened in the active pane or shown where it is open.
pub fn open_settings(
    workspace: &mut Workspace,
    scope: SettingsScope,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    workspace.show_or_add_item(
        |page: &SettingsPage| page.scope() == scope,
        |window, cx| SettingsPage::new(scope, window, cx),
        window,
        cx,
    );
}

type ModelSelect = SelectState<SearchableVec<Model>>;

pub struct SettingsPage {
    scope: SettingsScope,
    focus_handle: FocusHandle,
    providers: Entity<Providers>,
    project: Entity<ProjectSettings>,
    /// The project page's model selects, one for each role.
    model_selects: Vec<(ModelRole, Entity<ModelSelect>)>,
    _subscriptions: Vec<Subscription>,
}

impl SettingsPage {
    pub fn new(scope: SettingsScope, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let SettingsStore { providers, project } = SettingsStore::get(cx);
        let mut subscriptions = vec![
            cx.observe(&providers, |_, _, cx| cx.notify()),
            cx.observe(&project, |_, _, cx| cx.notify()),
        ];
        let roles: &[ModelRole] = match scope {
            SettingsScope::User => &[],
            SettingsScope::Project => &ModelRole::ALL,
        };
        let model_selects = roles.iter().map(|&role| {
            let (models, picked) = {
                let project = project.read(cx);
                let picked = project
                    .model(role)
                    .and_then(|id| project.models().iter().position(|model| &model.id == id));
                (project.models().to_vec(), picked)
            };
            let select = cx.new(|cx| {
                SelectState::new(
                    SearchableVec::new(models),
                    picked.map(|row| IndexPath::default().row(row)),
                    window,
                    cx,
                )
            });
            let project = project.downgrade();
            subscriptions.push(cx.subscribe(
                &select,
                move |_, _, event: &SelectEvent<SearchableVec<Model>>, cx| {
                    let SelectEvent::Confirm(Some(id)) = event else {
                        return;
                    };
                    project
                        .update(cx, |project, cx| project.set_model(role, id.clone(), cx))
                        .ok();
                },
            ));
            (role, select)
        });
        let model_selects = model_selects.collect();
        Self {
            scope,
            focus_handle: cx.focus_handle(),
            providers,
            project,
            model_selects,
            _subscriptions: subscriptions,
        }
    }

    pub fn scope(&self) -> SettingsScope {
        self.scope
    }

    /// The providers the Settings page lists.
    pub fn providers(&self) -> &Entity<Providers> {
        &self.providers
    }

    /// The project settings the Project Settings page edits.
    pub fn project(&self) -> &Entity<ProjectSettings> {
        &self.project
    }

    /// Settings' Providers section: a heading with the "Add Provider" button
    /// on its right, then a row for each provider with its kind, a switch
    /// to turn it on or off, its details and its buttons.
    fn render_providers(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        let providers = self.providers.read(cx).providers().to_vec();
        let last = providers.len().saturating_sub(1);
        let rows: Vec<AnyElement> = providers
            .into_iter()
            .enumerate()
            .map(|(ix, provider)| {
                self.render_provider(ix, provider, ix == last, cx)
                    .into_any_element()
            })
            .collect();
        div()
            .debug_selector(|| "providers".into())
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_start()
                    .justify_between()
                    .gap_3()
                    .child(list_page::section_heading(
                        "Providers",
                        Some("Open a provider to update its settings and manage its models."),
                        colors,
                    ))
                    .child(list_page::header_button(
                        "add-provider-button",
                        "Add Provider",
                        colors,
                    )),
            )
            .child(
                list_page::group_rows("providers-list".into(), "Providers", colors).children(rows),
            )
    }

    fn render_provider(
        &self,
        ix: usize,
        provider: Provider,
        last: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        let providers = self.providers.downgrade();
        let id = provider.id.clone();
        let switch = div()
            .id(ElementId::NamedInteger(
                "provider-enabled".into(),
                ix as u64,
            ))
            .debug_selector(move || format!("provider-{ix}-enabled"))
            .role(Role::Switch)
            .aria_label(SharedString::from(format!("{} enabled", provider.label)))
            .aria_toggled(if provider.enabled {
                Toggled::True
            } else {
                Toggled::False
            })
            .focusable()
            .flex_none()
            .rounded_full()
            .cursor_pointer()
            .on_click(move |_, _, cx| {
                providers
                    .update(cx, |providers, cx| providers.toggle(&id, cx))
                    .ok();
            })
            .child(list_page::render_switch(
                format!("provider-{ix}").into(),
                provider.enabled,
                colors,
            ));
        let details: Vec<AnyElement> = provider
            .details
            .iter()
            .map(|(key, value)| {
                div()
                    .w(relative(0.5))
                    .min_w_0()
                    .flex()
                    .gap_1()
                    .pr_3()
                    .child(div().flex_none().text_color(colors.text_muted).child(*key))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_color(colors.text)
                            .child(value.clone()),
                    )
                    .into_any_element()
            })
            .collect();
        let buttons: Vec<AnyElement> = ["Open", "Test", "Sync Models", "Remove"]
            .into_iter()
            .map(|label| {
                list_page::text_button(
                    SharedString::from(format!("provider-{ix}-{label}")),
                    label,
                    colors,
                )
                .into_any_element()
            })
            .collect();
        div()
            .id(ElementId::NamedInteger("provider".into(), ix as u64))
            .debug_selector(move || format!("provider-{ix}"))
            .role(Role::Group)
            .aria_label(provider.label.clone())
            .flex()
            .flex_col()
            .gap_2()
            .px_3()
            .py_2()
            .when(!last, |row| {
                row.border_b_1().border_color(colors.border_variant)
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_color(colors.text)
                            .child(provider.label.clone()),
                    )
                    .child(
                        div()
                            .flex_none()
                            .px_1p5()
                            .rounded(rems(0.25))
                            .bg(colors.element_background)
                            .text_size(theme::TEXT_UI_SM_SIZE)
                            .text_color(colors.text_muted)
                            .child(provider.kind.clone()),
                    )
                    .child(div().flex_1())
                    .child(switch),
            )
            .child(
                div()
                    .debug_selector(move || format!("provider-{ix}-details"))
                    .flex()
                    .flex_wrap()
                    .gap_y_1()
                    .text_size(theme::TEXT_UI_SM_SIZE)
                    .children(details),
            )
            .when_some(provider.error.clone(), |row, error| {
                row.child(
                    div()
                        .text_size(theme::TEXT_UI_SM_SIZE)
                        .text_color(colors.text_muted)
                        .child(error),
                )
            })
            .child(div().flex().gap_1().children(buttons))
    }

    /// A Project Settings section for a model role: its heading over
    /// "Using model:" and a select of the models.
    fn render_model_section(
        role: ModelRole,
        select: &Entity<ModelSelect>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        let name = role.name();
        div()
            .debug_selector(move || name.into())
            .flex()
            .flex_col()
            .gap_2()
            .child(list_page::section_heading(role.title(), None, colors))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_3()
                    .py_2()
                    .rounded(rems(0.375))
                    .border_1()
                    .border_color(colors.border_variant)
                    .child(
                        div()
                            .debug_selector(move || format!("{name}-label"))
                            .flex_none()
                            .text_color(colors.text)
                            .child("Using model:"),
                    )
                    .child(
                        div()
                            .debug_selector(move || format!("{name}-model"))
                            .flex_1()
                            .min_w_0()
                            .child(
                                Select::new(select)
                                    .accessibility_label(format!("{}: using model", role.title()))
                                    .placeholder("Pick a model"),
                            ),
                    ),
            )
    }
}

impl Focusable for SettingsPage {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Item for SettingsPage {
    fn tab_content_text(&self, _: &App) -> SharedString {
        self.scope.title().into()
    }

    fn can_split(&self) -> bool {
        true
    }

    fn clone_on_split(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<Entity<Self>> {
        let scope = self.scope;
        Some(cx.new(|cx| Self::new(scope, window, cx)))
    }
}

impl Render for SettingsPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme::colors(cx);
        let sections: Vec<AnyElement> = match self.scope {
            SettingsScope::User => vec![self.render_providers(cx).into_any_element()],
            SettingsScope::Project => self
                .model_selects
                .clone()
                .iter()
                .map(|(role, select)| {
                    Self::render_model_section(*role, select, cx).into_any_element()
                })
                .collect(),
        };
        div()
            .id("settings-page")
            .track_focus(&self.focus_handle)
            .size_full()
            .child(list_page::render_page(
                match self.scope {
                    SettingsScope::User => "settings",
                    SettingsScope::Project => "project-settings",
                },
                self.scope.title(),
                Some(self.scope.summary().into()),
                None,
                sections,
                colors,
            ))
    }
}
