//! Where the arrows and branch borders go, and painting them, the row bands and the dot grid.

use super::*;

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
    /// How it runs between the two rows.
    pub route: Route,
}

/// How an arrow runs from one row to the next.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Route {
    /// Where one of the rows has one box: straight down from the upper box
    /// to `start`, a curve from there to `end`, and straight down again to
    /// the arrowhead. Arrows that fan out from one box run together down
    /// its stem to `start`, [`FAN_STEM`] long, and arrows that gather into
    /// one box down its stem from `end`; otherwise `start` is
    /// [`CURVE_LEAD`] under the upper box and `end` at the arrowhead. The
    /// curve bends round out of a stem it `fans` from and into one it
    /// `gathers` into, as [`STEM_BEND`] makes it.
    Curve {
        start: Point<Pixels>,
        end: Point<Pixels>,
        fans: bool,
        gathers: bool,
    },
    /// Between rows of more than one box each: through where it runs down
    /// together with the others.
    Junction(Junction),
}

/// Where the arrows between two rows run together, routed as React Flow's
/// smooth step edges are: each turns from its upper box along the `top` to
/// `x`, runs down it with the others to the `bottom`, and turns along the
/// bottom to its lower box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Junction {
    pub x: Pixels,
    pub top: Pixels,
    pub bottom: Pixels,
}

/// Where the chosen boxes of each row that has them ended up this frame,
/// by the row's place, for the arrows between them.
#[derive(Default)]
pub(super) struct Anchors {
    pub(super) rows: BTreeMap<usize, Vec<Bounds<Pixels>>>,
}

impl Anchors {
    /// An arrow from every box of a row to every box of the row under it,
    /// where both have boxes: by row, then by upper box, then by lower box.
    /// They run together clear of the `lines` across the page, the
    /// branches' top and bottom edges and their tabs' tops, at `rem_size`.
    pub(super) fn edges(&self, lines: &[Pixels], rem_size: Pixels) -> Vec<Edge> {
        self.rows
            .iter()
            .filter_map(|(&row, upper)| Some((row, upper, self.rows.get(&(row + 1))?)))
            .flat_map(|(row, upper, lower)| {
                let junction = (upper.len() > 1 && lower.len() > 1)
                    .then(|| junction(upper, lower, lines, rem_size));
                let (stem, lead) = (FAN_STEM.to_pixels(rem_size), CURVE_LEAD.to_pixels(rem_size));
                let (fans, gathers) = (
                    upper.len() == 1 && lower.len() > 1,
                    lower.len() == 1 && upper.len() > 1,
                );
                let (out, into) = match (fans, gathers) {
                    (true, _) => (stem.max(lead), px(0.)),
                    (_, true) => (lead, stem),
                    _ => (lead, px(0.)),
                };
                let arrow = ARROW_LENGTH.to_pixels(rem_size);
                upper.iter().enumerate().flat_map(move |(from_box, from)| {
                    lower.iter().enumerate().map(move |(to_box, to)| {
                        let (from, to) = (
                            point(from.center().x, from.bottom()),
                            point(to.center().x, to.top()),
                        );
                        let route = match junction {
                            Some(junction) => Route::Junction(junction),
                            None => Route::Curve {
                                start: point(from.x, from.y + out),
                                end: point(to.x, to.y - arrow - into),
                                fans,
                                gathers,
                            },
                        };
                        Edge {
                            row,
                            from_box,
                            to_box,
                            from,
                            to,
                            route,
                        }
                    })
                })
            })
            .collect()
    }
}

