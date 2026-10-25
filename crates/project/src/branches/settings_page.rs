//! A 🔬 branch's Branch Settings page, which the "Branch Settings" item of
//! a row's "…" menu opens for the group whose tab the row is on, or Branch
//! 1 for a row in no set of tabs, or shows where it is open: "Branch
//! Settings: <name>", with the group's name to change, under "Branch Name",
//! and the rows it holds. While its set has another tab, it has a "Remove
//! Branch" button top right, which removes the tab and its rows, as the
//! close button on the tab does; a set left with one tab gives way to that
//! tab's rows. Changes are the group's at once, and the tab's title follows
//! its name. Once the group is removed, either way, the page is "Branch
//! Settings: removed", with nothing to change.

use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::*;
use ui::{list_page, theme};
use workspace::{Item, Workspace};

use crate::{
    branches::Group,
    level::{Level, Levels},
    setup::ProjectSetup,
};

/// The menu item that opens the page, and its title's prefix.
pub const GROUP_SETTINGS_TITLE: &str = "Branch Settings";
/// The group's name field: its heading, what screen readers call it, and
/// what it shows while empty.
pub const GROUP_NAME_FIELD_LABEL: &str = "Branch Name";
/// The button that removes the group.
pub const REMOVE_GROUP_LABEL: &str = "Remove Branch";

pub struct GroupSettingsPage {
    setup: ProjectSetup,
    /// The id of the group the page is for.
    group: usize,
    focus_handle: FocusHandle,
    name: Entity<InputState>,
    _subscriptions: Vec<Subscription>,
}

impl GroupSettingsPage {
    pub fn new(
        setup: ProjectSetup,
        group: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let levels = setup.levels.clone();
        let name_of = move |levels: &Entity<Levels>, cx: &App| {
            let group = levels.read(cx).tree().group_by_id(group)?;
            Some(group.name.clone())
        };
        let value = name_of(&levels, cx).unwrap_or_default();
        let name = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(GROUP_NAME_FIELD_LABEL)
                .default_value(value)
        });
        let subscriptions = vec![
            // Typing renames the group.
            cx.subscribe(&name, |this, name, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    let value = name.read(cx).value();
                    let group = this.group;
                    this.setup
                        .levels
                        .update(cx, |levels, cx| levels.rename_group(group, value, cx));
                }
            }),
            // A change elsewhere, as on a split's clone of the page or in the
            // TOML, shows here too.
            cx.observe_in(&levels, window, move |this, levels, window, cx| {
                if let Some(value) = name_of(&levels, cx)
                    && value != this.name.read(cx).value()
                {
                    this.name
                        .update(cx, |name, cx| name.set_value(value, window, cx));
                }
                cx.notify();
            }),
        ];
        Self {
            setup,
            group,
            focus_handle: cx.focus_handle(),
            name,
            _subscriptions: subscriptions,
        }
    }

    /// The id of the group the page is for.
    pub fn group(&self) -> usize {
        self.group
    }

    /// The group's name, as it is being edited.
    pub fn name(&self) -> &Entity<InputState> {
        &self.name
    }

    /// The group the page is for, if it is still there.
    fn shown_group<'a>(&self, cx: &'a App) -> Option<&'a Group<Level>> {
        self.setup.levels.read(cx).tree().group_by_id(self.group)
    }

    /// Whether the group can be removed: its set has another tab.
    fn removable(&self, cx: &App) -> bool {
        self.setup
            .levels
            .read(cx)
            .tree()
            .can_remove_group(self.group)
    }

    /// Removes the group, as its "Remove Branch" button does.
    pub fn remove_group(&mut self, cx: &mut Context<Self>) {
        let group = self.group;
        self.setup
            .levels
            .update(cx, |levels, cx| levels.remove_group(group, cx));
    }

    /// The group's name, in a card under its heading.
    fn render_name(&self, colors: theme::ThemeColors) -> impl IntoElement + use<> {
        section(
            "group-settings-name",
            GROUP_NAME_FIELD_LABEL,
            Input::new(&self.name)
                .aria_label(GROUP_NAME_FIELD_LABEL)
                .into_any_element(),
            colors,
        )
    }

    /// The names of the rows the group holds, in every tab of the sets in
    /// it, from the top, one a line.
    fn render_rows(&self, group: &Group<Level>, cx: &App) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        let names: Vec<SharedString> = group
            .rows()
            .iter()
            .map(|level| level.name.clone())
            .collect();
        let rows = div()
            .id("group-settings-row-list")
            .role(Role::List)
            .aria_label("Rows")
            .flex()
            .flex_col()
            .gap_1()
            .children(names.into_iter().enumerate().map(|(ix, name)| {
                div()
                    .id(("group-settings-row", ix))
                    .debug_selector(move || format!("group-settings-row-{ix}"))
                    .role(Role::ListItem)
                    .aria_label(name.clone())
                    .text_color(colors.text)
                    .child(name)
            }));
        section(
            "group-settings-rows",
            "Rows",
            rows.into_any_element(),
            colors,
        )
    }
}

