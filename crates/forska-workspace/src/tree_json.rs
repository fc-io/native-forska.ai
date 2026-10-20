//! The 🔬 tab's layout as JSON, which the `{}` button in the 🔬 page's top
//! right corner shows in the page's place, under the strip of buttons: the
//! rows from the top, each with its id, name and kind, and its boxes, the
//! data sources switched on on the data sources' row, and the prompts an AI
//! filter or AI analysis row includes.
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
//!       "id": 2,
//!       "name": "2 Retinol Uppsala",
//!       "kind": "ai_filter",
//!       "prompts": [
//!         "4530d7df-19f1-42ad-8d60-7d2e6498c29a"
//!       ]
//!     },
//!     {
//!       "id": 4,
//!       "name": "4 Thiamine Sorbonne",
//!       "kind": null
//!     }
//!   ]
//! }
//! ```
//!
//! The first row is the data sources' and no other is; at least one row
//! follows it, and each id is its row's own, up to [`MAX_ROW_ID`].
//! `"kind"` is `"data_sources"`, `"ai_filter"`, `"ai_analysis"` or, for a
//! new row that offers both, `null`. The data sources' row lists the routes of the
//! sources that are on in `"data_sources"`, and an AI filter or AI analysis
//! row the ids of the prompts it includes in `"prompts"`; no other row has
//! either. A row whose id is new is a new row, and a row left out is
//! removed. A missing `"name"` is empty, a missing list empty, and a
//! missing `"kind"` none. The lists are sets: the boxes keep their pages'
//! order, whatever the text's, and a route or id that isn't the project's
//! is left out of the layout, though the text keeps it.
//!
//! The rows, the data sources and the prompts are the layout's source of
//! truth. A change on the 🔬 page, or on a level's or a row's page, writes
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
use serde::{Deserialize, Serialize};

use crate::{
    ai_filters::Prompts,
    data_sources::DataSources,
    editor::{self, Buffer, BufferEvent},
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

/// The tree's layout: its rows from the top.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layout {
    pub rows: Vec<LayoutRow>,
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
    /// On an AI filter or AI analysis row, the ids of the prompts it
    /// includes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompts: Option<Vec<String>>,
}

