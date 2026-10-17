//! The 🔬 tab: a permanent first tab whose page holds a node graph in the
//! manner of React Flow, on its dot-grid background in One Dark's colours.
//!
//! The graph is a stack of levels, rows of boxes from the top down: the
//! data sources, then AI filters, then AI data extraction. A level with no
//! boxes shows one to add the first. The levels are local state: nothing
//! here talks to the API.

use gpui_kit::component::Icon;
use gpui_kit::*;

use crate::{
    data_sources::{self, DataSources, DataSourcesPageEvent},
    icons,
    item::Item,
    theme,
    workspace::Workspace,
};

/// The tab's title.
pub const TREE_TITLE: &str = "🔬";
/// What screen readers call the tab, rather than reading out the emoji.
pub const TREE_LABEL: &str = "Tree";
/// The distance between dots: React Flow's `Background` default gap.
const GRID_GAP: Pixels = px(20.);
/// The dots' diameter.
const DOT_SIZE: Pixels = px(2.);
/// From the top of the page to the first level.
pub const LEVELS_TOP: Pixels = px(48.);
/// Between one level and the next.
pub const LEVEL_GAP: Pixels = px(48.);
/// Between the boxes of a level.
const NODE_GAP: Pixels = px(24.);
/// A box's size, about a React Flow node's.
pub const NODE_WIDTH: Pixels = px(168.);
pub const NODE_HEIGHT: Pixels = px(108.);
const NODE_RADIUS: Pixels = px(8.);
/// From a level's boxes to its description on their right.
pub const DESCRIPTION_GAP: Pixels = px(24.);
/// The description's width: a narrow column its text wraps in.
pub const DESCRIPTION_WIDTH: Pixels = px(250.);
/// The add box's plus.
const ADD_ICON_SIZE: Pixels = px(30.);

/// What a level's boxes stand for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LevelKind {
    /// The data sources the tree grows from.
    DataSources,
    /// AI filters over the data sources' records.
    AiFilters,
    /// AI data extraction from the filtered records.
    AiDataExtraction,
}

impl LevelKind {
    /// What screen readers call the level's row.
    pub fn label(self) -> &'static str {
        match self {
            Self::DataSources => "Data sources",
            Self::AiFilters => "AI filters",
            Self::AiDataExtraction => "AI data extraction",
        }
    }

    /// The text of the level's add box, which screen readers read too.
    pub fn add_label(self) -> &'static str {
        match self {
            Self::DataSources => "Add Data Source",
            Self::AiFilters => "Add AI filter",
            Self::AiDataExtraction => "Add AI data extraction",
        }
    }

    /// The title of the level's page, which its add box opens: the add
    /// label without "Add".
    pub fn page_title(self) -> &'static str {
        match self {
            Self::DataSources => "Data Source",
            Self::AiFilters => "AI filter",
            Self::AiDataExtraction => "AI data extraction",
        }
    }

    /// What the level is for, shown to the right of its boxes.
    pub fn description(self) -> &'static str {
        match self {
            Self::DataSources => {
                "Records of interest, such as scientific articles from PubMed or preprint \
                 servers. You can also add a plugin to access other types of data records."
            }
            Self::AiFilters => "Filter records in data sources against your criteria.",
            Self::AiDataExtraction => {
                "Analyze, extract and/or summarize content from filtered records."
            }
        }
    }

    fn add_event(self) -> TreeEvent {
        match self {
            Self::DataSources => TreeEvent::AddDataSource,
            Self::AiFilters => TreeEvent::AddAiFilter,
            Self::AiDataExtraction => TreeEvent::AddAiDataExtraction,
        }
    }
}

/// A box on a level.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Node {
    pub label: SharedString,
}

/// A row of the tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Level {
    pub kind: LevelKind,
    pub nodes: Vec<Node>,
}