/// Where the arrows from the `upper` boxes to the `lower` ones run together:
/// across, halfway from the middle of the upper boxes to that of the lower
/// ones; down, [`JUNCTION_LENGTH`] about the middle of the longest
/// stretch from the lowest upper box's bottom to the highest arrowhead's base
/// that none of the `lines` across the page cross, the lowest of those as
/// long, and shorter where that leaves no room for a box's corner at
/// either end, at `rem_size`.
fn junction(
    upper: &[Bounds<Pixels>],
    lower: &[Bounds<Pixels>],
    lines: &[Pixels],
    rem_size: Pixels,
) -> Junction {
    let middle = |boxes: &[Bounds<Pixels>]| {
        let left = boxes.iter().map(|b| b.center().x).min().unwrap_or_default();
        let right = boxes.iter().map(|b| b.center().x).max().unwrap_or_default();
        (left + right) / 2.
    };
    let x = (middle(upper) + middle(lower)) / 2.;
    let bottom = upper.iter().map(|b| b.bottom()).max().unwrap_or_default();
    let base =
        lower.iter().map(|b| b.top()).min().unwrap_or_default() - ARROW_LENGTH.to_pixels(rem_size);
    let mut stops = vec![bottom, base];
    stops.extend(lines.iter().filter(|&&y| bottom < y && y < base));
    stops.sort();
    let (above, below) = stops
        .windows(2)
        .map(|pair| (pair[0], pair[1]))
        .max_by_key(|&(above, below)| below - above)
        .unwrap_or((bottom, base));
    let half = (JUNCTION_LENGTH.to_pixels(rem_size) / 2.)
        .min((below - above) / 2. - EDGE_CORNER.to_pixels(rem_size))
        .max(JUNCTION_CORNER.to_pixels(rem_size));
    let middle = (above + below) / 2.;
    Junction {
        x,
        top: middle - half,
        bottom: middle + half,
    }
}

/// While there are sets of tabs, what the page shows of them: a border
/// around the rows of each set's tab shown, with the set's tabs on its top
/// edge.
pub(super) struct BranchView {
    /// The sets of two or more tabs, from the outside in and the top down.
    pub(super) sets: Vec<ShownSet>,
    /// How many rows are shown.
    rows: usize,
    /// How far in from the page's sides the rows are: a padding in from the
    /// innermost border.
    pub(super) inset: Rems,
    /// Under the first row, the padding between an edge and the bands of
    /// the rows next to it, and between edges: [`BRANCH_PADDING`], or while
    /// editing rows [`EDIT_BRANCH_PADDING`].
    pub(super) padding: Rems,
    /// How much further apart, past the padding, the bottom edges of sets
    /// that end on the same row are: none, or while editing rows a tab's
    /// height, as the top edges of sets that start together are.
    closing_step: Rems,
}

impl BranchView {
    /// What the page shows of the sets of `shown`, while `editing` rows or
    /// not: none without one.
    pub(super) fn new(shown: &Shown<Level>, editing: bool) -> Option<Self> {
        let depth = shown.sets.iter().map(|set| set.depth).max()?;
        let (padding, closing_step) = if editing {
            (EDIT_BRANCH_PADDING, BRANCH_TAB_HEIGHT)
        } else {
            (BRANCH_PADDING, Rems::ZERO)
        };
        Some(Self {
            sets: shown.sets.clone(),
            rows: shown.rows.len(),
            inset: BRANCH_INSET + BRANCH_NEST_INSET * depth as f32 + BRANCH_PADDING,
            padding,
            closing_step,
        })
    }

    /// The sets that start on the row at `ix`, from the outermost in.
    pub(super) fn starting(&self, ix: usize) -> impl Iterator<Item = &ShownSet> {
        self.sets.iter().filter(move |set| set.rows.start == ix)
    }

    /// The sets that end on the row above the one at `ix`, or with `ix` past
    /// the last row on the last, from the innermost out.
    fn ending(&self, ix: usize) -> Vec<&ShownSet> {
        let mut ending: Vec<_> = self.sets.iter().filter(|set| set.rows.end == ix).collect();
        ending.sort_by_key(|set| std::cmp::Reverse(set.depth));
        ending
    }

    /// The room made above the row at `ix`, under the first row, past what
    /// rows have between them: for the bottom edges of the sets that end on
    /// the row above, then the tabs and top edges of those that start on
    /// this one, with a padding between each two.
    fn room_above(&self, ix: usize) -> Rems {
        self.room(self.ending(ix).len(), self.starting(ix).count())
    }

