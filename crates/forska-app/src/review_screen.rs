//! The project review screen: the "Assessed by LLM" article list beside the
//! selected article and its LLM assessment.

use std::{
    collections::{HashMap, HashSet, VecDeque},
    env,
    sync::Arc,
    time::{Duration, Instant},
};

use forska_api::{
    ApiError, Backend, HttpBackend, ListQuery, LlmStatus, Project, ReviewsWarnings,
    demo::DemoBackend,
};
use gpui_kit::component::{
    ActiveTheme as _, IndexPath, Sizable as _, StyledExt as _,
    button::{Button, ButtonVariants as _},
    checkbox::Checkbox,
    h_flex, h_resizable,
    input::{Input, InputEvent, InputState},
    resizable::resizable_panel,
    select::{Select, SelectEvent, SelectItem, SelectState},
    tab::{Tab, TabBar},
    table::{DataTable, TableEvent, TableState},
    v_flex,
};
use gpui_kit::{prelude::FluentBuilder as _, *};

use crate::{
    FocusSearch, NextArticle, NextJudgment, NextQuote, PrevArticle, PrevJudgment, ReloadList,
    ToggleArticleTab,
    articles_table::ArticlesDelegate,
    detail::{
        ArticleTab, DetailHost, DetailOutcome, ShownArticle, render_article_panel,
        render_assessment_panel, render_message,
    },
    format::{RowView, group_thousands},
};

/// Details kept in memory, most recently used first.
const DETAIL_CACHE_SIZE: usize = 128;
/// How long the selection must rest before its detail is requested, so
/// holding an arrow key does not queue a request per row.
const DETAIL_DEBOUNCE: Duration = Duration::from_millis(50);
/// The `secondary` modifier of the key bindings, as written in hints.
#[cfg(target_os = "macos")]
const MOD_KEY: &str = "⌘";
#[cfg(not(target_os = "macos"))]
const MOD_KEY: &str = "Ctrl+";

#[derive(Clone)]
pub struct ProjectItem {
    id: SharedString,
    name: SharedString,
}

impl SelectItem for ProjectItem {
    type Value = SharedString;

    fn title(&self) -> SharedString {
        self.name.clone()
    }

    fn value(&self) -> &Self::Value {
        &self.id
    }
}

enum Connection {
    Connecting,
    Connected,
    Failed(String),
}

enum DetailStatus {
    Empty,
    Loading,
    Shown,
    Message(String),
}

#[derive(Default)]
struct Metrics {
    first_rows_ms: Option<f64>,
    page_ms: Option<f64>,
    page_rows: usize,
    detail: Option<(f64, f64, bool)>,
}

pub struct ReviewScreen {
    started: Instant,
    backend: Option<Arc<dyn Backend>>,
    base_url: Option<String>,
    connection: Connection,
    projects: Vec<Project>,
    project_select: Entity<SelectState<Vec<ProjectItem>>>,
    project_id: Option<String>,
    warnings: Option<ReviewsWarnings>,
    search_input: Entity<InputState>,
    llm_status: LlmStatus,
    duplicates_only: bool,
    conflicts_only: bool,
    query: Option<ListQuery>,
    generation: u64,
    table: Entity<TableState<ArticlesDelegate>>,
    total_count: Option<u64>,
    list_error: Option<String>,
    detail_cache: HashMap<String, DetailOutcome>,
    detail_order: VecDeque<String>,
    prefetching: HashSet<String>,
    current_article: Option<String>,
    detail_status: DetailStatus,
    shown: Option<ShownArticle>,
    tab: ArticleTab,
    metrics: Metrics,
    list_focus: FocusHandle,
    _detail_task: Task<()>,
    _connect_task: Task<()>,
    _poll_task: Task<()>,
    _subscriptions: Vec<Subscription>,
}

impl DetailHost for ReviewScreen {
    fn shown(&mut self) -> Option<&mut ShownArticle> {
        self.shown.as_mut()
    }
}

