//! The 🔬 tab: a permanent first tab whose page holds a node graph in the
//! manner of React Flow, on its dot-grid background in One Dark's colours.
//!
//! The graph is a stack of levels, rows of boxes from the top down: the
//! data sources, then AI filters, then AI data extraction. A level with no
//! boxes shows one to add the first; once it has boxes, a small plus button
//! right of them adds more. The boxes are what the level's page has chosen:
//! on the data-sources level the sources switched on on the Data Source
//! page, on the AI-filters level the prompts included on the AI filter page,
//! named by their headings. Each has a button that takes it out again. The
//! levels are local state: nothing here talks to the API.
//!
//! Arrows run from each data source down to the AI filter its records go
//! to, as React Flow's default edges: a Bézier curve from the middle of the
//! source's bottom to the middle of the filter's top, ending in a filled
//! arrowhead. The boxes are laid out first and the arrows drawn from where
//! they ended up, under the boxes, in the same frame.

use std::{cell::RefCell, rc::Rc};

use gpui_kit::component::Icon;
use gpui_kit::*;

use crate::{
    ai_filters::{self, AiFilters},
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
pub const NODE_GAP: Pixels = px(24.);
/// A box's size, about a React Flow node's.
pub const NODE_WIDTH: Pixels = px(168.);
pub const NODE_HEIGHT: Pixels = px(108.);
const NODE_RADIUS: Pixels = px(8.);
const NODE_BORDER: Pixels = px(1.);
/// From a level's boxes to its description on their right.
pub const DESCRIPTION_GAP: Pixels = px(24.);
/// The description's width: a narrow column its text wraps in.
pub const DESCRIPTION_WIDTH: Pixels = px(250.);
/// The add box's plus.
const ADD_ICON_SIZE: Pixels = px(30.);
/// The plus button that stands in for the add box once a level has boxes.
pub const ADD_BUTTON_SIZE: Pixels = px(48.);
const ADD_BUTTON_ICON_SIZE: Pixels = px(20.);
/// Between the boxes of what a level has chosen and their plus button: two
/// boxes and the plus then span what a level's add box and description do,
/// (168 + 24 + 250 - 2 × 168 - 48) / 2, so the first box lines up with the
/// add boxes below it.
pub const CHOSEN_GAP: Pixels = px(29.);
/// The button that removes a box, centred on its top right corner.
pub const REMOVE_BUTTON_SIZE: Pixels = px(20.);
/// Its ring: a little heavier than a box's border.
const REMOVE_BUTTON_BORDER: Pixels = px(1.5);
const REMOVE_ICON_SIZE: Pixels = px(14.);
/// The most lines a chosen box's name wraps onto, the last ending in an
/// ellipsis when it doesn't fit.
pub const NODE_NAME_LINES: usize = 3;
/// The hover group of a chosen box, which shows its remove button.
const NODE_GROUP: &str = "tree-node";
/// An arrow's line.
pub const EDGE_WIDTH: Pixels = px(1.5);
/// Its head, from the base to the tip, which touches the filter's box, and
/// across the base.
pub const ARROW_LENGTH: Pixels = px(8.);
pub const ARROW_WIDTH: Pixels = px(10.);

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
    /// A level's add box or plus button was clicked, or pressed with enter
    /// or space.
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
    /// What the level pages set up, which they share with the tab.
    setup: ProjectSetup,
    /// The arrows the last frame drew.
    edges: Rc<RefCell<Vec<Edge>>>,
    _observe_setup: [Subscription; 2],
}

/// An arrow from a data source's box to an AI filter's, in window
/// coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edge {
    /// The source's and the filter's places on their levels.
    pub source: usize,
    pub filter: usize,
    /// The middle of the source box's bottom edge.
    pub from: Point<Pixels>,
    /// The middle of the filter box's top edge, where the arrowhead's tip
    /// is.
    pub to: Point<Pixels>,
}

/// Which AI filter each data source's records go to, by their places on
/// their levels. A source goes to one filter, so a filter takes one source
/// or several but never shares one: the sources are split in order into a
/// run per filter, as even as they can be with the longer runs first. With
/// more filters than sources, the first filters take a source each and the
/// rest none.
pub fn source_targets(sources: usize, filters: usize) -> Vec<usize> {
    if filters == 0 {
        return Vec::new();
    }
    (0..sources)
        .map(|source| {
            if sources >= filters {
                source * filters / sources
            } else {
                source
            }
        })
        .collect()
}

