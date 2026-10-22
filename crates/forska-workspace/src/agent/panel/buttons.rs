//! The panel's icon buttons and the model picker's button.

use super::*;

/// A small square icon button, as Zed's toolbar and composer buttons.
pub(super) fn icon_button(
    id: &'static str,
    icon: &'static [u8],
    label: &'static str,
    colors: theme::ThemeColors,
) -> IconButton {
    IconButton {
        base: div()
            .id(id)
            .role(Role::Button)
            .aria_label(label)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(BUTTON_SIZE)
            .rounded_sm(),
        icon,
        icon_color: colors.icon,
        background: None,
        hover_background: colors.ghost_element_hover,
        active_background: colors.ghost_element_active,
        enabled: true,
    }
}

#[derive(IntoElement)]
pub(super) struct IconButton {
    base: Stateful<Div>,
    icon: &'static [u8],
    icon_color: Hsla,
    background: Option<Hsla>,
    hover_background: Hsla,
    active_background: Hsla,
    enabled: bool,
}

impl IconButton {
    /// Its icon's colour and its fill, at rest and hovered.
    pub(super) fn colors(mut self, icon: Hsla, background: Hsla, hover: Hsla) -> Self {
        self.icon_color = icon;
        self.background = Some(background);
        self.hover_background = hover;
        self.active_background = hover;
        self
    }

    pub(super) fn disabled(mut self) -> Self {
        self.enabled = false;
        self
    }

    pub(super) fn debug_selector(mut self, selector: impl FnOnce() -> String) -> Self {
        self.base = self.base.debug_selector(selector);
        self
    }

    pub(super) fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.base = self.base.on_click(handler);
        self
    }
}

impl RenderOnce for IconButton {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let (hover, active) = (self.hover_background, self.active_background);
        self.base
            .when_some(self.background, |button, background| button.bg(background))
            .when(self.enabled, |button| {
                button
                    .cursor_pointer()
                    .hover(move |style| style.bg(hover))
                    .active(move |style| style.bg(active))
            })
            .child(
                Icon::default()
                    .data(self.icon)
                    .size(theme::TEXT_UI_SIZE)
                    .text_color(self.icon_color),
            )
    }
}

/// Zed's model selector: the model's name and a chevron, muted, and in the
/// accent colour while its menu is open.
#[derive(IntoElement)]
pub(super) struct ModelPickerButton {
    pub(super) base: Stateful<Div>,
    pub(super) label: SharedString,
    pub(super) open: bool,
}

impl InteractiveElement for ModelPickerButton {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.base.interactivity()
    }
}

impl StatefulInteractiveElement for ModelPickerButton {}

impl Styled for ModelPickerButton {
    fn style(&mut self) -> &mut StyleRefinement {
        self.base.style()
    }
}

impl Selectable for ModelPickerButton {
    fn selected(mut self, selected: bool) -> Self {
        self.open = selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.open
    }
}

impl DropdownMenu for ModelPickerButton {}

impl RenderOnce for ModelPickerButton {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = theme::colors(cx);
        let color = if self.open {
            colors.text_accent
        } else {
            colors.text_muted
        };
        self.base
            .debug_selector(|| "agent-model-picker".into())
            .role(Role::Button)
            .aria_label(SharedString::from(format!("Model: {}", self.label)))
            .aria_expanded(self.open)
            .flex()
            .flex_none()
            .items_center()
            .gap_0p5()
            .h(BUTTON_SIZE)
            .px_1p5()
            .rounded_sm()
            .text_size(theme::TEXT_UI_SM_SIZE)
            .text_color(color)
            .cursor_pointer()
            .hover(|style| style.bg(colors.ghost_element_hover))
            .when(self.open, |button| button.bg(colors.ghost_element_active))
            .child(self.label)
            .child(
                Icon::default()
                    .data(icons::CHEVRON_DOWN)
                    .size(theme::TEXT_UI_SM_SIZE)
                    .text_color(color),
            )
    }
}