impl ReviewScreen {
    pub fn new(started: Instant, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let screen = cx.entity().downgrade();
        let table = cx.new(|cx| {
            TableState::new(ArticlesDelegate::new(screen), window, cx)
                .col_movable(false)
                .sortable(false)
        });
        let project_select = cx.new(|cx| SelectState::new(Vec::new(), None, window, cx));
        let search_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Search titles, then press Enter")
                .clean_on_escape()
        });
        let subscriptions = vec![
            cx.subscribe_in(&table, window, |this, _, event: &TableEvent, window, cx| {
                if let TableEvent::SelectRow(ix) = event {
                    this.on_row_selected(*ix, window, cx);
                }
            }),
            cx.subscribe_in(
                &search_input,
                window,
                |this, _, event: &InputEvent, _, cx| {
                    if let InputEvent::PressEnter { .. } = event {
                        this.apply_filters(cx);
                    }
                },
            ),
            cx.subscribe_in(
                &project_select,
                window,
                |this, _, event: &SelectEvent<Vec<ProjectItem>>, _, cx| {
                    let SelectEvent::Confirm(Some(id)) = event else {
                        return;
                    };
                    this.select_project(id.to_string(), cx);
                },
            ),
        ];
        let mut this = Self {
            started,
            backend: None,
            base_url: None,
            connection: Connection::Connecting,
            projects: Vec::new(),
            project_select,
            project_id: None,
            warnings: None,
            search_input,
            llm_status: LlmStatus::Complete,
            duplicates_only: false,
            conflicts_only: false,
            query: None,
            generation: 0,
            table,
            total_count: None,
            list_error: None,
            detail_cache: HashMap::new(),
            detail_order: VecDeque::new(),
            prefetching: HashSet::new(),
            current_article: None,
            detail_status: DetailStatus::Empty,
            shown: None,
            tab: ArticleTab::Summary,
            metrics: Metrics::default(),
            list_focus: cx.focus_handle(),
            _detail_task: Task::ready(()),
            _connect_task: Task::ready(()),
            _poll_task: Task::ready(()),
            _subscriptions: subscriptions,
        };
        this.connect(window, cx);
        this
    }

    /// `FORSKA_DEMO=<articles>` uses synthetic data; otherwise the HTTP API.
    fn choose_backend() -> (Arc<dyn Backend>, Option<String>) {
        if let Ok(value) = env::var("FORSKA_DEMO") {
            let count = value.trim().parse().unwrap_or(50_000);
            let latency = env::var("FORSKA_DEMO_LATENCY_MS")
                .ok()
                .and_then(|ms| ms.trim().parse().ok())
                .map(Duration::from_millis)
                .unwrap_or_default();
            return (Arc::new(DemoBackend::new(count, latency)), None);
        }
        let backend = HttpBackend::discover();
        let base_url = backend.base_url().to_string();
        (Arc::new(backend), Some(base_url))
    }

    fn connect(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.connection = Connection::Connecting;
        cx.notify();
        self._connect_task = cx.spawn_in(window, async move |this, cx| {
            let (backend, base_url, projects) = cx
                .background_executor()
                .spawn(async move {
                    let (backend, base_url) = Self::choose_backend();
                    let projects = backend.projects();
                    (backend, base_url, projects)
                })
                .await;
            this.update_in(cx, |this, window, cx| {
                this.backend = Some(backend);
                this.base_url = base_url;
                match projects {
                    Ok(projects) => this.on_projects(projects, window, cx),
                    Err(error) => this.connection = Connection::Failed(error.to_string()),
                }
                cx.notify();
            })
            .ok();
        });
    }

    fn on_projects(&mut self, projects: Vec<Project>, window: &mut Window, cx: &mut Context<Self>) {
        self.connection = Connection::Connected;
        let wanted = env::var("FORSKA_PROJECT_ID").ok();
        let selected = projects
            .iter()
            .position(|p| Some(&p.id) == wanted.as_ref())
            .or((!projects.is_empty()).then_some(0));
        let items: Vec<ProjectItem> = projects
            .iter()
            .map(|p| ProjectItem {
                id: p.id.clone().into(),
                name: p.name.clone().into(),
            })
            .collect();
        self.project_select.update(cx, |select, cx| {
            select.set_items(items, window, cx);
            if let Some(ix) = selected {
                select.set_selected_index(Some(IndexPath::default().row(ix)), window, cx);
            }
        });
        self.projects = projects;
        if let Some(ix) = selected {
            let id = self.projects[ix].id.clone();
            self.select_project(id, cx);
        }
        self.table.read(cx).focus_handle(cx).focus(window, cx);
        self.start_polling(cx);
    }

    fn select_project(&mut self, project_id: String, cx: &mut Context<Self>) {
        if self.project_id.as_deref() == Some(project_id.as_str()) {
            return;
        }
        self.project_id = Some(project_id.clone());
        self.query = None;
        self.warnings = None;
        self.clear_detail();
        self.fetch_warnings(project_id, cx);
        cx.notify();
    }

    fn clear_detail(&mut self) {
        self.current_article = None;
        self.shown = None;
        self.detail_status = DetailStatus::Empty;
        self.detail_cache.clear();
        self.detail_order.clear();
    }

    fn fetch_warnings(&mut self, project_id: String, cx: &mut Context<Self>) {
        let Some(backend) = self.backend.clone() else {
            return;
        };
        cx.spawn(async move |this, cx| {
            let id = project_id.clone();
            let result = cx
                .background_executor()
                .spawn(async move { backend.warnings(&id) })
                .await;
            this.update(cx, |this, cx| this.on_warnings(project_id, result, cx))
                .ok();
        })
        .detach();
    }

    fn on_warnings(
        &mut self,
        project_id: String,
        result: forska_api::Result<ReviewsWarnings>,
        cx: &mut Context<Self>,
    ) {
        if self.project_id.as_deref() != Some(project_id.as_str()) {
            return;
        }
        match result {
            Ok(warnings) => {
                let readable = warnings.is_readable();
                self.warnings = Some(warnings);
                let loaded_for_project = self
                    .query
                    .as_ref()
                    .is_some_and(|query| query.project_id == project_id);
                if readable && !loaded_for_project {
                    self.apply_filters(cx);
                }
            }
            Err(error) => self.list_error = Some(error.to_string()),
        }
        cx.notify();
    }

    /// Polls index readiness: every 5 s while the index is not readable,
    /// every 30 s otherwise.
    fn start_polling(&mut self, cx: &mut Context<Self>) {
        self._poll_task = cx.spawn(async move |this, cx| {
            loop {
                let Ok(interval) = this.read_with(cx, |this, _| {
                    let readable = this.warnings.as_ref().is_some_and(|w| w.is_readable());
                    Duration::from_secs(if readable { 30 } else { 5 })
                }) else {
                    break;
                };
                cx.background_executor().timer(interval).await;
                let Ok(Some(project_id)) = this.read_with(cx, |this, _| this.project_id.clone())
                else {
                    break;
                };
                if this
                    .update(cx, |this, cx| this.fetch_warnings(project_id, cx))
                    .is_err()
                {
                    break;
                }
            }
        });
    }

    /// Rebuilds the query from the filter controls and reloads the list.
    fn apply_filters(&mut self, cx: &mut Context<Self>) {
        let Some(project_id) = self.project_id.clone() else {
            return;
        };
        let search = self.search_input.read(cx).value().trim().to_string();
        let mut query = ListQuery::new(project_id);
        query.search = (!search.is_empty()).then_some(search);
        query.llm_status = self.llm_status;
        query.duplicates_only = self.duplicates_only;
        query.conflicts_only = self.conflicts_only;
        self.query = Some(query);
        self.reload_list(cx);
    }

    fn reload_list(&mut self, cx: &mut Context<Self>) {
        if self.query.is_none() {
            return;
        }
        self.generation += 1;
        let generation = self.generation;
        self.total_count = None;
        self.list_error = None;
        self.table.update(cx, |table, cx| {
            table.delegate_mut().reset(generation);
            table.clear_selection(cx);
            table.scroll_to_row(0, cx);
            cx.notify();
        });
        self.fetch_page(generation, None, cx);
        cx.notify();
    }

    /// Fetches one page of rows. Called from the table's `load_more` while
    /// the table is being updated, so it must not update the table itself.
    pub fn fetch_page(&mut self, generation: u64, cursor: Option<String>, cx: &mut Context<Self>) {
        let (Some(backend), Some(query)) = (self.backend.clone(), self.query.clone()) else {
            return;
        };
        let first_page = cursor.is_none();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let started = Instant::now();
                    let page = backend.articles(&query, cursor.as_deref())?;
                    let readiness = page.detail_readiness.clone();
                    let rows: Vec<RowView> = page
                        .data
                        .iter()
                        .map(|row| RowView::new(row, readiness.as_deref()))
                        .collect();
                    Ok::<_, ApiError>((rows, page.next_cursor, elapsed_ms(started)))
                })
                .await;
            this.update(cx, |this, cx| {
                this.on_page(generation, first_page, result, cx)
            })
            .ok();
        })
        .detach();
    }

    fn on_page(
        &mut self,
        generation: u64,
        first_page: bool,
        result: forska_api::Result<(Vec<RowView>, Option<String>, f64)>,
        cx: &mut Context<Self>,
    ) {
        if generation != self.generation {
            return;
        }
        match result {
            Ok((rows, next_cursor, fetch_ms)) => {
                let has_rows = !rows.is_empty();
                self.metrics.page_ms = Some(fetch_ms);
                self.metrics.page_rows = rows.len();
                self.table.update(cx, |table, cx| {
                    table.delegate_mut().append(generation, rows, next_cursor);
                    cx.notify();
                });
                if first_page {
                    if self.metrics.first_rows_ms.is_none() && has_rows {
                        let ms = elapsed_ms(self.started);
                        self.metrics.first_rows_ms = Some(ms);
                        eprintln!("forska: first rows {ms:.0} ms after launch");
                    }
                    self.fetch_count(generation, cx);
                    if has_rows {
                        self.table
                            .update(cx, |table, cx| table.set_selected_row(0, cx));
                    }
                }
            }
            Err(ApiError::CursorInvalid) => self.reload_list(cx),
            Err(error) => {
                self.list_error = Some(error.to_string());
                self.table.update(cx, |table, cx| {
                    table.delegate_mut().finish_with_error(generation);
                    cx.notify();
                });
            }
        }
        cx.notify();
    }

    fn fetch_count(&mut self, generation: u64, cx: &mut Context<Self>) {
        let (Some(backend), Some(query)) = (self.backend.clone(), self.query.clone()) else {
            return;
        };
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { backend.count(&query) })
                .await;
            this.update(cx, |this, cx| {
                if generation != this.generation {
                    return;
                }
                if let Ok(count) = result.as_ref()
                    && count.error.is_none()
                {
                    this.total_count = count.total_count;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    fn on_row_selected(&mut self, ix: usize, _: &mut Window, cx: &mut Context<Self>) {
        let (id, next_id) = {
            let rows = &self.table.read(cx).delegate().rows;
            let Some(row) = rows.get(ix) else { return };
            (row.id.clone(), rows.get(ix + 1).map(|row| row.id.clone()))
        };
        self.show_article(id, cx);
        if let Some(next_id) = next_id {
            self.prefetch(next_id, cx);
        }
    }

    fn cache_detail(&mut self, id: String, outcome: DetailOutcome) {
        self.detail_order.retain(|cached| cached != &id);
        self.detail_order.push_front(id.clone());
        self.detail_cache.insert(id, outcome);
        while self.detail_order.len() > DETAIL_CACHE_SIZE {
            if let Some(evicted) = self.detail_order.pop_back() {
                self.detail_cache.remove(&evicted);
            }
        }
    }

    fn show_article(&mut self, id: String, cx: &mut Context<Self>) {
        if self.current_article.as_deref() == Some(id.as_str()) {
            return;
        }
        self.current_article = Some(id.clone());
        if let Some(outcome) = self.detail_cache.get(&id).cloned() {
            self._detail_task = Task::ready(());
            self.apply_detail(outcome, true, cx);
            return;
        }
        self.detail_status = DetailStatus::Loading;
        cx.notify();
        let (Some(backend), Some(project_id)) = (self.backend.clone(), self.project_id.clone())
        else {
            return;
        };
        // Replacing the task cancels the previous article's pending request.
        self._detail_task = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(DETAIL_DEBOUNCE).await;
            let article_id = id.clone();
            let result = cx
                .background_executor()
                .spawn(async move { fetch_detail(&*backend, &project_id, &article_id) })
                .await;
            this.update(cx, |this, cx| {
                match result {
                    Ok(outcome) => {
                        this.cache_detail(id.clone(), outcome.clone());
                        if this.current_article.as_deref() == Some(id.as_str()) {
                            this.apply_detail(outcome, false, cx);
                        }
                    }
                    Err(error) => {
                        if this.current_article.as_deref() == Some(id.as_str()) {
                            this.shown = None;
                            this.detail_status =
                                DetailStatus::Message(format!("Error loading article: {error}"));
                        }
                    }
                }
                cx.notify();
            })
            .ok();
        });
    }

    fn prefetch(&mut self, id: String, cx: &mut Context<Self>) {
        if self.detail_cache.contains_key(&id) || !self.prefetching.insert(id.clone()) {
            return;
        }
        let (Some(backend), Some(project_id)) = (self.backend.clone(), self.project_id.clone())
        else {
            return;
        };
        cx.spawn(async move |this, cx| {
            let article_id = id.clone();
            let result = cx
                .background_executor()
                .spawn(async move { fetch_detail(&*backend, &project_id, &article_id) })
                .await;
            this.update(cx, |this, _| {
                this.prefetching.remove(&id);
                if let Ok(outcome) = result {
                    this.cache_detail(id, outcome);
                }
            })
            .ok();
        })
        .detach();
    }

    fn apply_detail(&mut self, outcome: DetailOutcome, cached: bool, cx: &mut Context<Self>) {
        if let Some(previous) = &self.shown {
            self.tab = previous.tab;
        }
        match outcome {
            DetailOutcome::Ready(data) => {
                self.metrics.detail = Some((data.fetch_ms, data.prepare_ms, cached));
                self.shown = Some(ShownArticle::new(data, self.tab, cx));
                self.detail_status = DetailStatus::Shown;
            }
            DetailOutcome::Unavailable(reason) => {
                self.shown = None;
                self.detail_status = DetailStatus::Message(format!(
                    "Review details are unavailable while the review index catches up: {reason}."
                ));
            }
            DetailOutcome::Archived(message) => {
                self.shown = None;
                self.detail_status = DetailStatus::Message(format!("Archived project. {message}"));
            }
        }
        cx.notify();
    }

    fn move_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
        self.table.update(cx, |table, cx| {
            let count = table.delegate().rows.len();
            if count == 0 {
                return;
            }
            let next = match table.selected_row() {
                Some(ix) => (ix as isize + delta).clamp(0, count as isize - 1) as usize,
                None => 0,
            };
            table.set_selected_row(next, cx);
        });
    }

    fn next_article(&mut self, _: &NextArticle, _: &mut Window, cx: &mut Context<Self>) {
        self.move_selection(1, cx);
    }

    fn prev_article(&mut self, _: &PrevArticle, _: &mut Window, cx: &mut Context<Self>) {
        self.move_selection(-1, cx);
    }

    fn toggle_tab(&mut self, _: &ToggleArticleTab, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(shown) = self.shown.as_mut()
            && shown.full_text.is_some()
        {
            shown.tab = match shown.tab {
                ArticleTab::Summary => ArticleTab::FullText,
                ArticleTab::FullText => ArticleTab::Summary,
            };
            cx.notify();
        }
    }

    fn next_judgment(&mut self, _: &NextJudgment, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(shown) = self.shown.as_mut() {
            shown.step_judgment(1, cx);
            cx.notify();
        }
    }

    fn prev_judgment(&mut self, _: &PrevJudgment, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(shown) = self.shown.as_mut() {
            shown.step_judgment(-1, cx);
            cx.notify();
        }
    }

    fn next_quote(&mut self, _: &NextQuote, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(shown) = self.shown.as_mut() {
            shown.reveal_next_quote(cx);
            cx.notify();
        }
    }

    fn focus_search(&mut self, _: &FocusSearch, window: &mut Window, cx: &mut Context<Self>) {
        self.search_input
            .update(cx, |input, cx| input.focus(window, cx));
    }

    fn reload(&mut self, _: &ReloadList, window: &mut Window, cx: &mut Context<Self>) {
        match self.connection {
            Connection::Failed(_) => self.connect(window, cx),
            _ => {
                self.detail_cache.clear();
                self.detail_order.clear();
                self.current_article = None;
                self.reload_list(cx);
            }
        }
    }

    fn render_toolbar(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let count_label = match (self.total_count, self.query.is_some()) {
            (_, false) => String::new(),
            (Some(total), true) => format!(
                "Showing {} of {}",
                group_thousands(self.table.read(cx).delegate().rows.len() as u64),
                group_thousands(total)
            ),
            (None, true) => format!(
                "Showing {}",
                group_thousands(self.table.read(cx).delegate().rows.len() as u64)
            ),
        };
        h_flex()
            .flex_shrink_0()
            .gap_3()
            .px_3()
            .py_2()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                div().w(px(260.)).flex_shrink_0().child(
                    Select::new(&self.project_select)
                        .small()
                        .placeholder("Choose a project"),
                ),
            )
            .child(
                div()
                    .w(px(300.))
                    .flex_shrink_0()
                    .child(Input::new(&self.search_input).small().cleanable(true)),
            )
            .child(
                TabBar::new("llm-status")
                    .segmented()
                    .small()
                    .selected_index(match self.llm_status {
                        LlmStatus::Complete => 0,
                        LlmStatus::Both => 1,
                        LlmStatus::Partial => 2,
                    })
                    .child(Tab::new().label("Complete"))
                    .child(Tab::new().label("Both"))
                    .child(Tab::new().label("Partial"))
                    .on_click(cx.listener(|this, ix: &usize, _, cx| {
                        this.llm_status = match ix {
                            1 => LlmStatus::Both,
                            2 => LlmStatus::Partial,
                            _ => LlmStatus::Complete,
                        };
                        this.apply_filters(cx);
                    })),
            )
            .child(
                Checkbox::new("duplicates-only")
                    .label("Duplicates")
                    .checked(self.duplicates_only)
                    .on_click(cx.listener(|this, checked: &bool, _, cx| {
                        this.duplicates_only = *checked;
                        this.apply_filters(cx);
                    })),
            )
            .child(
                Checkbox::new("conflicts-only")
                    .label("Conflicts")
                    .checked(self.conflicts_only)
                    .on_click(cx.listener(|this, checked: &bool, _, cx| {
                        this.conflicts_only = *checked;
                        this.apply_filters(cx);
                    })),
            )
            .child(div().flex_1())
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(count_label),
            )
            .child(
                Button::new("reload")
                    .ghost()
                    .small()
                    .label("Reload")
                    .tooltip(format!("Reload the list ({MOD_KEY}R)"))
                    .on_click(
                        cx.listener(|this, _, window, cx| this.reload(&ReloadList, window, cx)),
                    ),
            )
    }

    fn render_banner(&self, cx: &App) -> Option<impl IntoElement> {
        let message = if let Some(error) = &self.list_error {
            error.clone()
        } else {
            let warnings = self.warnings.as_ref()?;
            if !warnings.is_readable() {
                "The review index is being built. The list loads when it is readable.".to_string()
            } else if warnings.is_refreshing() {
                let coverage = warnings.indexing.coverage.as_ref();
                match coverage.and_then(|c| c.row_ready_article_count.zip(c.total_article_count)) {
                    Some((ready, total)) => format!(
                        "The review index is refreshing ({} of {} articles ready). Reload to see updates.",
                        group_thousands(ready),
                        group_thousands(total)
                    ),
                    None => "The review index is refreshing. Reload to see updates.".to_string(),
                }
            } else {
                return None;
            }
        };
        let is_error = self.list_error.is_some();
        Some(
            div()
                .flex_shrink_0()
                .px_3()
                .py_1p5()
                .text_sm()
                .bg(if is_error {
                    cx.theme().danger.opacity(0.12)
                } else {
                    cx.theme().warning.opacity(0.15)
                })
                .child(message),
        )
    }

    fn render_status_bar(&self, cx: &App) -> impl IntoElement {
        let mut parts: Vec<String> = Vec::new();
        if let Some(backend) = &self.backend {
            parts.push(backend.describe());
        }
        if let Some(ms) = self.metrics.first_rows_ms {
            parts.push(format!("first rows {ms:.0} ms after launch"));
        }
        if let Some(ms) = self.metrics.page_ms {
            parts.push(format!(
                "last page {} rows in {ms:.0} ms",
                self.metrics.page_rows
            ));
        }
        if let Some((fetch_ms, prepare_ms, cached)) = self.metrics.detail {
            parts.push(if cached {
                "detail from cache".to_string()
            } else {
                format!("detail {fetch_ms:.0} ms + prepare {prepare_ms:.1} ms")
            });
        }
        if let Some(mb) = peak_rss_mb() {
            parts.push(format!("peak RSS {mb:.0} MB"));
        }
        h_flex()
            .flex_shrink_0()
            .px_3()
            .py_1()
            .gap_4()
            .border_t_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().muted.opacity(0.4))
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child(parts.join("  ·  "))
            .child(div().flex_1())
            .child(format!(
                "j/k article · [/] judgment · q next quote · t full text · {MOD_KEY}F search · {MOD_KEY}R reload"
            ))
    }

    fn render_detail(&mut self, cx: &mut Context<Self>) -> (AnyElement, AnyElement) {
        let loading = matches!(self.detail_status, DetailStatus::Loading);
        match (&self.detail_status, &self.shown) {
            (DetailStatus::Message(message), _) => {
                (render_message(message.clone(), cx), render_message("", cx))
            }
            (DetailStatus::Empty, _) | (DetailStatus::Loading, None) => {
                let message = if loading {
                    "Loading article…"
                } else {
                    "Select an article"
                };
                (render_message(message, cx), render_message("", cx))
            }
            (DetailStatus::Shown | DetailStatus::Loading, Some(shown)) => {
                // While the next article loads, the previous one stays, dimmed.
                let article = div()
                    .size_full()
                    .when(loading, |this| this.opacity(0.5))
                    .child(render_article_panel(shown, self.base_url.as_deref(), cx))
                    .into_any_element();
                let assessment = div()
                    .size_full()
                    .when(loading, |this| this.opacity(0.5))
                    .child(render_assessment_panel(shown, cx))
                    .into_any_element();
                (article, assessment)
            }
            (DetailStatus::Shown, None) => (render_message("", cx), render_message("", cx)),
        }
    }
}