/// Where the chosen boxes of the data-sources and AI-filters levels ended
/// up this frame, for the arrows between them.
#[derive(Default)]
struct Anchors {
    sources: Vec<Bounds<Pixels>>,
    filters: Vec<Bounds<Pixels>>,
}

impl Anchors {
    fn edges(&self) -> Vec<Edge> {
        let targets = source_targets(self.sources.len(), self.filters.len());
        self.sources
            .iter()
            .zip(targets)
            .enumerate()
            .map(|(source, (from, filter))| {
                let to = self.filters[filter];
                Edge {
                    source,
                    filter,
                    from: point(from.center().x, from.bottom()),
                    to: point(to.center().x, to.top()),
                }
            })
            .collect()
    }
}

/// Something a level's page has chosen, shown as a box on the level: a data
/// source that is on, or a prompt that is included.
struct Chosen {
    /// The source's route or the prompt's id.
    key: SharedString,
    name: SharedString,
}

/// What a project is set up with on the level pages: its data sources and
/// its AI filters' prompts. The 🔬 tab owns it, so it outlives the pages.
#[derive(Clone)]
pub struct ProjectSetup {
    pub data_sources: Entity<DataSources>,
    pub ai_filters: Entity<AiFilters>,
}

impl TreeItem {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let data_sources = cx.new(|_| DataSources::sample());
        let ai_filters = cx.new(|_| AiFilters::sample());
        // The levels show what is chosen on their pages.
        let observe_setup = [
            cx.observe(&data_sources, |_, _, cx| cx.notify()),
            cx.observe(&ai_filters, |_, _, cx| cx.notify()),
        ];
        Self {
            focus_handle: cx.focus_handle(),
            levels: vec![
                Level::new(LevelKind::DataSources),
                Level::new(LevelKind::AiFilters),
                Level::new(LevelKind::AiDataExtraction),
            ],
            workspace: None,
            setup: ProjectSetup {
                data_sources,
                ai_filters,
            },
            edges: Rc::default(),
            _observe_setup: observe_setup,
        }
    }

    /// The arrows from the data sources to the AI filters, as the page last
    /// drew them.
    pub fn edges(&self) -> Vec<Edge> {
        self.edges.borrow().clone()
    }

    /// The data sources and which are on.
    pub fn data_sources(&self) -> &Entity<DataSources> {
        &self.setup.data_sources
    }

    /// The prompts and which are included.
    pub fn ai_filters(&self) -> &Entity<AiFilters> {
        &self.setup.ai_filters
    }

    /// The levels, from the top. The boxes of what the pages have chosen
    /// are not in it: they are the sources that are on in
    /// [`Self::data_sources`] and the prompts included in
    /// [`Self::ai_filters`].
    pub fn levels(&self) -> &[Level] {
        &self.levels
    }

    fn render_level(
        &self,
        ix: usize,
        level: &Level,
        anchors: &Rc<RefCell<Anchors>>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = theme::colors(cx);
        let row = div()
            .id(ElementId::NamedInteger("tree-level".into(), ix as u64))
            .debug_selector(move || format!("tree-level-{ix}"))
            .role(Role::Group)
            .aria_label(level.kind.label())
            .aria_description(level.kind.description())
            .flex()
            .flex_none()
            .justify_center()
            .w_full();
        let chosen = self.chosen(level.kind, cx);
        if !chosen.is_empty() {
            // The chosen boxes, then the plus button, centred across the
            // page and wrapping onto more lines when they don't fit. Where
            // the boxes end up anchors the arrows.
            let count = chosen.len();
            let kind = level.kind;
            let anchors = anchors.clone();
            let record = move |bounds: Vec<Bounds<Pixels>>, _: &mut Window, _: &mut App| {
                let mut anchors = anchors.borrow_mut();
                let boxes = bounds.into_iter().take(count).collect();
                match kind {
                    LevelKind::DataSources => anchors.sources = boxes,
                    LevelKind::AiFilters => anchors.filters = boxes,
                    LevelKind::AiDataExtraction => {}
                }
            };
            let boxes: Vec<AnyElement> = chosen
                .into_iter()
                .enumerate()
                .map(|(n, chosen)| {
                    self.render_chosen_box(ix, n, level.kind, chosen, cx)
                        .into_any_element()
                })
                .collect();
            return row
                .px(NODE_GAP)
                .child(
                    div()
                        .debug_selector(move || format!("tree-level-{ix}-content"))
                        .flex()
                        .flex_none()
                        .flex_wrap()
                        .justify_center()
                        .items_center()
                        .max_w(relative(1.))
                        .gap(CHOSEN_GAP)
                        .on_children_prepainted(record)
                        .children(boxes)
                        .child(self.render_add_button(ix, level.kind, cx)),
                )
                .into_any_element();
        }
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
        row.child(
            div()
                .debug_selector(move || format!("tree-level-{ix}-content"))
                .flex()
                .flex_none()
                .items_center()
                .gap(DESCRIPTION_GAP)
                .child(boxes)
                .child(description),
        )
        .into_any_element()
    }

    /// An empty box with a big plus and the level's add label.
    fn render_add_box(
        &self,
        ix: usize,
        kind: LevelKind,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        add_style(node_box(colors), colors)
            .id(ElementId::NamedInteger("tree-add".into(), ix as u64))
            .debug_selector(move || format!("tree-level-{ix}-add"))
            .role(Role::Button)
            .aria_label(kind.add_label())
            .focusable()
            .flex_col()
            .gap_2()
            .focus_visible(|style| style.border_color(colors.border_focused))
            .on_click(
                cx.listener(move |this, _: &ClickEvent, window, cx| this.add(kind, window, cx)),
            )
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

    /// The add box shrunk to its plus, right of a level's boxes.
    fn render_add_button(
        &self,
        ix: usize,
        kind: LevelKind,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        let frame = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(ADD_BUTTON_SIZE)
            .rounded(NODE_RADIUS)
            .border_1()
            .border_color(colors.node_border)
            .bg(colors.node_background);
        add_style(frame, colors)
            .id(ElementId::NamedInteger("tree-add-button".into(), ix as u64))
            .debug_selector(move || format!("tree-level-{ix}-add-button"))
            .role(Role::Button)
            .aria_label(kind.add_label())
            .focusable()
            .focus_visible(|style| style.border_color(colors.border_focused))
            .on_click(
                cx.listener(move |this, _: &ClickEvent, window, cx| this.add(kind, window, cx)),
            )
            .child(Icon::default().data(icons::PLUS).size(ADD_BUTTON_ICON_SIZE))
    }

    /// What a level's page has chosen, in the page's order: the data
    /// sources that are on, by name, or the prompts that are included, by
    /// heading.
    fn chosen(&self, kind: LevelKind, cx: &App) -> Vec<Chosen> {
        match kind {
            LevelKind::DataSources => self
                .setup
                .data_sources
                .read(cx)
                .enabled_sources()
                .map(|source| Chosen {
                    key: source.route.clone(),
                    name: source.display_name(),
                })
                .collect(),
            LevelKind::AiFilters => self
                .setup
                .ai_filters
                .read(cx)
                .included_prompts()
                .map(|prompt| Chosen {
                    key: prompt.id.clone(),
                    name: prompt.title(),
                })
                .collect(),
            LevelKind::AiDataExtraction => Vec::new(),
        }
    }

    /// Takes a box's choice back on its level's page: switches the source
    /// off, or leaves the prompt out.
    fn unchoose(&mut self, kind: LevelKind, key: &SharedString, cx: &mut Context<Self>) {
        match kind {
            LevelKind::DataSources => self
                .setup
                .data_sources
                .update(cx, |sources, cx| sources.disable(key, cx)),
            LevelKind::AiFilters => self
                .setup
                .ai_filters
                .update(cx, |filters, cx| filters.exclude(key, cx)),
            LevelKind::AiDataExtraction => {}
        }
    }

    /// Something chosen on the level's page: a box with its name, and over
    /// its top right corner, shown on hover, a button that takes it out.
    fn render_chosen_box(
        &self,
        ix: usize,
        n: usize,
        kind: LevelKind,
        chosen: Chosen,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        let Chosen { key, name } = chosen;
        // The button is the box's sibling, painted after it, not its child:
        // GPUI paints an element's border over its children, and the box's
        // corner must not show through the button.
        div()
            .relative()
            .flex_none()
            .group(NODE_GROUP)
            .child(
                node_box(colors)
                    .id(SharedString::from(format!("tree-node-{ix}-{key}")))
                    .debug_selector(move || format!("tree-level-{ix}-node-{n}"))
                    .role(Role::Group)
                    .aria_label(name.clone())
                    .px_3()
                    .text_color(colors.text)
                    .hover(|style| style.border_color(colors.node_hover_border))
                    .child(
                        div()
                            .debug_selector(move || format!("tree-level-{ix}-node-{n}-label"))
                            .w_full()
                            .text_center()
                            .line_clamp(NODE_NAME_LINES)
                            .text_ellipsis()
                            .child(name.clone()),
                    ),
            )
            .child(
                div()
                    .id(SharedString::from(format!("tree-node-remove-{ix}-{key}")))
                    .debug_selector(move || format!("tree-level-{ix}-node-{n}-remove"))
                    .role(Role::Button)
                    .aria_label(SharedString::from(format!("Remove {name}")))
                    .focusable()
                    // Centred on the box's top right corner.
                    .absolute()
                    .top(-REMOVE_BUTTON_SIZE / 2.)
                    .right(-REMOVE_BUTTON_SIZE / 2.)
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(REMOVE_BUTTON_SIZE)
                    .rounded_full()
                    .border(REMOVE_BUTTON_BORDER)
                    .border_color(colors.node_hover_border)
                    .bg(colors.node_remove_background)
                    .text_color(colors.text_muted)
                    .cursor_pointer()
                    .opacity(0.)
                    .group_hover(NODE_GROUP, |style| style.opacity(1.))
                    .hover(|style| style.opacity(1.).text_color(colors.text))
                    .focus_visible(|style| style.opacity(1.).border_color(colors.border_focused))
                    .on_click(
                        cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.unchoose(kind, &key, cx)
                        }),
                    )
                    .child(Icon::default().data(icons::CLOSE).size(REMOVE_ICON_SIZE)),
            )
    }

    /// Reports a click on a level's add box or plus button, and opens the
    /// level's page or shows the open one.
    fn add(&mut self, kind: LevelKind, window: &mut Window, cx: &mut Context<Self>) {
        cx.emit(kind.add_event());
        // After this update: activating the page deactivates this tab.
        if let Some(workspace) = self.workspace.clone() {
            let setup = self.setup.clone();
            window.defer(cx, move |window, cx| {
                workspace
                    .update(cx, |workspace, cx| {
                        open_level_page(workspace, kind, setup, window, cx)
                    })
                    .ok();
            });
        }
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
        .border(NODE_BORDER)
        .border_color(colors.node_border)
        .bg(colors.node_background)
        .text_size(theme::TEXT_UI_SIZE)
}

