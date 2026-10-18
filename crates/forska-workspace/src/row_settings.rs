//! A 🔬 row's Row Settings page, which the "Row Settings" item of the row's
//! "…" menu opens, or shows where it is open: "Row Settings: <name>", with
//! the row's name to change. A change is the row's at once, and its tab's
//! title follows. Once the row is removed, the page is "Row Settings:
//! removed", with nothing to change.

use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::*;

use crate::{
    item::Item,
    list_page, theme,
    tree::{Level, Levels},
    workspace::Workspace,
};

/// The menu item that opens the page, and its title's prefix.
pub const ROW_SETTINGS_TITLE: &str = "Row Settings";

pub struct RowSettingsPage {
    levels: Entity<Levels>,
    /// The id of the row the page is for.
    row: usize,
    focus_handle: FocusHandle,
    name: Entity<InputState>,
    _subscriptions: Vec<Subscription>,
}

impl RowSettingsPage {
    pub fn new(
        levels: Entity<Levels>,
        row: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let level_name = move |levels: &Entity<Levels>, cx: &App| {
            levels
                .read(cx)
                .level_by_id(row)
                .map(|level| level.name.clone())
        };
        let value = level_name(&levels, cx).unwrap_or_default();
        let name = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Name")
                .default_value(value)
        });
        let subscriptions = vec![
            // Typing renames the row.
            cx.subscribe(&name, |this, name, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    let value = name.read(cx).value();
                    let row = this.row;
                    this.levels
                        .update(cx, |levels, cx| levels.rename(row, value, cx));
                }
            }),
            // A rename elsewhere, as on a split's clone of the page, shows
            // here too.
            cx.observe_in(&levels, window, move |this, levels, window, cx| {
                if let Some(value) = level_name(&levels, cx)
                    && value != this.name.read(cx).value()
                {
                    this.name
                        .update(cx, |name, cx| name.set_value(value, window, cx));
                }
                cx.notify();
            }),
        ];
        Self {
            levels,
            row,
            focus_handle: cx.focus_handle(),
            name,
            _subscriptions: subscriptions,
        }
    }

    /// The id of the row the page is for.
    pub fn row(&self) -> usize {
        self.row
    }

    /// The row's name, as it is being edited.
    pub fn name(&self) -> &Entity<InputState> {
        &self.name
    }

    fn level<'a>(&self, cx: &'a App) -> Option<&'a Level> {
        self.levels.read(cx).level_by_id(self.row)
    }

    /// The row's name, under a small label.
    fn render_name(&self, colors: theme::ThemeColors) -> impl IntoElement + use<> {
        div()
            .debug_selector(|| "row-settings-name".into())
            .flex()
            .flex_col()
            .gap_2()
            .child(list_page::section_heading("Name", None, colors))
            .child(
                div()
                    .p_3()
                    .rounded(px(6.))
                    .border_1()
                    .border_color(colors.border_variant)
                    .child(Input::new(&self.name).aria_label("Name")),
            )
    }
}

/// Shows the Row Settings page of the row `row`: the open one, in the
/// active pane first, else a new one after the active pane's active tab.
pub fn open_row_settings(
    workspace: &mut Workspace,
    levels: Entity<Levels>,
    row: usize,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    workspace.show_or_add_item(
        |page: &RowSettingsPage| page.row == row,
        |window, cx| RowSettingsPage::new(levels, row, window, cx),
        window,
        cx,
    );
}

impl Focusable for RowSettingsPage {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Item for RowSettingsPage {
    fn tab_content_text(&self, cx: &App) -> SharedString {
        match self.level(cx) {
            Some(level) if level.name.is_empty() => ROW_SETTINGS_TITLE.into(),
            Some(level) => format!("{ROW_SETTINGS_TITLE}: {}", level.name).into(),
            None => format!("{ROW_SETTINGS_TITLE}: removed").into(),
        }
    }

    fn can_split(&self) -> bool {
        true
    }

    fn clone_on_split(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<Entity<Self>> {
        let (levels, row) = (self.levels.clone(), self.row);
        Some(cx.new(|cx| Self::new(levels, row, window, cx)))
    }
}

impl Render for RowSettingsPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme::colors(cx);
        let title = self.tab_content_text(cx);
        let (summary, sections) = match self.level(cx) {
            Some(level) => (
                format!("{} row", level.label()),
                vec![self.render_name(colors).into_any_element()],
            ),
            None => ("The row was removed".into(), Vec::new()),
        };
        div()
            .id("row-settings-page")
            .track_focus(&self.focus_handle)
            .size_full()
            .child(list_page::render_page(
                "row-settings",
                title,
                summary,
                None,
                sections,
                colors,
            ))
    }
}