impl Render for ReviewScreen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match &self.connection {
            Connection::Connecting => render_message("Connecting to forska.ai…", cx),
            Connection::Failed(error) => v_flex()
                .size_full()
                .items_center()
                .justify_center()
                .gap_3()
                .child(
                    div()
                        .text_lg()
                        .font_semibold()
                        .child("Could not connect to forska.ai"),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(error.clone()),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(
                            "Start the server with `bun run dev:server` in forska.ai, set \
                             FORSKA_API_URL, or run with FORSKA_DEMO=50000 for demo data.",
                        ),
                )
                .child(
                    Button::new("retry")
                        .primary()
                        .label("Retry")
                        .on_click(cx.listener(|this, _, window, cx| this.connect(window, cx))),
                )
                .into_any_element(),
            Connection::Connected => {
                let (article, assessment) = self.render_detail(cx);
                div()
                    .flex_1()
                    .min_h_0()
                    .key_context("ArticleList")
                    .track_focus(&self.list_focus)
                    .on_action(cx.listener(Self::next_article))
                    .on_action(cx.listener(Self::prev_article))
                    .on_action(cx.listener(Self::toggle_tab))
                    .on_action(cx.listener(Self::next_judgment))
                    .on_action(cx.listener(Self::prev_judgment))
                    .on_action(cx.listener(Self::next_quote))
                    .child(
                        h_resizable("review-panels")
                            .child(
                                resizable_panel()
                                    .size(px(640.))
                                    .size_range(px(320.)..px(1400.))
                                    .child(
                                        DataTable::new(&self.table).stripe(true).bordered(false),
                                    ),
                            )
                            .child(
                                resizable_panel()
                                    .size_range(px(320.)..Pixels::MAX)
                                    .child(article),
                            )
                            .child(
                                resizable_panel()
                                    .size(px(380.))
                                    .size_range(px(260.)..px(800.))
                                    .child(assessment),
                            ),
                    )
                    .into_any_element()
            }
        };
        let connected = matches!(self.connection, Connection::Connected);
        v_flex()
            .size_full()
            .key_context("ReviewScreen")
            .on_action(cx.listener(Self::focus_search))
            .on_action(cx.listener(Self::reload))
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .when(connected, |this| this.child(self.render_toolbar(cx)))
            .when_some(self.render_banner(cx), |this, banner| this.child(banner))
            .child(div().flex_1().min_h_0().flex().flex_col().child(body))
            .child(self.render_status_bar(cx))
    }
}

