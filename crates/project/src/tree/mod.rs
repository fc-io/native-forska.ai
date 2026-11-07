//! The 🔬 tab: a permanent first tab whose page holds a node graph in the
//! manner of React Flow, on its dot-grid background in One Dark's colours.
//!
//! The graph is a stack of levels, rows of boxes from the top down: the
//! data sources, then AI Classifiers, then Analysis or transformation. A level with no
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
//! its own; and on an Analysis or transformation level the one analysis the row runs,
//! picked on its Analysis or transformation page (see [`crate::analyses`]). Each has a
//! button that takes it out again. A prompt's box opens the prompt's page,
//! "AI Classifier: <heading>"; an analysis's box holds three square
//! buttons, an eye that shows the analysis's page, such as "Filter
//! analysis", a cog wheel that opens the row's Analysis or transformation page, and a "…"
//! button with a menu of the same and "Remove Analysis"; but the boxes of
//! Count records and Deduplicate show counts of the records the row
//! receives in their place, and open their settings pages. The levels are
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
//! AI Classifier and Analysis or transformation rows and reorder them. Left of it, a `{}`
//! button shows the layout, the rows and their boxes, as TOML in the rows'
//! place, under the strip of buttons, where editing the TOML edits them
//! (see [`crate::layout`]); pressed again, or the button that edits the
//! rows pressed, it shows the rows again. Each page shows the TOML or the
//! rows on its own, and a split's clone shows what the page did. While row
//! editing is on, the arrows, the plus buttons and the
//! descriptions are hidden, leaving the boxes where they were, and a column
//! of controls runs down the page's right side: between each two rows and
//! under the last a button that inserts one there, and on each row but the
//! data sources', which stays first, a handle to drag it by.
//!
//! An inserted row holds two add boxes, one for an AI Classifier and one for an
//! Analysis or transformation. A click on one makes the row that type and shows its Row
//! Settings page, with the type picked. While it is new it is a
//! band of darker background across the page: above and below its boxes it
//! has as much band as there is page between it and the rows next to it,
//! half the gap between two rows. The band marks what is new only: it shows
//! while the rows are being edited, and fades away, easing in and out, once
//! editing is turned off, not to show again; a row inserted from a "…" menu
//! fades at once. The insert buttons in the gaps above and below it, half a
//! gap high, centred between its boxes and those next to them, stand on
//! its band's edges. Right of the handles, in a column of its own so that the handles
//! and insert buttons line up, every row but the data sources' has a button
//! that removes it, inserted or one the tree starts with, unless it is the
//! only row under the data sources'.
//!
//! Dragged by its handle, a row goes next to each row whose middle the
//! pointer passes, as it goes, past the last row too, but never above the
//! first, and into and out of branches across their edges (see
//! [`TreeItem::drag_row`]). The rows belong to the project: a split's clone of the page shows
//! the same ones. When they don't fit, the page scrolls, its dots and the
//! buttons in its top corners with it.
//!
//! Once a data source is on and the row under the data sources' has boxes,
//! AI Classifiers or Analysis or transformation that the arrows connect to the sources, a play
//! button in the page's top left corner, the size of the one that edits the
//! rows, runs the tree, and while it runs, a pause button in its place
//! pauses it. The run is the project's too, and of the layout it started
//! on: any change to the layout, made here, on a level's or a row's page or
//! in the TOML, pauses it, and only the play button starts it again. It
//! stops when nothing is left to run, as it does while the TOML shown holds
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
//! and, but on the data sources' row, makes it an AI Classifier or Analysis or transformation
//! row. Last, on every row but the data sources', "Remove Row" removes it,
//! unless it is the only row under the data sources'. While the pointer is
//! over the button or its menu is open, the row has the band of a new row,
//! under the arrows.
//!
//! Every row has a name, which its Row Settings page changes: at first its
//! number in the order the rows were made, the first inserted row being 4,
//! then a vitamin and a university picked at random (see [`crate::rows::names`]).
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
//! The rows can fork into branches, tabbed alternatives, each tab holding
//! rows of its own, which never merge again: nothing follows a set of
//! branches (see [`crate::branches`]). A row's "…" menu's "Branch From Here"
//! puts the row and the rows after it in its sequence into a set of two
//! tabs, the first holding them and the second a copy, or where they are
//! all their sequence holds, gives its branch another tab, a copy of
//! itself; on the last row of several, the row goes alone. A row alone in
//! its tab takes the tab's set with it, every tab of it, and on out while
//! that set is all its own tab holds; on the first row, that wraps the
//! whole tree. Where it gives a set of two or more tabs another, as on a
//! row that starts its tab, the item says "Add Branch". A copy takes what
//! was set on its rows: their kinds, their data sources and their prompts.
//! The page then shows the copy, and in it the tabs it showed in the
//! original. With two or more branches, the menu's "Branch Settings" shows
//! the Branch Settings page of the branch whose tab the row is on (see
//! [`crate::branches`]). On a row that starts a tab, the menu's first item,
//! "Add Row Above Outside the Branch", adds a row above the tab's set, in
//! the sequence that holds it; no item adds one under a set.
//!
//! The page shows one tab of each set at a time, its first until another is
//! picked, then the one picked last, and its rows are those of the tabs
//! shown, from the top; the arrows run between them, across the sets'
//! edges, and each row's counts of records follow them. Which tabs show is
//! the page's own, as whether it shows the TOML is, and a split's clone
//! starts with them. Each set has a
//! rounded border around the rows of its tab shown, in that branch's colour
//! (see [`theme::branch_color`]), inset from the page's sides, and further
//! for each set that holds it, so that it stretches with the page. Its tabs
//! stand along its top edge, from a little in from its left end: the one
//! shown in its colour, joining the border, and the others tinted with
//! theirs; a click on one shows its rows. While the pointer is over a tab,
//! a close button shows after its name, in room the tab keeps for it, as on
//! a pane's tabs; a click on it removes the branch, as its Branch Settings
//! page's "Remove Branch" does, without showing it first. A page that showed
//! a branch removed shows the tab of its set it showed last, or else the one
//! left of it, or right, as a pane picks the tab to activate when its active
//! tab closes. The tabs of sets that start on the same row go side by side,
//! each a step down on its own border. Room is made between the rows for
//! the edges and tabs, and the rows are a padding in from the innermost
//! border, the same for every row so that their controls line up. While
//! editing rows, the edges in a gap move apart, under the first row, to
//! make room for an insert button on each side of every edge (see
//! [`EDIT_BRANCH_PADDING`]): the first adds a row under the row above, in
//! its sequence, and the others inside each set that starts on the row
//! below, from the outermost in, the last above that row, in its sequence.
//! Sets end on the last row only, and under it one button adds a row under
//! it, in its sequence, as no row goes under a set. A row dragged goes a
//! step at a time: past another row's middle, next to it, in its sequence;
//! past the top edge of a set under it, into its tab shown, first; and up
//! past its own branch's top edge, out of it, above its set. It never goes
//! below a set, and never leaves a tab empty: a row alone in its tab stays.
//! A row's bands, the new row's and the highlighted
//! row's, span the page, under the borders. With the default branch alone,
//! none of this shows, and the page is as it was.
//!
//! The page is sized in rems, its lengths given below in pixels at the
//! 16px rem. What it measures and paints itself, the dots, the arrows, the
//! borders and the widths a row's content needs, is worked out at the rem
//! size it is drawn at, so that all of it grows and shrinks together.