impl LayoutRow {
    /// Whether the row has boxes.
    fn has_boxes(&self) -> bool {
        self.data_sources
            .iter()
            .chain(&self.prompts)
            .any(|boxes| !boxes.is_empty())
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

    /// What the schema asks beyond the types: the data sources' row first
    /// and alone, another row under it, the ids each a row's own and at
    /// most [`MAX_ROW_ID`], and each list on a row of its kind.
    fn check(&self) -> Result<(), String> {
        match self.rows.first() {
            None => return Err("there are no rows".into()),
            Some(first) if first.kind != Some(LevelKind::DataSources) => {
                return Err(
                    r#"the first row is the data sources' ("kind": "data_sources")"#.into(),
                );
            }
            Some(_) if self.rows.len() < 2 => {
                return Err("a row must follow the data sources'".into());
            }
            Some(_) => {}
        }
        let mut ids = HashSet::new();
        for (ix, row) in self.rows.iter().enumerate() {
            let id = row.id;
            if id > MAX_ROW_ID {
                return Err(format!("row {id}: an id is at most {MAX_ROW_ID}"));
            }
            if !ids.insert(id) {
                return Err(format!("two rows have the id {id}"));
            }
            if ix != 0 && row.kind == Some(LevelKind::DataSources) {
                return Err(format!("row {id}: only the first row holds data sources"));
            }
            if row.data_sources.is_some() && row.kind != Some(LevelKind::DataSources) {
                return Err(format!(
                    r#"row {id}: only the data sources' row has "data_sources""#
                ));
            }
            if row.prompts.is_some()
                && !matches!(row.kind, Some(LevelKind::AiFilters | LevelKind::AiAnalysis))
            {
                return Err(format!(
                    r#"row {id}: only AI filter and AI analysis rows have "prompts""#
                ));
            }
        }
        Ok(())
    }

    /// The layout as the JSON view shows it: pretty-printed, two spaces to an
    /// indent, ending in a newline.
    pub fn to_json(&self) -> String {
        let mut json = serde_json::to_string_pretty(self).expect("a layout serializes");
        json.push('\n');
        json
    }

    /// Whether there is something to run: a data source that is on, and
    /// under it, connected by the arrows, boxes on the next row, AI filters
    /// or AI analysis.
    pub fn can_run(&self) -> bool {
        matches!(
            self.rows.as_slice(),
            [first, second, ..] if first.has_boxes() && second.has_boxes()
        )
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
    ai_filters: Entity<Prompts>,
    ai_analysis: Entity<Prompts>,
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
        ai_filters: Entity<Prompts>,
        ai_analysis: Entity<Prompts>,
        cx: &mut Context<Self>,
    ) -> Self {
        let layout = read(
            levels.read(cx),
            data_sources.read(cx),
            ai_filters.read(cx),
            ai_analysis.read(cx),
        );
        let text = cx.new(|cx| Buffer::new(&layout.to_json(), None, cx));
        let subscriptions = [
            cx.observe(&levels, |this, _, cx| this.refresh(cx)),
            cx.observe(&data_sources, |this, _, cx| this.refresh(cx)),
            cx.observe(&ai_filters, |this, _, cx| this.refresh(cx)),
            cx.observe(&ai_analysis, |this, _, cx| this.refresh(cx)),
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
            ai_filters,
            ai_analysis,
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

    /// The prompts of the rows of `kind`: none for the data sources.
    fn prompts(&self, kind: LevelKind) -> Option<&Entity<Prompts>> {
        match kind {
            LevelKind::DataSources => None,
            LevelKind::AiFilters => Some(&self.ai_filters),
            LevelKind::AiAnalysis => Some(&self.ai_analysis),
        }
    }

    /// Takes in a change to the rows, the data sources or the prompts: if
    /// the layout changed, writes the text anew and reports it.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        let layout = read(
            self.levels.read(cx),
            self.data_sources.read(cx),
            self.ai_filters.read(cx),
            self.ai_analysis.read(cx),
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
    /// order.
    fn resolve(&self, layout: Layout, cx: &App) -> Layout {
        let (sources, filters, analysis) = (
            self.data_sources.read(cx),
            self.ai_filters.read(cx),
            self.ai_analysis.read(cx),
        );
        Layout {
            rows: layout
                .rows
                .into_iter()
                .map(|row| {
                    let listed: HashSet<String> = row
                        .data_sources
                        .into_iter()
                        .chain(row.prompts)
                        .flatten()
                        .collect();
                    layout_row(
                        row.id,
                        row.name,
                        row.kind,
                        sources,
                        [filters, analysis],
                        |_, key| listed.contains(key),
                    )
                })
                .collect(),
        }
    }

    /// Gives the rows, the data sources and the prompts the layout.
    fn apply(&self, cx: &mut App) {
        let rows = &self.layout.rows;
        self.levels.update(cx, |levels, cx| {
            levels.set_rows(
                rows.iter()
                    .map(|row| (row.id, SharedString::from(row.name.clone()), row.kind)),
                cx,
            )
        });
        for row in rows {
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
                    .update(cx, |sources, cx| sources.set_enabled(keys(), cx)),
                Some(kind) => {
                    if let Some(prompts) = self.prompts(kind) {
                        prompts.update(cx, |prompts, cx| prompts.set_included(row.id, keys(), cx))
                    }
                }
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

/// What `levels` hold, with the data sources that are on and the prompts
/// each row includes.
fn read(levels: &Levels, sources: &DataSources, filters: &Prompts, analysis: &Prompts) -> Layout {
    Layout {
        rows: levels
            .levels()
            .iter()
            .map(|level| {
                let row = level.id;
                layout_row(
                    row,
                    level.name.to_string(),
                    level.kind,
                    sources,
                    [filters, analysis],
                    |kind, key| match kind {
                        LevelKind::DataSources => sources.is_enabled(key),
                        LevelKind::AiFilters => filters.is_included(row, key),
                        LevelKind::AiAnalysis => analysis.is_included(row, key),
                    },
                )
            })
            .collect(),
    }
}

/// A row of a layout: its boxes those of its kind's data sources or
/// prompts that are `chosen`, in their pages' order.
fn layout_row(
    id: usize,
    name: String,
    kind: Option<LevelKind>,
    sources: &DataSources,
    [filters, analysis]: [&Prompts; 2],
    chosen: impl Fn(LevelKind, &str) -> bool,
) -> LayoutRow {
    let mut row = LayoutRow {
        id,
        name,
        kind,
        data_sources: None,
        prompts: None,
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
        Some(kind) => {
            let prompts = if kind == LevelKind::AiFilters {
                filters
            } else {
                analysis
            };
            row.prompts = Some(
                prompts
                    .in_page_order()
                    .filter(|prompt| chosen(kind, &prompt.id))
                    .map(|prompt| prompt.id.to_string())
                    .collect(),
            )
        }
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
    use crate::tree::LevelKind;

    fn row(id: usize, kind: Option<LevelKind>, boxes: &[&str]) -> LayoutRow {
        let boxes = Some(boxes.iter().map(|key| key.to_string()).collect());
        LayoutRow {
            id,
            name: format!("{id} Retinol Uppsala"),
            kind,
            data_sources: (kind == Some(LevelKind::DataSources))
                .then(|| boxes.clone())
                .flatten(),
            prompts: matches!(kind, Some(LevelKind::AiFilters | LevelKind::AiAnalysis))
                .then_some(boxes)
                .flatten(),
        }
    }

    fn sample() -> Layout {
        Layout {
            rows: vec![
                row(
                    1,
                    Some(LevelKind::DataSources),
                    &["/api/datasources/import/pubmed"],
                ),
                row(2, Some(LevelKind::AiFilters), &["a", "b"]),
                row(4, None, &[]),
                row(3, Some(LevelKind::AiAnalysis), &[]),
            ],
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
            r#""kind": "ai_filter""#,
            r#""kind": "ai_analysis""#,
            r#""kind": null"#,
        ] {
            assert!(json.contains(kind), "{kind} in {json}");
        }
        // A new row has no list, and an AI analysis row with no prompts an
        // empty one.
        let new_row = &json[json.find(r#""id": 4"#).unwrap()..json.find(r#""id": 3"#).unwrap()];
        assert!(!new_row.contains("prompts"), "{new_row}");
        assert!(json.ends_with("\"prompts\": []\n    }\n  ]\n}\n"), "{json}");
    }

    #[test]
    fn a_missing_name_list_or_kind_is_empty() {
        let layout =
            Layout::parse(r#"{ "rows": [{ "id": 1, "kind": "data_sources" }, { "id": 2 }] }"#)
                .unwrap();
        assert_eq!(layout.rows[0].name, "");
        assert_eq!(layout.rows[0].data_sources, None);
        assert_eq!(layout.rows[1].kind, None);
    }

    #[test]
    fn json_that_doesnt_fit_the_schema_is_no_layout() {
        let first = r#"{ "id": 1, "kind": "data_sources" }"#;
        let cases = [
            (String::new(), "EOF while parsing"),
            (r#"{ "rows": [ "#.into(), "EOF while parsing"),
            (r#"{ "rows": [] }"#.into(), "there are no rows"),
            (
                r#"{ "rows": [{ "id": 1, "kind": "ai_filter" }, { "id": 2 }] }"#.into(),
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
                r#"row 1: only AI filter and AI analysis rows have "prompts""#,
            ),
            (
                format!(r#"{{ "rows": [{first}, {{ "id": 2, "kind": "ai_filters" }}] }}"#),
                "unknown variant `ai_filters`",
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
    fn a_layout_runs_with_boxes_on_its_first_two_rows() {
        let mut layout = sample();
        assert!(layout.can_run());
        layout.rows.swap(1, 2);
        assert!(!layout.can_run(), "a row without boxes under the sources");
        layout.rows.swap(1, 2);
        layout.rows[0].data_sources = Some(Vec::new());
        assert!(!layout.can_run(), "no source on");
    }
}