    /// The room made under the last row, for the bottom edges of the sets
    /// that end on it.
    pub(super) fn room_below(&self) -> Rems {
        self.room(self.ending(self.rows).len(), 0)
    }

    /// The room made between two rows, past what rows have between them,
    /// for the bottom edges of `ending` branches, then the tabs and top edges
    /// of `starting` ones, with a padding between each two and at either
    /// end, and the closing step between each two bottom edges.
    fn room(&self, ending: usize, starting: usize) -> Rems {
        if ending + starting == 0 {
            return Rems::ZERO;
        }
        self.padding * (ending + starting + 1) as f32
            + BRANCH_TAB_HEIGHT * starting as f32
            + self.closing_step * ending.saturating_sub(1) as f32
    }

    /// Where `set`'s border goes on `page`, around the bands of its rows,
    /// the rows having been laid out in `rows`, of which those `inserted`
    /// hold their bands, at `rem_size`: its top edge under the tabs of the
    /// sets that start on the same row and hold it, and its bottom edge
    /// under the edges of those it holds that end on the same row, each a
    /// padding further out, and its sides further in for each set that
    /// holds it.
    pub(super) fn border(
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
        // Over the first row, there is nothing to insert.
        let top_padding = if start == 0 {
            BRANCH_PADDING
        } else {
            self.padding
        };
        let (top_padding, padding, closing_step, tab) = (
            top_padding.to_pixels(rem_size),
            self.padding.to_pixels(rem_size),
            self.closing_step.to_pixels(rem_size),
            BRANCH_TAB_HEIGHT.to_pixels(rem_size),
        );
        let top = top.top() - top_padding * above as f32 - tab * (above - 1) as f32;
        let bottom = bottom.bottom()
            + padding * (set.closing + 1) as f32
            + closing_step * set.closing as f32;
        let side = (BRANCH_INSET + BRANCH_NEST_INSET * set.depth as f32).to_pixels(rem_size);
        Some(Bounds::from_corners(
            point(page.left() + side, top),
            point(page.right() - side, bottom),
        ))
    }
}

/// The page above the row at `ix` of `levels`, under another row shown: a
/// gap, of which an inserted row's band makes up half next to it, and the
/// room made for the branches' edges and tabs.
pub(super) fn gap_above(ix: usize, levels: &[Level], view: Option<&BranchView>) -> Rems {
    let gap = if levels[ix].kind.is_none() || levels[ix - 1].kind.is_none() {
        INSERTED_ROW_MARGIN
    } else {
        LEVEL_GAP
    };
    gap + view.map_or(Rems::ZERO, |view| view.room_above(ix))
}

/// While editing rows, a place in a gap where an insert button puts a row:
/// next to the row `id`, above it or `below`, `out` sets out from its
/// sequence (see [`Levels::insert_beside`]).
pub(super) struct InsertSlot {
    pub(super) id: usize,
    pub(super) below: bool,
    pub(super) out: usize,
    /// How far under the bottom of the upper row the middle of its button
    /// is: between the edges on either side of it, or the boxes of the rows
    /// next to them.
    pub(super) middle: Rems,
    /// What its button says it does: "Insert row below Branch 3".
    pub(super) label: SharedString,
}