/// A section of the page: `title` over `field` in a card, `name` its
/// selector.
fn section(
    name: &'static str,
    title: &'static str,
    field: AnyElement,
    colors: theme::ThemeColors,
) -> impl IntoElement + use<> {
    div()
        .debug_selector(move || name.into())
        .flex()
        .flex_col()
        .gap_2()
        .child(list_page::section_heading(title, None, colors))
        .child(
            div()
                .debug_selector(move || format!("{name}-field"))
                .p_3()
                .rounded(rems(0.375))
                .border_1()
                .border_color(colors.border_variant)
                .child(field),
        )
}

/// Shows the Branch Settings page of the group `group`: the open one, in the
/// active pane first, else a new one after the active pane's active tab.
pub fn open_group_settings(
    workspace: &mut Workspace,
    setup: ProjectSetup,
    group: usize,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    workspace.show_or_add_item(
        |page: &GroupSettingsPage| page.group == group,
        |window, cx| GroupSettingsPage::new(setup, group, window, cx),
        window,
        cx,
    );
}

impl Focusable for GroupSettingsPage {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Item for GroupSettingsPage {
    fn tab_content_text(&self, cx: &App) -> SharedString {
        match self.shown_group(cx) {
            Some(group) if group.name.is_empty() => GROUP_SETTINGS_TITLE.into(),
            Some(group) => format!("{GROUP_SETTINGS_TITLE}: {}", group.name).into(),
            None => format!("{GROUP_SETTINGS_TITLE}: removed").into(),
        }
    }

    fn can_split(&self) -> bool {
        true
    }

    fn clone_on_split(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<Entity<Self>> {
        let (setup, group) = (self.setup.clone(), self.group);
        Some(cx.new(|cx| Self::new(setup, group, window, cx)))
    }
}

impl Render for GroupSettingsPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme::colors(cx);
        let title = self.tab_content_text(cx);
        // The title alone heads the page: the group's name, or that it was
        // removed.
        let mut sections = Vec::new();
        let mut button = None;
        if let Some(group) = self.shown_group(cx).cloned() {
            sections.push(self.render_name(colors).into_any_element());
            sections.push(self.render_rows(&group, cx).into_any_element());
            if self.removable(cx) {
                button = Some(
                    list_page::text_button("group-settings-remove", REMOVE_GROUP_LABEL, colors)
                        .debug_selector(|| "group-settings-remove".into())
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            // The page keeps the focus as the button goes.
                            window.focus(&this.focus_handle, cx);
                            this.remove_group(cx)
                        }))
                        .into_any_element(),
                );
            }
        }
        div()
            .id("group-settings-page")
            .track_focus(&self.focus_handle)
            .size_full()
            .child(list_page::render_page(
                "group-settings",
                title,
                None,
                button,
                sections,
                colors,
            ))
    }
}
