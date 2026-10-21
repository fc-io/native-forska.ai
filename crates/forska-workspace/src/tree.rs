//! The 🔬 tab: a permanent first tab whose page holds a node graph in the
//! manner of React Flow, on its dot-grid background in One Dark's colours.
//!
//! The graph is a stack of levels, rows of boxes from the top down: the
//! data sources, then AI filters, then AI analysis. A level with no
//! boxes shows one to add the first, with what the level is for to its
//! right, unless the page is too narrow for it to clear the row's "…"
//! button; once it has boxes, a small plus-minus button right of them opens
//! its page to add more or take some out. A level's boxes stay on one line
//! with the plus:
//! those that don't fit stack under the last one that does, which says how
//! many more there are. The boxes are what the level's page has chosen:
//! on the data-sources level the sources switched on on the Data Source
//! page, on an AI-filters level the prompts the row includes on its AI
//! filter page, named by their headings: each AI filter row has its own,
//! and an AI analysis row likewise its analysis prompts, of which
//! there are none yet. Each has a button that takes it out again, and a
//! prompt's box opens the prompt's page, "AI filter: <heading>" or "AI
//! analysis: <heading>". The levels are local state: nothing here talks
//! to the API.
//!
//! Arrows run from each box of a row down to each box of the row under it,
//! as the records flow down the rows: every AI filter screens every
//! source's records, and the next row takes what the row above it gives.
//! They are drawn as React Flow's default edges: a Bézier curve from the
//! middle of the upper box's bottom to the middle of the lower box's top,
//! ending in a filled arrowhead. The boxes are laid out first and the arrows
//! drawn from where they ended up, under the boxes, in the same frame. They
//! run from one row to the next only: a row with no boxes between two
//! leaves none, as no arrow crosses a row.
//!
//! A button in the page's top right corner turns row editing on, to add
//! AI filter and AI analysis rows and reorder them. Left of it, a `{}`
//! button shows the layout, the rows and their boxes, as JSON in the rows'
//! place, under the strip of buttons, where editing the JSON edits them
//! (see [`crate::tree_json`]); pressed again, or the button that edits the
//! rows pressed, it shows the rows again. Each page shows the JSON or the
//! rows on its own, and a split's clone shows what the page did. While row
//! editing is on, the arrows, the plus buttons and the
//! descriptions are hidden, leaving the boxes where they were, and a column
//! of controls runs down the page's right side: between each two rows a
//! button that inserts one there, and on each row but the first and the
//! last a handle to drag it by, once there are two such rows to trade
//! places.
//!
//! An inserted row holds two add boxes, one for an AI filter and one for an
//! AI analysis. A click on one makes the row that type and shows its Row
//! Settings page, with the type picked. While it is new it is a
//! band of darker background across the page: above and below its boxes it
//! has as much band as there is page between it and the rows next to it,
//! half the gap between two rows. The band marks what is new only: it shows
//! while the rows are being edited, and fades away, easing in and out, once
//! editing is turned off, not to show again; a row inserted from a "…" menu
//! fades at once. Its handle stands where the insert button was. The insert
//! buttons in the gaps above and below it, half a gap high, overlap its
//! band. Right of the handles, in a column of its own so that the handles
//! and insert buttons line up, every row but the data sources' has a button
//! that removes it, inserted or one the tree starts with, unless it is the
//! only row under the data sources'.
//!
//! Dragged by its handle, a row trades places with each row whose middle
//! the pointer passes, as it goes, but it never passes the first row or the
//! last. The rows belong to the project: a split's clone of the page shows
//! the same ones. When they don't fit, the page scrolls, its dots and the
//! buttons in its top corners with it.
//!
//! Once a data source is on and the row under the data sources' has boxes,
//! AI filters or AI analysis that the arrows connect to the sources, a play
//! button in the page's top left corner, the size of the one that edits the
//! rows, runs the tree, and while it runs, a pause button in its place
//! pauses it. The run is the project's too, and of the layout it started
//! on: any change to the layout, made here, on a level's or a row's page or
//! in the JSON, pauses it, and only the play button starts it again. It
//! stops when nothing is left to run, as it does while the JSON shown holds
//! text that doesn't apply. Once shown, the button stays: with nothing to
//! run, it shows a stop sign, disabled, until there is something to run
//! again. Nothing runs yet: it is the button's state only. While it runs,
//! the arrows are dashed and the dashes flow towards the arrowheads, as
//! React Flow's animated edges do; with reduced motion asked for, they stay
//! still.
//!
//! Once the play button has first been clicked, the page shows the
//! project's revision right of it, or of its place while it is hidden, and
//! never hides it again: "Revision: 3 1f0c7a2", its number in blue and its
//! hash in yellow, both standing out from the muted label. The first click
//! makes the first revision, of the layout it runs; from then on, each click
//! that runs a layout other than the revision's makes a new one, the number
//! one up and a new hash picked at random (see [`Revision`]). Changes in
//! between make none, and before the first click there is none to show.
//!
//! At each row's right end, under the button that edits the rows and where
//! a row's remove button is while editing, a "…" button opens a
//! menu of the row's actions. Row editing's controls take its place. The
//! menu's "Add Row Above" and "Add Row Below" insert a row as the insert
//! buttons do, and below the last row too, but not above the first, and its
//! "Row Settings" shows the row's Row Settings page, which names the row
//! and, but on the data sources' row, makes it an AI filter or AI analysis
//! row. Last, on every row but the data sources', "Remove Row" removes it,
//! unless it is the only row under the data sources'. While the pointer is
//! over the button or its menu is open, the row has the band of a new row,
//! under the arrows.
//!
//! Every row has a name, which its Row Settings page changes: at first its
//! number in the order the rows were made, the first inserted row being 4,
//! then a vitamin and a university picked at random (see [`row_names`]).
//! It shows, after a muted "Row Name:", while the pointer is over the row's
//! "…" button or its menu is open, in the row's top left corner, level with
//! the top of its boxes and as far in from the page's edge as the "…"
//! button. Under it, each on a line of its own, come the records the row
//! received from the row above, "Total records received:", and forwarded
//! to the row under it, "Total records forwarded:": none received on the
//! first row, none forwarded on the last, and on the data sources' row,
//! what they hold in all, "Total records:". They are faked for the prototype
//! (see [`record_counts`]). Where a line would run under the row's boxes,
//! its label goes first, then its value is cut short with an ellipsis; with
//! too little room, none shows.

use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, HashMap},
    rc::Rc,
    time::{Duration, Instant},
};

use gpui_kit::base::Selectable;
use gpui_kit::component::{
    Icon,
    menu::{DropdownMenu, PopupMenu},
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde::{Deserialize, Serialize};

use crate::{
    ai_filters::{self, Prompts},
    data_sources::{self, DataSources, DataSourcesPageEvent},
    icons,
    item::Item,
    pane::menu_entry,
    prompt_page::PromptPage,
    row_names,
    row_settings::{ROW_SETTINGS_TITLE, open_row_settings},
    tab::TabBarButton,
    theme,
    tree_json::{JsonView, Layout, TreeLayout, TreeLayoutEvent},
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
/// The strip along the top of the page whose corners hold the play button,
/// with the revision right of it, and the button that edits the rows, each
/// centred in it.
pub const TOP_BAR_HEIGHT: Pixels = px(48.);
/// From the top of the page to the first level: the strip, then as much
/// page as a highlighted row's band reaches above its boxes, half a gap
/// ([`INSERTED_ROW_MARGIN`]), so that the first row's band keeps clear of
/// the buttons and the revision, as far below them as they are below the
/// top. The same under the last level.
pub const LEVELS_TOP: Pixels = px(72.);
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
/// The plus button, which shows a plus-minus sign, that stands in for the
/// add box once a level has boxes.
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
/// The one box outline that stands for the boxes that don't fit on a
/// level's line, under the last box that does: how far it shows below that
/// box, and how far in from its sides.
pub const STACK_OFFSET: Pixels = px(6.);
pub const STACK_INSET: Pixels = px(8.);
/// An arrow's line.
pub const EDGE_WIDTH: Pixels = px(1.5);
/// Its head, from the base to the tip, which touches the filter's box, and
/// across the base.
pub const ARROW_LENGTH: Pixels = px(8.);
pub const ARROW_WIDTH: Pixels = px(10.);
/// While editing rows, the controls down the page's right side: how far in
/// from its edge, and their size, under the add buttons' 48px so that the
/// insert buttons sit in the gaps between rows with room around them.
pub const ROW_CONTROLS_INSET: Pixels = px(16.);
pub const ROW_CONTROL_SIZE: Pixels = px(32.);
const ROW_CONTROL_ICON_SIZE: Pixels = px(20.);
const ROW_CONTROL_RADIUS: Pixels = px(6.);
/// Between the column of handles and insert buttons and, at the page's
/// edge, the column of remove buttons.
pub const ROW_CONTROL_GAP: Pixels = px(8.);
/// From the page's right edge to the column of handles and insert buttons.
pub const ROW_HANDLES_INSET: Pixels = px(56.);
/// An inserted row's band: as much of it above and below its boxes as
/// there is page between it and the rows next to it.
pub const INSERTED_ROW_MARGIN: Pixels = px(24.);
/// The button that turns row editing on and off, Zed's `IconButton` as in
/// the tab bar: centred over the column of remove buttons, and in the strip
/// above the rows. The play button mirrors it in the top left corner.
pub const EDIT_ROWS_BUTTON_SIZE: Pixels = px(22.);
/// Between the button that shows the layout as JSON and the one that edits
/// the rows, as between the buttons at a tab bar's end.
pub const TOP_BAR_BUTTON_GAP: Pixels = px(4.);
/// Between the play button, or its place, and the revision right of it.
pub const REVISION_GAP: Pixels = px(8.);
/// Between a row's name and its boxes, at the least.
pub const ROW_NAME_GAP: Pixels = px(16.);
/// The least room a row's name and counts show in: with less, they are
/// hidden rather than cut down to a letter or two.
pub const ROW_NAME_MIN_WIDTH: Pixels = px(48.);
/// What a row's name follows, as "Revision:" does the revision.
pub const ROW_NAME_LABEL: &str = "Row Name:";
/// What a row's counts of records follow.
pub const RECEIVED_LABEL: &str = "Total records received:";
pub const FORWARDED_LABEL: &str = "Total records forwarded:";
/// On the data sources' row, what they hold in all, rather than forwarded.
pub const TOTAL_RECORDS_LABEL: &str = "Total records:";
/// While the tree runs, its arrows' dashes and the gaps between them, as
/// React Flow's animated edges' `stroke-dasharray: 5`, and how fast they
/// flow, as its `dashdraw` animation: a dash and a gap each half second.
pub const EDGE_DASH: Pixels = px(5.);
pub const EDGE_FLOW_SPEED: f32 = 20.;
/// Between a label and its value, as the revision's.
const ROW_INFO_LABEL_GAP: Pixels = px(4.);
/// For the prototype, the records each data source's box sends on, and how
/// many an AI filter row takes in for each it passes on.
pub const RECORDS_PER_SOURCE: u64 = 100_000;
pub const FILTER_RATIO: u64 = 1_000;
/// What screen readers call an inserted row.
pub const INSERTED_ROW_LABEL: &str = "New row";
/// How long a new row's band takes to fade away, easing in and out.
pub const NEW_ROW_FADE: Duration = Duration::from_millis(1200);

/// What a level's boxes stand for, and in the JSON layout, the row's
/// `"kind"`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LevelKind {
    /// The data sources the tree grows from.
    #[serde(rename = "data_sources")]
    DataSources,
    /// AI filters over the data sources' records.
    #[serde(rename = "ai_filter")]
    AiFilters,
    /// AI analysis of the filtered records.
    #[serde(rename = "ai_analysis")]
    AiAnalysis,
}

impl LevelKind {
    /// What screen readers call the level's row.
    pub fn label(self) -> &'static str {
        match self {
            Self::DataSources => "Data sources",
            Self::AiFilters => "AI filters",
            Self::AiAnalysis => "AI analysis",
        }
    }

    /// The text of the level's add box, which screen readers read too.
    pub fn add_label(self) -> &'static str {
        match self {
            Self::DataSources => "Add Data Source",
            Self::AiFilters => "Add AI filter",
            Self::AiAnalysis => "Add AI analysis",
        }
    }

    /// What screen readers call the plus-minus button right of the level's
    /// boxes, which opens the level's page to add more or take some out.
    pub fn edit_label(self) -> &'static str {
        match self {
            Self::DataSources => "Add or remove data sources",
            Self::AiFilters => "Add or remove AI filters",
            Self::AiAnalysis => "Add or remove AI analyses",
        }
    }

    /// The title of the level's page, which its add box opens: the add
    /// label without "Add".
    pub fn page_title(self) -> &'static str {
        match self {
            Self::DataSources => "Data Source",
            Self::AiFilters => "AI filter",
            Self::AiAnalysis => "AI analysis",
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
            Self::AiAnalysis => "Analyze, extract and/or summarize content from filtered records.",
        }
    }

    /// What the last box on the level's line says under its name when
    /// `count` boxes don't fit: "…and 1 additional filter".
    pub fn more_label(self, count: usize) -> String {
        let (one, many) = match self {
            Self::DataSources => ("data source", "data sources"),
            Self::AiFilters => ("filter", "filters"),
            Self::AiAnalysis => ("analysis", "analyses"),
        };
        let noun = if count == 1 { one } else { many };
        format!("…and {count} additional {noun}")
    }

    fn add_event(self) -> TreeEvent {
        match self {
            Self::DataSources => TreeEvent::AddDataSource,
            Self::AiFilters => TreeEvent::AddAiFilter,
            Self::AiAnalysis => TreeEvent::AddAiAnalysis,
        }
    }
}

