//! The tree of split panes in the centre of the workspace.
//!
//! Splitting along an axis that matches the parent's adds a sibling;
//! splitting across it nests a new axis. Removing a pane collapses an axis
//! that is left with one member into that member. Members of an axis share
//! its length by flex values, which the dividers between them resize.

use std::{cell::RefCell, rc::Rc};

use gpui_kit::*;
use ui::theme;

use crate::pane::Pane;

/// The width of a divider's grab area, centred on the divider.
pub const HANDLE_HITBOX_SIZE: Pixels = px(4.);
const DIVIDER_SIZE: Pixels = px(1.);
const HORIZONTAL_MIN_SIZE: Pixels = px(80.);
const VERTICAL_MIN_SIZE: Pixels = px(100.);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplitDirection {
    Up,
    Down,
    Left,
    Right,
}

impl SplitDirection {
    pub fn axis(self) -> Axis {
        match self {
            Self::Up | Self::Down => Axis::Vertical,
            Self::Left | Self::Right => Axis::Horizontal,
        }
    }

    /// Whether the new pane goes after the existing one along the axis.
    pub fn increasing(self) -> bool {
        matches!(self, Self::Down | Self::Right)
    }

    pub fn opposite(self) -> Self {
        match self {
            Self::Up => Self::Down,
            Self::Down => Self::Up,
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }
}

#[derive(Clone)]
pub struct PaneGroup {
    pub root: Member,
}

#[derive(Clone)]
pub enum Member {
    Axis(PaneAxis),
    Pane(Entity<Pane>),
}

#[derive(Clone)]
pub struct PaneAxis {
    pub axis: Axis,
    pub members: Vec<Member>,
    flexes: Rc<RefCell<Vec<f32>>>,
    bounding_boxes: Rc<RefCell<Vec<Option<Bounds<Pixels>>>>>,
}

impl PaneGroup {
    pub fn new(pane: Entity<Pane>) -> Self {
        Self {
            root: Member::Pane(pane),
        }
    }

    /// Puts `new_pane` next to `old_pane` in `direction`. Falls back to the
    /// first pane if `old_pane` is not in the group.
    pub fn split(
        &mut self,
        old_pane: &Entity<Pane>,
        new_pane: &Entity<Pane>,
        direction: SplitDirection,
    ) {
        let found = match &mut self.root {
            Member::Pane(pane) if pane == old_pane => {
                self.root = Member::new_axis(old_pane.clone(), new_pane.clone(), direction);
                true
            }
            Member::Pane(_) => false,
            Member::Axis(axis) => axis.split(old_pane, new_pane, direction),
        };
        if !found {
            let first = self.first_pane();
            match &mut self.root {
                Member::Pane(_) => {
                    self.root = Member::new_axis(first, new_pane.clone(), direction);
                }
                Member::Axis(axis) => {
                    axis.split(&first, new_pane, direction);
                }
            }
        }
    }

    /// Removes `pane`. Returns false when it is the only pane, which stays.
    pub fn remove(&mut self, pane: &Entity<Pane>) -> bool {
        match &mut self.root {
            Member::Pane(_) => false,
            Member::Axis(axis) => match axis.remove(pane) {
                Some(Some(last)) => {
                    self.root = last;
                    true
                }
                Some(None) => true,
                None => false,
            },
        }
    }

    /// Swaps two panes in place.
    pub fn swap(&mut self, from: &Entity<Pane>, to: &Entity<Pane>) {
        self.root.swap(from, to);
    }

    pub fn panes(&self) -> Vec<&Entity<Pane>> {
        let mut panes = Vec::new();
        self.root.collect_panes(&mut panes);
        panes
    }

    pub fn first_pane(&self) -> Entity<Pane> {
        self.root.first_pane()
    }

    /// The pane's bounds from the last frame. None while it is the only pane.
    pub fn bounding_box_for_pane(&self, pane: &Entity<Pane>) -> Option<Bounds<Pixels>> {
        match &self.root {
            Member::Pane(_) => None,
            Member::Axis(axis) => axis.bounding_box_for_pane(pane),
        }
    }

    pub fn pane_at_pixel_position(&self, position: Point<Pixels>) -> Option<&Entity<Pane>> {
        match &self.root {
            Member::Pane(pane) => Some(pane),
            Member::Axis(axis) => axis.pane_at_pixel_position(position),
        }
    }

