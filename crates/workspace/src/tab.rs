//! A tab and the buttons in a tab bar, drawn the way Zed's `ui::Tab` and
//! `ui::IconButton` draw them.

use std::cmp::Ordering;

use gpui_kit::base::Selectable;
use gpui_kit::component::{Icon, menu::DropdownMenu};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use ui::theme;

use crate::item::Severity;

const START_SLOT_SIZE: Pixels = px(12.);
const END_SLOT_SIZE: Pixels = px(14.);

/// Zed's `DynamicSpacing::Base32` at the default density: the tab bar height.
pub const TAB_CONTAINER_HEIGHT: Pixels = px(32.);
/// The tab's content height: the container minus its 1px bottom border.
pub const TAB_CONTENT_HEIGHT: Pixels = px(31.);

/// Where a tab sits relative to the ends of the bar and to the active tab.
/// Each case draws a different set of borders, so neighbouring tabs share
/// one line and the active tab has none at the bottom.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum TabPosition {
    First,
    /// Between the ends. The ordering is this tab's place relative to the
    /// active tab.
    Middle(Ordering),
    Last,
}

#[derive(IntoElement)]
pub struct Tab {
    div: Stateful<Div>,
    selected: bool,
    position: TabPosition,
    start_slot: Option<AnyElement>,
    end_slot: Option<AnyElement>,
    children: Vec<AnyElement>,
}

impl Tab {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            div: div().id(id),
            selected: false,
            position: TabPosition::First,
            start_slot: None,
            end_slot: None,
            children: Vec::new(),
        }
    }

    /// What the slot before the label holds: the item's indicator.
    pub fn start_slot(mut self, element: Option<AnyElement>) -> Self {
        self.start_slot = element;
        self
    }

    pub fn position(mut self, position: TabPosition) -> Self {
        self.position = position;
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn end_slot(mut self, element: impl IntoElement) -> Self {
        self.end_slot = Some(element.into_any_element());
        self
    }
}

impl InteractiveElement for Tab {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.div.interactivity()
    }
}

impl StatefulInteractiveElement for Tab {}

impl Styled for Tab {
    fn style(&mut self) -> &mut StyleRefinement {
        self.div.style()
    }
}

impl ParentElement for Tab {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements)
    }
}

impl RenderOnce for Tab {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = theme::colors(cx);
        let (text_color, background) = if self.selected {
            (colors.text, colors.tab_active_background)
        } else {
            (colors.text_muted, colors.tab_inactive_background)
        };
        let selected = self.selected;

        self.div
            .flex_none()
            .h(TAB_CONTAINER_HEIGHT)
            .bg(background)
            .border_color(colors.border)
            .map(|tab| match self.position {
                TabPosition::First if selected => tab.pl_px().border_r_1().pb_px(),
                TabPosition::First => tab.pl_px().pr_px().border_b_1(),
                TabPosition::Last if selected => tab.border_l_1().border_r_1().pb_px(),
                TabPosition::Last => tab.pl_px().border_b_1().border_r_1(),
                TabPosition::Middle(Ordering::Equal) => tab.border_l_1().border_r_1().pb_px(),
                TabPosition::Middle(Ordering::Less) => tab.border_l_1().pr_px().border_b_1(),
                TabPosition::Middle(Ordering::Greater) => tab.border_r_1().pl_px().border_b_1(),
            })
            .cursor_pointer()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .group("tab")
                    .relative()
                    .h(TAB_CONTENT_HEIGHT)
                    .px_1()
                    .gap_1()
                    .text_color(text_color)
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .size(START_SLOT_SIZE)
                            .children(self.start_slot),
                    )
                    .children(self.children)
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .size(END_SLOT_SIZE)
                            .children(self.end_slot),
                    ),
            )
    }
}

/// Zed's `IconButton` with `ButtonSize::None` and `IconSize::Small`: a 14px
/// icon in an 18px square, as used for a tab's close and unpin buttons.
pub fn tab_button(
    id: impl Into<ElementId>,
    icon: &'static [u8],
    visible_on_hover: bool,
    cx: &App,
) -> Stateful<Div> {
    let colors = theme::colors(cx);
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(18.))
        .rounded_sm()
        .cursor_pointer()
        .hover(|style| style.bg(colors.ghost_element_hover))
        .active(|style| style.bg(colors.ghost_element_active))
        .when(visible_on_hover, |button| {
            button
                .invisible()
                .group_hover("tab", |style| style.visible())
        })
        .child(
            Icon::default()
                .data(icon)
                .size(theme::TEXT_UI_SIZE)
                .text_color(colors.icon_muted),
        )
}

/// Zed's `Indicator::dot()`, the 6px dot in a tab's start slot, in the
/// `Accent` color for what is kept with no file (Zed's unsaved dot), the
/// `Warning` color for a file changed on disk under edits not yet written to
/// it (Zed's conflict dot) or the `Error` color for a failed write.
pub fn indicator(severity: Severity, cx: &App) -> Div {
    let colors = theme::colors(cx);
    div()
        .flex_none()
        .size(px(6.))
        .rounded_full()
        .bg(match severity {
            Severity::Unsaved => colors.text_accent,
            Severity::Warning => colors.warning,
            Severity::Error => colors.error,
        })
}

/// Zed's `IconButton` at `ButtonSize::Default`: a 22px ghost button with a
/// 14px icon. Used for the tab bar's "+" and split buttons, and on the 🔬
/// page, where it is sized in rems to follow the page's zoom.
#[derive(IntoElement)]
pub struct TabBarButton {
    base: Stateful<Div>,
    icon: &'static [u8],
    disabled: bool,
    selected: bool,
}

impl TabBarButton {
    pub fn new(id: impl Into<ElementId>, icon: &'static [u8]) -> Self {
        Self {
            base: div().id(id),
            icon,
            disabled: false,
            selected: false,
        }
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl InteractiveElement for TabBarButton {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.base.interactivity()
    }
}

impl StatefulInteractiveElement for TabBarButton {}

impl Styled for TabBarButton {
    fn style(&mut self) -> &mut StyleRefinement {
        self.base.style()
    }
}

impl Selectable for TabBarButton {
    fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.selected
    }
}

impl DropdownMenu for TabBarButton {}

impl RenderOnce for TabBarButton {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = theme::colors(cx);
        let icon_color = if self.disabled {
            colors.hidden
        } else {
            colors.icon
        };
        self.base
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(rems(1.375))
            .rounded_sm()
            .when(self.selected, |button| {
                button.bg(colors.ghost_element_active)
            })
            .when(!self.disabled, |button| {
                button
                    .cursor_pointer()
                    .hover(|style| style.bg(colors.ghost_element_hover))
                    .active(|style| style.bg(colors.ghost_element_active))
            })
            .child(
                Icon::default()
                    .data(self.icon)
                    .size(theme::TEXT_UI_SIZE)
                    .text_color(icon_color),
            )
    }
}