/// A row with a kind, as its parts are drawn: where it is, its id and what
/// its boxes stand for.
#[derive(Clone, Copy, Debug)]
struct RowRef {
    ix: usize,
    id: usize,
    kind: LevelKind,
}

/// A box on a level.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Node {
    pub label: SharedString,
}

/// A row of the tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Level {
    /// The row's own, which stays with it as rows move.
    pub id: usize,
    /// What its boxes stand for: none yet on an inserted row, which offers
    /// to add an AI filter or AI analysis.
    pub kind: Option<LevelKind>,
    pub nodes: Vec<Node>,
    /// Whether it was inserted, rather than one the tree starts with.
    pub inserted: bool,
    /// What the user calls it, which they can change on its Row Settings
    /// page: at first its number, in the order the rows were made, then a
    /// vitamin and a university picked at random (see [`row_names`]).
    pub name: SharedString,
}

impl Level {
    /// The row's name, which screen readers read.
    pub fn label(&self) -> &'static str {
        self.kind.map_or(INSERTED_ROW_LABEL, LevelKind::label)
    }
}

/// The tree's rows, from the top. The project's, so every page showing its
/// tree shows the same rows.
pub struct Levels {
    levels: Vec<Level>,
    next_id: usize,
}

impl Levels {
    /// The rows the tree starts with, which stay first, in the middle and
    /// last: data sources, AI filters and AI analysis.
    pub fn new() -> Self {
        let mut levels = Self {
            levels: Vec::new(),
            next_id: 0,
        };
        for kind in [
            LevelKind::DataSources,
            LevelKind::AiFilters,
            LevelKind::AiAnalysis,
        ] {
            let level = levels.level(Some(kind), false);
            levels.levels.push(level);
        }
        levels
    }

    /// A new row: its id, which is its number in the order the rows were
    /// made, and a name to go with it.
    fn level(&mut self, kind: Option<LevelKind>, inserted: bool) -> Level {
        self.next_id += 1;
        Level {
            id: self.next_id,
            kind,
            nodes: Vec::new(),
            inserted,
            name: row_names::generate(self.next_id),
        }
    }

    pub fn levels(&self) -> &[Level] {
        &self.levels
    }

    /// The row `id`, if it is still there.
    pub fn level_by_id(&self, id: usize) -> Option<&Level> {
        self.levels.iter().find(|level| level.id == id)
    }

    /// Makes the row `id` an AI filter or an AI analysis row, as its
    /// Row Settings page does. The first row stays the data sources'.
    pub fn set_kind(&mut self, id: usize, kind: LevelKind, cx: &mut Context<Self>) {
        if kind != LevelKind::DataSources
            && let Some(ix) = self.index_of(id)
            && ix != 0
            && self.levels[ix].kind != Some(kind)
        {
            self.levels[ix].kind = Some(kind);
            cx.notify();
        }
    }

    /// Names the row `id` `name`.
    pub fn rename(&mut self, id: usize, name: SharedString, cx: &mut Context<Self>) {
        if let Some(ix) = self.index_of(id)
            && self.levels[ix].name != name
        {
            self.levels[ix].name = name;
            cx.notify();
        }
    }

    fn index_of(&self, id: usize) -> Option<usize> {
        self.levels.iter().position(|level| level.id == id)
    }

    /// Inserts a row, with no kind yet, at `ix`, anywhere under the first
    /// row, and returns its id.
    pub fn insert(&mut self, ix: usize, cx: &mut Context<Self>) -> Option<usize> {
        if !(1..=self.levels.len()).contains(&ix) {
            return None;
        }
        let level = self.level(None, true);
        let id = level.id;
        self.levels.insert(ix, level);
        cx.notify();
        Some(id)
    }

    /// Inserts a row, with no kind yet, above or below the row `id`, as its
    /// "…" menu does: anywhere but above the first row. Returns its id.
    pub fn insert_next_to(
        &mut self,
        id: usize,
        below: bool,
        cx: &mut Context<Self>,
    ) -> Option<usize> {
        let ix = self.index_of(id)?;
        self.insert(ix + usize::from(below), cx)
    }

    /// Whether the row `id` can be removed: any row but the first, the data
    /// sources', while another stays under it.
    pub fn can_remove(&self, id: usize) -> bool {
        self.index_of(id)
            .is_some_and(|ix| ix != 0 && self.levels.len() > 2)
    }

    /// Removes the row `id`, if it can be.
    pub fn remove(&mut self, id: usize, cx: &mut Context<Self>) {
        if self.can_remove(id)
            && let Some(ix) = self.index_of(id)
        {
            self.levels.remove(ix);
            cx.notify();
        }
    }

    /// Makes the rows those given, by id, name and kind, from the top, as
    /// the JSON page does: a row whose id is kept stays the row it was,
    /// and one whose id is new is inserted. Rows made later are numbered on
    /// from the highest id.
    pub fn set_rows(
        &mut self,
        rows: impl IntoIterator<Item = (usize, SharedString, Option<LevelKind>)>,
        cx: &mut Context<Self>,
    ) {
        let levels: Vec<Level> = rows
            .into_iter()
            .map(|(id, name, kind)| match self.level_by_id(id) {
                Some(level) => Level {
                    kind,
                    name,
                    ..level.clone()
                },
                None => Level {
                    id,
                    kind,
                    nodes: Vec::new(),
                    inserted: true,
                    name,
                },
            })
            .collect();
        if levels != self.levels {
            self.next_id = levels
                .iter()
                .map(|level| level.id)
                .fold(self.next_id, usize::max);
            self.levels = levels;
            cx.notify();
        }
    }

    /// Moves the row at `from` to `to`, shifting the rows between: neither
    /// can be the first row or the last.
    pub fn move_level(&mut self, from: usize, to: usize, cx: &mut Context<Self>) {
        let middle = 1..self.levels.len().saturating_sub(1);
        if from != to && middle.contains(&from) && middle.contains(&to) {
            let level = self.levels.remove(from);
            self.levels.insert(to, level);
            cx.notify();
        }
    }
}

impl Default for Levels {
    fn default() -> Self {
        Self::new()
    }
}

/// What a row's handle drags: the row, by its id, on the page it is on.
#[derive(Clone)]
pub struct DraggedRow {
    tree: EntityId,
    id: usize,
}

impl Render for DraggedRow {
    /// The handle, lifted: where the pointer took it, raised over the page.
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme::colors(cx);
        div()
            .flex()
            .items_center()
            .justify_center()
            .size(ROW_CONTROL_SIZE)
            .rounded(ROW_CONTROL_RADIUS)
            .border_1()
            .border_color(colors.border)
            .bg(colors.elevated_surface_background)
            .shadow_md()
            .text_color(colors.text)
            .child(
                Icon::default()
                    .data(icons::DRAG_HANDLE)
                    .size(ROW_CONTROL_ICON_SIZE),
            )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreeEvent {
    /// A level's add box or plus button was clicked, or pressed with enter
    /// or space.
    AddDataSource,
    AddAiFilter,
    AddAiAnalysis,
}

/// The tree page. It is a permanent item: always the first tab of its pane.
/// A split clones it into a pinned tab that is not permanent, so the new
/// pane closes once its tabs do.
pub struct TreeItem {
    focus_handle: FocusHandle,
    /// False for a split's clone.
    permanent: bool,
    /// The workspace the tab is in, where the add boxes open their pages.
    workspace: Option<WeakEntity<Workspace>>,
    /// What the level pages set up, which they share with the tab.
    setup: ProjectSetup,
    /// Whether the rows are being edited: the page's own state, which a
    /// split's clone starts without.
    editing_rows: bool,
    /// While the `{}` button is pressed, the layout as JSON, shown in the
    /// rows' place: the page's own state too, which a split's clone keeps.
    json: Option<Entity<JsonView>>,
    /// The id of the row being dragged by its handle on this page.
    dragged: Option<usize>,
    /// Where the levels are scrolled to.
    scroll: ScrollHandle,
    /// The arrows the last frame drew.
    edges: Rc<RefCell<Vec<Edge>>>,
    /// How far the last frame's dashes had flowed along the arrows, while
    /// the tree ran.
    edge_flow: Rc<Cell<Option<Pixels>>>,
    /// The ids of the row whose "…" button the pointer is over and of the
    /// row whose menu is open, either of which highlights its row.
    actions_hovered: Option<usize>,
    actions_menu: Option<usize>,
    /// The band the last frame drew behind the highlighted row.
    highlight: Rc<RefCell<Option<Bounds<Pixels>>>>,
    /// The rows inserted on this page that its band still marks new, by
    /// id.
    new_rows: HashMap<usize, NewRow>,
    _observe_setup: [Subscription; 7],
}

/// How an inserted row's band marks it new.
#[derive(Clone, Copy, Debug, PartialEq)]
enum NewRow {
    /// In full, while the rows are being edited.
    Held,
    /// Fading away since the instant given.
    Fading(Instant),
}

impl NewRow {
    /// How strongly the band shows at `now`: 1 in full, to 0 once it has
    /// faded, or at once when motion is reduced.
    fn opacity(self, now: Instant, reduce_motion: bool) -> f32 {
        match self {
            Self::Held => 1.,
            Self::Fading(_) if reduce_motion => 0.,
            Self::Fading(start) => {
                let elapsed = now.saturating_duration_since(start);
                let progress = elapsed.as_secs_f32() / NEW_ROW_FADE.as_secs_f32();
                1. - ease_in_out(progress.min(1.))
            }
        }
    }
}

/// An arrow from a box on one row to a box on the row under it, in window
/// coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edge {
    /// The upper row's place among the rows; the lower row is the next.
    pub row: usize,
    /// The two boxes' places on their rows, among the boxes shown: the last
    /// one shown stands for those stacked under it.
    pub from_box: usize,
    pub to_box: usize,
    /// The middle of the upper box's bottom edge, or of its stack's.
    pub from: Point<Pixels>,
    /// The middle of the lower box's top edge, where the arrowhead's tip
    /// is.
    pub to: Point<Pixels>,
}