    /// The pane just past `active`'s edge in `direction`, level with its centre.
    pub fn find_pane_in_direction(
        &self,
        active: &Entity<Pane>,
        direction: SplitDirection,
    ) -> Option<&Entity<Pane>> {
        let bounds = self.bounding_box_for_pane(active)?;
        let center = bounds.center();
        let target = match direction {
            SplitDirection::Left => point(bounds.left() - HANDLE_HITBOX_SIZE, center.y),
            SplitDirection::Right => point(bounds.right() + HANDLE_HITBOX_SIZE, center.y),
            SplitDirection::Up => point(center.x, bounds.top() - HANDLE_HITBOX_SIZE),
            SplitDirection::Down => point(center.x, bounds.bottom() + HANDLE_HITBOX_SIZE),
        };
        self.pane_at_pixel_position(target)
    }

    pub fn render(&self, cx: &App) -> AnyElement {
        self.root.render(0, &mut 0, cx)
    }
}

impl Member {
    fn new_axis(old_pane: Entity<Pane>, new_pane: Entity<Pane>, direction: SplitDirection) -> Self {
        let members = if direction.increasing() {
            vec![Member::Pane(old_pane), Member::Pane(new_pane)]
        } else {
            vec![Member::Pane(new_pane), Member::Pane(old_pane)]
        };
        Member::Axis(PaneAxis::new(direction.axis(), members))
    }

    fn first_pane(&self) -> Entity<Pane> {
        match self {
            Member::Axis(axis) => axis.members[0].first_pane(),
            Member::Pane(pane) => pane.clone(),
        }
    }

    fn collect_panes<'a>(&'a self, panes: &mut Vec<&'a Entity<Pane>>) {
        match self {
            Member::Axis(axis) => axis
                .members
                .iter()
                .for_each(|member| member.collect_panes(panes)),
            Member::Pane(pane) => panes.push(pane),
        }
    }

    fn swap(&mut self, from: &Entity<Pane>, to: &Entity<Pane>) {
        match self {
            Member::Axis(axis) => axis
                .members
                .iter_mut()
                .for_each(|member| member.swap(from, to)),
            Member::Pane(pane) if pane == from => *pane = to.clone(),
            Member::Pane(pane) if pane == to => *pane = from.clone(),
            Member::Pane(_) => {}
        }
    }

    /// `pane_count` counts the panes rendered so far. It numbers them for
    /// assistive technology in the order cmd-1…cmd-9 focuses them.
    fn render(&self, basis: usize, pane_count: &mut usize, cx: &App) -> AnyElement {
        match self {
            Member::Pane(pane) => {
                *pane_count += 1;
                div()
                    .id(ElementId::NamedInteger(
                        "pane".into(),
                        pane.entity_id().as_u64(),
                    ))
                    .role(Role::Group)
                    .aria_label(format!("Pane {pane_count}"))
                    .relative()
                    .flex_1()
                    .size_full()
                    .child(pane.clone())
                    .into_any_element()
            }
            Member::Axis(axis) => axis.render(basis + 1, pane_count, cx),
        }
    }
}

impl PaneAxis {
    pub fn new(axis: Axis, members: Vec<Member>) -> Self {
        let len = members.len();
        Self {
            axis,
            members,
            flexes: Rc::new(RefCell::new(vec![1.; len])),
            bounding_boxes: Rc::new(RefCell::new(vec![None; len])),
        }
    }

    /// Each member's share of the axis. They sum to the member count.
    pub fn flexes(&self) -> Vec<f32> {
        self.flexes.borrow().clone()
    }

    /// Gives the members these shares, as a restored session had them, if
    /// there is one for each.
    pub(crate) fn set_flexes(&self, flexes: Vec<f32>) {
        if flexes.len() == self.members.len() && flexes.iter().all(|flex| *flex > 0.) {
            *self.flexes.borrow_mut() = flexes;
        }
    }

    fn reset_flexes(&self) {
        *self.flexes.borrow_mut() = vec![1.; self.members.len()];
        *self.bounding_boxes.borrow_mut() = vec![None; self.members.len()];
    }

    fn split(
        &mut self,
        old_pane: &Entity<Pane>,
        new_pane: &Entity<Pane>,
        direction: SplitDirection,
    ) -> bool {
        for ix in 0..self.members.len() {
            match &mut self.members[ix] {
                Member::Axis(axis) => {
                    if axis.split(old_pane, new_pane, direction) {
                        return true;
                    }
                }
                Member::Pane(pane) if pane == old_pane => {
                    if direction.axis() == self.axis {
                        let at = if direction.increasing() { ix + 1 } else { ix };
                        self.members.insert(at, Member::Pane(new_pane.clone()));
                        self.reset_flexes();
                    } else {
                        self.members[ix] =
                            Member::new_axis(old_pane.clone(), new_pane.clone(), direction);
                    }
                    return true;
                }
                Member::Pane(_) => {}
            }
        }
        false
    }