impl Level {
    pub fn new(kind: LevelKind) -> Self {
        Self {
            kind,
            nodes: Vec::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreeEvent {
    /// A level's add box was clicked, or pressed with enter or space.
    AddDataSource,
    AddAiFilter,
    AddAiDataExtraction,
}

/// The tree page. It is a permanent item: always the first tab of its pane.
pub struct TreeItem {
    focus_handle: FocusHandle,
    levels: Vec<Level>,
    /// The workspace the tab is in, where the add boxes open their pages.
    workspace: Option<WeakEntity<Workspace>>,
    /// The data sources and which are on, shared with the Data Source page.
    data_sources: Entity<DataSources>,
}

impl TreeItem {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            levels: vec![
                Level::new(LevelKind::DataSources),
                Level::new(LevelKind::AiFilters),
                Level::new(LevelKind::AiDataExtraction),
            ],
            workspace: None,
            data_sources: cx.new(|_| DataSources::sample()),
        }
    }

    /// The data sources and which are on.
    pub fn data_sources(&self) -> &Entity<DataSources> {
        &self.data_sources
    }

    /// The levels, from the top.
    pub fn levels(&self) -> &[Level] {
        &self.levels
    }

    fn render_level(
        &self,
        ix: usize,
        level: &Level,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        // The boxes and, to their right, the description in a narrow
        // wrapping column, centred together across the page.
        let boxes = div().flex().flex_none().gap(NODE_GAP);
        let boxes = if level.nodes.is_empty() {
            boxes.child(self.render_add_box(ix, level.kind, cx))
        } else {
            boxes.children(level.nodes.iter().map(|node| {
                node_box(colors)
                    .text_color(colors.text)
                    .child(node.label.clone())
            }))
        };
        let description = div()
            .debug_selector(move || format!("tree-level-{ix}-description"))
            .flex_none()
            .w(DESCRIPTION_WIDTH)
            .text_size(theme::TEXT_UI_SIZE)
            .text_color(colors.text_muted)
            .child(
                div()
                    .debug_selector(move || format!("tree-level-{ix}-description-text"))
                    .w_full()
                    .child(level.kind.description()),
            );
        div()
            .id(ElementId::NamedInteger("tree-level".into(), ix as u64))
            .debug_selector(move || format!("tree-level-{ix}"))
            .role(Role::Group)
            .aria_label(level.kind.label())
            .aria_description(level.kind.description())
            .flex()
            .flex_none()
            .justify_center()
            .w_full()
            .child(
                div()
                    .debug_selector(move || format!("tree-level-{ix}-content"))
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(DESCRIPTION_GAP)
                    .child(boxes)
                    .child(description),
            )
    }

    /// An empty box with a big plus and the level's add label.
    fn render_add_box(
        &self,
        ix: usize,
        kind: LevelKind,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        node_box(colors)
            .id(ElementId::NamedInteger("tree-add".into(), ix as u64))
            .debug_selector(move || format!("tree-level-{ix}-add"))
            .role(Role::Button)
            .aria_label(kind.add_label())
            .focusable()
            .flex_col()
            .gap_2()
            .border_dashed()
            .text_color(colors.text_muted)
            .cursor_pointer()
            .hover(|style| {
                style
                    .bg(colors.node_hover_background)
                    .border_color(colors.node_hover_border)
                    .text_color(colors.text)
            })
            .focus_visible(|style| style.border_color(colors.border_focused))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                cx.emit(kind.add_event());
                // After this update: activating the page deactivates this tab.
                if let Some(workspace) = this.workspace.clone() {
                    let data_sources = this.data_sources.clone();
                    window.defer(cx, move |window, cx| {
                        workspace
                            .update(cx, |workspace, cx| {
                                open_level_page(workspace, kind, data_sources, window, cx)
                            })
                            .ok();
                    });
                }
            }))
            .child(
                div()
                    .debug_selector(move || format!("tree-level-{ix}-add-icon"))
                    .child(Icon::default().data(icons::PLUS).size(ADD_ICON_SIZE)),
            )
            .child(
                div()
                    .debug_selector(move || format!("tree-level-{ix}-add-label"))
                    .child(kind.add_label()),
            )
    }
}

/// A box's frame: its size, corners, border and background.
fn node_box(colors: theme::ThemeColors) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .w(NODE_WIDTH)
        .h(NODE_HEIGHT)
        .rounded(NODE_RADIUS)
        .border_1()
        .border_color(colors.node_border)
        .bg(colors.node_background)
        .text_size(theme::TEXT_UI_SIZE)
}

impl EventEmitter<TreeEvent> for TreeItem {}

impl Focusable for TreeItem {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Item for TreeItem {
    fn tab_content_text(&self, _: &App) -> SharedString {
        TREE_TITLE.into()
    }

    fn tab_accessibility_label(&self, _: &App) -> SharedString {
        TREE_LABEL.into()
    }