/// Where the chosen boxes of each row that has them ended up this frame,
/// by the row's place, for the arrows between them.
#[derive(Default)]
struct Anchors {
    rows: BTreeMap<usize, Vec<Bounds<Pixels>>>,
}

impl Anchors {
    /// An arrow from every box of a row to every box of the row under it,
    /// where both have boxes: by row, then by upper box, then by lower box.
    fn edges(&self) -> Vec<Edge> {
        self.rows
            .iter()
            .filter_map(|(&row, upper)| Some((row, upper, self.rows.get(&(row + 1))?)))
            .flat_map(|(row, upper, lower)| {
                upper.iter().enumerate().flat_map(move |(from_box, from)| {
                    lower.iter().enumerate().map(move |(to_box, to)| Edge {
                        row,
                        from_box,
                        to_box,
                        from: point(from.center().x, from.bottom()),
                        to: point(to.center().x, to.top()),
                    })
                })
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

/// What a project is set up with: the tree's rows, its layout, whether it
/// runs, its revision, and on the level pages its data sources and the
/// prompts of its AI filters and its AI analysis. The 🔬 tab owns it, so it
/// outlives the pages.
#[derive(Clone)]
pub struct ProjectSetup {
    pub levels: Entity<Levels>,
    /// What the rows hold, as the JSON shows it.
    pub layout: Entity<TreeLayout>,
    pub run: Entity<Run>,
    pub revision: Entity<Revision>,
    pub data_sources: Entity<DataSources>,
    pub ai_filters: Entity<Prompts>,
    /// None yet: there are no AI analysis prompts to start from.
    pub ai_analysis: Entity<Prompts>,
}

impl ProjectSetup {
    /// The prompts of the rows of `kind`: none for the data sources.
    pub fn prompts(&self, kind: LevelKind) -> Option<&Entity<Prompts>> {
        match kind {
            LevelKind::DataSources => None,
            LevelKind::AiFilters => Some(&self.ai_filters),
            LevelKind::AiAnalysis => Some(&self.ai_analysis),
        }
    }
}

/// Whether the project's tree runs, its AI filters and AI analysis taking
/// in its data sources' records. A run is of the layout it started on: any
/// change to the layout pauses it, made on the 🔬 page, a level's or a
/// row's page or in the JSON, and it starts again only from the play
/// button.
pub struct Run {
    running: bool,
    /// When the play button last started the run.
    since: Option<Instant>,
    /// Whether there has been something to run, since when the play button
    /// shows, if only as a stop sign.
    shown: bool,
    layout: Entity<TreeLayout>,
    _subscriptions: [Subscription; 2],
}

/// What a [`Run`] reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunEvent {
    /// The play button started a run.
    Started,
}

impl EventEmitter<RunEvent> for Run {}

impl Run {
    pub fn new(layout: Entity<TreeLayout>, cx: &mut Context<Self>) -> Self {
        let subscriptions = [
            cx.subscribe(&layout, |this, _, _: &TreeLayoutEvent, cx| {
                if this.running {
                    this.running = false;
                    cx.notify();
                }
            }),
            // A run stops when nothing is left to run: the last source
            // switched off, the boxes under the sources gone, or JSON that
            // doesn't apply. The button shows once there is something.
            cx.observe(&layout, |this, _, cx| {
                let can_run = this.can_run(cx);
                if (this.running && !can_run) || (can_run && !this.shown) {
                    this.running &= can_run;
                    this.shown |= can_run;
                    cx.notify();
                }
            }),
        ];
        Self {
            running: false,
            since: None,
            shown: layout.read(cx).can_run(),
            layout,
            _subscriptions: subscriptions,
        }
    }

    /// Whether there is something to run: a data source that is on, and
    /// under it, connected by the arrows, boxes on the next row, AI filters
    /// or AI analysis; and no JSON shown holding text that doesn't apply.
    pub fn can_run(&self, cx: &App) -> bool {
        self.layout.read(cx).can_run()
    }

    /// Whether the play button shows: once there has been something to run,
    /// it stays, a stop sign while there is nothing.
    pub fn is_shown(&self) -> bool {
        self.shown
    }

    pub fn is_running(&self) -> bool {
        self.running
    }

    /// While the tree runs, when the play button started it.
    pub fn running_since(&self) -> Option<Instant> {
        self.since.filter(|_| self.running)
    }

    /// Runs the tree, if there is something to run, or pauses it.
    pub fn toggle(&mut self, cx: &mut Context<Self>) {
        if self.running {
            self.running = false;
        } else if self.can_run(cx) {
            self.running = true;
            self.since = Some(cx.background_executor().now());
            cx.emit(RunEvent::Started);
        } else {
            return;
        }
        cx.notify();
    }
}

/// The project's revision, shown right of the play button once it has
/// first been clicked: a number and a hash for the layout the tree runs, as
/// a commit's for a tree of files. The first click makes the first, 1,
/// from the layout it runs. From then on, a click that runs a layout other
/// than the revision's, with rows added, removed, moved, renamed or made
/// the other type, or boxes added or taken away, makes a new one, the
/// number one up and a new hash picked at random; one that runs the same
/// layout leaves it. Changes between clicks make none.
pub struct Revision {
    number: usize,
    hash: SharedString,
    /// The layout the revision is of, once the tree has run.
    layout_run: Option<Layout>,
    layout: Entity<TreeLayout>,
    _subscription: Subscription,
}

impl Revision {
    /// The first revision, 1, which `run` makes of the layout it first
    /// runs.
    pub fn new(layout: Entity<TreeLayout>, run: &Entity<Run>, cx: &mut Context<Self>) -> Self {
        Self {
            number: 1,
            hash: new_hash(),
            layout_run: None,
            layout,
            _subscription: cx.subscribe(run, |this, _, _: &RunEvent, cx| this.run(cx)),
        }
    }

    /// Whether the tree has run, so that the revision shows.
    pub fn is_shown(&self) -> bool {
        self.layout_run.is_some()
    }

    /// One for the first revision, and one up for each after it.
    pub fn number(&self) -> usize {
        self.number
    }

    /// Seven hex digits, as git shortens a commit's hash.
    pub fn hash(&self) -> &SharedString {
        &self.hash
    }

    /// Takes in a run of the layout as it is now: a new revision if the
    /// layout isn't the revision's.
    fn run(&mut self, cx: &mut Context<Self>) {
        let layout = self.layout.read(cx).layout().clone();
        match &self.layout_run {
            Some(run) if *run == layout => return,
            Some(_) => {
                self.number += 1;
                self.hash = new_hash();
            }
            None => {}
        }
        self.layout_run = Some(layout);
        cx.notify();
    }
}

/// A new revision's hash, picked at random: seven hex digits.
fn new_hash() -> SharedString {
    format!("{:07x}", fastrand::u32(..1 << 28)).into()
}

impl TreeItem {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let levels = cx.new(|_| Levels::new());
        let data_sources = cx.new(|_| DataSources::sample());
        let ai_filters = cx.new(|_| Prompts::sample());
        let ai_analysis = cx.new(|_| Prompts::new(Vec::new()));
        let layout = cx.new(|cx| {
            TreeLayout::new(
                levels.clone(),
                data_sources.clone(),
                ai_filters.clone(),
                ai_analysis.clone(),
                cx,
            )
        });
        let run = cx.new(|cx| Run::new(layout.clone(), cx));
        let setup = ProjectSetup {
            revision: cx.new(|cx| Revision::new(layout.clone(), &run, cx)),
            run,
            layout,
            levels,
            data_sources,
            ai_filters,
            ai_analysis,
        };
        Self::on_setup(setup, true, cx)
    }

    /// A page showing `setup`, which a split's clone shares with the page
    /// it was cloned from.
    fn on_setup(setup: ProjectSetup, permanent: bool, cx: &mut Context<Self>) -> Self {
        // The levels show what is chosen on their pages, and the play
        // button whether the JSON applies.
        let observe_setup = [
            cx.observe(&setup.levels, |_, _, cx| cx.notify()),
            cx.observe(&setup.layout, |_, _, cx| cx.notify()),
            cx.observe(&setup.run, |_, _, cx| cx.notify()),
            cx.observe(&setup.revision, |_, _, cx| cx.notify()),
            cx.observe(&setup.data_sources, |_, _, cx| cx.notify()),
            cx.observe(&setup.ai_filters, |_, _, cx| cx.notify()),
            cx.observe(&setup.ai_analysis, |_, _, cx| cx.notify()),
        ];
        Self {
            focus_handle: cx.focus_handle(),
            permanent,
            workspace: None,
            setup,
            editing_rows: false,
            json: None,
            dragged: None,
            scroll: ScrollHandle::new(),
            edges: Rc::default(),
            edge_flow: Rc::default(),
            actions_hovered: None,
            actions_menu: None,
            highlight: Rc::default(),
            new_rows: HashMap::new(),
            _observe_setup: observe_setup,
        }
    }

    /// The arrows from the data sources to the AI filters, as the page last
    /// drew them: none while the rows are being edited.
    pub fn edges(&self) -> Vec<Edge> {
        self.edges.borrow().clone()
    }

    /// While the tree runs, how far the last frame's dashes had flowed
    /// along the arrows, within a dash and a gap: none while it doesn't.
    pub fn edge_flow(&self) -> Option<Pixels> {
        self.edge_flow.get()
    }

    /// The id of the row highlighted because the pointer is over its "…"
    /// button or its menu is open: the open menu's row, if there is one.
    pub fn highlighted_row(&self) -> Option<usize> {
        self.actions_menu.or(self.actions_hovered)
    }

    /// The band the page last drew behind the highlighted row, in window
    /// coordinates.
    pub fn row_highlight(&self) -> Option<Bounds<Pixels>> {
        *self.highlight.borrow()
    }

    /// Whether the rows are being edited.
    pub fn is_editing_rows(&self) -> bool {
        self.editing_rows
    }

    /// The layout as JSON, while the page shows it in the rows' place.
    pub fn json_view(&self) -> Option<&Entity<JsonView>> {
        self.json.as_ref()
    }

    /// Shows the layout as JSON in the rows' place, focused, as the `{}`
    /// button does, ending row editing; or, while it shows, the rows
    /// again.
    pub fn toggle_json(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(view) = self.json.take() {
            // Closed now rather than once the view is released, so that
            // text that doesn't apply goes as the rows show.
            let id = view.entity_id();
            self.setup
                .layout
                .update(cx, |layout, cx| layout.set_view_open(id, false, cx));
            window.focus(&self.focus_handle, cx);
        } else {
            if self.editing_rows {
                self.toggle_editing_rows(cx);
            }
            self.clear_row_highlight();
            let (layout, page, workspace) = (
                self.setup.layout.clone(),
                cx.entity_id(),
                self.workspace.clone(),
            );
            let view = cx.new(|cx| JsonView::new(layout, page, workspace, window, cx));
            window.focus(&view.read(cx).focus_handle(cx), cx);
            self.json = Some(view);
        }
        cx.notify();
    }

    /// Turns row editing on or off, as the button in the page's top right
    /// corner does. Its controls take the place of the "…" buttons. Turned
    /// off, the bands of the rows inserted while it was on fade away.
    pub fn toggle_editing_rows(&mut self, cx: &mut Context<Self>) {
        self.editing_rows = !self.editing_rows;
        self.clear_row_highlight();
        if !self.editing_rows {
            let now = cx.background_executor().now();
            for new in self.new_rows.values_mut() {
                if *new == NewRow::Held {
                    *new = NewRow::Fading(now);
                }
            }
        }
        cx.notify();
    }

    /// Marks the row `id`, just inserted on this page, new: its band shows
    /// in full while the rows are being edited, and otherwise fades away
    /// from now.
    fn mark_new(&mut self, id: Option<usize>, cx: &mut Context<Self>) {
        if let Some(id) = id {
            let new = if self.editing_rows {
                NewRow::Held
            } else {
                NewRow::Fading(cx.background_executor().now())
            };
            self.new_rows.insert(id, new);
            cx.notify();
        }
    }

    /// How strongly the band of the row `id` shows: 1 while it is new and
    /// the rows are being edited, then fading to 0, at which it stays, as
    /// for every row not inserted on this page.
    pub fn new_row_opacity(&self, id: usize, cx: &App) -> f32 {
        self.new_rows.get(&id).map_or(0., |new| {
            new.opacity(cx.background_executor().now(), cx.reduce_motion())
        })
    }

    /// Forgets the "…" button hovered and the menu open, as the buttons go.
    /// One that goes from under the pointer reports no hover end.
    fn clear_row_highlight(&mut self) {
        self.actions_hovered = None;
        self.actions_menu = None;
    }

    /// What the project is set up with, which the page's split clones and
    /// the agent panel share.
    pub fn setup(&self) -> &ProjectSetup {
        &self.setup
    }

    /// The data sources and which are on.
    pub fn data_sources(&self) -> &Entity<DataSources> {
        &self.setup.data_sources
    }

    /// Whether the tree runs.
    pub fn run(&self) -> &Entity<Run> {
        &self.setup.run
    }

    /// The project's revision.
    pub fn revision(&self) -> &Entity<Revision> {
        &self.setup.revision
    }

    /// The project's layout, which the JSON shows.
    pub fn layout(&self) -> &Entity<TreeLayout> {
        &self.setup.layout
    }

    /// The AI filters' prompts and which each row includes.
    pub fn ai_filters(&self) -> &Entity<Prompts> {
        &self.setup.ai_filters
    }

    /// The AI analysis prompts and which each row includes.
    pub fn ai_analysis(&self) -> &Entity<Prompts> {
        &self.setup.ai_analysis
    }

    /// The levels, from the top. The boxes of what the pages have chosen
    /// are not in it: they are the sources that are on in
    /// [`Self::data_sources`] and the prompts included in
    /// [`Self::ai_filters`].
    pub fn levels<'a>(&self, cx: &'a App) -> &'a [Level] {
        self.setup.levels.read(cx).levels()
    }