/// While editing rows, the places where a row can be inserted in the gap
/// above the row at `ix` of `levels`, or with `ix` past the last row under
/// it, from the top: one on each side of every edge in it, so inside each
/// set that ends on the row above, from the innermost out, and then inside
/// each that starts on the row below, from the outermost in. Under the last
/// row, the one inside every set that ends on it alone: a row outside one
/// would follow it, and nothing follows a set. A place under the last row
/// itself is as far under it as a gap between rows.
pub(super) fn insert_slots(
    ix: usize,
    levels: &[Level],
    view: Option<&BranchView>,
) -> Vec<InsertSlot> {
    let upper = &levels[ix - 1];
    let lower = levels.get(ix);
    let ending = view.map_or_else(Vec::new, |view| view.ending(ix));
    let starting: Vec<&ShownSet> = match (view, lower) {
        (Some(view), Some(_)) => view.starting(ix).collect(),
        _ => Vec::new(),
    };
    let (padding, closing_step) = view.map_or((BRANCH_PADDING, Rems::ZERO), |view| {
        (view.padding, view.closing_step)
    });
    // From the bottom of the upper row's band: the bottom of its boxes,
    // its sets' bottom edges, those of the lower row's top edges, and the
    // top of its boxes.
    let mut lines = vec![-INSERTED_ROW_MARGIN];
    for k in 1..=ending.len() {
        lines.push(padding * k as f32 + closing_step * (k - 1) as f32);
    }
    match lower {
        Some(lower) => {
            let between =
                gap_above(ix, levels, view) - row_band_margin(upper) - row_band_margin(lower);
            for k in (1..=starting.len()).rev() {
                lines.push(between - padding * k as f32 - BRANCH_TAB_HEIGHT * (k - 1) as f32);
            }
            lines.push(between + INSERTED_ROW_MARGIN);
        }
        None => {
            let last = lines[lines.len() - 1];
            let room = if ending.is_empty() {
                LEVEL_GAP
            } else {
                padding + BRANCH_TAB_HEIGHT
            };
            lines.push(last + room);
        }
    }
    let shown_name = |set: &ShownSet| {
        set.tabs
            .iter()
            .find(|(id, _)| *id == set.shown)
            .map_or_else(SharedString::default, |(_, name)| name.clone())
    };
    let (e, s) = (ending.len(), starting.len());
    let places = if lower.is_some() { e + s } else { 0 };
    (0..=places)
        .map(|n| {
            let (id, below, out, label) = if n <= e {
                let next = if n == 0 {
                    upper.label().into()
                } else {
                    shown_name(ending[n - 1])
                };
                (upper.id, true, n, format!("Insert row below {next}"))
            } else {
                let lower = lower.expect("sets start on a row under it");
                let out = e + s - n;
                let next = if out == 0 {
                    lower.label().into()
                } else {
                    shown_name(starting[s - out])
                };
                (lower.id, false, out, format!("Insert row above {next}"))
            };
            InsertSlot {
                id,
                below,
                out,
                middle: (lines[n] + lines[n + 1]) / 2. + row_band_margin(upper),
                label: label.into(),
            }
        })
        .collect()
}