    fn is_permanent(&self) -> bool {
        true
    }

    fn added_to_workspace(
        &mut self,
        workspace: &mut Workspace,
        _: &mut Window,
        _: &mut Context<Self>,
    ) {
        self.workspace = Some(workspace.weak_handle());
    }
}

impl Render for TreeItem {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme::colors(cx);
        let dot_color = colors.border;
        let levels: Vec<_> = self
            .levels
            .iter()
            .enumerate()
            .map(|(ix, level)| self.render_level(ix, level, cx))
            .collect();
        div()
            .id("tree-item")
            .track_focus(&self.focus_handle)
            .size_full()
            .bg(colors.editor_background)
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| paint_dot_grid(bounds, dot_color, window),
                )
                .size_full(),
            )
            .child(
                // The levels, stacked over the grid.
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .flex()
                    .flex_col()
                    .gap(LEVEL_GAP)
                    .pt(LEVELS_TOP)
                    .children(levels),
            )
    }
}

/// React Flow's dots background: a dot every [`GRID_GAP`] across and down,
/// the first half a gap in from the top-left corner, on whole pixels.
fn paint_dot_grid(bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let radius = DOT_SIZE / 2.;
    let start = |edge: Pixels| (edge + GRID_GAP / 2.).round();
    let mut y = start(bounds.top());
    while y < bounds.bottom() {
        let mut x = start(bounds.left());
        while x < bounds.right() {
            let dot = Bounds::new(point(x - radius, y - radius), size(DOT_SIZE, DOT_SIZE));
            window.paint_quad(fill(dot, color).corner_radii(radius));
            x += GRID_GAP;
        }
        y += GRID_GAP;
    }
}

/// Shows the page of `kind`, as its add box does: the open one, in the
/// active pane first, else a new one after the active pane's active tab.
pub fn open_level_page(
    workspace: &mut Workspace,
    kind: LevelKind,
    data_sources: Entity<DataSources>,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let active = workspace.active_pane().clone();
    let others = workspace.panes().iter().filter(|pane| **pane != active);
    for pane in std::iter::once(&active).chain(others) {
        let ix = pane.read(cx).items().position(|item| {
            item.to_any_view()
                .downcast::<LevelPage>()
                .is_ok_and(|page| page.read(cx).kind == kind)
        });
        if let Some(ix) = ix {
            pane.update(cx, |pane, cx| {
                pane.activate_item(ix, true, true, window, cx)
            });
            return;
        }
    }
    let page = cx.new(|cx| LevelPage::new(kind, data_sources, cx));
    workspace.add_item_to_active_pane(Box::new(page), true, window, cx);
}

/// A level's page, opened from its add box. The Data Source page lists the
/// data sources to switch on; the others have no content yet.
pub struct LevelPage {
    kind: LevelKind,
    data_sources: Entity<DataSources>,
    focus_handle: FocusHandle,
    _observe: Subscription,
}

impl LevelPage {
    pub fn new(kind: LevelKind, data_sources: Entity<DataSources>, cx: &mut Context<Self>) -> Self {
        Self {
            kind,
            _observe: cx.observe(&data_sources, |_, _, cx| cx.notify()),
            data_sources,
            focus_handle: cx.focus_handle(),
        }
    }

    pub fn kind(&self) -> LevelKind {
        self.kind
    }
}

impl EventEmitter<DataSourcesPageEvent> for LevelPage {}

impl Focusable for LevelPage {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Item for LevelPage {
    fn tab_content_text(&self, _: &App) -> SharedString {
        self.kind.page_title().into()
    }

    fn can_split(&self) -> bool {
        true
    }

    fn clone_on_split(&self, _: &mut Window, cx: &mut Context<Self>) -> Option<Entity<Self>> {
        let (kind, data_sources) = (self.kind, self.data_sources.clone());
        Some(cx.new(|cx| Self::new(kind, data_sources, cx)))
    }
}

impl Render for LevelPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = div()
            .id("level-page")
            .track_focus(&self.focus_handle)
            .size_full()
            .bg(theme::colors(cx).editor_background);
        match self.kind {
            LevelKind::DataSources => page.child(data_sources::render_page(&self.data_sources, cx)),
            LevelKind::AiFilters | LevelKind::AiDataExtraction => page,
        }
    }
}