    /// Inserts a row under the row at `ix`, as the insert button in the gap
    /// under it does.
    pub fn insert_level_below(&mut self, ix: usize, cx: &mut Context<Self>) {
        let id = self
            .setup
            .levels
            .update(cx, |levels, cx| levels.insert(ix + 1, cx));
        self.mark_new(id, cx);
    }

    /// Inserts a row above or below the row `id`, as its "…" menu's "Add
    /// Row Above" and "Add Row Below" do.
    pub fn insert_level_next_to(&mut self, id: usize, below: bool, cx: &mut Context<Self>) {
        let id = self
            .setup
            .levels
            .update(cx, |levels, cx| levels.insert_next_to(id, below, cx));
        self.mark_new(id, cx);
    }

    /// Makes the row `id` an AI filter or AI analysis row, as its Row
    /// Settings page does.
    pub fn set_level_kind(&mut self, id: usize, kind: LevelKind, cx: &mut Context<Self>) {
        self.setup
            .levels
            .update(cx, |levels, cx| levels.set_kind(id, kind, cx));
    }

    /// Names the row `id` `name`, as its Row Settings page does.
    pub fn rename_level(&mut self, id: usize, name: SharedString, cx: &mut Context<Self>) {
        self.setup
            .levels
            .update(cx, |levels, cx| levels.rename(id, name, cx));
    }

    /// Removes the row `id`, as an inserted row's remove button and a row's
    /// "Remove Row" do.
    pub fn remove_level(&mut self, id: usize, cx: &mut Context<Self>) {
        self.setup
            .levels
            .update(cx, |levels, cx| levels.remove(id, cx));
        // Its "…" button goes, and the rows under it move up.
        self.clear_row_highlight();
    }

    /// While a row is dragged, moves it into the place of the row `target`,
    /// whose row was last drawn in `bounds`, when the pointer is past the
    /// target's middle in the direction it is moving from: above it for a
    /// row from below, below it for a row from above.
    fn drag_row_over(
        &mut self,
        target: usize,
        event: &DragMoveEvent<DraggedRow>,
        cx: &mut Context<Self>,
    ) {
        let dragged = event.drag(cx).clone();
        if dragged.tree != cx.entity_id() {
            return;
        }
        if self.dragged != Some(dragged.id) {
            self.dragged = Some(dragged.id);
            cx.notify();
        }
        let y = event.event.position.y;
        let middle = event.bounds.center().y;
        self.setup.levels.update(cx, |levels, cx| {
            let (Some(from), Some(to)) = (levels.index_of(dragged.id), levels.index_of(target))
            else {
                return;
            };
            if (to < from && y < middle) || (to > from && y > middle) {
                levels.move_level(from, to, cx);
            }
        });
    }

    /// The records each of `levels` receives and forwards, by its boxes.
    fn record_counts(&self, levels: &[Level], cx: &App) -> Vec<RecordCounts> {
        let sources = self.setup.data_sources.read(cx);
        let rows: Vec<_> = levels
            .iter()
            .map(|level| {
                let boxes = level.kind.map_or(0, |kind| {
                    let prompts = self.setup.prompts(kind).map(|prompts| prompts.read(cx));
                    chosen(kind, level.id, sources, prompts).len()
                });
                (level.kind, boxes)
            })
            .collect();
        record_counts(&rows)
    }

    fn render_level(
        &self,
        ix: usize,
        levels: &[Level],
        counts: RecordCounts,
        anchors: &Rc<RefCell<Anchors>>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = theme::colors(cx);
        let level = &levels[ix];
        let last = levels.len() - 1;
        // Next to an inserted row, its band makes up half the gap.
        let top = if ix == 0 {
            px(0.)
        } else if level.kind.is_none() || levels[ix - 1].kind.is_none() {
            INSERTED_ROW_MARGIN
        } else {
            LEVEL_GAP
        };
        let row = div()
            .id(ElementId::NamedInteger(
                "tree-level".into(),
                level.id as u64,
            ))
            .debug_selector(move || format!("tree-level-{ix}"))
            .role(Role::Group)
            .aria_label(level.label())
            .when_some(level.kind, |row, kind| {
                row.aria_description(kind.description())
            })
            .relative()
            .flex()
            .flex_none()
            .justify_center()
            .w_full()
            .mt(top);
        let band = self.new_row_opacity(level.id, cx);
        let (row, content) = match level.kind {
            Some(kind) => {
                let at = RowRef {
                    ix,
                    id: level.id,
                    kind,
                };
                let chosen = self.chosen(at, cx);
                let content = match chosen.len() {
                    0 => RowContent::Add,
                    count => RowContent::Chosen(count),
                };
                (
                    self.render_level_content(row, at, chosen, anchors, cx),
                    content,
                )
            }
            None => (
                row.when(band > 0., |row| {
                    row.bg(colors.inserted_row_background.opacity(band))
                })
                .py(INSERTED_ROW_MARGIN)
                .child(
                    // Where a level's first two boxes are, with the place
                    // of its plus after them.
                    div()
                        .debug_selector(move || format!("tree-level-{ix}-content"))
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap(CHOSEN_GAP)
                        .child(self.render_choice_box(ix, level.id, LevelKind::AiFilters, cx))
                        .child(self.render_choice_box(ix, level.id, LevelKind::AiAnalysis, cx))
                        .child(div().flex_none().size(ADD_BUTTON_SIZE)),
                ),
                RowContent::Choice,
            ),
        };
        // The name, level with the top of the boxes: inside an inserted
        // row's band. How much room it has depends on the row's width,
        // which is only known once it is laid out: the name is built then.
        // Shown only while the row is highlighted from its "…" button.
        let (name, colors) = (level.name.clone(), theme::colors(cx));
        let name_top = if level.kind.is_none() {
            INSERTED_ROW_MARGIN
        } else {
            px(0.)
        };
        let row = row.when(self.highlighted_row() == Some(level.id), |row| {
            row.child(
                container_query(move |size, window, _| {
                    let width = row_name_width(content, size.width);
                    render_row_info(ix, name, counts, width, colors, window).pt(name_top)
                })
                .absolute()
                .top_0()
                .left_0(),
            )
        });
        // The first and last rows stay put, so a row in between moves only
        // when there is another to trade places with.
        let draggable = ix != 0 && ix != last && levels.len() > 3;
        let target = level.id;
        row.when(!self.editing_rows, |row| {
            row.child(self.render_row_actions_button(ix, level, cx))
        })
        .when(self.editing_rows && draggable, |row| {
            row.on_drag_move(
                cx.listener(move |this, event, _, cx| this.drag_row_over(target, event, cx)),
            )
            .when(self.dragged == Some(level.id), |row| row.opacity(0.5))
            .child(self.render_drag_handle(ix, level, cx))
        })
        // The button in the gap above the row is the row's, not the one
        // above's, so that it is painted over the band of an inserted row.
        .when(self.editing_rows && ix > 0, |row| {
            row.child(self.render_insert_button(ix - 1, &levels[ix - 1], top, cx))
        })
        // Any row but the first, the data sources', goes, as long as
        // another stays under it, as with its "…" menu's "Remove Row".
        .when(self.editing_rows && ix != 0 && levels.len() > 2, |row| {
            row.child(self.render_remove_row_button(ix, level, cx))
        })
        .into_any_element()
    }