/// An add box's or button's look: a dashed frame and a muted plus that
/// light up on hover.
fn add_style(frame: Div, colors: theme::ThemeColors) -> Div {
    frame
        .border_dashed()
        .text_color(colors.text_muted)
        .cursor_pointer()
        .hover(|style| {
            style
                .bg(colors.node_hover_background)
                .border_color(colors.node_hover_border)
                .text_color(colors.text)
        })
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
        let edge_color = colors.edge;
        // Filled in as the levels are prepainted, which GPUI does for the
        // whole page before it paints any of it, so the arrows, painted
        // before the boxes, already know where the boxes are.
        let anchors = Rc::new(RefCell::new(Anchors::default()));
        let levels: Vec<_> = self
            .levels
            .iter()
            .enumerate()
            .map(|(ix, level)| self.render_level(ix, level, &anchors, cx))
            .collect();
        let drawn = self.edges.clone();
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
                // The arrows, over the grid and under the boxes.
                canvas(
                    |_, _, _| {},
                    move |_, _, window, _| {
                        let edges = anchors.borrow().edges();
                        for edge in &edges {
                            paint_edge(edge, edge_color, window);
                        }
                        *drawn.borrow_mut() = edges;
                    },
                )
                .absolute()
                .top_0()
                .left_0()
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

/// An arrow as React Flow's default edge between a bottom and a top handle:
/// a cubic Bézier that leaves the source straight down and comes into the
/// filter straight down, its control points half the drop away, then a
/// filled arrowhead. The line stops at the head's base, so it doesn't show
/// past the head's sides near the tip.
fn paint_edge(edge: &Edge, color: Hsla, window: &mut Window) {
    let tip = edge.to;
    let base = point(tip.x, tip.y - ARROW_LENGTH);
    let offset = control_offset(base.y - edge.from.y);
    let mut line = PathBuilder::stroke(EDGE_WIDTH);
    line.move_to(edge.from);
    line.cubic_bezier_to(
        base,
        point(edge.from.x, edge.from.y + offset),
        point(base.x, base.y - offset),
    );
    if let Ok(path) = line.build() {
        window.paint_path(path, color);
    }
    let mut head = PathBuilder::fill();
    head.add_polygon(
        &[
            point(tip.x - ARROW_WIDTH / 2., base.y),
            tip,
            point(tip.x + ARROW_WIDTH / 2., base.y),
        ],
        true,
    );
    if let Ok(path) = head.build() {
        window.paint_path(path, color);
    }
}

/// How far a Bézier's control points sit from its ends, as React Flow's
/// `calculateControlOffset` with its default curvature of 0.25: half the
/// drop, or a loop out and back when the end is above the start.
fn control_offset(drop: Pixels) -> Pixels {
    if drop >= px(0.) {
        drop / 2.
    } else {
        px(0.25 * 25. * (-f32::from(drop)).sqrt())
    }
}

/// Shows the page of `kind`, as its add box does: the open one, in the
/// active pane first, else a new one after the active pane's active tab.
pub fn open_level_page(
    workspace: &mut Workspace,
    kind: LevelKind,
    setup: ProjectSetup,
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
    let page = cx.new(|cx| LevelPage::new(kind, setup, window, cx));
    workspace.add_item_to_active_pane(Box::new(page), true, window, cx);
}

/// A level's page, opened from its add box. The Data Source page lists the
/// data sources to switch on, and the AI filter page the prompts to include
/// and new ones to write; the AI data extraction page has no content yet.
pub struct LevelPage {
    kind: LevelKind,
    setup: ProjectSetup,
    focus_handle: FocusHandle,
    _observe: [Subscription; 2],
}

impl LevelPage {
    pub fn new(
        kind: LevelKind,
        setup: ProjectSetup,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        if kind == LevelKind::AiFilters {
            setup
                .ai_filters
                .update(cx, |filters, cx| filters.ensure_draft(window, cx));
        }
        Self {
            kind,
            _observe: [
                cx.observe(&setup.data_sources, |_, _, cx| cx.notify()),
                cx.observe(&setup.ai_filters, |_, _, cx| cx.notify()),
            ],
            setup,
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

    fn clone_on_split(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<Entity<Self>> {
        let (kind, setup) = (self.kind, self.setup.clone());
        Some(cx.new(|cx| Self::new(kind, setup, window, cx)))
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
            LevelKind::DataSources => {
                page.child(data_sources::render_page(&self.setup.data_sources, cx))
            }
            LevelKind::AiFilters => page.child(ai_filters::render_page(&self.setup.ai_filters, cx)),
            LevelKind::AiDataExtraction => page,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::source_targets;

    #[test]
    fn each_source_goes_to_one_filter_in_even_runs() {
        assert_eq!(source_targets(3, 0), Vec::<usize>::new());
        assert_eq!(source_targets(0, 2), Vec::<usize>::new());
        assert_eq!(source_targets(1, 1), [0]);
        assert_eq!(source_targets(3, 1), [0, 0, 0]);
        assert_eq!(source_targets(3, 3), [0, 1, 2]);
        assert_eq!(source_targets(3, 2), [0, 0, 1]);
        assert_eq!(source_targets(5, 2), [0, 0, 0, 1, 1]);
        assert_eq!(source_targets(4, 3), [0, 0, 1, 2]);
        assert_eq!(source_targets(2, 3), [0, 1]);
    }
}