    /// Returns None if the pane is not in this axis, otherwise the member
    /// this axis collapses into, if it has one left.
    fn remove(&mut self, pane_to_remove: &Entity<Pane>) -> Option<Option<Member>> {
        let mut found = false;
        let mut remove_ix = None;
        for (ix, member) in self.members.iter_mut().enumerate() {
            match member {
                Member::Axis(axis) => {
                    if let Some(collapsed) = axis.remove(pane_to_remove) {
                        if let Some(collapsed) = collapsed {
                            *member = collapsed;
                        }
                        found = true;
                        break;
                    }
                }
                Member::Pane(pane) if pane == pane_to_remove => {
                    found = true;
                    remove_ix = Some(ix);
                    break;
                }
                Member::Pane(_) => {}
            }
        }
        if !found {
            return None;
        }
        if let Some(ix) = remove_ix {
            self.members.remove(ix);
            self.reset_flexes();
        }
        if self.members.len() == 1 {
            Some(self.members.pop())
        } else {
            Some(None)
        }
    }

    fn bounding_box_for_pane(&self, pane: &Entity<Pane>) -> Option<Bounds<Pixels>> {
        let bounding_boxes = self.bounding_boxes.borrow();
        self.members
            .iter()
            .enumerate()
            .find_map(|(ix, member)| match member {
                Member::Pane(candidate) if candidate == pane => {
                    bounding_boxes.get(ix).copied().flatten()
                }
                Member::Pane(_) => None,
                Member::Axis(axis) => axis.bounding_box_for_pane(pane),
            })
    }

    fn pane_at_pixel_position(&self, position: Point<Pixels>) -> Option<&Entity<Pane>> {
        let bounding_boxes = self.bounding_boxes.borrow();
        for (ix, member) in self.members.iter().enumerate() {
            if bounding_boxes
                .get(ix)
                .copied()
                .flatten()
                .is_some_and(|bounds| bounds.contains(&position))
            {
                return match member {
                    Member::Pane(pane) => Some(pane),
                    Member::Axis(axis) => axis.pane_at_pixel_position(position),
                };
            }
        }
        None
    }

    fn render(&self, basis: usize, pane_count: &mut usize, cx: &App) -> AnyElement {
        let mut children = Vec::with_capacity(self.members.len());
        for (ix, member) in self.members.iter().enumerate() {
            children.push(member.render((basis + ix) * 10, pane_count, cx));
        }
        PaneAxisElement {
            axis: self.axis,
            basis,
            flexes: self.flexes.clone(),
            bounding_boxes: self.bounding_boxes.clone(),
            divider_color: theme::colors(cx).pane_group_border,
            children,
        }
        .into_any_element()
    }
}

/// Lays out an axis's members by their flexes and draws the dividers
/// between them, which resize the two neighbours when dragged and reset
/// every member to an equal share on double-click. Assistive technology
/// sees a group of the members followed by a splitter for each divider.
struct PaneAxisElement {
    axis: Axis,
    basis: usize,
    flexes: Rc<RefCell<Vec<f32>>>,
    bounding_boxes: Rc<RefCell<Vec<Option<Bounds<Pixels>>>>>,
    divider_color: Hsla,
    children: Vec<AnyElement>,
}

struct PaneAxisLayout {
    dragged_handle: Rc<RefCell<Option<usize>>>,
    bounds: Bounds<Pixels>,
    scale_factor: f32,
    children: Vec<PaneAxisChildLayout>,
}

struct PaneAxisChildLayout {
    bounds: Bounds<Pixels>,
    element: AnyElement,
    handle: Option<(Hitbox, Bounds<Pixels>)>,
}