    /// A level's boxes: what its page has chosen, or its add box and
    /// description.
    fn render_level_content(
        &self,
        row: Stateful<Div>,
        at: RowRef,
        chosen: Vec<Chosen>,
        anchors: &Rc<RefCell<Anchors>>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        if !chosen.is_empty() {
            // How many boxes fit beside the plus depends on the row's width,
            // which is only known once it is laid out: the row is built then.
            let anchors = anchors.clone();
            let tree = cx.entity();
            let line = container_query(move |size, _, cx| {
                tree.update(cx, |this, cx| {
                    this.render_chosen_line(at, chosen, size, anchors, cx)
                })
            });
            return row.px(NODE_GAP).child(line.h(NODE_HEIGHT));
        }
        // Whether the description fits depends on the row's width, which
        // is only known once it is laid out: the row is built then. At its
        // longest the description is shorter than the box.
        let tree = cx.entity();
        let line = container_query(move |size, _, cx| {
            tree.update(cx, |this, cx| this.render_add_line(at, size, cx))
        });
        row.child(line.h(NODE_HEIGHT))
    }

    /// A level's add box and, to its right, the description in a narrow
    /// wrapping column, centred together in `size`. The description shows
    /// only where it fits clear of the row's controls at either end, and
    /// not while editing rows, when its place is kept so the add box stays
    /// where it was; where it doesn't fit, the box is centred alone.
    fn render_add_line(&self, at: RowRef, size: Size<Pixels>, cx: &mut Context<Self>) -> Div {
        let colors = theme::colors(cx);
        let RowRef { ix, kind, .. } = at;
        let fits = description_fits(size.width);
        let description = fits.then(|| {
            div()
                .flex_none()
                .w(DESCRIPTION_WIDTH)
                .when(!self.editing_rows, |this| {
                    this.debug_selector(move || format!("tree-level-{ix}-description"))
                        .text_size(theme::TEXT_UI_SIZE)
                        .text_color(colors.text_muted)
                        .child(
                            div()
                                .debug_selector(move || format!("tree-level-{ix}-description-text"))
                                .w_full()
                                .child(kind.description()),
                        )
                })
        });
        div()
            .flex()
            .justify_center()
            .items_center()
            .w(size.width)
            .h(size.height)
            .child(
                div()
                    .debug_selector(move || format!("tree-level-{ix}-content"))
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(DESCRIPTION_GAP)
                    .child(self.render_add_box(at, cx))
                    .children(description),
            )
    }