fn fetch_detail(
    backend: &dyn Backend,
    project_id: &str,
    article_id: &str,
) -> forska_api::Result<DetailOutcome> {
    let started = Instant::now();
    let response = backend.detail(project_id, article_id)?;
    Ok(DetailOutcome::prepare(response, elapsed_ms(started)))
}

fn elapsed_ms(started: Instant) -> f64 {
    started.elapsed().as_secs_f64() * 1000.0
}

/// Peak resident set size of this process.
#[cfg(unix)]
fn peak_rss_mb() -> Option<f64> {
    let mut usage = std::mem::MaybeUninit::<libc::rusage>::zeroed();
    // SAFETY: getrusage fills the struct it is given.
    let result = unsafe { libc::getrusage(libc::RUSAGE_SELF, usage.as_mut_ptr()) };
    if result != 0 {
        return None;
    }
    // SAFETY: getrusage succeeded, so the struct is initialized.
    let max_rss = unsafe { usage.assume_init() }.ru_maxrss as f64;
    // macOS reports bytes, Linux kilobytes.
    Some(if cfg!(target_os = "macos") {
        max_rss / 1024.0 / 1024.0
    } else {
        max_rss / 1024.0
    })
}

/// Peak working set of this process, the Windows counterpart of peak RSS.
#[cfg(windows)]
fn peak_rss_mb() -> Option<f64> {
    use windows_sys::Win32::System::ProcessStatus::{
        GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    let mut counters = std::mem::MaybeUninit::<PROCESS_MEMORY_COUNTERS>::zeroed();
    let size = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    // SAFETY: GetProcessMemoryInfo fills at most `size` bytes of the struct it
    // is given, and the current-process pseudo handle needs no closing.
    let ok = unsafe { GetProcessMemoryInfo(GetCurrentProcess(), counters.as_mut_ptr(), size) };
    if ok == 0 {
        return None;
    }
    // SAFETY: GetProcessMemoryInfo succeeded, so the struct is initialized.
    let peak = unsafe { counters.assume_init() }.PeakWorkingSetSize as f64;
    Some(peak / 1024.0 / 1024.0)
}

#[cfg(not(any(unix, windows)))]
fn peak_rss_mb() -> Option<f64> {
    None
}
