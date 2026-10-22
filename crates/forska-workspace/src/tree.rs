//! The 🔬 tab: a permanent first tab whose page holds a node graph in the
//! manner of React Flow, on its dot-grid background in One Dark's colours.
//!
//! The graph is a stack of levels, rows of boxes from the top down: the
//! data sources, then AI Classifiers, then AI analysis. A level with no
//! boxes shows one to add the first, with what the level is for to its
//! right, unless the page is too narrow for it to clear the row's "…"
//! button; once it has boxes, a small plus-minus button right of them opens
//! its page to add more or take some out. A level's boxes stay on one line
//! with the plus:
//! those that don't fit stack under the last one that does, which says how
//! many more there are. The boxes are what the level's page has chosen:
//! on the data-sources level the sources switched on on the Data Source
//! page, on an AI Classifiers level the prompts the row includes on its AI
//! Classifier page, named by their headings, each AI Classifier row having
//! its own; and on an AI analysis level the one analysis the row runs,
//! picked on its AI analysis page (see [`crate::analyses`]). Each has a
//! button that takes it out again. A prompt's box opens the prompt's page,
//! "AI Classifier: <heading>"; an analysis's box holds three square
//! buttons, an eye that shows the analysis's page, such as "Filter
//! analysis", a cog wheel that opens the row's AI analysis page, and a "…"
//! button with a menu of the same and "Remove Analysis". The levels are
//! local state: nothing here talks to the API.
//!
//! Arrows run from each box of a row down to each box of the row under it,
//! as the records flow down the rows: every AI Classifier screens every
//! source's records, and the next row takes what the row above it gives.
//! They are drawn as React Flow's default edges: a Bézier curve from the
//! middle of the upper box's bottom to the middle of the lower box's top,
//! ending in a filled arrowhead. The boxes are laid out first and the arrows
//! drawn from where they ended up, under the boxes, in the same frame. They
//! run from one row to the next only: a row with no boxes between two
//! leaves none, as no arrow crosses a row.
//!
//! A button in the page's top right corner turns row editing on, to add
//! AI Classifier and AI analysis rows and reorder them. Left of it, a `{}`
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
//! An inserted row holds two add boxes, one for an AI Classifier and one for an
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
//! AI Classifiers or AI analysis that the arrows connect to the sources, a play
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
//! and, but on the data sources' row, makes it an AI Classifier or AI analysis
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
//!
//! The rows can be grouped into tabbed alternatives, each tab holding rows
//! of its own (see [`crate::groups`]). A row's "…" menu's "Group Row" and
//! "Group From Here Down" group the row, or it and the rows after it in its
//! sequence: the rows go into a set of two tabs, the first holding them and
//! the second a copy, or where they are all their sequence holds, its group
//! gets another tab, a copy of itself. From here down, a row alone in its
//! tab takes the tab's set with it, every tab of it, and on out while that
//! set is all its own tab holds; on the first row, that wraps the whole
//! tree. Where that leaves the last of several items, as on the page's last
//! row or the last row of a tab of several, there is nothing under it, and
//! "Group From Here Down" is disabled, as "Remove Row" is where the row
//! can't go, and the keys pass over it. A copy takes what was set on its
//! rows: their kinds, their data sources and their prompts. The page then
//! shows the copy, and in it the tabs it showed in the original. With two
//! or more groups, the menu's "Group Settings" shows the Group Settings
//! page of the group whose tab the row is on (see
//! [`crate::group_settings`]).
//!
//! The page shows one tab of each set at a time, its first until another is
//! picked, then the one picked last, and its rows are those of the tabs
//! shown, from the top; the arrows run between them, across the sets'
//! edges, and each row's counts of records follow them. Which tabs show is
//! the page's own, as whether it shows the JSON is, and a split's clone
//! starts with them. Each set has a
//! rounded border around the rows of its tab shown, in that group's colour
//! (see [`theme::group_color`]), inset from the page's sides, and further
//! for each set that holds it, so that it stretches with the page. Its tabs
//! stand along its top edge, from a little in from its left end: the one
//! shown in its colour, joining the border, and the others tinted with
//! theirs; a click on one shows its rows. While the pointer is over a tab,
//! a close button shows after its name, in room the tab keeps for it, as on
//! a pane's tabs; a click on it removes the group, as its Group Settings
//! page's "Remove Group" does, without showing it first. A page that showed
//! a group removed shows the tab of its set it showed last, or else the one
//! left of it, or right, as a pane picks the tab to activate when its active
//! tab closes. The tabs of sets that start on the same row go side by side,
//! each a step down on its own border. Room is made between the rows for
//! the edges and tabs, and the rows are a padding in from the innermost
//! border, the same for every row so that their controls line up. While
//! editing rows, the insert buttons add a row under the row above, in its
//! sequence, the edges stop short of them, and a row dragged trades places
//! within its sequence. A row's bands, the new row's and the highlighted
//! row's, span the page, under the borders. With the default group alone,
//! none of this shows, and the page is as it was.
//!
//! The page is sized in rems, its lengths given below in pixels at the
//! 16px rem. What it measures and paints itself, the dots, the arrows, the
//! borders and the widths a row's content needs, is worked out at the rem
//! size it is drawn at, so that all of it grows and shrinks together.

use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, HashMap},
    ops::Range,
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
    ai_classifiers::{self, Prompts},
    analyses::{
        self, ANALYSIS_SETTINGS_LABEL, Analyses, Analysis, REMOVE_ANALYSIS_LABEL,
        open_analysis_page,
    },
    data_sources::{self, DataSources, DataSourcesPageEvent},
    group_settings::{GROUP_SETTINGS_TITLE, open_group_settings},
    groups::{DEFAULT_GROUP_ID, Group, GroupSet, Shown, ShownSet, Tree, TreeRow},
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
    zoom::{self, WithRemSize},
};