    /// One of an inserted row's two add boxes, which say what the row can
    /// hold. A click makes the row one and shows its Row Settings page.
    fn render_choice_box(
        &self,
        ix: usize,
        id: usize,
        kind: LevelKind,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let slug = match kind {
            LevelKind::DataSources => "data-source",
            LevelKind::AiFilters => "ai-filter",
            LevelKind::AiAnalysis => "ai-analysis",
        };
        add_box(
            theme::colors(cx),
            SharedString::from(format!("tree-choice-{ix}-{slug}")).into(),
            format!("tree-level-{ix}-add-{slug}"),
            kind.add_label(),
        )
        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
            this.choose_kind(id, kind, window, cx)
        }))
    }

    /// While editing rows, a handle at the right end of a row to drag it
    /// up or down by, centred on the row.
    fn render_drag_handle(
        &self,
        ix: usize,
        level: &Level,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        let dragged = DraggedRow {
            tree: cx.entity_id(),
            id: level.id,
        };
        row_control_slot().right(ROW_HANDLES_INSET).child(
            // Filled, so the dots don't show between the handle's bars.
            row_control(self.control_fill(level, cx), colors)
                .id(ElementId::NamedInteger(
                    "tree-drag-row".into(),
                    level.id as u64,
                ))
                .debug_selector(move || format!("tree-level-{ix}-drag-handle"))
                .role(Role::Button)
                .aria_label(SharedString::from(format!("Move {}", row_name(level))))
                .focusable()
                .cursor_grab()
                .on_drag(dragged, |row, _, _, cx| cx.new(|_| row.clone()))
                .child(
                    Icon::default()
                        .data(icons::DRAG_HANDLE)
                        .size(ROW_CONTROL_ICON_SIZE),
                ),
        )
    }

    /// While editing rows, a button in the gap under the row at `ix`,
    /// `gap` high, in the column of handles, that inserts a row there: an
    /// add button's dashed frame, centred in the gap. Next to an inserted
    /// row, whose band leaves half a gap, it overlaps the band.
    fn render_insert_button(
        &self,
        ix: usize,
        level: &Level,
        gap: Pixels,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        let frame = div()
            .absolute()
            .top(-(gap + ROW_CONTROL_SIZE) / 2.)
            .right(ROW_HANDLES_INSET)
            .flex()
            .items_center()
            .justify_center()
            .size(ROW_CONTROL_SIZE)
            .rounded(ROW_CONTROL_RADIUS)
            .border_1()
            .border_color(colors.node_border)
            .bg(colors.node_background);
        add_style(frame, colors)
            .id(ElementId::NamedInteger(
                "tree-insert-row".into(),
                level.id as u64,
            ))
            .debug_selector(move || format!("tree-level-{ix}-insert-below"))
            .role(Role::Button)
            .aria_label(SharedString::from(format!(
                "Insert row below {}",
                level.label()
            )))
            .focusable()
            .focus_visible(|style| style.border_color(colors.border_focused))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                // The button gives way to the new row's handle: the page
                // keeps the focus.
                window.focus(&this.focus_handle, cx);
                this.insert_level_below(ix, cx)
            }))
            .child(
                Icon::default()
                    .data(icons::ROW_INSERT)
                    .size(ROW_CONTROL_ICON_SIZE),
            )
    }

    /// While editing rows, a button right of a row's handle, or of where
    /// its handle would be, at the page's edge, that removes the row.
    fn render_remove_row_button(
        &self,
        ix: usize,
        level: &Level,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        let id = level.id;
        row_control_slot().right(ROW_CONTROLS_INSET).child(
            row_control(self.control_fill(level, cx), colors)
                .id(ElementId::NamedInteger("tree-remove-row".into(), id as u64))
                .debug_selector(move || format!("tree-level-{ix}-remove-row"))
                .role(Role::Button)
                .aria_label(SharedString::from(format!("Remove {}", row_name(level))))
                .focusable()
                .cursor_pointer()
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    // The page keeps the focus as the button goes.
                    window.focus(&this.focus_handle, cx);
                    this.remove_level(id, cx)
                }))
                .child(
                    Icon::default()
                        .data(icons::CLOSE)
                        .size(ROW_CONTROL_ICON_SIZE),
                ),
        )
    }

    /// The fill of the row `level`'s controls.
    fn control_fill(&self, level: &Level, cx: &App) -> Hsla {
        control_background(self.new_row_opacity(level.id, cx), theme::colors(cx))
    }

    /// Unless the rows are being edited, a button at the right end of every
    /// row, where a row's remove button is while they are, for a
    /// menu of the row's actions, opening under it towards the page: "Add
    /// Row Above" and "Add Row Below", disabled above the first row and
    /// below the last, then "Row Settings", which shows the Row Settings
    /// page, and on every row but the first, "Remove Row", disabled on the
    /// only row under it. While the pointer is over it or its menu is open,
    /// its row is highlighted.
    fn render_row_actions_button(
        &self,
        ix: usize,
        level: &Level,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        let id = level.id;
        // Set while true, and cleared only by the row that set it, as the
        // next row's button may report its start before this one its end.
        let track = |state: fn(&mut Self) -> &mut Option<usize>| {
            cx.listener(move |this: &mut Self, on: &bool, _, cx| {
                let state = state(this);
                if *on {
                    *state = Some(id);
                } else if *state == Some(id) {
                    *state = None;
                }
                cx.notify();
            })
        };
        let (on_hover, on_open_change) = (
            track(|this| &mut this.actions_hovered),
            track(|this| &mut this.actions_menu),
        );
        let button = row_control(self.control_fill(level, cx), colors)
            .id(ElementId::NamedInteger(
                "tree-row-actions".into(),
                level.id as u64,
            ))
            .debug_selector(move || format!("tree-level-{ix}-actions"))
            .role(Role::Button)
            .aria_label(SharedString::from(format!(
                "Actions for {}",
                row_name(level)
            )))
            .focusable()
            .cursor_pointer()
            .on_hover(on_hover)
            .child(
                Icon::default()
                    .data(icons::ELLIPSIS)
                    .size(ROW_CONTROL_ICON_SIZE),
            );
        let (workspace, focus) = (self.workspace.clone(), self.focus_handle.clone());
        let (tree, setup) = (cx.weak_entity(), self.setup.clone());
        // No row goes above the first, and the first stays, with a row
        // under it.
        let removable = setup.levels.read(cx).can_remove(id);
        row_control_slot().right(ROW_CONTROLS_INSET).child(
            RowActionsButton {
                base: button,
                open: false,
            }
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu: PopupMenu, _, _| {
                let add = |label, below: bool| {
                    let tree = tree.clone();
                    menu_entry(label, None, focus.clone())
                        .disabled(!below && ix == 0)
                        .on_click(move |_, _, cx| {
                            tree.update(cx, |tree, cx| tree.insert_level_next_to(id, below, cx))
                                .ok();
                        })
                };
                let (workspace, setup) = (workspace.clone(), setup.clone());
                let remove = {
                    let tree = tree.clone();
                    menu_entry("Remove Row", None, focus.clone())
                        .disabled(!removable)
                        .on_click(move |_, window, cx| {
                            tree.update(cx, |tree, cx| {
                                // The page keeps the focus as the "…"
                                // button, which had it, goes.
                                window.focus(&tree.focus_handle, cx);
                                tree.remove_level(id, cx)
                            })
                            .ok();
                        })
                };
                menu.item(add("Add Row Above", false))
                    .item(add("Add Row Below", true))
                    .separator()
                    .item(
                        menu_entry(ROW_SETTINGS_TITLE, None, focus.clone()).on_click(
                            move |_, window, cx| {
                                if let Some(workspace) =
                                    workspace.as_ref().and_then(WeakEntity::upgrade)
                                {
                                    let setup = setup.clone();
                                    workspace.update(cx, |workspace, cx| {
                                        open_row_settings(workspace, setup, id, window, cx)
                                    });
                                }
                            },
                        ),
                    )
                    .when(ix != 0, |menu| menu.separator().item(remove))
            })
            .on_open_change(on_open_change),
        )
    }

    /// The page's top right corner: the button that shows the layout as
    /// JSON, then the one that turns row editing on and off, centred over
    /// the column of remove buttons, each shown pressed while it is on.
    fn render_top_right_buttons(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (json, editing) = (self.json.is_some(), self.editing_rows);
        let toggled = |on: bool| if on { Toggled::True } else { Toggled::False };
        div()
            .absolute()
            .top((TOP_BAR_HEIGHT - EDIT_ROWS_BUTTON_SIZE) / 2.)
            .right(ROW_CONTROLS_INSET + (ROW_CONTROL_SIZE - EDIT_ROWS_BUTTON_SIZE) / 2.)
            .flex()
            .gap(TOP_BAR_BUTTON_GAP)
            .child(
                TabBarButton::new("tree-show-json", icons::BRACES)
                    .debug_selector(|| "tree-show-json".into())
                    .role(Role::Button)
                    .aria_label("Show JSON")
                    .aria_toggled(toggled(json))
                    .selected(json)
                    .on_click(
                        cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.toggle_json(window, cx)
                        }),
                    ),
            )
            .child(
                // Shown pressed while the rows are being edited; while the
                // JSON shows, it shows the rows again, being edited.
                TabBarButton::new("tree-edit-rows", icons::TABLE_INSERT_ROW)
                    .debug_selector(|| "tree-edit-rows".into())
                    .role(Role::Button)
                    .aria_label("Edit Rows")
                    .aria_toggled(toggled(editing))
                    .selected(editing)
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        if this.json.is_some() {
                            this.toggle_json(window, cx);
                        }
                        this.toggle_editing_rows(cx)
                    })),
            )
    }

    /// The page while the `{}` button is pressed: the strip of buttons
    /// along its top, where they are over the rows, then the layout as
    /// JSON under it, with no rows, arrows or band drawn.
    fn render_json(&self, json: Entity<JsonView>, cx: &mut Context<Self>) -> impl IntoElement {
        self.edges.borrow_mut().clear();
        self.edge_flow.set(None);
        *self.highlight.borrow_mut() = None;
        let colors = theme::colors(cx);
        div()
            .id("tree-item")
            .track_focus(&self.focus_handle)
            .size_full()
            .flex()
            .flex_col()
            .bg(colors.editor_background)
            .child(
                div()
                    .debug_selector(|| "tree-top-bar".into())
                    .relative()
                    .flex_none()
                    .w_full()
                    .h(TOP_BAR_HEIGHT)
                    .border_b_1()
                    .border_color(colors.border_variant)
                    .child(self.render_run_bar(cx))
                    .child(self.render_top_right_buttons(cx)),
            )
            .child(div().flex_1().min_h_0().child(json))
    }

    /// The page's top left corner: the play button, the size of the one
    /// that edits the rows and as far in, or while the tree runs, the pause
    /// button, shown once there is something to run, and from then on a
    /// disabled stop sign while there is nothing; and right of it, or of its
    /// place, the project's revision, once the tree has first run.
    fn render_run_bar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        let run = self.setup.run.clone();
        let (can_run, shown, running) = {
            let run = run.read(cx);
            (run.can_run(cx), run.is_shown(), run.is_running())
        };
        let button = if can_run {
            let (icon, label) = if running {
                (icons::PAUSE, "Pause")
            } else {
                (icons::PLAY, "Play")
            };
            TabBarButton::new("tree-run", icon)
                .debug_selector(|| "tree-run".into())
                .role(Role::Button)
                .aria_label(label)
                .on_click(move |_, _, cx| run.update(cx, |run, cx| run.toggle(cx)))
                .into_any_element()
        } else if shown {
            TabBarButton::new("tree-run-stopped", icons::STOP)
                .debug_selector(|| "tree-run-stopped".into())
                .role(Role::Button)
                .aria_label("Nothing to run")
                .disabled(true)
                .into_any_element()
        } else {
            div()
                .flex_none()
                .size(EDIT_ROWS_BUTTON_SIZE)
                .into_any_element()
        };
        let revision = self.setup.revision.read(cx);
        let value = |selector: &'static str, color: Hsla, text: SharedString| {
            div()
                .debug_selector(move || selector.into())
                .text_color(color)
                .child(text)
        };
        div()
            .absolute()
            .top((TOP_BAR_HEIGHT - EDIT_ROWS_BUTTON_SIZE) / 2.)
            .left(ROW_CONTROLS_INSET + (ROW_CONTROL_SIZE - EDIT_ROWS_BUTTON_SIZE) / 2.)
            .h(EDIT_ROWS_BUTTON_SIZE)
            .flex()
            .items_center()
            .gap(REVISION_GAP)
            .child(button)
            .when(revision.is_shown(), |bar| {
                bar.child(
                    div()
                        .debug_selector(|| "tree-revision".into())
                        .flex()
                        .flex_none()
                        .gap_1()
                        .text_size(theme::TEXT_UI_SM_SIZE)
                        .text_color(colors.text_muted)
                        .child("Revision:")
                        .child(value(
                            "tree-revision-number",
                            colors.revision_number,
                            revision.number().to_string().into(),
                        ))
                        .child(value(
                            "tree-revision-hash",
                            colors.revision,
                            revision.hash().clone(),
                        )),
                )
            })
    }

    /// A level's chosen boxes, then its plus button, on one line centred
    /// in `size`: as many boxes as fit beside the plus, the last of them
    /// standing for the rest, which stack under it. Where the boxes end up
    /// anchors the arrows; a stack's leave from its bottom. While editing
    /// rows the plus is hidden, its place kept so the boxes stay put.
    fn render_chosen_line(
        &self,
        at: RowRef,
        chosen: Vec<Chosen>,
        size: Size<Pixels>,
        anchors: Rc<RefCell<Anchors>>,
        cx: &mut Context<Self>,
    ) -> Div {
        let RowRef { ix, .. } = at;
        let shown = boxes_shown(chosen.len(), size.width);
        let stacked = chosen.len() - shown;
        let record = move |bounds: Vec<Bounds<Pixels>>, _: &mut Window, _: &mut App| {
            let mut boxes: Vec<_> = bounds.into_iter().take(shown).collect();
            if stacked > 0
                && let Some(last) = boxes.last_mut()
            {
                last.size.height += STACK_OFFSET;
            }
            anchors.borrow_mut().rows.insert(ix, boxes);
        };
        let boxes: Vec<AnyElement> = chosen
            .into_iter()
            .take(shown)
            .enumerate()
            .map(|(n, chosen)| {
                let more = (n + 1 == shown && stacked > 0).then_some(stacked);
                self.render_chosen_box(at, n, chosen, more, cx)
                    .into_any_element()
            })
            .collect();
        div()
            .flex()
            .justify_center()
            .items_center()
            .w(size.width)
            .h(size.height)
            .child(
                div()
                    .debug_selector(move || format!("tree-level-{ix}-content"))
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(CHOSEN_GAP)
                    .on_children_prepainted(record)
                    .children(boxes)
                    .child(if self.editing_rows {
                        div().flex_none().size(ADD_BUTTON_SIZE).into_any_element()
                    } else {
                        self.render_add_button(at, cx).into_any_element()
                    }),
            )
    }

    /// An empty box with a big plus and the level's add label, which opens
    /// the level's page.
    fn render_add_box(&self, at: RowRef, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let RowRef { ix, kind, .. } = at;
        add_box(
            theme::colors(cx),
            ElementId::NamedInteger("tree-add".into(), ix as u64),
            format!("tree-level-{ix}-add"),
            kind.add_label(),
        )
        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.add(at, window, cx)))
    }

    /// The add box shrunk to a plus-minus sign, right of a level's boxes.
    fn render_add_button(&self, at: RowRef, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let RowRef { ix, kind, .. } = at;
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
            .aria_label(kind.edit_label())
            .focusable()
            .focus_visible(|style| style.border_color(colors.border_focused))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.add(at, window, cx)))
            .child(
                Icon::default()
                    .data(icons::PLUS_MINUS)
                    .size(ADD_BUTTON_ICON_SIZE),
            )
    }

    /// What a level's page has chosen (see [`chosen`]).
    fn chosen(&self, at: RowRef, cx: &App) -> Vec<Chosen> {
        let prompts = self.setup.prompts(at.kind).map(|prompts| prompts.read(cx));
        chosen(at.kind, at.id, self.setup.data_sources.read(cx), prompts)
    }

    /// Takes a box's choice back on its level's page: switches the source
    /// off, or leaves the prompt out of the row.
    fn unchoose(&mut self, at: RowRef, key: &SharedString, cx: &mut Context<Self>) {
        match at.kind {
            LevelKind::DataSources => self
                .setup
                .data_sources
                .update(cx, |sources, cx| sources.disable(key, cx)),
            LevelKind::AiFilters | LevelKind::AiAnalysis => {
                if let Some(prompts) = self.setup.prompts(at.kind).cloned() {
                    prompts.update(cx, |prompts, cx| prompts.exclude(at.id, key, cx))
                }
            }
        }
    }

    /// Something chosen on the level's page: a box with its name, and over
    /// its top right corner, shown on hover, a button that takes it out.
    /// With `more` boxes that don't fit after it, one outline under it
    /// stands for them, and it says how many there are under its name.
    fn render_chosen_box(
        &self,
        at: RowRef,
        n: usize,
        chosen: Chosen,
        more: Option<usize>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let RowRef { ix, kind, .. } = at;
        let colors = theme::colors(cx);
        let Chosen { key, name } = chosen;
        // A prompt's box, on an AI filter or AI analysis row, opens
        // its page.
        let opens = kind != LevelKind::DataSources;
        let open = key.clone();
        let more = more.map(|count| SharedString::from(kind.more_label(count)));
        // The stack is painted first, under the box. The button is the
        // box's sibling, painted after it, not its child: GPUI paints an
        // element's border over its children, and the box's corner must not
        // show through the button.
        div()
            .relative()
            .flex_none()
            .group(NODE_GROUP)
            .when(more.is_some(), |this| {
                this.child(
                    div()
                        .debug_selector(move || format!("tree-level-{ix}-node-{n}-stack"))
                        .absolute()
                        .top(STACK_OFFSET)
                        .left(STACK_INSET)
                        .right(STACK_INSET)
                        .h(NODE_HEIGHT)
                        .rounded(NODE_RADIUS)
                        .border(NODE_BORDER)
                        .border_color(colors.node_border)
                        .bg(colors.node_background),
                )
            })
            .child(
                node_box(colors)
                    .id(SharedString::from(format!("tree-node-{ix}-{key}")))
                    .debug_selector(move || format!("tree-level-{ix}-node-{n}"))
                    .role(if opens { Role::Button } else { Role::Group })
                    .aria_label(name.clone())
                    .when(opens, |this| {
                        this.focusable()
                            .cursor_pointer()
                            .focus_visible(|style| style.border_color(colors.border_focused))
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                this.open_prompt(at, open.clone(), window, cx)
                            }))
                    })
                    .when_some(more.clone(), |this, more| this.aria_description(more))
                    .flex_col()
                    .gap_1()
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
                    )
                    .when_some(more, |this, more| {
                        this.child(
                            div()
                                .debug_selector(move || format!("tree-level-{ix}-node-{n}-more"))
                                .w_full()
                                .text_center()
                                .text_size(theme::TEXT_UI_SM_SIZE)
                                .text_color(colors.text_muted)
                                .child(more),
                        )
                    }),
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
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        // The box under the button would take the click
                        // too, and open its page.
                        cx.stop_propagation();
                        this.unchoose(at, &key, cx)
                    }))
                    .child(Icon::default().data(icons::CLOSE).size(REMOVE_ICON_SIZE)),
            )
    }

    /// Opens the page of the prompt whose id is `id` in the row `at`, an AI
    /// filter or AI analysis row, or shows the open one.
    fn open_prompt(
        &mut self,
        at: RowRef,
        id: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (Some(workspace), Some(prompts)) =
            (self.workspace.clone(), self.setup.prompts(at.kind).cloned())
        else {
            return;
        };
        let RowRef { id: row, kind, .. } = at;
        // After this update: activating the page deactivates this tab.
        window.defer(cx, move |window, cx| {
            workspace
                .update(cx, |workspace, cx| {
                    let shown = id.clone();
                    workspace.show_or_add_item(
                        move |page: &PromptPage| {
                            *page.id() == shown && page.row() == row && page.kind() == kind
                        },
                        move |window, cx| PromptPage::new(id, row, kind, prompts, window, cx),
                        window,
                        cx,
                    )
                })
                .ok();
        });
    }

    /// Makes the inserted row `id` a `kind` row, as its Row Settings page
    /// does, and shows that page, the type picked.
    fn choose_kind(
        &mut self,
        id: usize,
        kind: LevelKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.setup
            .levels
            .update(cx, |levels, cx| levels.set_kind(id, kind, cx));
        // After this update: activating the page deactivates this tab.
        if let Some(workspace) = self.workspace.clone() {
            let setup = self.setup.clone();
            window.defer(cx, move |window, cx| {
                workspace
                    .update(cx, |workspace, cx| {
                        open_row_settings(workspace, setup, id, window, cx)
                    })
                    .ok();
            });
        }
    }

    /// Reports a click on a level's add box or plus button, and opens the
    /// row's level page or shows the open one.
    fn add(&mut self, at: RowRef, window: &mut Window, cx: &mut Context<Self>) {
        cx.emit(at.kind.add_event());
        // After this update: activating the page deactivates this tab.
        if let Some(workspace) = self.workspace.clone() {
            let setup = self.setup.clone();
            window.defer(cx, move |window, cx| {
                workspace
                    .update(cx, |workspace, cx| {
                        open_level_page(workspace, at.kind, at.id, setup, window, cx)
                    })
                    .ok();
            });
        }
    }
}