impl PaneAxisElement {
    /// Moves the divider after member `ix` to the cursor. As in Zed, a
    /// neighbour shrinks to the minimum size and then the divider pushes
    /// on, shrinking the members beyond it in turn, nearest first. No
    /// member shrinks below the minimum, and, as in Zed, a member already
    /// under it keeps the divider after it where it is.
    fn resize(
        flexes: &RefCell<Vec<f32>>,
        axis: Axis,
        ix: usize,
        cursor: Point<Pixels>,
        container: Bounds<Pixels>,
    ) {
        let min_size = match axis {
            Axis::Horizontal => HORIZONTAL_MIN_SIZE,
            Axis::Vertical => VERTICAL_MIN_SIZE,
        };
        let mut flexes = flexes.borrow_mut();
        let len = flexes.len();
        let total_flex = len as f32;
        let length = container.size.along(axis);
        if length <= Pixels::ZERO || ix + 1 >= len {
            return;
        }
        let mut sizes: Vec<Pixels> = flexes
            .iter()
            .map(|flex| length * (flex / total_flex))
            .collect();
        if sizes[ix] < min_size - px(1.) {
            return;
        }
        // From the container's start rather than the member's, which moves
        // when the members before it shrink.
        let divider: Pixels = container.origin.along(axis) + sizes[..=ix].iter().copied().sum();
        let delta = cursor.along(axis) - divider;
        // The side the divider moves towards gives up the space, nearest
        // member first; the member on the other side takes what it gave.
        let (growing, shrinking): (usize, Vec<usize>) = if delta > Pixels::ZERO {
            (ix, (ix + 1..len).collect())
        } else {
            (ix + 1, (0..=ix).rev().collect())
        };
        let mut wanted = delta.abs();
        let mut moved = Pixels::ZERO;
        for member in shrinking {
            let taken = (sizes[member] - min_size).max(Pixels::ZERO).min(wanted);
            sizes[member] -= taken;
            moved += taken;
            wanted -= taken;
            if wanted <= Pixels::ZERO {
                break;
            }
        }
        sizes[growing] += moved;
        for (flex, size) in flexes.iter_mut().zip(sizes) {
            *flex = size / length * total_flex;
        }
    }
}

impl IntoElement for PaneAxisElement {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for PaneAxisElement {
    type RequestLayoutState = ();
    type PrepaintState = PaneAxisLayout;