/// The tab's title.
pub const TREE_TITLE: &str = "🔬";
/// What screen readers call the tab, rather than reading out the emoji.
pub const TREE_LABEL: &str = "Tree";
/// The distance between dots: React Flow's `Background` default gap.
const GRID_GAP: Rems = rems(1.25);
/// The dots' diameter.
const DOT_SIZE: Rems = rems(0.125);
/// The strip along the top of the page whose corners hold the play button,
/// with the revision right of it, and the button that edits the rows, each
/// centred in it.
pub const TOP_BAR_HEIGHT: Rems = rems(3.);
/// From the top of the page to the first level: the strip, then as much
/// page as a highlighted row's band reaches above its boxes, half a gap
/// ([`INSERTED_ROW_MARGIN`]), so that the first row's band keeps clear of
/// the buttons and the revision, as far below them as they are below the
/// top. The same under the last level.
pub const LEVELS_TOP: Rems = rems(4.5);
/// Between one level and the next.
pub const LEVEL_GAP: Rems = rems(3.);
/// Between the boxes of a level.
pub const NODE_GAP: Rems = rems(1.5);
/// A box's size, about a React Flow node's.
pub const NODE_WIDTH: Rems = rems(10.5);
pub const NODE_HEIGHT: Rems = rems(6.75);
const NODE_RADIUS: Rems = rems(0.5);
const NODE_BORDER: Pixels = px(1.);
/// An AI analysis box's square buttons, side by side under its name.
pub const NODE_BUTTON_SIZE: Rems = rems(1.75);
pub const NODE_BUTTON_GAP: Rems = rems(0.5);
const NODE_BUTTON_ICON_SIZE: Rems = rems(1.);
const NODE_BUTTON_RADIUS: Rems = rems(0.375);
/// From a level's boxes to its description on their right.
pub const DESCRIPTION_GAP: Rems = rems(1.5);
/// The description's width: a narrow column its text wraps in.
pub const DESCRIPTION_WIDTH: Rems = rems(15.625);
/// The add box's plus.
const ADD_ICON_SIZE: Rems = rems(1.875);
/// The plus button, which shows a plus-minus sign, that stands in for the
/// add box once a level has boxes.
pub const ADD_BUTTON_SIZE: Rems = rems(3.);
const ADD_BUTTON_ICON_SIZE: Rems = rems(1.25);
/// Between the boxes of what a level has chosen and their plus button: two
/// boxes and the plus then span what a level's add box and description do,
/// (168 + 24 + 250 - 2 × 168 - 48) / 2, so the first box lines up with the
/// add boxes below it.
pub const CHOSEN_GAP: Rems = rems(1.8125);
/// The button that removes a box, centred on its top right corner.
pub const REMOVE_BUTTON_SIZE: Rems = rems(1.25);
/// Its ring: a little heavier than a box's border.
const REMOVE_BUTTON_BORDER: Rems = rems(0.09375);
const REMOVE_ICON_SIZE: Rems = rems(0.875);
/// The most lines a chosen box's name wraps onto, the last ending in an
/// ellipsis when it doesn't fit.
pub const NODE_NAME_LINES: usize = 3;
/// The hover group of a chosen box, which shows its remove button.
const NODE_GROUP: &str = "tree-node";
/// The one box outline that stands for the boxes that don't fit on a
/// level's line, under the last box that does: how far it shows below that
/// box, and how far in from its sides.
pub const STACK_OFFSET: Rems = rems(0.375);
pub const STACK_INSET: Rems = rems(0.5);
/// An arrow's line.
pub const EDGE_WIDTH: Rems = rems(0.09375);
/// Its head, from the base to the tip, which touches the classifier's box, and
/// across the base.
pub const ARROW_LENGTH: Rems = rems(0.5);
pub const ARROW_WIDTH: Rems = rems(0.625);
/// While editing rows, the controls down the page's right side: how far in
/// from its edge, and their size, under the add buttons' 48px so that the
/// insert buttons sit in the gaps between rows with room around them.
pub const ROW_CONTROLS_INSET: Rems = rems(1.);
pub const ROW_CONTROL_SIZE: Rems = rems(2.);
const ROW_CONTROL_ICON_SIZE: Rems = rems(1.25);
const ROW_CONTROL_RADIUS: Rems = rems(0.375);
/// Between the column of handles and insert buttons and, at the page's
/// edge, the column of remove buttons.
pub const ROW_CONTROL_GAP: Rems = rems(0.5);
/// From the page's right edge to the column of handles and insert buttons.
pub const ROW_HANDLES_INSET: Rems = rems(3.5);
/// An inserted row's band: as much of it above and below its boxes as
/// there is page between it and the rows next to it.
pub const INSERTED_ROW_MARGIN: Rems = rems(1.5);
/// The button that turns row editing on and off, Zed's `IconButton` as in
/// the tab bar: centred over the column of remove buttons, and in the strip
/// above the rows. The play button mirrors it in the top left corner.
pub const EDIT_ROWS_BUTTON_SIZE: Rems = rems(1.375);
/// Between the button that shows the layout as JSON and the one that edits
/// the rows, as between the buttons at a tab bar's end.
pub const TOP_BAR_BUTTON_GAP: Rems = rems(0.25);
/// Between the play button, or its place, and the revision right of it.
pub const REVISION_GAP: Rems = rems(0.5);
/// Between a row's name and its boxes, at the least.
pub const ROW_NAME_GAP: Rems = rems(1.);
/// The least room a row's name and counts show in: with less, they are
/// hidden rather than cut down to a letter or two.
pub const ROW_NAME_MIN_WIDTH: Rems = rems(3.);
/// What a row's name follows, as "Revision:" does the revision.
pub const ROW_NAME_LABEL: &str = "Row Name:";
/// What a row's counts of records follow.
pub const RECEIVED_LABEL: &str = "Total records received:";
pub const FORWARDED_LABEL: &str = "Total records forwarded:";
/// On the data sources' row, what they hold in all, rather than forwarded.
pub const TOTAL_RECORDS_LABEL: &str = "Total records:";
/// While the tree runs, its arrows' dashes and the gaps between them, as
/// React Flow's animated edges' `stroke-dasharray: 5`, and how fast they
/// flow, as its `dashdraw` animation, per second: a dash and a gap each
/// half second.
pub const EDGE_DASH: Rems = rems(0.3125);
pub const EDGE_FLOW_SPEED: Rems = rems(1.25);
/// Between a label and its value, as the revision's.
const ROW_INFO_LABEL_GAP: Rems = rems(0.25);
/// For the prototype, the records each data source's box sends on, and how
/// many an AI Classifier row takes in for each it passes on.
pub const RECORDS_PER_SOURCE: u64 = 100_000;
pub const CLASSIFIER_RATIO: u64 = 1_000;
/// What screen readers call an inserted row.
pub const INSERTED_ROW_LABEL: &str = "New row";
/// The items of a row's "…" menu that make a group of it, and of it and the
/// rows under it.
pub const GROUP_ROW_LABEL: &str = "Group Row";
pub const GROUP_FROM_HERE_DOWN_LABEL: &str = "Group From Here Down";
/// With two or more groups, how far in from the page's sides the border of
/// the group shown is, and how much further in each group's inside it is
/// than that of the group that holds it.
pub const GROUP_INSET: Rems = rems(0.75);
pub const GROUP_NEST_INSET: Rems = rems(0.75);
/// Between a border and the bands of the rows in it, and between the
/// borders of groups that start or end on the same row.
pub const GROUP_PADDING: Rems = rems(0.5);
/// A border, a little heavier than a box's.
pub const GROUP_BORDER: Rems = rems(0.09375);
const GROUP_RADIUS: Rems = rems(0.625);
/// While editing rows, how far a border's edge stops short of an insert
/// button it would run under, either side.
pub const GROUP_NOTCH: Rems = rems(0.25);
/// A group's tab, on its border's top edge: how far it stands above the
/// edge, which a group's own tab covers too, how far in from the border's
/// left end the first is, and how far apart tabs side by side are. The
/// tabs of groups that start on the same row go side by side, each a tab's
/// height and a padding under the one before.
pub const GROUP_TAB_HEIGHT: Rems = rems(1.25);
pub const GROUP_TAB_INSET: Rems = rems(0.75);
pub const GROUP_TAB_GAP: Rems = rems(0.25);
const GROUP_TAB_RADIUS: Rems = rems(0.375);
/// The longest a tab's name runs before it is cut short with an ellipsis,
/// and the narrowest a tab gets when there are more than fit.
const GROUP_TAB_MAX_WIDTH: Rems = rems(15.);
const GROUP_TAB_MIN_WIDTH: Rems = rems(2.5);
/// How strongly a tab that isn't picked is tinted with its group's colour,
/// and under the pointer.
const GROUP_TAB_TINT: f32 = 0.18;
const GROUP_TAB_HOVER_TINT: f32 = 0.3;
/// A tab's close button, which removes its group, shown while the pointer is
/// over the tab: Zed's, a pane tab's, scaled to the tab's text, its icon the
/// text's size in a square two pixels wider each side. It sits in a slot
/// after the name, a gap from it, that it overflows by those two pixels as
/// Zed's does its slot, and the tab keeps the slot, so its name stays put.
pub const GROUP_TAB_CLOSE_SIZE: Rems = rems(1.);
const GROUP_TAB_CLOSE_SLOT: Rems = rems(0.75);
/// How strongly the close button under the pointer, and pressed, shows the
/// tab's text colour, as Zed's ghost button shows a lighter grey.
const GROUP_TAB_CLOSE_HOVER: f32 = 0.15;
const GROUP_TAB_CLOSE_ACTIVE: f32 = 0.25;
/// The group whose hover shows a tab's close button.
const GROUP_TAB_HOVER_GROUP: &str = "tree-group-tab";
/// What screen readers call the tabs, and the tab of a group whose name is
/// empty.
pub const GROUP_TABS_LABEL: &str = "Groups";
const UNNAMED_GROUP_LABEL: &str = "Unnamed group";
/// How strongly a row being dragged by its handle shows, band and all.
const DRAGGED_ROW_OPACITY: f32 = 0.5;
/// How long a new row's band takes to fade away, easing in and out.
pub const NEW_ROW_FADE: Duration = Duration::from_millis(1200);

/// What a level's boxes stand for, and in the JSON layout, the row's
/// `"kind"`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LevelKind {
    /// The data sources the tree grows from.
    #[serde(rename = "data_sources")]
    DataSources,
    /// AI Classifiers over the data sources' records.
    #[serde(rename = "ai_classifier")]
    AiClassifiers,
    /// AI analysis of the classified records.
    #[serde(rename = "ai_analysis")]
    AiAnalysis,
}