/// What the row `row`, of `kind`, has chosen on its page, in the page's
/// order: the data sources that are on, by name, or the prompts of its
/// kind's `prompts` that it includes, by heading.
fn chosen(
    kind: LevelKind,
    row: usize,
    sources: &DataSources,
    prompts: Option<&Prompts>,
) -> Vec<Chosen> {
    match kind {
        LevelKind::DataSources => sources
            .enabled_sources()
            .map(|source| Chosen {
                key: source.route.clone(),
                name: source.display_name(),
            })
            .collect(),
        LevelKind::AiFilters | LevelKind::AiAnalysis => prompts
            .map(|prompts| {
                prompts
                    .included_prompts(row)
                    .map(|prompt| Chosen {
                        key: prompt.id.clone(),
                        name: prompt.title(),
                    })
                    .collect()
            })
            .unwrap_or_default(),
    }
}

/// Whether a level's description fits right of its add box on a row
/// `width` wide, the two centred together: clear, at either end, of the
/// column of the row's controls, the "…" button outermost.
pub fn description_fits(width: Pixels) -> bool {
    let controls = ROW_CONTROLS_INSET + ROW_CONTROL_SIZE + ROW_CONTROL_GAP;
    NODE_WIDTH + DESCRIPTION_GAP + DESCRIPTION_WIDTH <= width - controls * 2.
}

/// How many of a level's `count` chosen boxes fit on its line, `width`
/// wide, before the plus button, which always shows: at least one.
pub fn boxes_shown(count: usize, width: Pixels) -> usize {
    let fit = ((width - ADD_BUTTON_SIZE) / (NODE_WIDTH + CHOSEN_GAP)).floor();
    (fit.max(1.) as usize).min(count)
}

/// What a row lays out across the page, centred.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowContent {
    /// `count` chosen boxes, as many of them as fit, and the plus.
    Chosen(usize),
    /// The add box, and the description where it fits.
    Add,
    /// An inserted row's two add boxes, and the plus's place.
    Choice,
}

impl RowContent {
    /// How wide it is on a row `width` wide. The chosen boxes' line is a
    /// box's gap in from either end of the row.
    pub fn width(self, width: Pixels) -> Pixels {
        match self {
            Self::Chosen(count) => {
                let shown = boxes_shown(count, width - NODE_GAP * 2.);
                (NODE_WIDTH + CHOSEN_GAP) * shown as f32 + ADD_BUTTON_SIZE
            }
            Self::Add if description_fits(width) => {
                NODE_WIDTH + DESCRIPTION_GAP + DESCRIPTION_WIDTH
            }
            Self::Add => NODE_WIDTH,
            Self::Choice => (NODE_WIDTH + CHOSEN_GAP) * 2. + ADD_BUTTON_SIZE,
        }
    }
}

/// How wide a row's name may be on a row `width` wide holding `content`:
/// from as far in as the "…" button to [`ROW_NAME_GAP`] short of the
/// content. None where that is under [`ROW_NAME_MIN_WIDTH`].
pub fn row_name_width(content: RowContent, width: Pixels) -> Option<Pixels> {
    let room = (width - content.width(width)) / 2. - ROW_CONTROLS_INSET - ROW_NAME_GAP;
    (room >= ROW_NAME_MIN_WIDTH).then_some(room)
}

/// What shows in the row at `ix`'s top left corner while its "…" button is
/// hovered, as far in from the page's edge as the button, one item a line:
/// its name, then the records it received and forwarded, each after a muted
/// label. A line at most `width` wide drops its label where label and value
/// don't fit, then cuts the value short with an ellipsis; none shows
/// without the room.
fn render_row_info(
    ix: usize,
    name: SharedString,
    counts: RecordCounts,
    width: Option<Pixels>,
    colors: theme::ThemeColors,
    window: &mut Window,
) -> Div {
    let lines = [
        Some(("name", ROW_NAME_LABEL, name)),
        counts
            .received
            .map(|n| ("received", RECEIVED_LABEL, format_count(n).into())),
        counts.forwarded.map(|n| {
            let label = if ix == 0 {
                TOTAL_RECORDS_LABEL
            } else {
                FORWARDED_LABEL
            };
            ("forwarded", label, format_count(n).into())
        }),
    ];
    div()
        .flex()
        .pl(ROW_CONTROLS_INSET)
        .when_some(width, |this, width| {
            this.child(
                div()
                    .flex()
                    .flex_col()
                    .text_size(theme::TEXT_UI_SM_SIZE)
                    .children(lines.into_iter().flatten().map(|(part, label, value)| {
                        let fits = text_width(label, window)
                            + ROW_INFO_LABEL_GAP
                            + text_width(&value, window)
                            <= width;
                        div()
                            .debug_selector(move || format!("tree-level-{ix}-{part}"))
                            .flex()
                            .gap(ROW_INFO_LABEL_GAP)
                            .max_w(width)
                            .when(fits, |line| {
                                line.child(
                                    div()
                                        .debug_selector(move || {
                                            format!("tree-level-{ix}-{part}-label")
                                        })
                                        .flex_none()
                                        .text_color(colors.text_muted)
                                        .child(label),
                                )
                            })
                            .child(
                                div()
                                    .debug_selector(move || format!("tree-level-{ix}-{part}-value"))
                                    .min_w_0()
                                    .truncate()
                                    .text_color(colors.text)
                                    .child(value),
                            )
                    })),
            )
        })
}

/// How wide `text` is in the row info's font.
fn text_width(text: &str, window: &mut Window) -> Pixels {
    let run = TextRun {
        len: text.len(),
        font: font(theme::UI_FONT_FAMILY),
        color: Hsla::default(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    window
        .text_system()
        .shape_line(
            SharedString::from(text.to_string()),
            theme::TEXT_UI_SM_SIZE,
            &[run],
            None,
        )
        .width()
}

/// A count of records with a space between each three digits: "100 000".
pub fn format_count(count: u64) -> String {
    let digits = count.to_string();
    let mut out = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(' ');
        }
        out.push(digit);
    }
    out
}

/// The records a row received from the row above and forwarded to the row
/// under it: the first row receives none, and the last forwards none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RecordCounts {
    pub received: Option<u64>,
    pub forwarded: Option<u64>,
}

/// The records each row receives and forwards, from each row's kind and
/// number of boxes, faked for the prototype: each data source's box sends
/// [`RECORDS_PER_SOURCE`], an AI filter row forwards one in each
/// [`FILTER_RATIO`] it receives, and an AI analysis row all of them. A row
/// takes in what the row above forwards when it has boxes for the arrows to
/// run to; one with none receives and forwards nothing.
pub fn record_counts(rows: &[(Option<LevelKind>, usize)]) -> Vec<RecordCounts> {
    let last = rows.len().saturating_sub(1);
    let mut forwarded = 0;
    rows.iter()
        .enumerate()
        .map(|(ix, &(kind, boxes))| {
            let received = if boxes > 0 { forwarded } else { 0 };
            forwarded = match kind {
                _ if boxes == 0 => 0,
                Some(LevelKind::DataSources) => RECORDS_PER_SOURCE * boxes as u64,
                Some(LevelKind::AiFilters) => received / FILTER_RATIO,
                Some(LevelKind::AiAnalysis) | None => received,
            };
            RecordCounts {
                received: (ix != 0).then_some(received),
                forwarded: (ix != last).then_some(forwarded),
            }
        })
        .collect()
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

/// An add box, `selector` naming it and, suffixed, its plus and label:
/// a dashed box with a big plus over `label`.
fn add_box(
    colors: theme::ThemeColors,
    id: ElementId,
    selector: String,
    label: &'static str,
) -> Stateful<Div> {
    let (icon, text) = (format!("{selector}-icon"), format!("{selector}-label"));
    add_style(node_box(colors), colors)
        .id(id)
        .debug_selector(move || selector)
        .role(Role::Button)
        .aria_label(label)
        .focusable()
        .flex_col()
        .gap_2()
        .focus_visible(|style| style.border_color(colors.border_focused))
        .child(
            div()
                .debug_selector(move || icon)
                .child(Icon::default().data(icons::PLUS).size(ADD_ICON_SIZE)),
        )
        .child(div().debug_selector(move || text).child(label))
}

/// Where a row's control sits: centred on the row, at the page's edge it is
/// placed in from.
fn row_control_slot() -> Div {
    div().absolute().top_0().bottom_0().flex().items_center()
}

/// A row's "…" button, which shows pressed while its menu is open.
#[derive(IntoElement)]
struct RowActionsButton {
    base: Stateful<Div>,
    open: bool,
}

impl InteractiveElement for RowActionsButton {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.base.interactivity()
    }
}

impl StatefulInteractiveElement for RowActionsButton {}

impl Styled for RowActionsButton {
    fn style(&mut self) -> &mut StyleRefinement {
        self.base.style()
    }
}

impl Selectable for RowActionsButton {
    fn selected(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    fn is_selected(&self) -> bool {
        self.open
    }
}

impl DropdownMenu for RowActionsButton {}

impl RenderOnce for RowActionsButton {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = theme::colors(cx);
        self.base.when(self.open, |button| {
            button
                .bg(colors.ghost_element_active)
                .text_color(colors.text)
        })
    }
}

/// A row's control: a muted icon on `fill`, the row's background, that
/// lights up on hover and focus.
fn row_control(fill: Hsla, colors: theme::ThemeColors) -> Div {
    div()
        .flex()
        .items_center()
        .justify_center()
        .size(ROW_CONTROL_SIZE)
        .rounded(ROW_CONTROL_RADIUS)
        .bg(fill)
        .text_color(colors.text_muted)
        .hover(|style| style.bg(colors.ghost_element_hover).text_color(colors.text))
        .focus_visible(|style| style.bg(colors.ghost_element_hover).text_color(colors.text))
}