/// How far a row's band reaches above and below its boxes outside the row:
/// an inserted row has it inside.
pub(super) fn row_band_margin(level: &Level) -> Rems {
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
pub(super) fn row_band(row: Bounds<Pixels>, inserted: bool, rem_size: Pixels) -> Bounds<Pixels> {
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
pub(super) fn paint_dot_grid(
    bounds: Bounds<Pixels>,
    offset: Point<Pixels>,
    color: Hsla,
    window: &mut Window,
) {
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

/// The arrows `edges`: those with a junction routed through it as React
/// Flow's smooth step edges are, a line from each upper box down, along the
/// junction's top and down into it, a line down the junction, and an arrow
/// out along its bottom and down to each lower box, each painted once, the
/// dashes running on from the first upper box's line, down the junction and
/// out to the lower boxes; the others down their stems and curves, as
/// [`paint_curve`] paints them, each stem painted once.
pub(super) fn paint_edges(edges: &[Edge], color: Hsla, flow: Option<Pixels>, window: &mut Window) {
    let rem_size = window.rem_size();
    let (corner, bend, dash) = (
        EDGE_CORNER.to_pixels(rem_size),
        JUNCTION_CORNER.to_pixels(rem_size),
        EDGE_DASH.to_pixels(rem_size),
    );
    let after = |length: Pixels| {
        flow.map(|flow| px(f32::from(flow - length).rem_euclid(f32::from(dash) * 2.)))
    };
    let straight = px(0.);
    for edge in edges {
        let Junction { x, top, bottom } = match edge.route {
            Route::Junction(junction) => junction,
            Route::Curve {
                start,
                end,
                fans,
                gathers,
            } => {
                // Each upper box's stem, then each arrow's curve, then each
                // lower box's stem and head.
                let stem = start.y - edge.from.y;
                if edge.to_box == 0 && stem > px(0.) {
                    paint_route(
                        &[(edge.from, straight), (start, straight)],
                        color,
                        flow,
                        window,
                    );
                }
                let bends = (fans, gathers);
                let curve = paint_curve(start, end, bends, color, after(stem), window);
                if edge.from_box == 0 {
                    if end.y < edge.to.y - ARROW_LENGTH.to_pixels(rem_size) {
                        let points = [(end, straight)];
                        paint_arrow(&points, edge.to, color, after(stem + curve), window);
                    } else {
                        paint_head(edge.to, color, window);
                    }
                }
                continue;
            }
        };
        let into = [
            (edge.from, straight),
            (point(edge.from.x, top), corner),
            (point(x, top), bend),
            (point(x, top + bend), straight),
        ];
        let down = [
            (point(x, top + bend), straight),
            (point(x, bottom - bend), straight),
        ];
        let out = [
            (point(x, bottom - bend), straight),
            (point(x, bottom), bend),
            (point(edge.to.x, bottom), corner),
        ];
        // Each upper box's first arrow, the first of all, and each lower
        // box's.
        if edge.to_box == 0 {
            paint_route(&into, color, flow, window);
        }
        if edge.from_box == 0 {
            let into = route(&into, px(0.)).1;
            if edge.to_box == 0 {
                paint_route(&down, color, after(into), window);
            }
            let down = bottom - top - bend * 2.;
            paint_arrow(&out, edge.to, color, after(into + down), window);
        }
    }
}

/// An arrow along `points`, then down to a filled arrowhead with its tip at
/// `tip`, under the last of them. The line stops at the head's base, so it
/// doesn't show past the head's sides near the tip. The head stays whole
/// while the line is dashed, and is as big as the rem size the page is
/// drawn at makes it.
fn paint_arrow(
    points: &[(Point<Pixels>, Pixels)],
    tip: Point<Pixels>,
    color: Hsla,
    flow: Option<Pixels>,
    window: &mut Window,
) {
    let rem_size = window.rem_size();
    let base = point(tip.x, tip.y - ARROW_LENGTH.to_pixels(rem_size));
    let points: Vec<_> = points.iter().copied().chain([(base, px(0.))]).collect();
    paint_route(&points, color, flow, window);
    paint_head(tip, color, window);
}

/// A line as React Flow's default edge between a bottom and a top handle
/// draws it: a cubic Bézier from `from` that leaves straight down and comes
/// straight down into `to`, its control points half the drop away, or at
/// either end that `bends` round out of or into a stem, [`STEM_BEND`] of it;
/// and how long it is at most, its control polygon. While the tree runs, the
/// line is dashed, its dashes shifted `flow` along it. Its width and dashes
/// are as big as the rem size the page is drawn at makes them.
fn paint_curve(
    from: Point<Pixels>,
    to: Point<Pixels>,
    bends: (bool, bool),
    color: Hsla,
    flow: Option<Pixels>,
    window: &mut Window,
) -> Pixels {
    let rem_size = window.rem_size();
    let drop = to.y - from.y;
    let offset = |bends: bool| {
        if bends && drop > px(0.) {
            drop * STEM_BEND
        } else {
            control_offset(drop, rem_size)
        }
    };
    let controls = [
        from,
        point(from.x, from.y + offset(bends.0)),
        point(to.x, to.y - offset(bends.1)),
        to,
    ];
    // The curve is no longer than its control polygon.
    let length = controls
        .windows(2)
        .map(|pair| {
            let d = pair[1] - pair[0];
            px((f32::from(d.x).powi(2) + f32::from(d.y).powi(2)).sqrt())
        })
        .fold(px(0.), |sum, side| sum + side);
    let mut line = PathBuilder::stroke(EDGE_WIDTH.to_pixels(rem_size));
    if let Some(flow) = flow {
        let dash = EDGE_DASH.to_pixels(rem_size);
        line = line.dash_array(&flowing_dashes(flow, length, dash));
    }
    line.move_to(from);
    line.cubic_bezier_to(to, controls[1], controls[2]);
    if let Ok(path) = line.build() {
        window.paint_path(path, color);
    }
    length
}

/// A filled arrowhead with its tip at `tip`, pointing down, as big as the
/// rem size the page is drawn at makes it.
fn paint_head(tip: Point<Pixels>, color: Hsla, window: &mut Window) {
    let rem_size = window.rem_size();
    let base = point(tip.x, tip.y - ARROW_LENGTH.to_pixels(rem_size));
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

/// The line [`route`] makes along `points`, as wide as the rem size the
/// page is drawn at makes [`EDGE_WIDTH`]. While the tree runs, it is
/// dashed, its dashes shifted `flow` along it.
fn paint_route(
    points: &[(Point<Pixels>, Pixels)],
    color: Hsla,
    flow: Option<Pixels>,
    window: &mut Window,
) {
    let rem_size = window.rem_size();
    let (mut line, length) = route(points, EDGE_WIDTH.to_pixels(rem_size));
    if let Some(flow) = flow {
        let dash = EDGE_DASH.to_pixels(rem_size);
        line = line.dash_array(&flowing_dashes(flow, length, dash));
    }
    if let Ok(path) = line.build() {
        window.paint_path(path, color);
    }
}

/// How long a quarter turn on a quadratic curve whose control point is the
/// corner is, for each pixel of its width.
const QUARTER_TURN: f32 = 1.478_943;

/// A line along `points`, which go straight down or across from one to the
/// next, as React Flow's smooth step edges draw it: straight, but turning
/// at each corner on a quadratic curve as wide as the corner's point asks,
/// or as the side next to it allows: all of a side that ends the line, half
/// of one shared with another corner. Points repeated or in line with those
/// either side of them are no corners. It is `width` wide; and how long.
fn route(points: &[(Point<Pixels>, Pixels)], width: Pixels) -> (PathBuilder, Pixels) {
    let mut corners: Vec<(Point<Pixels>, Pixels)> = Vec::new();
    for &(at, turn) in points {
        if corners.last().is_some_and(|&(last, _)| last == at) {
            continue;
        }
        if let [.., (before, _), (last, _)] = corners[..]
            && ((before.x == last.x && last.x == at.x) || (before.y == last.y && last.y == at.y))
        {
            corners.pop();
        }
        corners.push((at, turn));
    }
    let apart = |a: Point<Pixels>, b: Point<Pixels>| (b.x - a.x).abs() + (b.y - a.y).abs();
    let toward = |from: Point<Pixels>, to: Point<Pixels>, by: Pixels| {
        let t = by / apart(from, to);
        point(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t)
    };
    let mut line = PathBuilder::stroke(width);
    let mut length = px(0.);
    let Some(&(first, _)) = corners.first() else {
        return (line, length);
    };
    line.move_to(first);
    let mut at = first;
    let last = corners.len() - 1;
    for ix in 1..last {
        let ((before, _), (corner, turn), (after, _)) =
            (corners[ix - 1], corners[ix], corners[ix + 1]);
        let side = |other: usize, length: Pixels| {
            if other == 0 || other == last {
                length
            } else {
                length / 2.
            }
        };
        let turn = turn
            .min(side(ix - 1, apart(before, corner)))
            .min(side(ix + 1, apart(corner, after)));
        let (start, end) = (toward(corner, before, turn), toward(corner, after, turn));
        line.line_to(start);
        line.curve_to(end, corner);
        length += apart(at, start) + turn * QUARTER_TURN;
        at = end;
    }
    let (end, _) = corners[last];
    line.line_to(end);
    length += apart(at, end);
    (line, length)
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