impl LevelKind {
    /// What screen readers call the level's row.
    pub fn label(self) -> &'static str {
        match self {
            Self::DataSources => "Data sources",
            Self::AiClassifiers => "AI Classifiers",
            Self::AiAnalysis => "AI analysis",
        }
    }

    /// The text of the level's add box, which screen readers read too.
    pub fn add_label(self) -> &'static str {
        match self {
            Self::DataSources => "Add Data Source",
            Self::AiClassifiers => "Add AI Classifier",
            Self::AiAnalysis => "Add AI analysis",
        }
    }

    /// What screen readers call the plus-minus button right of the level's
    /// boxes, which opens the level's page to add more or take some out.
    pub fn edit_label(self) -> &'static str {
        match self {
            Self::DataSources => "Add or remove data sources",
            Self::AiClassifiers => "Add or remove AI Classifiers",
            Self::AiAnalysis => "Add or remove AI analyses",
        }
    }

    /// The title of the level's page, which its add box opens: the add
    /// label without "Add".
    pub fn page_title(self) -> &'static str {
        match self {
            Self::DataSources => "Data Source",
            Self::AiClassifiers => "AI Classifier",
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
            Self::AiClassifiers => "Classify records in data sources against your criteria.",
            Self::AiAnalysis => {
                "Analyze, extract and/or summarize content from classified records."
            }
        }
    }

    /// What the last box on the level's line says under its name when
    /// `count` boxes don't fit: "…and 1 additional classifier".
    pub fn more_label(self, count: usize) -> String {
        let (one, many) = match self {
            Self::DataSources => ("data source", "data sources"),
            Self::AiClassifiers => ("classifier", "classifiers"),
            Self::AiAnalysis => ("analysis", "analyses"),
        };
        let noun = if count == 1 { one } else { many };
        format!("…and {count} additional {noun}")
    }

    fn add_event(self) -> TreeEvent {
        match self {
            Self::DataSources => TreeEvent::AddDataSource,
            Self::AiClassifiers => TreeEvent::AddAiClassifier,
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
    /// to add an AI Classifier or AI analysis.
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

/// The tree's rows, from the top, and their groups. The project's, so every
/// page showing its tree shows the same rows.
pub struct Levels {
    tree: Tree<Level>,
    next_id: usize,
    /// The number the next group made gets.
    next_group: usize,
}

/// A group gone from its set, removed or with its last row: its id, and
/// the ids of the set's tabs before, so that a page that showed it can show
/// another in its place.
#[derive(Clone, Debug)]
pub struct GroupRemoved {
    pub id: usize,
    pub tabs: Vec<usize>,
}

impl EventEmitter<GroupRemoved> for Levels {}

impl TreeRow for Level {
    fn row_id(&self) -> usize {
        self.id
    }

    fn is_data_sources(&self) -> bool {
        self.kind == Some(LevelKind::DataSources)
    }
}

impl Levels {
    /// The rows the tree starts with, which stay first, in the middle and
    /// last: data sources, AI Classifiers and AI analysis.
    pub fn new() -> Self {
        let mut levels = Self {
            tree: Tree::new(Vec::new()),
            next_id: 0,
            next_group: DEFAULT_GROUP_ID + 1,
        };
        let rows = [
            LevelKind::DataSources,
            LevelKind::AiClassifiers,
            LevelKind::AiAnalysis,
        ]
        .map(|kind| levels.level(Some(kind), false));
        levels.tree = Tree::new(rows.to_vec());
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

    /// The rows in their groups.
    pub fn tree(&self) -> &Tree<Level> {
        &self.tree
    }

    /// Every row, in every tab, from the top.
    pub fn rows(&self) -> Vec<&Level> {
        self.tree.rows()
    }

    /// The row `id`, if it is still there.
    pub fn level_by_id(&self, id: usize) -> Option<&Level> {
        self.tree.row(id)
    }

    /// How many groups there are, the default among them.
    pub fn group_count(&self) -> usize {
        self.tree.groups().len()
    }

    /// The group whose tab the row `id` is on, whose Group Settings its
    /// "…" menu shows.
    pub fn group_of_row(&self, id: usize) -> Option<&Group<Level>> {
        self.tree.group_of_row(id)
    }

    /// Whether the row `id`'s "Group From Here Down" has rows under it to
    /// group, so that its "…" menu offers it (see
    /// [`Tree::can_group_from_here_down`]).
    pub fn can_group_from_here_down(&self, id: usize) -> bool {
        self.tree.can_group_from_here_down(id)
    }

    /// Groups the row `id` alone, as its "…" menu's "Group Row" does, or
    /// with `down` the row and those after it in its sequence, as "Group
    /// From Here Down" does (see [`Tree::add_group`]). Returns the id of the
    /// new tab, a copy, and the ids of the rows copied with those of their
    /// copies, which take what was set on them.
    pub fn add_group(
        &mut self,
        id: usize,
        down: bool,
        cx: &mut Context<Self>,
    ) -> Option<(usize, Vec<(usize, usize)>)> {
        let mut copies = Vec::new();
        let mut next_id = self.next_id;
        let mut copy = |level: &Level| {
            next_id += 1;
            copies.push((level.id, next_id));
            Level {
                id: next_id,
                name: row_names::generate(next_id),
                ..level.clone()
            }
        };
        let shown = self
            .tree
            .add_group(id, down, &mut self.next_group, &mut copy)?;
        self.next_id = next_id;
        cx.notify();
        Some((shown, copies))
    }

    /// Names the group `id` `name`, as its Group Settings page does.
    pub fn rename_group(&mut self, id: usize, name: SharedString, cx: &mut Context<Self>) {
        if self.tree.rename_group(id, name) {
            cx.notify();
        }
    }

    /// Removes the group `id`, a tab of a set with another, as its tab's
    /// close button and its Group Settings page's "Remove Group" do: a set
    /// left with one tab is dissolved.
    pub fn remove_group(&mut self, id: usize, cx: &mut Context<Self>) {
        let tabs = self.tree.tabs_of(id);
        if self.tree.remove_group(id) {
            cx.emit(GroupRemoved { id, tabs });
            cx.notify();
        }
    }

    /// Makes the row `id` an AI Classifier or an AI analysis row, as its
    /// Row Settings page does. A data sources row stays one.
    pub fn set_kind(&mut self, id: usize, kind: LevelKind, cx: &mut Context<Self>) {
        if kind != LevelKind::DataSources
            && let Some(level) = self.tree.row_mut(id)
            && level.kind != Some(LevelKind::DataSources)
            && level.kind != Some(kind)
        {
            level.kind = Some(kind);
            cx.notify();
        }
    }

    /// Names the row `id` `name`.
    pub fn rename(&mut self, id: usize, name: SharedString, cx: &mut Context<Self>) {
        if let Some(level) = self.tree.row_mut(id)
            && level.name != name
        {
            level.name = name;
            cx.notify();
        }
    }

    /// Inserts a row, with no kind yet, above or below the row `id`, in its
    /// sequence, as its "…" menu does, or below it as the insert button
    /// under it does: anywhere but above a data sources row. Returns its id.
    pub fn insert_next_to(
        &mut self,
        id: usize,
        below: bool,
        cx: &mut Context<Self>,
    ) -> Option<usize> {
        let above_sources = !below && self.level_by_id(id)?.is_data_sources();
        if above_sources {
            return None;
        }
        let level = self.level(None, true);
        let new = level.id;
        if !self.tree.insert_next_to(id, below, level) {
            return None;
        }
        cx.notify();
        Some(new)
    }

    /// Whether the row `id` can be removed: every way through the tabs
    /// still starts with a data sources row and has a row after it.
    pub fn can_remove(&self, id: usize) -> bool {
        self.tree.can_remove_row(id)
    }

    /// Removes the row `id`, if it can be, and the tab it was the last row
    /// of.
    pub fn remove(&mut self, id: usize, cx: &mut Context<Self>) {
        let group = self.tree.group_of_row(id).map(|group| group.id);
        let tabs = group.map_or_else(Vec::new, |group| self.tree.tabs_of(group));
        if self.tree.remove_row(id) {
            if let Some(group) = group
                && self.tree.find_group(group).is_none()
            {
                cx.emit(GroupRemoved { id: group, tabs });
            }
            cx.notify();
        }
    }

    /// Makes the rows those of `tree`, by id, name and kind, as the JSON
    /// page does: a row whose id is kept stays the row it was, and one whose
    /// id is new is inserted. Rows and groups made later are numbered on
    /// from the highest ids.
    pub fn set_tree(
        &mut self,
        tree: &Tree<(usize, SharedString, Option<LevelKind>)>,
        cx: &mut Context<Self>,
    ) {
        let tree = tree.map(&mut |(id, name, kind)| match self.level_by_id(*id) {
            Some(level) => Level {
                kind: *kind,
                name: name.clone(),
                ..level.clone()
            },
            None => Level {
                id: *id,
                kind: *kind,
                nodes: Vec::new(),
                inserted: true,
                name: name.clone(),
            },
        });
        if tree != self.tree {
            self.next_id = tree
                .rows()
                .iter()
                .map(|level| level.id)
                .fold(self.next_id, usize::max);
            self.next_group = tree
                .groups()
                .iter()
                .map(|group| group.id.saturating_add(1))
                .fold(self.next_group, usize::max);
            self.tree = tree;
            cx.notify();
        }
    }

    /// Whether the row `id` can be dragged: it can trade places in its
    /// sequence (see [`Tree::can_move_row`]).
    pub fn can_move(&self, id: usize) -> bool {
        self.tree.can_move_row(id)
    }

    /// Moves the row `id` to the place of the row `target`, in the same
    /// sequence, shifting the items between.
    pub fn move_level(&mut self, id: usize, target: usize, cx: &mut Context<Self>) {
        if self.tree.move_row(id, target) {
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
    /// The handle, lifted: where the pointer took it, raised over the page,
    /// at the page's zoom, though the window draws it outside the page.
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme::colors(cx);
        WithRemSize::new(zoom::zoom(cx).page_rem_size()).child(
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
                ),
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreeEvent {
    /// A level's add box or plus button was clicked, or pressed with enter
    /// or space.
    AddDataSource,
    AddAiClassifier,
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
    /// The ids of the groups whose tabs were picked on this page, the last
    /// picked last: each set shows the one of its tabs picked last, or else
    /// its first. The page's own state, which a split's clone keeps.
    picked: Vec<usize>,
    /// The borders the last frame drew, the group shown's first, by group
    /// id.
    group_borders: DrawnById,
    /// The bands the last frame drew behind the rows it marked new, by row
    /// id.
    new_row_bands: DrawnById,
    /// The rows inserted on this page that its band still marks new, by
    /// id.
    new_rows: HashMap<usize, NewRow>,
    _observe_setup: [Subscription; 8],
}

/// Where a frame drew the groups' borders or the rows' bands, by the id of
/// the group or row.
type DrawnById = Rc<RefCell<Vec<(usize, Bounds<Pixels>)>>>;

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

/// While there are sets of tabs, what the page shows of them: a border
/// around the rows of each set's tab shown, with the set's tabs on its top
/// edge.
struct GroupView {
    /// The sets of two or more tabs, from the outside in and the top down.
    sets: Vec<ShownSet>,
    /// How many rows are shown.
    rows: usize,
    /// How far in from the page's sides the rows are: a padding in from the
    /// innermost border.
    inset: Rems,
}

impl GroupView {
    /// What the page shows of the sets of `shown`: none without one.
    fn new(shown: &Shown<Level>) -> Option<Self> {
        let depth = shown.sets.iter().map(|set| set.depth).max()?;
        Some(Self {
            sets: shown.sets.clone(),
            rows: shown.rows.len(),
            inset: GROUP_INSET + GROUP_NEST_INSET * depth as f32 + GROUP_PADDING,
        })
    }

    /// The sets that start on the row at `ix`, from the outermost in.
    fn starting(&self, ix: usize) -> impl Iterator<Item = &ShownSet> {
        self.sets.iter().filter(move |set| set.rows.start == ix)
    }

    /// The room made above the row at `ix`, under the first row, past what
    /// rows have between them: for the bottom edges of the sets that end on
    /// the row above, then the tabs and top edges of those that start on
    /// this one, with a padding between each two.
    fn room_above(&self, ix: usize) -> Rems {
        let ending = self.sets.iter().filter(|set| set.rows.end == ix);
        group_room(ending.count(), self.starting(ix).count())
    }

    /// The room made under the last row, for the bottom edges of the sets
    /// that end on it.
    fn room_below(&self) -> Rems {
        let ending = self.sets.iter().filter(|set| set.rows.end == self.rows);
        group_room(ending.count(), 0)
    }

    /// Where `set`'s border goes on `page`, around the bands of its rows,
    /// the rows having been laid out in `rows`, of which those `inserted`
    /// hold their bands, at `rem_size`: its top edge under the tabs of the
    /// sets that start on the same row and hold it, and its bottom edge
    /// under the edges of those it holds that end on the same row, each a
    /// padding further out, and its sides further in for each set that
    /// holds it.
    fn border(
        &self,
        set: &ShownSet,
        page: Bounds<Pixels>,
        rows: &[Bounds<Pixels>],
        inserted: &[bool],
        rem_size: Pixels,
    ) -> Option<Bounds<Pixels>> {
        let band = |ix: usize| Some(row_band(*rows.get(ix)?, *inserted.get(ix)?, rem_size));
        let Range { start, end } = set.rows;
        let (top, bottom) = (band(start)?, band(end.checked_sub(1)?)?);
        let above = set.starting - set.stair;
        let (padding, tab) = (
            GROUP_PADDING.to_pixels(rem_size),
            GROUP_TAB_HEIGHT.to_pixels(rem_size),
        );
        let top = top.top() - padding * above as f32 - tab * (above - 1) as f32;
        let bottom = bottom.bottom() + padding * (set.closing + 1) as f32;
        let side = (GROUP_INSET + GROUP_NEST_INSET * set.depth as f32).to_pixels(rem_size);
        Some(Bounds::from_corners(
            point(page.left() + side, top),
            point(page.right() - side, bottom),
        ))
    }
}

/// The room made between two rows, past what rows have between them, for
/// the bottom edges of `ending` groups, then the tabs and top edges of
/// `starting` ones, with a padding between each two and at either end.
fn group_room(ending: usize, starting: usize) -> Rems {
    if ending + starting == 0 {
        return Rems::ZERO;
    }
    GROUP_PADDING * (ending + starting + 1) as f32 + GROUP_TAB_HEIGHT * starting as f32
}

/// The page above the row at `ix` of `levels`, under another row shown: a
/// gap, of which an inserted row's band makes up half next to it, and the
/// room made for the groups' edges and tabs.
fn gap_above(ix: usize, levels: &[Level], view: Option<&GroupView>) -> Rems {
    let gap = if levels[ix].kind.is_none() || levels[ix - 1].kind.is_none() {
        INSERTED_ROW_MARGIN
    } else {
        LEVEL_GAP
    };
    gap + view.map_or(Rems::ZERO, |view| view.room_above(ix))
}

/// Something a level's page has chosen, shown as a box on the level: a data
/// source that is on, a prompt that is included, or the analysis the row
/// runs.
struct Chosen {
    /// The source's route, the prompt's id or the analysis's name.
    key: SharedString,
    name: SharedString,
    /// On an AI analysis row, the analysis.
    analysis: Option<Analysis>,
}

/// What a project is set up with: the tree's rows, its layout, whether it
/// runs, its revision, and on the level pages its data sources, the
/// prompts of its AI Classifiers and the analyses of its AI analysis rows.
/// The 🔬 tab owns it, so it outlives the pages.
#[derive(Clone)]
pub struct ProjectSetup {
    pub levels: Entity<Levels>,
    /// What the rows hold, as the JSON shows it.
    pub layout: Entity<TreeLayout>,
    pub run: Entity<Run>,
    pub revision: Entity<Revision>,
    pub data_sources: Entity<DataSources>,
    pub ai_classifiers: Entity<Prompts>,
    pub analyses: Entity<Analyses>,
}

impl ProjectSetup {
    /// The prompts of the rows of `kind`: the AI Classifiers' only.
    pub fn prompts(&self, kind: LevelKind) -> Option<&Entity<Prompts>> {
        (kind == LevelKind::AiClassifiers).then_some(&self.ai_classifiers)
    }
}

/// Whether the project's tree runs, its AI Classifiers and AI analysis taking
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
    /// under it, connected by the arrows, boxes on the next row, AI Classifiers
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
        let ai_classifiers = cx.new(|_| Prompts::sample());
        let analyses = cx.new(|_| Analyses::default());
        let layout = cx.new(|cx| {
            TreeLayout::new(
                levels.clone(),
                data_sources.clone(),
                ai_classifiers.clone(),
                analyses.clone(),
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
            ai_classifiers,
            analyses,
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
            cx.observe(&setup.ai_classifiers, |_, _, cx| cx.notify()),
            cx.observe(&setup.analyses, |_, _, cx| cx.notify()),
            cx.subscribe(&setup.levels, |this, _, removed: &GroupRemoved, cx| {
                this.group_removed(removed, cx)
            }),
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
            picked: Vec::new(),
            group_borders: Rc::default(),
            new_row_bands: Rc::default(),
            new_rows: HashMap::new(),
            _observe_setup: observe_setup,
        }
    }

    /// The arrows from the data sources to the AI Classifiers, as the page last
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

    /// The bands the page last drew behind the inserted rows it marks new,
    /// by row id, in window coordinates.
    pub fn new_row_bands(&self) -> Vec<(usize, Bounds<Pixels>)> {
        self.new_row_bands.borrow().clone()
    }

    /// The borders the page last drew, by group id, in window coordinates:
    /// the group shown's first, then those of the groups inside it. None
    /// with only the default group, or while the JSON shows.
    pub fn group_borders(&self) -> Vec<(usize, Bounds<Pixels>)> {
        self.group_borders.borrow().clone()
    }

    /// The id of the group whose rows the page shows: the one whose tab was
    /// picked, or the default group.
    pub fn shown(&self, cx: &App) -> Shown<Level> {
        let pick = |set: &GroupSet<Level>| {
            self.last_picked(set.groups.iter().map(|group| group.id))
                .unwrap_or(0)
        };
        self.setup.levels.read(cx).tree().shown(&pick)
    }

    /// The place among `tabs` of the one picked last on this page, if any
    /// was.
    fn last_picked(&self, tabs: impl IntoIterator<Item = usize>) -> Option<usize> {
        tabs.into_iter()
            .enumerate()
            .filter_map(|(ix, id)| Some((self.picked.iter().position(|&p| p == id)?, ix)))
            .max()
            .map(|(_, ix)| ix)
    }

    /// The ids of the groups whose tabs the page shows, one for each set of
    /// tabs, from the outside in and the top down.
    pub fn shown_groups(&self, cx: &App) -> Vec<usize> {
        self.shown(cx).sets.iter().map(|set| set.shown).collect()
    }

    /// Shows the tab of the group `id` in its set, as a click on the tab
    /// does.
    pub fn show_group(&mut self, id: usize, cx: &mut Context<Self>) {
        let tabs = self.setup.levels.read(cx).tree().tabs_of(id);
        if tabs.is_empty() || self.picked.last() == Some(&id) {
            return;
        }
        self.picked.retain(|&picked| picked != id);
        self.picked.push(id);
        self.clear_row_highlight();
        cx.notify();
    }

    /// Removes the group `id`, as its tab's close button does (see
    /// [`Levels::remove_group`]).
    pub fn remove_group(&mut self, id: usize, cx: &mut Context<Self>) {
        self.setup
            .levels
            .update(cx, |levels, cx| levels.remove_group(id, cx));
    }

    /// After a group went from its set: if the page showed it, it shows the
    /// tab left that it showed last, or else the tab left of it, or the one
    /// right of it, as a pane picks the tab to activate when its active tab
    /// closes, after Zed's `activate_on_close: history`.
    fn group_removed(&mut self, removed: &GroupRemoved, cx: &mut Context<Self>) {
        let GroupRemoved { id, tabs } = removed;
        let Some(ix) = tabs.iter().position(|tab| tab == id) else {
            return;
        };
        let shown = self.last_picked(tabs.iter().copied()).unwrap_or(0) == ix;
        self.picked.retain(|picked| picked != id);
        if !shown {
            return;
        }
        let others: Vec<usize> = tabs.iter().copied().filter(|tab| tab != id).collect();
        let next = self
            .last_picked(others.iter().copied())
            .map(|other| others[other])
            .or_else(|| ix.checked_sub(1).map(|left| tabs[left]))
            .or_else(|| tabs.get(ix + 1).copied());
        if let Some(next) = next {
            self.picked.retain(|&picked| picked != next);
            self.picked.push(next);
        }
        cx.notify();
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

    /// The AI Classifiers' prompts and which each row includes.
    pub fn ai_classifiers(&self) -> &Entity<Prompts> {
        &self.setup.ai_classifiers
    }

    /// The analysis each AI analysis row runs.
    pub fn analyses(&self) -> &Entity<Analyses> {
        &self.setup.analyses
    }

    /// The levels, from the top. The boxes of what the pages have chosen
    /// are not in it: they are the sources that are on in
    /// [`Self::data_sources`], the prompts included in
    /// [`Self::ai_classifiers`] and the analyses in [`Self::analyses`].
    pub fn levels(&self, cx: &App) -> Vec<Level> {
        self.shown(cx).rows
    }

    /// The rows in their groups.
    pub fn tree<'a>(&self, cx: &'a App) -> &'a Tree<Level> {
        self.setup.levels.read(cx).tree()
    }

    /// Inserts a row under the row at `ix` among those shown, in its
    /// sequence, as the insert button in the gap under it does.
    pub fn insert_level_below(&mut self, ix: usize, cx: &mut Context<Self>) {
        if let Some(above) = self.levels(cx).get(ix).map(|level| level.id) {
            self.insert_level_next_to(above, true, cx);
        }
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

    /// Groups the row `id` alone, as its "…" menu's "Group Row" does.
    pub fn group_row(&mut self, id: usize, cx: &mut Context<Self>) {
        self.add_group(id, false, cx)
    }

    /// Groups the row `id` and those after it in its sequence, as its "…"
    /// menu's "Group From Here Down" does.
    pub fn group_from_here_down(&mut self, id: usize, cx: &mut Context<Self>) {
        self.add_group(id, true, cx)
    }

    /// Groups rows (see [`Levels::add_group`]): the rows copied give their
    /// copies their data sources, prompts and analyses, and the page shows
    /// the new tab, with the tabs in it that it showed in the original.
    fn add_group(&mut self, id: usize, down: bool, cx: &mut Context<Self>) {
        let added = self
            .setup
            .levels
            .update(cx, |levels, cx| levels.add_group(id, down, cx));
        let Some((shown, copies)) = added else {
            return;
        };
        for (from, to) in copies {
            self.setup
                .data_sources
                .update(cx, |sources, cx| sources.copy_row(from, to, cx));
            self.setup
                .ai_classifiers
                .update(cx, |prompts, cx| prompts.copy_row(from, to, cx));
            self.setup
                .analyses
                .update(cx, |analyses, cx| analyses.copy_row(from, to, cx));
        }
        // The copies are picked in the order their originals were.
        let groups: HashMap<usize, usize> = self
            .setup
            .levels
            .read(cx)
            .tree()
            .groups_copied(shown)
            .into_iter()
            .collect();
        let copies: Vec<usize> = self
            .picked
            .iter()
            .filter_map(|group| groups.get(group).copied())
            .collect();
        self.picked.extend(copies);
        self.show_group(shown, cx);
    }

    /// Shows the Group Settings page of the group `group`, as a row's "…"
    /// menu's "Group Settings" does for the group whose tab the row is on.
    pub fn show_group_settings(
        &mut self,
        group: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // After this update: activating the page deactivates this tab.
        if let Some(workspace) = self.workspace.clone() {
            let setup = self.setup.clone();
            window.defer(cx, move |window, cx| {
                workspace
                    .update(cx, |workspace, cx| {
                        open_group_settings(workspace, setup, group, window, cx)
                    })
                    .ok();
            });
        }
    }

    /// Makes the row `id` an AI Classifier or AI analysis row, as its Row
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
        let rows = self.levels(cx);
        let place = |id: usize| rows.iter().position(|level| level.id == id);
        let (Some(from), Some(to)) = (place(dragged.id), place(target)) else {
            return;
        };
        if (to < from && y < middle) || (to > from && y > middle) {
            self.setup
                .levels
                .update(cx, |levels, cx| levels.move_level(dragged.id, target, cx));
        }
    }

    /// The records each of `levels` receives and forwards, by its boxes.
    fn record_counts(&self, levels: &[Level], cx: &App) -> Vec<RecordCounts> {
        let rows: Vec<_> = levels
            .iter()
            .map(|level| {
                let boxes = level
                    .kind
                    .map_or(0, |kind| chosen(kind, level.id, &self.setup, cx).len());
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
        view: Option<&GroupView>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let level = &levels[ix];
        let last = levels.len() - 1;
        // The first row has no gap above it; under sets' tabs, its band is a
        // padding under the innermost of their top edges.
        let top = if ix > 0 {
            gap_above(ix, levels, view)
        } else if view.is_some_and(|view| view.starting(0).next().is_some()) {
            GROUP_PADDING + row_band_margin(level) - GROUP_BORDER
        } else {
            Rems::ZERO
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
            .mt(top)
            .when_some(view.filter(|_| ix == last), |row, view| {
                row.mb(view.room_below())
            });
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
            // Its band, while it is new, is painted under the page's
            // groups, across the page.
            None => (
                row.py(INSERTED_ROW_MARGIN).child(
                    // Where a level's first two boxes are, with the place
                    // of its plus after them.
                    div()
                        .debug_selector(move || format!("tree-level-{ix}-content"))
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap(CHOSEN_GAP)
                        .child(self.render_choice_box(ix, level.id, LevelKind::AiClassifiers, cx))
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
            Rems::ZERO
        };
        let row = row.when(self.highlighted_row() == Some(level.id), |row| {
            row.child(
                container_query(move |size, window, _| {
                    let width = row_name_width(content, size.width, window.rem_size());
                    render_row_info(ix, name, counts, width, colors, window).pt(name_top)
                })
                .absolute()
                .top_0()
                .left_0(),
            )
        });
        // The first and last rows stay put, so a row in between moves only
        // when there is another shown to trade places with.
        // A row trades places within its sequence, never its first or its
        // last, when there is another row to trade with.
        let rows = self.setup.levels.read(cx);
        let (draggable, removable) = (rows.can_move(level.id), rows.can_remove(level.id));
        let target = level.id;
        row.when(!self.editing_rows, |row| {
            row.child(self.render_row_actions_button(ix, level, cx))
        })
        .when(self.editing_rows && draggable, |row| {
            row.on_drag_move(
                cx.listener(move |this, event, _, cx| this.drag_row_over(target, event, cx)),
            )
            .when(self.is_dragged(level), |row| {
                row.opacity(DRAGGED_ROW_OPACITY)
            })
            .child(self.render_drag_handle(ix, level, cx))
        })
        // The button in the gap above the row is the row's, not the one
        // above's, so that it is painted over the band of an inserted row. It
        // inserts a row under the row above, in that row's sequence.
        .when(self.editing_rows && ix > 0, |row| {
            row.child(self.render_insert_button(ix - 1, &levels[ix - 1], top, cx))
        })
        // A row goes if every way through the tabs keeps its data sources
        // row and a row after it, as with its "…" menu's "Remove Row".
        .when(self.editing_rows && removable, |row| {
            row.child(self.render_remove_row_button(ix, level, cx))
        })
        // The tabs of the sets that start on the row, under the first row,
        // go with it, but for a row being dragged, dimmed, with the row
        // above: the sets keep their places.
        .when_some(view.filter(|_| !self.is_dragged(level)), |row, view| {
            row.children(self.render_row_tabs(ix, levels, view, Rems::ZERO, cx))
        })
        .when_some(view.zip(levels.get(ix + 1)), |row, (view, next)| {
            let below = gap_above(ix + 1, levels, Some(view));
            row.when(self.is_dragged(next), |row| {
                row.child(
                    div()
                        .absolute()
                        .top(relative(1.))
                        .left_0()
                        .children(self.render_row_tabs(ix + 1, levels, view, below, cx)),
                )
            })
        })
        .into_any_element()
    }

    /// Whether `level` is the row being dragged on this page.
    fn is_dragged(&self, level: &Level) -> bool {
        self.dragged == Some(level.id)
    }

    /// The tabs of the sets that start on the first row, in the page's flow
    /// above it: each set's tabs along its border's top edge, from a little
    /// in from its left end, the strips of sets that start together side by
    /// side, each a step down on its own border. When there are more than
    /// fit, they narrow, their names cut short.
    fn render_top_tabs(
        &self,
        view: &GroupView,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let starting: Vec<ShownSet> = view.starting(0).cloned().collect();
        let step = GROUP_PADDING + GROUP_TAB_HEIGHT;
        let strips: Vec<_> = starting
            .iter()
            .map(|set| self.render_set_tabs(set, step * set.stair as f32, cx))
            .collect();
        let stairs = strips.len().checked_sub(1)?;
        let margin = GROUP_INSET + GROUP_TAB_INSET - view.inset;
        Some(
            div()
                .debug_selector(|| "tree-group-tabs".into())
                .flex()
                .flex_none()
                .items_start()
                .gap(GROUP_TAB_GAP)
                .h(step * stairs as f32 + GROUP_TAB_HEIGHT + GROUP_BORDER)
                .ml(margin)
                .mr(margin)
                .overflow_hidden()
                .children(strips),
        )
    }

    /// The tabs of the sets that start on the row at `ix`, under the first
    /// row, over its band, from the outermost in: each set's on its border's
    /// top edge, side by side, so that each set's tabs are right of those of
    /// the sets that hold it, and as far down as its top edge is under
    /// theirs. They are placed from the top of what holds them, the row
    /// itself, or `below` it, from the bottom of the row above.
    fn render_row_tabs(
        &self,
        ix: usize,
        levels: &[Level],
        view: &GroupView,
        below: Rems,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        if ix == 0 {
            return None;
        }
        let starting: Vec<ShownSet> = view.starting(ix).cloned().collect();
        let first = starting.first()?;
        let step = GROUP_PADDING + GROUP_TAB_HEIGHT;
        let left = GROUP_INSET + GROUP_NEST_INSET * first.depth as f32 + GROUP_TAB_INSET;
        let strips: Vec<_> = starting
            .iter()
            .map(|set| self.render_set_tabs(set, step * set.stair as f32, cx))
            .collect();
        Some(
            div()
                .absolute()
                .top(below - row_band_margin(&levels[ix]) - step * starting.len() as f32)
                .left(left - view.inset)
                .flex()
                .items_start()
                .gap(GROUP_TAB_GAP)
                .children(strips),
        )
    }

    /// A set's tabs, `top` down, side by side: the one shown in its group's
    /// colour, joining the border, and the others tinted with theirs,
    /// stopping at it.
    fn render_set_tabs(
        &self,
        set: &ShownSet,
        top: Rems,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let first = set.tabs.first().map_or(0, |(id, _)| *id);
        let tabs: Vec<_> = set
            .tabs
            .iter()
            .map(|(id, name)| self.render_group_tab(*id, name.clone(), *id == set.shown, cx))
            .collect();
        div()
            .id(ElementId::NamedInteger(
                "tree-group-set".into(),
                first as u64,
            ))
            .debug_selector(move || format!("tree-group-set-{first}"))
            .role(Role::TabList)
            .aria_label(GROUP_TABS_LABEL)
            .flex()
            .flex_none()
            .items_start()
            .gap(GROUP_TAB_GAP)
            .mt(top)
            .children(tabs)
    }

    /// The tab of the group `id`, named `name`: a click shows its rows in
    /// its set's place. Shown, it is in the group's colour and reaches over
    /// the border's edge; otherwise it is tinted with its colour, and stops
    /// at the edge.
    fn render_group_tab(
        &self,
        id: usize,
        name: SharedString,
        shown: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        let color = theme::group_color(id);
        let tint = |amount: f32| colors.editor_background.blend(color.opacity(amount));
        let label = if name.is_empty() {
            SharedString::from(UNNAMED_GROUP_LABEL)
        } else {
            name.clone()
        };
        let text = if shown {
            colors.editor_background
        } else {
            color
        };
        // Named after the tab, as a pane tab's close button is, since a row
        // of buttons all called "Remove Group" is ambiguous out of context.
        let close = div()
            .id(ElementId::NamedInteger(
                "tree-group-tab-close".into(),
                id as u64,
            ))
            .debug_selector(move || format!("tree-group-{id}-tab-close"))
            .role(Role::Button)
            .aria_label(format!("Remove {label}"))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(GROUP_TAB_CLOSE_SIZE)
            .rounded_sm()
            .cursor_pointer()
            .hover(|style| style.bg(text.opacity(GROUP_TAB_CLOSE_HOVER)))
            .active(|style| style.bg(text.opacity(GROUP_TAB_CLOSE_ACTIVE)))
            .invisible()
            .group_hover(GROUP_TAB_HOVER_GROUP, |style| style.visible())
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                // Not a click on the tab too, which would show it first.
                cx.stop_propagation();
                window.focus(&this.focus_handle, cx);
                this.remove_group(id, cx)
            }))
            .child(
                Icon::default()
                    .data(icons::CLOSE)
                    .size(theme::TEXT_UI_SM_SIZE)
                    .text_color(text),
            );
        div()
            .id(ElementId::NamedInteger("tree-group-tab".into(), id as u64))
            .debug_selector(move || format!("tree-group-{id}-tab"))
            .group(GROUP_TAB_HOVER_GROUP)
            .role(Role::Tab)
            .aria_label(label)
            .aria_selected(shown)
            .focusable()
            .flex()
            .items_center()
            .gap_1()
            .min_w(GROUP_TAB_MIN_WIDTH)
            .max_w(GROUP_TAB_MAX_WIDTH)
            .pl_2()
            .pr_1()
            .rounded_t(GROUP_TAB_RADIUS)
            .text_size(theme::TEXT_UI_SM_SIZE)
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(text)
            .map(|tab| {
                if shown {
                    tab.h(GROUP_TAB_HEIGHT + GROUP_BORDER).bg(color)
                } else {
                    tab.h(GROUP_TAB_HEIGHT)
                        .bg(tint(GROUP_TAB_TINT))
                        .cursor_pointer()
                        .hover(|style| style.bg(tint(GROUP_TAB_HOVER_TINT)))
                }
            })
            .focus_visible(|style| style.border_1().border_color(colors.border_focused))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                // The page keeps the focus as the rows under the tab change.
                window.focus(&this.focus_handle, cx);
                this.show_group(id, cx)
            }))
            .child(
                div()
                    .debug_selector(move || format!("tree-group-{id}-tab-label"))
                    .min_w_0()
                    .truncate()
                    .child(name),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(GROUP_TAB_CLOSE_SLOT)
                    .child(close),
            )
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
            let line = container_query(move |size, window, cx| {
                let rem_size = window.rem_size();
                tree.update(cx, |this, cx| {
                    this.render_chosen_line(at, chosen, size, rem_size, anchors, cx)
                })
            });
            return row.px(NODE_GAP).child(line.h(NODE_HEIGHT));
        }
        // Whether the description fits depends on the row's width, which
        // is only known once it is laid out: the row is built then. At its
        // longest the description is shorter than the box.
        let tree = cx.entity();
        let line = container_query(move |size, window, cx| {
            let rem_size = window.rem_size();
            tree.update(cx, |this, cx| this.render_add_line(at, size, rem_size, cx))
        });
        row.child(line.h(NODE_HEIGHT))
    }

    /// A level's add box and, to its right, the description in a narrow
    /// wrapping column, centred together in `size`, at `rem_size`. The
    /// description shows only where it fits clear of the row's controls at
    /// either end, and not while editing rows, when its place is kept so the
    /// add box stays where it was; where it doesn't fit, the box is centred
    /// alone.
    fn render_add_line(
        &self,
        at: RowRef,
        size: Size<Pixels>,
        rem_size: Pixels,
        cx: &mut Context<Self>,
    ) -> Div {
        let colors = theme::colors(cx);
        let RowRef { ix, kind, .. } = at;
        let fits = description_fits(size.width, rem_size);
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
            LevelKind::AiClassifiers => "ai-classifier",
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
        gap: Rems,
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
    /// Row Above" and "Add Row Below", which add a row to the row's sequence,
    /// "Add Row Above" disabled on a data sources row, then "Row Settings",
    /// which shows the Row Settings page, then "Group Row" and "Group From
    /// Here Down", which group the row, or it and the rows after it in its
    /// sequence (see [`Levels::add_group`]), "Group From Here Down" disabled
    /// where there is nothing under the row to group, as on the last row,
    /// and with two or more groups
    /// "Group Settings", which shows the Group Settings page of the group
    /// whose tab the row is on, and last "Remove Row", disabled where every
    /// way through the tabs wouldn't keep a data sources row and a row after
    /// it, and left out on a data sources row that can't go. While the
    /// pointer is over it or its menu is open, its row is highlighted.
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
        let rows = setup.levels.read(cx);
        let (removable, grouped) = (rows.can_remove(id), rows.group_count() > 1);
        let down = rows.can_group_from_here_down(id);
        let sources = level.kind == Some(LevelKind::DataSources);
        row_control_slot().right(ROW_CONTROLS_INSET).child(
            RowActionsButton {
                base: button,
                open: false,
            }
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu: PopupMenu, _, _| {
                let add = |label, below: bool| {
                    let tree = tree.clone();
                    menu_entry(label, None, focus.clone())
                        .disabled(!below && sources)
                        .on_click(move |_, _, cx| {
                            tree.update(cx, |tree, cx| tree.insert_level_next_to(id, below, cx))
                                .ok();
                        })
                };
                let group = |label, down: bool| {
                    let tree = tree.clone();
                    menu_entry(label, None, focus.clone()).on_click(move |_, _, cx| {
                        tree.update(cx, |tree, cx| {
                            if down {
                                tree.group_from_here_down(id, cx)
                            } else {
                                tree.group_row(id, cx)
                            }
                        })
                        .ok();
                    })
                };
                let group_settings = {
                    let tree = tree.clone();
                    menu_entry(GROUP_SETTINGS_TITLE, None, focus.clone()).on_click(
                        move |_, window, cx| {
                            tree.update(cx, |tree, cx| {
                                let group = tree.setup.levels.read(cx).group_of_row(id);
                                if let Some(group) = group.map(|group| group.id) {
                                    tree.show_group_settings(group, window, cx)
                                }
                            })
                            .ok();
                        },
                    )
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
                    .separator()
                    .item(group(GROUP_ROW_LABEL, false))
                    .item(group(GROUP_FROM_HERE_DOWN_LABEL, true).disabled(!down))
                    .when(grouped, |menu| menu.item(group_settings))
                    .when(removable || !sources, |menu| menu.separator().item(remove))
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
        self.group_borders.borrow_mut().clear();
        self.new_row_bands.borrow_mut().clear();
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
    /// in `size`, at `rem_size`: as many boxes as fit beside the plus, the
    /// last of them standing for the rest, which stack under it. Where the
    /// boxes end up anchors the arrows; a stack's leave from its bottom.
    /// While editing rows the plus is hidden, its place kept so the boxes
    /// stay put.
    fn render_chosen_line(
        &self,
        at: RowRef,
        chosen: Vec<Chosen>,
        size: Size<Pixels>,
        rem_size: Pixels,
        anchors: Rc<RefCell<Anchors>>,
        cx: &mut Context<Self>,
    ) -> Div {
        let RowRef { ix, .. } = at;
        let shown = boxes_shown(chosen.len(), size.width, rem_size);
        let stacked = chosen.len() - shown;
        let stack_offset = STACK_OFFSET.to_pixels(rem_size);
        let record = move |bounds: Vec<Bounds<Pixels>>, _: &mut Window, _: &mut App| {
            let mut boxes: Vec<_> = bounds.into_iter().take(shown).collect();
            if stacked > 0
                && let Some(last) = boxes.last_mut()
            {
                last.size.height += stack_offset;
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
        chosen(at.kind, at.id, &self.setup, cx)
    }

    /// Takes a box's choice back on its level's page: switches the source
    /// off, leaves the prompt out of the row, or leaves the row with no
    /// analysis.
    fn unchoose(&mut self, at: RowRef, key: &SharedString, cx: &mut Context<Self>) {
        match at.kind {
            LevelKind::DataSources => self
                .setup
                .data_sources
                .update(cx, |sources, cx| sources.disable(at.id, key, cx)),
            LevelKind::AiClassifiers => self
                .setup
                .ai_classifiers
                .update(cx, |prompts, cx| prompts.exclude(at.id, key, cx)),
            LevelKind::AiAnalysis => self
                .setup
                .analyses
                .update(cx, |analyses, cx| analyses.set(at.id, None, cx)),
        }
    }

    /// Something chosen on the level's page: a box with its name, and over
    /// its top right corner, shown on hover, a button that takes it out.
    /// With `more` boxes that don't fit after it, one outline under it
    /// stands for them, and it says how many there are under its name. An
    /// analysis's box has its square buttons under its name (see
    /// [`Self::render_analysis_buttons`]).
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
        let Chosen {
            key,
            name,
            analysis,
        } = chosen;
        // A prompt's box, on an AI Classifier row, opens its page; an
        // analysis's buttons open its pages.
        let opens = kind == LevelKind::AiClassifiers;
        let open = key.clone();
        let more = more.map(|count| SharedString::from(kind.more_label(count)));
        let buttons = analysis.map(|analysis| self.render_analysis_buttons(at, n, analysis, cx));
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
                    })
                    .when_some(buttons, |this, buttons| this.gap_2().child(buttons)),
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

    /// An AI analysis box's square buttons, side by side under its name: an
    /// eye that shows the analysis's page, a cog wheel that opens the row's
    /// AI analysis page, and a "…" button whose menu does the same or takes
    /// the analysis out of the row.
    fn render_analysis_buttons(
        &self,
        at: RowRef,
        n: usize,
        analysis: Analysis,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let RowRef { ix, id, .. } = at;
        let colors = theme::colors(cx);
        let button = |name: &'static str, icon, label: SharedString| {
            node_button(
                ElementId::NamedInteger(format!("tree-node-{name}").into(), id as u64),
                icon,
                label,
                colors,
            )
            .debug_selector(move || format!("tree-level-{ix}-node-{n}-{name}"))
        };
        let show = button("show", icons::EYE, analysis.show_label().into()).on_click(cx.listener(
            move |this, _: &ClickEvent, window, cx| this.show_analysis(at, analysis, window, cx),
        ));
        let settings = button("settings", icons::SETTINGS, ANALYSIS_SETTINGS_LABEL.into())
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.open_level_page(at, window, cx)
            }));
        let actions = button(
            "actions",
            icons::ELLIPSIS,
            format!("Actions for {}", analysis.name()).into(),
        );
        let (tree, focus) = (cx.weak_entity(), self.focus_handle.clone());
        let actions = RowActionsButton {
            base: actions,
            open: false,
        }
        .dropdown_menu_with_anchor(Anchor::TopLeft, move |menu: PopupMenu, _, _| {
            type Action = fn(&mut TreeItem, RowRef, Analysis, &mut Window, &mut Context<TreeItem>);
            let entry = |label, action: Action| {
                let tree = tree.clone();
                menu_entry(label, None, focus.clone()).on_click(move |_, window, cx| {
                    tree.update(cx, |tree, cx| action(tree, at, analysis, window, cx))
                        .ok();
                })
            };
            menu.item(entry(analysis.show_label(), Self::show_analysis))
                .item(entry(ANALYSIS_SETTINGS_LABEL, |tree, at, _, window, cx| {
                    tree.open_level_page(at, window, cx)
                }))
                .separator()
                .item(entry(
                    REMOVE_ANALYSIS_LABEL,
                    |tree, at, analysis, window, cx| {
                        // The page keeps the focus as the "…" button, which had
                        // it, goes.
                        window.focus(&tree.focus_handle, cx);
                        tree.unchoose(at, &analysis.name().into(), cx)
                    },
                ))
        });
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(NODE_BUTTON_GAP)
            .child(show)
            .child(settings)
            .child(actions)
    }

    /// Opens the page of the prompt whose id is `id` in the row `at`, an AI
    /// Classifier row, or shows the open one.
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
        self.open_level_page(at, window, cx);
    }

    /// Opens the row's level page or shows the open one, as its plus button
    /// does, and an AI analysis box's cog wheel.
    fn open_level_page(&mut self, at: RowRef, window: &mut Window, cx: &mut Context<Self>) {
        self.in_workspace(window, cx, move |workspace, setup, window, cx| {
            open_level_page(workspace, at.kind, at.id, setup, window, cx)
        });
    }

    /// Shows the page of `analysis`, which the row `at` runs, as its box's
    /// eye button does: the open one, or a new one.
    fn show_analysis(
        &mut self,
        at: RowRef,
        analysis: Analysis,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.in_workspace(window, cx, move |workspace, setup, window, cx| {
            open_analysis_page(workspace, setup, at.id, analysis, window, cx)
        });
    }

    /// Runs `open` on the workspace with the setup, after this update:
    /// activating the page it opens deactivates this tab.
    fn in_workspace(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
        open: impl FnOnce(&mut Workspace, ProjectSetup, &mut Window, &mut Context<Workspace>) + 'static,
    ) {
        if let Some(workspace) = self.workspace.clone() {
            let setup = self.setup.clone();
            window.defer(cx, move |window, cx| {
                workspace
                    .update(cx, |workspace, cx| open(workspace, setup, window, cx))
                    .ok();
            });
        }
    }
}

/// How many boxes the row `row`, of `kind`, shows: what it has chosen on
/// its page (see [`chosen`]).
pub fn box_count(kind: LevelKind, row: usize, setup: &ProjectSetup, cx: &App) -> usize {
    chosen(kind, row, setup, cx).len()
}

/// What the row `row`, of `kind`, has chosen on its page, in the page's
/// order: the data sources that are on, by name, the prompts it includes,
/// by heading, or the analysis it runs, by name.
fn chosen(kind: LevelKind, row: usize, setup: &ProjectSetup, cx: &App) -> Vec<Chosen> {
    match kind {
        LevelKind::DataSources => setup
            .data_sources
            .read(cx)
            .enabled_sources(row)
            .map(|source| Chosen {
                key: source.route.clone(),
                name: source.display_name(),
                analysis: None,
            })
            .collect(),
        LevelKind::AiClassifiers => setup
            .ai_classifiers
            .read(cx)
            .included_prompts(row)
            .map(|prompt| Chosen {
                key: prompt.id.clone(),
                name: prompt.title(),
                analysis: None,
            })
            .collect(),
        LevelKind::AiAnalysis => setup
            .analyses
            .read(cx)
            .analysis(row)
            .map(|analysis| Chosen {
                key: analysis.name().into(),
                name: analysis.name().into(),
                analysis: Some(analysis),
            })
            .into_iter()
            .collect(),
    }
}

/// Whether a level's description fits right of its add box on a row
/// `width` wide, laid out at `rem_size`, the two centred together: clear,
/// at either end, of the column of the row's controls, the "…" button
/// outermost.
pub fn description_fits(width: Pixels, rem_size: Pixels) -> bool {
    let controls = (ROW_CONTROLS_INSET + ROW_CONTROL_SIZE + ROW_CONTROL_GAP).to_pixels(rem_size);
    (NODE_WIDTH + DESCRIPTION_GAP + DESCRIPTION_WIDTH).to_pixels(rem_size) <= width - controls * 2.
}

/// How many of a level's `count` chosen boxes fit on its line, `width`
/// wide at `rem_size`, before the plus button, which always shows: at
/// least one.
pub fn boxes_shown(count: usize, width: Pixels, rem_size: Pixels) -> usize {
    let (plus, step) = (
        ADD_BUTTON_SIZE.to_pixels(rem_size),
        (NODE_WIDTH + CHOSEN_GAP).to_pixels(rem_size),
    );
    let fit = ((width - plus) / step).floor();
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
    /// How wide it is on a row `width` wide, laid out at `rem_size`. The
    /// chosen boxes' line is a box's gap in from either end of the row.
    pub fn width(self, width: Pixels, rem_size: Pixels) -> Pixels {
        let content = match self {
            Self::Chosen(count) => {
                let line = width - NODE_GAP.to_pixels(rem_size) * 2.;
                let shown = boxes_shown(count, line, rem_size);
                (NODE_WIDTH + CHOSEN_GAP) * shown as f32 + ADD_BUTTON_SIZE
            }
            Self::Add if description_fits(width, rem_size) => {
                NODE_WIDTH + DESCRIPTION_GAP + DESCRIPTION_WIDTH
            }
            Self::Add => NODE_WIDTH,
            Self::Choice => (NODE_WIDTH + CHOSEN_GAP) * 2. + ADD_BUTTON_SIZE,
        };
        content.to_pixels(rem_size)
    }
}

/// How wide a row's name may be on a row `width` wide holding `content`,
/// laid out at `rem_size`: from as far in as the "…" button to
/// [`ROW_NAME_GAP`] short of the content. None where that is under
/// [`ROW_NAME_MIN_WIDTH`].
pub fn row_name_width(content: RowContent, width: Pixels, rem_size: Pixels) -> Option<Pixels> {
    let room = (width - content.width(width, rem_size)) / 2.
        - (ROW_CONTROLS_INSET + ROW_NAME_GAP).to_pixels(rem_size);
    (room >= ROW_NAME_MIN_WIDTH.to_pixels(rem_size)).then_some(room)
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
    let label_gap = ROW_INFO_LABEL_GAP.to_pixels(window.rem_size());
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
                        let fits =
                            text_width(label, window) + label_gap + text_width(&value, window)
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

/// How wide `text` is in the row info's font, at the rem size it is drawn
/// at.
fn text_width(text: &str, window: &mut Window) -> Pixels {
    let font_size = theme::TEXT_UI_SM_SIZE.to_pixels(window.rem_size());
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
            font_size,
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
/// [`RECORDS_PER_SOURCE`], an AI Classifier row forwards one in each
/// [`CLASSIFIER_RATIO`] it receives, and an AI analysis row all of them. A row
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
                Some(LevelKind::AiClassifiers) => received / CLASSIFIER_RATIO,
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

/// A square button on a box, called `label`: a muted icon in an outline
/// that lights up on hover and focus.
fn node_button(
    id: ElementId,
    icon: &'static [u8],
    label: SharedString,
    colors: theme::ThemeColors,
) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .focusable()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(NODE_BUTTON_SIZE)
        .rounded(NODE_BUTTON_RADIUS)
        .border(NODE_BORDER)
        .border_color(colors.node_border)
        .bg(colors.node_background)
        .text_color(colors.text_muted)
        .cursor_pointer()
        .hover(|style| {
            style
                .bg(colors.node_hover_background)
                .border_color(colors.node_hover_border)
                .text_color(colors.text)
        })
        .active(|style| style.bg(colors.ghost_element_active))
        .focus_visible(|style| {
            style
                .border_color(colors.border_focused)
                .text_color(colors.text)
        })
        .child(Icon::default().data(icon).size(NODE_BUTTON_ICON_SIZE))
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

/// A row's or an AI analysis box's "…" button, which shows pressed while
/// its menu is open.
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

/// How a row's controls name it: "AI Classifiers row", or "new row".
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
        let picked = self.picked.clone();
        Some(cx.new(|cx| {
            let mut page = Self::on_setup(setup, false, cx);
            page.picked = picked;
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
        let shown = self.shown(cx);
        let rows = shown.rows.clone();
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
        // The rows of the tabs shown, and the sets they are in.
        let view = GroupView::new(&shown);
        let levels: Vec<_> = (0..rows.len())
            .map(|ix| self.render_level(ix, &rows, counts[ix], &anchors, view.as_ref(), cx))
            .collect();
        // The groups' borders, painted over the rows' bands and under the
        // arrows, from where the rows shown were laid out.
        let inserted: Vec<bool> = rows.iter().map(|level| level.kind.is_none()).collect();
        let group_borders = self.group_borders.clone();
        // The bands of the inserted rows that are new, as strongly as they
        // show, and half that for a row being dragged, which is dimmed.
        let new_bands: Vec<(usize, usize, f32)> = (0..rows.len())
            .filter(|&ix| rows[ix].kind.is_none())
            .filter_map(|ix| {
                let level = &rows[ix];
                let band = self.new_row_opacity(level.id, cx);
                let dimmed = self.editing_rows && self.is_dragged(level);
                let band = if dimmed {
                    band * DRAGGED_ROW_OPACITY
                } else {
                    band
                };
                (band > 0.).then_some((ix, level.id, band))
            })
            .collect();
        let new_row_bands = self.new_row_bands.clone();
        let drawn = self.edges.clone();
        let show_edges = !self.editing_rows;
        // While the tree runs, the arrows' dashes flow, drawn again each
        // frame, or stay still with reduced motion asked for.
        let flow = self.setup.run.read(cx).running_since().map(|since| {
            if reduce_motion {
                return px(0.);
            }
            window.request_animation_frame();
            let rem_size = window.rem_size();
            let speed = f32::from(EDGE_FLOW_SPEED.to_pixels(rem_size));
            let flowed = now.saturating_duration_since(since).as_secs_f32() * speed;
            px(flowed % (f32::from(EDGE_DASH.to_pixels(rem_size)) * 2.))
        });
        self.edge_flow.set(flow.filter(|_| show_edges));
        // The highlighted row's band, painted under the border and the
        // arrows, from where the rows shown were laid out, by their places
        // among them.
        let row_bounds: Rc<RefCell<Vec<Bounds<Pixels>>>> = Rc::default();
        let highlighted = self
            .highlighted_row()
            .and_then(|id| rows.iter().position(|level| level.id == id))
            .map(|ix| (ix, rows[ix].kind.is_none()));
        let (highlight, highlight_color) = (self.highlight.clone(), colors.inserted_row_background);
        let scroll = self.scroll.clone();
        // The rows shown are a padding in from the innermost border, and
        // the tabs over the first come first.
        let (inset, tabs) = match &view {
            Some(view) => (view.inset, self.render_top_tabs(view, cx)),
            None => (Rems::ZERO, None),
        };
        let editing = self.editing_rows;
        let page_color = colors.editor_background;
        let skipped = usize::from(tabs.is_some());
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
                        // rows, over the group's border, and it over the
                        // rows' bands, which span the page. In the scrolling
                        // levels, so that the page's edge clips them as it
                        // does the boxes.
                        canvas(|_, _, _| {}, {
                            let row_bounds = row_bounds.clone();
                            move |page, _, window, _| {
                                let rem_size = window.rem_size();
                                let rows = row_bounds.borrow();
                                let across = |band: Bounds<Pixels>| {
                                    Bounds::from_corners(
                                        point(page.left(), band.top()),
                                        point(page.right(), band.bottom()),
                                    )
                                };
                                let bands: Vec<_> = new_bands
                                    .iter()
                                    .filter_map(|&(ix, id, opacity)| {
                                        let band = across(*rows.get(ix)?);
                                        window.paint_quad(fill(
                                            band,
                                            highlight_color.opacity(opacity),
                                        ));
                                        Some((id, band))
                                    })
                                    .collect();
                                *new_row_bands.borrow_mut() = bands;
                                let band = highlighted.and_then(|(ix, inserted)| {
                                    Some(across(row_band(*rows.get(ix)?, inserted, rem_size)))
                                });
                                if let Some(band) = band {
                                    window.paint_quad(fill(band, highlight_color));
                                }
                                *highlight.borrow_mut() = band;
                                let borders: Vec<_> = view
                                    .iter()
                                    .flat_map(|view| {
                                        view.sets.iter().filter_map(|set| {
                                            let border =
                                                view.border(set, page, &rows, &inserted, rem_size)?;
                                            Some((set.shown, border))
                                        })
                                    })
                                    .collect();
                                for &(id, bounds) in &borders {
                                    window.paint_quad(quad(
                                        bounds,
                                        GROUP_RADIUS.to_pixels(rem_size),
                                        transparent_black(),
                                        GROUP_BORDER.to_pixels(rem_size),
                                        theme::group_color(id),
                                        BorderStyle::Solid,
                                    ));
                                }
                                if editing {
                                    let notches = insert_button_notches(&rows, &borders, rem_size);
                                    for notch in notches {
                                        window.paint_quad(fill(notch, page_color));
                                    }
                                }
                                *group_borders.borrow_mut() = borders;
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
                        // far it scrolls. The tabs are as far under the
                        // strip of buttons as the buttons are under the
                        // page's top.
                        div()
                            .flex()
                            .flex_col()
                            .flex_none()
                            .w_full()
                            .pt(if tabs.is_some() {
                                TOP_BAR_HEIGHT + GROUP_PADDING
                            } else {
                                LEVELS_TOP
                            })
                            .pb(LEVELS_TOP)
                            .px(inset)
                            .on_children_prepainted(move |bounds, _, _| {
                                *row_bounds.borrow_mut() =
                                    bounds.into_iter().skip(skipped).collect()
                            })
                            .children(tabs)
                            .children(levels),
                    )
                    .child(self.render_run_bar(cx))
                    .child(self.render_top_right_buttons(cx)),
            )
            .into_any_element()
    }
}

/// Where the groups' `borders` stop short of the insert buttons in the gaps
/// between `rows`, which they would otherwise run under, at `rem_size`: the
/// stretches of their top and bottom edges that cross a button, and
/// [`GROUP_NOTCH`] to either side.
fn insert_button_notches(
    rows: &[Bounds<Pixels>],
    borders: &[(usize, Bounds<Pixels>)],
    rem_size: Pixels,
) -> Vec<Bounds<Pixels>> {
    let (inset, notch, control, border_width) = (
        ROW_HANDLES_INSET.to_pixels(rem_size),
        GROUP_NOTCH.to_pixels(rem_size),
        ROW_CONTROL_SIZE.to_pixels(rem_size),
        GROUP_BORDER.to_pixels(rem_size),
    );
    let mut notches = Vec::new();
    for pair in rows.windows(2) {
        let middle = (pair[0].bottom() + pair[1].top()) / 2.;
        let right = pair[1].right() - inset + notch;
        let left = right - control - notch * 2.;
        let (top, bottom) = (middle - control / 2., middle + control / 2.);
        for (_, border) in borders {
            for edge in [border.top(), border.bottom() - border_width] {
                if edge + border_width > top && edge < bottom {
                    notches.push(Bounds::from_corners(
                        point(left, edge - px(0.5)),
                        point(right, edge + border_width + px(0.5)),
                    ));
                }
            }
        }
    }
    notches
}

/// How far a row's band reaches above and below its boxes outside the row:
/// an inserted row has it inside.
fn row_band_margin(level: &Level) -> Rems {
    if level.kind.is_none() {
        Rems::ZERO
    } else {
        INSERTED_ROW_MARGIN
    }
}

/// The band behind a row laid out in `row` at `rem_size`, from top to
/// bottom: an inserted row's, with [`INSERTED_ROW_MARGIN`] above and below
/// its boxes. An inserted row has that margin inside it. It is drawn across
/// the page.
fn row_band(row: Bounds<Pixels>, inserted: bool, rem_size: Pixels) -> Bounds<Pixels> {
    if inserted {
        return row;
    }
    let margin = INSERTED_ROW_MARGIN.to_pixels(rem_size);
    Bounds::from_corners(
        point(row.left(), row.top() - margin),
        point(row.right(), row.bottom() + margin),
    )
}

/// React Flow's dots background: a dot every [`GRID_GAP`] across and down,
/// half a gap in from the top-left corner of the page scrolled by `offset`,
/// on whole pixels, at the rem size the page is drawn at.
fn paint_dot_grid(bounds: Bounds<Pixels>, offset: Point<Pixels>, color: Hsla, window: &mut Window) {
    let rem_size = window.rem_size();
    let (dot_size, grid_gap) = (DOT_SIZE.to_pixels(rem_size), GRID_GAP.to_pixels(rem_size));
    let radius = dot_size / 2.;
    let gap = f32::from(grid_gap);
    let start = |edge: Pixels, offset: Pixels| {
        (edge + px((gap / 2. + f32::from(offset)).rem_euclid(gap))).round()
    };
    let mut y = start(bounds.top(), offset.y);
    while y < bounds.bottom() {
        let mut x = start(bounds.left(), offset.x);
        while x < bounds.right() {
            let center = point(x.round(), y.round());
            let dot = Bounds::new(
                point(center.x - radius, center.y - radius),
                size(dot_size, dot_size),
            );
            window.paint_quad(fill(dot, color).corner_radii(radius));
            x += grid_gap;
        }
        y += grid_gap;
    }
}

/// An arrow as React Flow's default edge between a bottom and a top handle:
/// a cubic Bézier that leaves the source straight down and comes into the
/// classifier straight down, its control points half the drop away, then a
/// filled arrowhead. The line stops at the head's base, so it doesn't show
/// past the head's sides near the tip. While the tree runs, the line is
/// dashed, its dashes shifted `flow` along it; the head stays whole. Its
/// line, head and dashes are as big as the rem size the page is drawn at
/// makes them.
fn paint_edge(edge: &Edge, color: Hsla, flow: Option<Pixels>, window: &mut Window) {
    let rem_size = window.rem_size();
    let tip = edge.to;
    let base = point(tip.x, tip.y - ARROW_LENGTH.to_pixels(rem_size));
    let offset = control_offset(base.y - edge.from.y, rem_size);
    let controls = [
        edge.from,
        point(edge.from.x, edge.from.y + offset),
        point(base.x, base.y - offset),
        base,
    ];
    let mut line = PathBuilder::stroke(EDGE_WIDTH.to_pixels(rem_size));
    if let Some(flow) = flow {
        // The curve is no longer than its control polygon.
        let length = controls
            .windows(2)
            .map(|pair| {
                let d = pair[1] - pair[0];
                px((f32::from(d.x).powi(2) + f32::from(d.y).powi(2)).sqrt())
            })
            .fold(px(0.), |sum, side| sum + side);
        let dash = EDGE_DASH.to_pixels(rem_size);
        line = line.dash_array(&flowing_dashes(flow, length, dash));
    }
    line.move_to(edge.from);
    line.cubic_bezier_to(base, controls[1], controls[2]);
    if let Ok(path) = line.build() {
        window.paint_path(path, color);
    }
    let half_width = ARROW_WIDTH.to_pixels(rem_size) / 2.;
    let mut head = PathBuilder::fill();
    head.add_polygon(
        &[
            point(tip.x - half_width, base.y),
            tip,
            point(tip.x + half_width, base.y),
        ],
        true,
    );
    if let Ok(path) = head.build() {
        window.paint_path(path, color);
    }
}

/// The dashes and gaps along an arrow `length` long, alternately, each
/// `dash` long ([`EDGE_DASH`] at the page's rem size) and shifted `flow`
/// along it, within a dash and a gap, as a stroke's dash offset would:
/// starting with what is left of the gap or the dash the shift leaves at the
/// arrow's start.
pub fn flowing_dashes(flow: Pixels, length: Pixels, dash: Pixels) -> Vec<Pixels> {
    let mut dashes = if flow > dash {
        vec![flow - dash, dash]
    } else if flow > px(0.) {
        vec![px(0.), flow]
    } else {
        Vec::new()
    };
    let mut covered = dashes.iter().fold(px(0.), |sum, &d| sum + d);
    while covered < length {
        dashes.extend([dash, dash]);
        covered += dash * 2.;
    }
    dashes
}

/// How far a Bézier's control points sit from its ends, as React Flow's
/// `calculateControlOffset` with its default curvature of 0.25: half the
/// drop, or a loop out and back when the end is above the start, as wide
/// as `rem_size` makes React Flow's 25px.
fn control_offset(drop: Pixels, rem_size: Pixels) -> Pixels {
    if drop >= px(0.) {
        drop / 2.
    } else {
        let scale = rem_size / theme::UI_FONT_SIZE;
        px(0.25 * 25. * scale * (-f32::from(drop) / scale).sqrt())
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
/// data sources to switch on, the AI Classifier page the prompts the row
/// includes and new ones to write, and the AI analysis page the analyses,
/// of which the row runs one at a time.
pub struct LevelPage {
    kind: LevelKind,
    /// The id of the row whose add box opened it.
    row: usize,
    setup: ProjectSetup,
    focus_handle: FocusHandle,
    _observe: [Subscription; 3],
}

impl LevelPage {
    pub fn new(
        kind: LevelKind,
        row: usize,
        setup: ProjectSetup,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        if kind == LevelKind::AiClassifiers {
            setup
                .ai_classifiers
                .update(cx, |classifiers, cx| classifiers.ensure_draft(window, cx));
        }
        Self {
            kind,
            row,
            _observe: [
                cx.observe(&setup.data_sources, |_, _, cx| cx.notify()),
                cx.observe(&setup.ai_classifiers, |_, _, cx| cx.notify()),
                cx.observe(&setup.analyses, |_, _, cx| cx.notify()),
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
                self.row,
                window,
                cx,
            )),
            LevelKind::AiClassifiers => page.child(ai_classifiers::render_page(
                &self.setup.ai_classifiers,
                self.row,
                cx,
            )),
            LevelKind::AiAnalysis => {
                page.child(analyses::render_page(&self.setup.analyses, self.row, cx))
            }
        }
    }
}
