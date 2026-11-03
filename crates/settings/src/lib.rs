//! The settings pages that the app menu's Settings submenu opens, as Zed's
//! Open Settings and Open Project Settings do: a tab for each, shown again
//! rather than opened twice.
//!
//! Settings holds the user's settings for every project ([`UserSettings`]),
//! kept in the database as they change, then the providers, as the web
//! app's `/providers` page lists them, each switched on or off. Project
//! Settings holds the models that make AI suggestions and that AI
//! Classifiers and Analysis or transformation use by default, picked from
//! the models the web app's project creation page offers. The providers
//! and models are local for now: [`SAMPLE_PROVIDERS`] and [`SAMPLE_MODELS`]
//! are copies of the server's `/api/provider-connections` and
//! `/api/models`, and what is picked lives in entities that outlive the
//! pages. Nothing here talks to the API. [`init`] lets each workspace open
//! the pages.
//!
//! It depends on `db`, `ui` and `workspace`.

mod page;

use db::Db;
use gpui_kit::component::IndexPath;
use gpui_kit::component::select::{SearchableVec, Select, SelectEvent, SelectItem, SelectState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde::{Deserialize, Serialize};
use ui::{list_page, select, theme};
use workspace::{
    Item, Workspace,
    actions::app::{OpenProjectSettings, OpenSettings},
};

pub use page::{CONTINUE_PLAYING_LABEL, SettingsPage, init, open_settings};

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
    /// Analysis or transformation, by default.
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
            Self::DefaultAiAnalysis => "Default Analysis or transformation model",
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

// MARK: User

/// The key the database keeps the user's settings under, as JSON.
pub const USER_SETTINGS_KEY: &str = "settings:user";

/// The user's settings, for every project: read from the database ([`Db`])
/// as the app first needs them, and kept there as each changes. A setting
/// the database doesn't hold yet is its default.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UserSettings {
    /// Whether a project that was playing when it closed, or when the app
    /// quit, plays again as it opens. On by default.
    pub continue_playing: bool,
}

impl Default for UserSettings {
    fn default() -> Self {
        Self {
            continue_playing: true,
        }
    }
}

impl UserSettings {
    /// What the database keeps, or the defaults without one, or where it
    /// keeps nothing that reads.
    fn load(cx: &App) -> Self {
        Db::global(cx)
            .and_then(|db| db.session(USER_SETTINGS_KEY))
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_default()
    }

    /// Keeps them in the database.
    fn save(&self, cx: &App) {
        let Some(db) = Db::global(cx) else {
            return;
        };
        match serde_json::to_string(self) {
            Ok(json) => db.put_session(USER_SETTINGS_KEY, json),
            Err(err) => eprintln!("forska: couldn't keep the settings: {err}"),
        }
    }

    pub fn set_continue_playing(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.continue_playing != on {
            self.continue_playing = on;
            self.save(cx);
            cx.notify();
        }
    }
}

/// The user's settings, which the Settings page edits.
pub fn user_settings(cx: &mut App) -> Entity<UserSettings> {
    SettingsStore::get(cx).user
}

/// Whether a project that was playing when it closed plays again as it
/// opens ([`UserSettings::continue_playing`]).
pub fn continue_playing(cx: &mut App) -> bool {
    user_settings(cx).read(cx).continue_playing
}

// MARK: Store

/// The settings the pages edit, one of each for the app, so they outlive
/// the pages: the user's, kept in the database, and the providers and
/// project settings, a stand-in until they are saved.
#[derive(Clone)]
struct SettingsStore {
    user: Entity<UserSettings>,
    providers: Entity<Providers>,
    project: Entity<ProjectSettings>,
}

impl Global for SettingsStore {}

/// The app's providers and project settings, which the settings pages edit
/// and the agent panel reads.
pub fn settings_store(cx: &mut App) -> (Entity<Providers>, Entity<ProjectSettings>) {
    let SettingsStore {
        providers, project, ..
    } = SettingsStore::get(cx);
    (providers, project)
}

impl SettingsStore {
    fn get(cx: &mut App) -> Self {
        if !cx.has_global::<Self>() {
            let user = UserSettings::load(cx);
            let store = Self {
                user: cx.new(|_| user),
                providers: cx.new(|_| Providers::sample()),
                project: cx.new(|_| ProjectSettings::sample()),
            };
            cx.set_global(store);
        }
        cx.global::<Self>().clone()
    }
}

#[cfg(test)]
mod tests {
    use db::Db;
    use gpui_kit::TestAppContext;

    use super::{SettingsStore, USER_SETTINGS_KEY, continue_playing, user_settings};

    #[gpui_kit::test]
    fn the_user_settings_are_kept_in_the_database(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(db::FILE_NAME);
        let launch = |cx: &mut TestAppContext| {
            let db = Db::open(&path).unwrap();
            cx.update(|cx| db.clone().set_global(cx));
            db
        };

        // "Continue playing on open" is on until it is turned off.
        let db = launch(cx);
        assert!(cx.update(continue_playing));
        cx.update(|cx| {
            user_settings(cx).update(cx, |user, cx| user.set_continue_playing(false, cx))
        });
        assert!(!cx.update(continue_playing));

        // After a relaunch it is still off.
        assert!(db.flush(std::time::Duration::from_secs(5)));
        cx.update(|cx| {
            cx.remove_global::<SettingsStore>();
            Db::remove_global(cx);
        });
        drop(db);
        let db = launch(cx);
        assert!(!cx.update(continue_playing));
        assert_eq!(
            db.session(USER_SETTINGS_KEY).as_deref(),
            Some(r#"{"continue_playing":false}"#)
        );
    }
}