mod boxes;
mod layout;
mod level_page;
mod levels;
mod parts;
mod render;
mod rows;
mod state;
mod top_bar;

use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, HashMap},
    ops::Range,
    rc::Rc,
    time::{Duration, Instant},
};

use editor::Buffer;
use gpui_kit::base::Selectable;
use gpui_kit::component::{
    Icon,
    menu::{DropdownMenu, PopupMenu},
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use ui::{
    icons, theme,
    zoom::{self, WithRemSize},
};
use workspace::{Item, TabBarButton, TabIndicator, Workspace, menu_entry};

use crate::{
    ai_classifiers::{self, PromptLibrary, PromptPage, Prompts},
    analyses::{
        self, Analyses, Analysis, REMOVE_ANALYSIS_LABEL, open_analysis_page, open_analysis_settings,
    },
    branches::{
        BRANCH_SETTINGS_TITLE, BranchSet, Next, Shown, ShownSet, Tree, open_branch_settings,
    },
    data_sources::{self, DataSources, DataSourcesPageEvent},
    file::ProjectState,
    human_classifiers::{
        self, HumanClassifiers, HumanKind, HumanView, REMOVE_HUMAN_LABEL, open_human_page,
        open_human_settings,
    },
    layout::{TomlView, TreeLayout},
    level::{BranchRemoved, Level, LevelKind, Levels},
    records::{RecordCounts, format_count, record_counts},
    rows::{ROW_SETTINGS_TITLE, open_row_settings},
    setup::{Chosen, ProjectSetup, Revision, Run, chosen, received_articles, record_rows},
};

use layout::{
    Anchors, BranchView, InsertSlot, gap_above, insert_slots, paint_dot_grid, paint_edges,
    row_band, row_band_margin,
};
pub use layout::{Edge, Junction, Route, flowing_dashes};
pub use level_page::{LevelPage, open_level_page};
pub use levels::DraggedRow;
use levels::RowRef;
use parts::{
    RowActionsButton, add_box, add_style, control_background, node_box, node_button,
    render_row_info, row_control, row_control_slot, row_name,
};
pub use parts::{RowContent, boxes_shown, description_fits, row_name_width};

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
pub const LEVEL_GAP: Rems = rems(4.);
/// Between the boxes of a level.
pub const NODE_GAP: Rems = rems(1.5);
/// A box's size, about a React Flow node's.
pub const NODE_WIDTH: Rems = rems(10.5);
pub const NODE_HEIGHT: Rems = rems(6.75);
const NODE_RADIUS: Rems = rems(0.5);
const NODE_BORDER: Pixels = px(1.);
/// An Analysis or transformation box's square buttons, side by side under its name.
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
/// How far down the arrows between two rows run together, from the
/// corners where they turn down into it to those where they turn out of it.
pub const JUNCTION_LENGTH: Rems = rems(1.75);
/// How wide an arrow's corners are under and over the boxes, where it
/// turns across and back down, and the wider ones where it turns into the
/// junction and out of it.
pub const EDGE_CORNER: Rems = rems(0.375);
pub const JUNCTION_CORNER: Rems = rems(0.5);
/// How far arrows that fan out from one box, or gather into one, run
/// together straight down from it, or into its arrowhead.
pub const FAN_STEM: Rems = rems(0.5);
/// How far a curved arrow runs straight down out of its box before it
/// bends, where it doesn't share a [`FAN_STEM`] there.
pub const CURVE_LEAD: Rems = rems(0.375);
/// How far down the drop a curve's control point sits where it bends into
/// a stem or out of one, as a share of the drop: further than React Flow's
/// half, so that it bends round into the stem rather than sliding in.
pub const STEM_BEND: f32 = 0.7;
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
/// Between the button that shows the layout as TOML and the one that edits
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
/// The item of a row's "…" menu that branches from it, the row and the
/// rows under it, and what it says where that gives a set of two or more
/// tabs another.
pub const BRANCH_FROM_HERE_LABEL: &str = "Branch From Here";
pub const ADD_BRANCH_LABEL: &str = "Add Branch";
/// The item of the "…" menu of a row that starts its branch that adds a row
/// above the branch, outside it.
pub const ADD_ROW_ABOVE_OUTSIDE_LABEL: &str = "Add Row Above Outside the Branch";
/// With two or more branches, how far in from the page's sides the border of
/// the branch shown is, and how much further in each branch's inside it is
/// than that of the branch that holds it.
pub const BRANCH_INSET: Rems = rems(0.75);
pub const BRANCH_NEST_INSET: Rems = rems(0.75);
/// Between a border and the bands of the rows in it, and between the
/// borders of branches that start or end on the same row.
pub const BRANCH_PADDING: Rems = rems(0.5);
/// A border, a little heavier than a box's.
pub const BRANCH_BORDER: Rems = rems(0.09375);
const BRANCH_RADIUS: Rems = rems(0.625);
/// While editing rows, under the first row, the padding in
/// [`BRANCH_PADDING`]'s place: with a tab's height, as much as an insert
/// button and a quarter rem either side, so that one fits between every two
/// edges in a gap, and one between an edge and the boxes of a row.
pub const EDIT_BRANCH_PADDING: Rems = rems(1.25);
/// A branch's tab, on its border's top edge: how far it stands above the
/// edge, which a branch's own tab covers too, how far in from the border's
/// left end the first is, and how far apart tabs side by side are. The
/// tabs of branches that start on the same row go side by side, each a tab's
/// height and a padding under the one before.
pub const BRANCH_TAB_HEIGHT: Rems = rems(1.25);
pub const BRANCH_TAB_INSET: Rems = rems(0.75);
pub const BRANCH_TAB_GAP: Rems = rems(0.25);
const BRANCH_TAB_RADIUS: Rems = rems(0.375);
/// The longest a tab's name runs before it is cut short with an ellipsis,
/// and the narrowest a tab gets when there are more than fit.
const BRANCH_TAB_MAX_WIDTH: Rems = rems(15.);
const BRANCH_TAB_MIN_WIDTH: Rems = rems(2.5);
/// How strongly a tab that isn't picked is tinted with its branch's colour,
/// and under the pointer.
const BRANCH_TAB_TINT: f32 = 0.18;
const BRANCH_TAB_HOVER_TINT: f32 = 0.3;
/// A tab's close button, which removes its branch, shown while the pointer is
/// over the tab: Zed's, a pane tab's, scaled to the tab's text, its icon the
/// text's size in a square two pixels wider each side. It sits in a slot
/// after the name, a gap from it, that it overflows by those two pixels as
/// Zed's does its slot, and the tab keeps the slot, so its name stays put.
pub const BRANCH_TAB_CLOSE_SIZE: Rems = rems(1.);
const BRANCH_TAB_CLOSE_SLOT: Rems = rems(0.75);
/// How strongly the close button under the pointer, and pressed, shows the
/// tab's text colour, as Zed's ghost button shows a lighter grey.
const BRANCH_TAB_CLOSE_HOVER: f32 = 0.15;
const BRANCH_TAB_CLOSE_ACTIVE: f32 = 0.25;
/// The group whose hover shows a tab's close button.
const BRANCH_TAB_HOVER_GROUP: &str = "tree-branch-tab";
/// What screen readers call the tabs, and the tab of a branch whose name is
/// empty.
pub const BRANCH_TABS_LABEL: &str = "Branches";
const UNNAMED_BRANCH_LABEL: &str = "Unnamed branch";
/// How strongly a row being dragged by its handle shows, band and all.
const DRAGGED_ROW_OPACITY: f32 = 0.5;
/// How long a new row's band takes to fade away, easing in and out.
pub const NEW_ROW_FADE: Duration = Duration::from_millis(1200);

impl LevelKind {
    fn add_event(self) -> TreeEvent {
        match self {
            Self::DataSources => TreeEvent::AddDataSource,
            Self::AiClassifiers => TreeEvent::AddAiClassifier,
            Self::HumanClassifiers => TreeEvent::AddHumanClassification,
            Self::AiAnalysis => TreeEvent::AddAiAnalysis,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreeEvent {
    /// A level's add box or plus button was clicked, or pressed with enter
    /// or space.
    AddDataSource,
    AddAiClassifier,
    AddHumanClassification,
    AddAiAnalysis,
}

/// The tree page. It is a permanent item: always the first tab of its pane.
/// A split clones it into a pinned tab that is not permanent, so the new
/// pane closes once its tabs do. In the app's windows its project is kept
/// in the journal as it changes, and in a project window in its file too
/// (see [`crate::file`]).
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
    /// While the `{}` button is pressed, the layout as TOML, shown in the
    /// rows' place: the page's own state too, which a split's clone keeps.
    toml: Option<Entity<TomlView>>,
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
    /// Where the last frame laid out the rows shown, from the top, which a
    /// row being dragged passes.
    row_bounds: Rc<RefCell<Vec<Bounds<Pixels>>>>,
    /// The ids of the branches whose tabs were picked on this page, the last
    /// picked last: each set shows the one of its tabs picked last, or else
    /// its first. The page's own state, which a split's clone keeps.
    picked: Vec<usize>,
    /// The borders the last frame drew, the branch shown's first, by branch
    /// id.
    branch_borders: DrawnById,
    /// The bands the last frame drew behind the rows it marked new, by row
    /// id.
    new_row_bands: DrawnById,
    /// The rows inserted on this page that its band still marks new, by
    /// id.
    new_rows: HashMap<usize, NewRow>,
    /// In the app's windows, where the project is kept, which a split's
    /// clone shares.
    state: Option<Entity<ProjectState>>,
    _observe_state: Option<Subscription>,
    _observe_setup: [Subscription; 9],
}

/// Where a frame drew the branches' borders or the rows' bands, by the id of
/// the branch or row.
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