    fn id(&self) -> Option<ElementId> {
        Some(ElementId::NamedInteger(
            "pane-axis".into(),
            self.basis as u64,
        ))
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn a11y_role(&self) -> Option<Role> {
        Some(Role::Group)
    }

    fn write_a11y_info(&self, node: &mut accesskit::Node) {
        node.set_label("Split Panes");
        node.set_orientation(match self.axis {
            Axis::Horizontal => Orientation::Horizontal,
            Axis::Vertical => Orientation::Vertical,
        });
    }

    /// A splitter per divider, over its grab area. Its value is the
    /// divider's position along the axis, in percent.
    fn a11y_synthetic_children(
        &mut self,
        layout: &mut Self::PrepaintState,
        builder: &mut A11ySubtreeBuilder,
    ) {
        let scale = layout.scale_factor;
        let start = layout.bounds.origin.along(self.axis);
        let length = layout.bounds.size.along(self.axis);
        for (ix, child) in layout.children.iter().enumerate() {
            let Some((hitbox, divider)) = &child.handle else {
                continue;
            };
            let mut node = accesskit::Node::new(Role::Splitter);
            node.set_label("Pane Divider");
            // The divider runs across the axis.
            node.set_orientation(match self.axis {
                Axis::Horizontal => Orientation::Vertical,
                Axis::Vertical => Orientation::Horizontal,
            });
            if length > Pixels::ZERO {
                let position = (divider.origin.along(self.axis) - start) / length;
                node.set_numeric_value((f64::from(position) * 100.).round());
            }
            node.set_min_numeric_value(0.);
            node.set_max_numeric_value(100.);
            let device = |pixels: Pixels| f64::from(pixels * scale);
            node.set_bounds(accesskit::Rect {
                x0: device(hitbox.bounds.left()),
                y0: device(hitbox.bounds.top()),
                x1: device(hitbox.bounds.right()),
                y1: device(hitbox.bounds.bottom()),
            });
            builder.push_child(builder.synthetic_node_id(ix), node);
        }
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let style = Style {
            flex_grow: 1.,
            flex_shrink: 1.,
            flex_basis: relative(0.).into(),
            size: size(relative(1.).into(), relative(1.).into()),
            ..Style::default()
        };
        (window.request_layout(style, None, cx), ())
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _state: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let dragged_handle = window.with_element_state::<Rc<RefCell<Option<usize>>>, _>(
            id.expect("PaneAxisElement has an id"),
            |state, _| {
                let state = state.unwrap_or_default();
                (state.clone(), state)
            },
        );
        let flexes = self.flexes.borrow().clone();
        let len = self.children.len();
        let total_flex = len as f32;
        let axis_length = bounds.size.along(self.axis);
        let space_per_flex = axis_length / total_flex;

        let mut bounding_boxes = self.bounding_boxes.borrow_mut();
        bounding_boxes.clear();
        let mut origin = bounds.origin;
        let mut used = Pixels::ZERO;
        let mut children = Vec::with_capacity(len);
        for (ix, mut child) in std::mem::take(&mut self.children).into_iter().enumerate() {
            // The last member takes what rounding left over.
            let length = if ix + 1 == len {
                axis_length - used
            } else {
                (space_per_flex * flexes.get(ix).copied().unwrap_or(1.)).round()
            };
            used += length;
            let child_size = bounds.size.apply_along(self.axis, |_| length);
            let child_bounds = Bounds {
                origin,
                size: child_size,
            };
            bounding_boxes.push(Some(child_bounds));
            child.layout_as_root(child_size.into(), window, cx);
            child.prepaint_at(origin, window, cx);
            origin = origin.apply_along(self.axis, |value| value + length);
            children.push(PaneAxisChildLayout {
                bounds: child_bounds,
                element: child,
                handle: None,
            });
        }

        // As in Zed, the handles go in after every member, so each is on
        // top of the panes on both sides of it: the half over the next
        // pane would otherwise sit under that pane's tabs and content.
        for child in children.iter_mut().take(len.saturating_sub(1)) {
            let bounds = child.bounds;
            let end = bounds.origin.along(self.axis) + bounds.size.along(self.axis);
            let hitbox_bounds = Bounds {
                origin: bounds
                    .origin
                    .apply_along(self.axis, |_| end - HANDLE_HITBOX_SIZE / 2.),
                size: bounds.size.apply_along(self.axis, |_| HANDLE_HITBOX_SIZE),
            };
            let divider_bounds = Bounds {
                origin: bounds.origin.apply_along(self.axis, |_| end),
                size: bounds.size.apply_along(self.axis, |_| DIVIDER_SIZE),
            };
            child.handle = Some((
                window.insert_hitbox(hitbox_bounds, HitboxBehavior::BlockMouse),
                divider_bounds,
            ));
        }

        PaneAxisLayout {
            dragged_handle,
            bounds,
            scale_factor: window.scale_factor(),
            children,
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _state: &mut Self::RequestLayoutState,
        layout: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        for child in &mut layout.children {
            child.element.paint(window, cx);
        }

        let cursor_style = match self.axis {
            Axis::Horizontal => CursorStyle::ResizeColumn,
            Axis::Vertical => CursorStyle::ResizeRow,
        };
        for (ix, child) in layout.children.iter().enumerate() {
            let Some((hitbox, divider_bounds)) = child.handle.clone() else {
                continue;
            };
            if *layout.dragged_handle.borrow() == Some(ix) {
                window.set_window_cursor_style(cursor_style);
            } else {
                window.set_cursor_style(cursor_style, &hitbox);
            }
            window.paint_quad(fill(divider_bounds, self.divider_color));

            window.on_mouse_event({
                let dragged_handle = layout.dragged_handle.clone();
                let flexes = self.flexes.clone();
                let hitbox = hitbox.clone();
                move |event: &MouseDownEvent, phase, window, cx| {
                    if phase.bubble()
                        && event.button == MouseButton::Left
                        && hitbox.is_hovered(window)
                    {
                        dragged_handle.replace(Some(ix));
                        if event.click_count >= 2 {
                            let len = flexes.borrow().len();
                            *flexes.borrow_mut() = vec![1.; len];
                            window.refresh();
                        }
                        cx.stop_propagation();
                    }
                }
            });
            window.on_mouse_event({
                let dragged_handle = layout.dragged_handle.clone();
                let flexes = self.flexes.clone();
                let axis = self.axis;
                move |event: &MouseMoveEvent, phase, window, cx| {
                    if phase.bubble() && *dragged_handle.borrow() == Some(ix) {
                        Self::resize(&flexes, axis, ix, event.position, bounds);
                        cx.stop_propagation();
                        window.refresh();
                    }
                }
            });
        }

        window.on_mouse_event({
            let dragged_handle = layout.dragged_handle.clone();
            move |_: &MouseUpEvent, phase, _, _| {
                if phase.bubble() {
                    dragged_handle.replace(None);
                }
            }
        });
    }
}
