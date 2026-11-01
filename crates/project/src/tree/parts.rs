//! Pieces the page is built from: what a row has chosen, its info and counts, and its boxes and controls.

use super::*;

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
pub(super) fn render_row_info(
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

/// A box's frame: its size, corners, border and background.
pub(super) fn node_box(colors: theme::ThemeColors) -> Div {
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
pub(super) fn node_button(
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
pub(super) fn add_box(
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
        .px_3()
        .focus_visible(|style| style.border_color(colors.border_focused))
        .child(
            div()
                .debug_selector(move || icon)
                .child(Icon::default().data(icons::PLUS).size(ADD_ICON_SIZE)),
        )
        // A label that wraps, such as "Add analysis or transformation",
        // stays centred, each of its lines.
        .child(
            div()
                .debug_selector(move || text)
                .w_full()
                .text_center()
                .child(label),
        )
}

/// Where a row's control sits: centred on the row, at the page's edge it is
/// placed in from.
pub(super) fn row_control_slot() -> Div {
    div().absolute().top_0().bottom_0().flex().items_center()
}

/// A row's or an Analysis or transformation box's "…" button, which shows pressed while
/// its menu is open.
#[derive(IntoElement)]
pub(super) struct RowActionsButton {
    pub(super) base: Stateful<Div>,
    pub(super) open: bool,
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
pub(super) fn row_control(fill: Hsla, colors: theme::ThemeColors) -> Div {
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
pub(super) fn control_background(band: f32, colors: theme::ThemeColors) -> Hsla {
    colors
        .node_background
        .blend(colors.inserted_row_background.opacity(band))
}

/// How a row's controls name it: "AI Classifiers row", or "new row".
pub(super) fn row_name(level: &Level) -> String {
    match level.kind {
        Some(kind) => format!("{} row", kind.label()),
        None => "new row".into(),
    }
}

/// An add box's or button's look: a dashed frame and a muted plus that
/// light up on hover.
pub(super) fn add_style(frame: Div, colors: theme::ThemeColors) -> Div {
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
