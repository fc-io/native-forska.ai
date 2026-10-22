//! Where the arrows and group borders go, and painting them, the row bands and the dot grid.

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
    pub(super) fn edges(&self) -> Vec<Edge> {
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
pub(super) struct GroupView {
    /// The sets of two or more tabs, from the outside in and the top down.
    pub(super) sets: Vec<ShownSet>,
    /// How many rows are shown.
    rows: usize,
    /// How far in from the page's sides the rows are: a padding in from the
    /// innermost border.
    pub(super) inset: Rems,
}

impl GroupView {
    /// What the page shows of the sets of `shown`: none without one.
    pub(super) fn new(shown: &Shown<Level>) -> Option<Self> {
        let depth = shown.sets.iter().map(|set| set.depth).max()?;
        Some(Self {
            sets: shown.sets.clone(),
            rows: shown.rows.len(),
            inset: GROUP_INSET + GROUP_NEST_INSET * depth as f32 + GROUP_PADDING,
        })
    }

    /// The sets that start on the row at `ix`, from the outermost in.
    pub(super) fn starting(&self, ix: usize) -> impl Iterator<Item = &ShownSet> {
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
    pub(super) fn room_below(&self) -> Rems {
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
pub(super) fn gap_above(ix: usize, levels: &[Level], view: Option<&GroupView>) -> Rems {
    let gap = if levels[ix].kind.is_none() || levels[ix - 1].kind.is_none() {
        INSERTED_ROW_MARGIN
    } else {
        LEVEL_GAP
    };
    gap + view.map_or(Rems::ZERO, |view| view.room_above(ix))
}

/// Where the groups' `borders` stop short of the insert buttons in the gaps
/// between `rows`, which they would otherwise run under, at `rem_size`: the
/// stretches of their top and bottom edges that cross a button, and
/// [`GROUP_NOTCH`] to either side.
pub(super) fn insert_button_notches(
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

/// An arrow as React Flow's default edge between a bottom and a top handle:
/// a cubic Bézier that leaves the source straight down and comes into the
/// classifier straight down, its control points half the drop away, then a
/// filled arrowhead. The line stops at the head's base, so it doesn't show
/// past the head's sides near the tip. While the tree runs, the line is
/// dashed, its dashes shifted `flow` along it; the head stays whole. Its
/// line, head and dashes are as big as the rem size the page is drawn at
/// makes them.
pub(super) fn paint_edge(edge: &Edge, color: Hsla, flow: Option<Pixels>, window: &mut Window) {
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