/// The fill of a row's controls: the row's background, so that the dots
/// don't show through them, with its band as strongly as it shows.
fn control_background(band: f32, colors: theme::ThemeColors) -> Hsla {
    colors
        .node_background
        .blend(colors.inserted_row_background.opacity(band))
}

/// How a row's controls name it: "AI filters row", or "new row".
fn row_name(level: &Level) -> String {
    match level.kind {
        Some(kind) => format!("{} row", kind.label()),
        None => "new row".into(),
    }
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
    /// The JSON's editor while it shows, so that activating the tab
    /// focuses it.
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match &self.json {
            Some(json) => json.read(cx).focus_handle(cx),
            None => self.focus_handle.clone(),
        }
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
        self.permanent
    }

    fn can_split(&self) -> bool {
        true
    }

    /// A second page on the same setup, as Zed's split opens a second
    /// editor on the same buffer, showing the JSON if the page does.
    fn clone_on_split(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<Entity<Self>> {
        let (setup, json) = (self.setup.clone(), self.json.clone());
        Some(cx.new(|cx| {
            let mut page = Self::on_setup(setup, false, cx);
            let id = cx.entity_id();
            page.json = json.map(|json| json.update(cx, |json, cx| json.split(id, window, cx)));
            page
        }))
    }

    fn added_to_workspace(
        &mut self,
        workspace: &mut Workspace,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.workspace = Some(workspace.weak_handle());
        if let Some(json) = &self.json {
            json.update(cx, |json, cx| json.added_to_workspace(workspace, cx));
        }
    }

    fn deactivated(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.clear_row_highlight();
        cx.notify();
    }
}

impl Render for TreeItem {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(json) = self.json.clone() {
            return self.render_json(json, cx).into_any_element();
        }
        let colors = theme::colors(cx);
        let dot_color = colors.border;
        let edge_color = colors.edge;
        // Filled in as the levels are prepainted, which GPUI does for the
        // whole page before it paints any of it, so the arrows, painted
        // before the boxes, already know where the boxes are.
        let anchors = Rc::new(RefCell::new(Anchors::default()));
        // A drag that ended, wherever it was dropped, leaves no row dimmed.
        if !cx.has_active_drag() {
            self.dragged = None;
        }
        let rows = self.levels(cx).to_vec();
        // New rows' bands that have faded, or whose rows are gone, are
        // forgotten; while one fades, the page is drawn again each frame.
        let (now, reduce_motion) = (cx.background_executor().now(), cx.reduce_motion());
        self.new_rows.retain(|id, new| {
            new.opacity(now, reduce_motion) > 0. && rows.iter().any(|level| level.id == *id)
        });
        if self
            .new_rows
            .values()
            .any(|new| matches!(new, NewRow::Fading(_)))
        {
            window.request_animation_frame();
        }
        let counts = self.record_counts(&rows, cx);
        let levels: Vec<_> = (0..rows.len())
            .map(|ix| self.render_level(ix, &rows, counts[ix], &anchors, cx))
            .collect();
        let drawn = self.edges.clone();
        let show_edges = !self.editing_rows;
        // While the tree runs, the arrows' dashes flow, drawn again each
        // frame, or stay still with reduced motion asked for.
        let flow = self.setup.run.read(cx).running_since().map(|since| {
            if reduce_motion {
                return px(0.);
            }
            window.request_animation_frame();
            let flowed = now.saturating_duration_since(since).as_secs_f32() * EDGE_FLOW_SPEED;
            px(flowed % (f32::from(EDGE_DASH) * 2.))
        });
        self.edge_flow.set(flow.filter(|_| show_edges));
        // The highlighted row's band, painted under the arrows, from where
        // the rows were laid out.
        let row_bounds: Rc<RefCell<Vec<Bounds<Pixels>>>> = Rc::default();
        let highlighted = self
            .highlighted_row()
            .and_then(|id| rows.iter().position(|level| level.id == id))
            .map(|ix| (ix, rows[ix].kind.is_none()));
        let (highlight, highlight_color) = (self.highlight.clone(), colors.inserted_row_background);
        let scroll = self.scroll.clone();
        div()
            .id("tree-item")
            .track_focus(&self.focus_handle)
            .size_full()
            .bg(colors.editor_background)
            .child(
                // The grid, which scrolls with the levels.
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| {
                        paint_dot_grid(bounds, scroll.offset(), dot_color, window)
                    },
                )
                .size_full(),
            )
            .child(
                // The levels, stacked over the grid, with as much page under
                // the last as over the first, scrolling when they don't fit.
                // The buttons in its top corners scroll with them.
                div()
                    .id("tree-levels")
                    .debug_selector(|| "tree-levels".into())
                    .track_scroll(&self.scroll)
                    .overflow_y_scroll()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .flex()
                    .flex_col()
                    .child(
                        // The arrows, under the boxes, hidden while editing
                        // rows, over the highlighted row's band. In the
                        // scrolling levels, so that the page's edge clips
                        // them as it does the boxes.
                        canvas(|_, _, _| {}, {
                            let row_bounds = row_bounds.clone();
                            move |_, _, window, _| {
                                let band = highlighted.and_then(|(ix, inserted)| {
                                    let row = *row_bounds.borrow().get(ix)?;
                                    Some(row_band(row, inserted))
                                });
                                if let Some(band) = band {
                                    window.paint_quad(fill(band, highlight_color));
                                }
                                *highlight.borrow_mut() = band;
                                let edges = if show_edges {
                                    anchors.borrow().edges()
                                } else {
                                    Vec::new()
                                };
                                for edge in &edges {
                                    paint_edge(edge, edge_color, flow, window);
                                }
                                *drawn.borrow_mut() = edges;
                            }
                        })
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full(),
                    )
                    .child(
                        // Padded in a column of its own: GPUI would count
                        // the scrolling element's top padding twice in how
                        // far it scrolls.
                        div()
                            .flex()
                            .flex_col()
                            .flex_none()
                            .w_full()
                            .pt(LEVELS_TOP)
                            .pb(LEVELS_TOP)
                            .on_children_prepainted(move |bounds, _, _| {
                                *row_bounds.borrow_mut() = bounds
                            })
                            .children(levels),
                    )
                    .child(self.render_run_bar(cx))
                    .child(self.render_top_right_buttons(cx)),
            )
            .into_any_element()
    }
}

/// The band behind a row laid out in `row`: an inserted row's, across the
/// page with [`INSERTED_ROW_MARGIN`] above and below its boxes. An inserted
/// row has that margin inside it.
fn row_band(row: Bounds<Pixels>, inserted: bool) -> Bounds<Pixels> {
    if inserted {
        return row;
    }
    Bounds::from_corners(
        point(row.left(), row.top() - INSERTED_ROW_MARGIN),
        point(row.right(), row.bottom() + INSERTED_ROW_MARGIN),
    )
}

/// React Flow's dots background: a dot every [`GRID_GAP`] across and down,
/// half a gap in from the top-left corner of the page scrolled by `offset`,
/// on whole pixels.
fn paint_dot_grid(bounds: Bounds<Pixels>, offset: Point<Pixels>, color: Hsla, window: &mut Window) {
    let radius = DOT_SIZE / 2.;
    let gap = f32::from(GRID_GAP);
    let start = |edge: Pixels, offset: Pixels| {
        (edge + px((gap / 2. + f32::from(offset)).rem_euclid(gap))).round()
    };
    let mut y = start(bounds.top(), offset.y);
    while y < bounds.bottom() {
        let mut x = start(bounds.left(), offset.x);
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
/// past the head's sides near the tip. While the tree runs, the line is
/// dashed, its dashes shifted `flow` along it; the head stays whole.
fn paint_edge(edge: &Edge, color: Hsla, flow: Option<Pixels>, window: &mut Window) {
    let tip = edge.to;
    let base = point(tip.x, tip.y - ARROW_LENGTH);
    let offset = control_offset(base.y - edge.from.y);
    let controls = [
        edge.from,
        point(edge.from.x, edge.from.y + offset),
        point(base.x, base.y - offset),
        base,
    ];
    let mut line = PathBuilder::stroke(EDGE_WIDTH);
    if let Some(flow) = flow {
        // The curve is no longer than its control polygon.
        let length = controls
            .windows(2)
            .map(|pair| {
                let d = pair[1] - pair[0];
                px((f32::from(d.x).powi(2) + f32::from(d.y).powi(2)).sqrt())
            })
            .fold(px(0.), |sum, side| sum + side);
        line = line.dash_array(&flowing_dashes(flow, length));
    }
    line.move_to(edge.from);
    line.cubic_bezier_to(base, controls[1], controls[2]);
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

/// The dashes and gaps along an arrow `length` long, alternately, each
/// [`EDGE_DASH`] long and shifted `flow` along it, within a dash and a gap,
/// as a stroke's dash offset would: starting with what is left of the gap
/// or the dash the shift leaves at the arrow's start.
pub fn flowing_dashes(flow: Pixels, length: Pixels) -> Vec<Pixels> {
    let mut dashes = if flow > EDGE_DASH {
        vec![flow - EDGE_DASH, EDGE_DASH]
    } else if flow > px(0.) {
        vec![px(0.), flow]
    } else {
        Vec::new()
    };
    let mut covered = dashes.iter().fold(px(0.), |sum, &d| sum + d);
    while covered < length {
        dashes.extend([EDGE_DASH, EDGE_DASH]);
        covered += EDGE_DASH * 2.;
    }
    dashes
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

/// Shows the page of `kind` for the row `row`, as its add box does: the
/// open one, in the active pane first, else a new one after the active
/// pane's active tab.
pub fn open_level_page(
    workspace: &mut Workspace,
    kind: LevelKind,
    row: usize,
    setup: ProjectSetup,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    workspace.show_or_add_item(
        |page: &LevelPage| page.kind == kind && page.row == row,
        |window, cx| LevelPage::new(kind, row, setup, window, cx),
        window,
        cx,
    );
}

/// A level's page, opened from its add box. The Data Source page lists the
/// data sources to switch on, and the AI filter page the prompts the row
/// includes and new ones to write; the AI analysis page has no
/// content yet.
pub struct LevelPage {
    kind: LevelKind,
    /// The id of the row whose add box opened it.
    row: usize,
    setup: ProjectSetup,
    focus_handle: FocusHandle,
    _observe: [Subscription; 2],
}

impl LevelPage {
    pub fn new(
        kind: LevelKind,
        row: usize,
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
            row,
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

    /// The id of the row the page is for.
    pub fn row(&self) -> usize {
        self.row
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
        let (kind, row, setup) = (self.kind, self.row, self.setup.clone());
        Some(cx.new(|cx| Self::new(kind, row, setup, window, cx)))
    }
}

impl Render for LevelPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = div()
            .id("level-page")
            .track_focus(&self.focus_handle)
            .size_full()
            .bg(theme::colors(cx).editor_background);
        match self.kind {
            LevelKind::DataSources => page.child(data_sources::render_page(
                &self.setup.data_sources,
                window,
                cx,
            )),
            LevelKind::AiFilters => page.child(ai_filters::render_page(
                &self.setup.ai_filters,
                self.row,
                cx,
            )),
            LevelKind::AiAnalysis => page,
        }
    }
}
