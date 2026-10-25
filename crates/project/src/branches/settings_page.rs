//! A 🔬 branch's Branch Settings page, which the "Branch Settings" item of
//! a row's "…" menu opens for the branch whose tab the row is on, or Branch
//! 1 for a row in no set of tabs, or shows where it is open: "Branch
//! Settings: <name>", with the branch's name to change, under "Branch Name",
//! and the rows it holds. While its set has another tab, it has a "Remove
//! Branch" button top right, which removes the tab and its rows, as the
//! close button on the tab does; a set left with one tab gives way to that
//! tab's rows. Changes are the branch's at once, and the tab's title follows
//! its name. Once the branch is removed, either way, the page is "Branch
//! Settings: removed", with nothing to change.

use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::*;
use ui::{list_page, theme};
use workspace::{Item, Workspace};

use crate::{
    branches::Branch,
    level::{Level, Levels},
    setup::ProjectSetup,
};

/// The menu item that opens the page, and its title's prefix.
pub const BRANCH_SETTINGS_TITLE: &str = "Branch Settings";
/// The branch's name field: its heading, what screen readers call it, and
/// what it shows while empty.
pub const BRANCH_NAME_FIELD_LABEL: &str = "Branch Name";
/// The button that removes the branch.
pub const REMOVE_BRANCH_LABEL: &str = "Remove Branch";

pub struct BranchSettingsPage {
    setup: ProjectSetup,
    /// The id of the branch the page is for.
    branch: usize,
    focus_handle: FocusHandle,
    name: Entity<InputState>,
    _subscriptions: Vec<Subscription>,
}

impl BranchSettingsPage {
    pub fn new(
        setup: ProjectSetup,
        branch: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let levels = setup.levels.clone();
        let name_of = move |levels: &Entity<Levels>, cx: &App| {
            let branch = levels.read(cx).tree().branch_by_id(branch)?;
            Some(branch.name.clone())
        };
        let value = name_of(&levels, cx).unwrap_or_default();
        let name = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(BRANCH_NAME_FIELD_LABEL)
                .default_value(value)
        });
        let subscriptions = vec![
            // Typing renames the branch.
            cx.subscribe(&name, |this, name, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    let value = name.read(cx).value();
                    let branch = this.branch;
                    this.setup
                        .levels
                        .update(cx, |levels, cx| levels.rename_branch(branch, value, cx));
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
            branch,
            focus_handle: cx.focus_handle(),
            name,
            _subscriptions: subscriptions,
        }
    }

    /// The id of the branch the page is for.
    pub fn branch(&self) -> usize {
        self.branch
    }

    /// The branch's name, as it is being edited.
    pub fn name(&self) -> &Entity<InputState> {
        &self.name
    }

    /// The branch the page is for, if it is still there.
    fn shown_branch<'a>(&self, cx: &'a App) -> Option<&'a Branch<Level>> {
        self.setup.levels.read(cx).tree().branch_by_id(self.branch)
    }

    /// Whether the branch can be removed: its set has another tab.
    fn removable(&self, cx: &App) -> bool {
        self.setup
            .levels
            .read(cx)
            .tree()
            .can_remove_branch(self.branch)
    }

    /// Removes the branch, as its "Remove Branch" button does.
    pub fn remove_branch(&mut self, cx: &mut Context<Self>) {
        let branch = self.branch;
        self.setup
            .levels
            .update(cx, |levels, cx| levels.remove_branch(branch, cx));
    }

    /// The branch's name, in a card under its heading.
    fn render_name(&self, colors: theme::ThemeColors) -> impl IntoElement + use<> {
        section(
            "branch-settings-name",
            BRANCH_NAME_FIELD_LABEL,
            Input::new(&self.name)
                .aria_label(BRANCH_NAME_FIELD_LABEL)
                .into_any_element(),
            colors,
        )
    }

    /// The names of the rows the branch holds, in every tab of the sets in
    /// it, from the top, one a line.
    fn render_rows(&self, branch: &Branch<Level>, cx: &App) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        let names: Vec<SharedString> = branch
            .rows()
            .iter()
            .map(|level| level.name.clone())
            .collect();
        let rows = div()
            .id("branch-settings-row-list")
            .role(Role::List)
            .aria_label("Rows")
            .flex()
            .flex_col()
            .gap_1()
            .children(names.into_iter().enumerate().map(|(ix, name)| {
                div()
                    .id(("branch-settings-row", ix))
                    .debug_selector(move || format!("branch-settings-row-{ix}"))
                    .role(Role::ListItem)
                    .aria_label(name.clone())
                    .text_color(colors.text)
                    .child(name)
            }));
        section(
            "branch-settings-rows",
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

/// Shows the Branch Settings page of the branch `branch`: the open one, in the
/// active pane first, else a new one after the active pane's active tab.
pub fn open_branch_settings(
    workspace: &mut Workspace,
    setup: ProjectSetup,
    branch: usize,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    workspace.show_or_add_item(
        |page: &BranchSettingsPage| page.branch == branch,
        |window, cx| BranchSettingsPage::new(setup, branch, window, cx),
        window,
        cx,
    );
}

impl Focusable for BranchSettingsPage {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Item for BranchSettingsPage {
    fn tab_content_text(&self, cx: &App) -> SharedString {
        match self.shown_branch(cx) {
            Some(branch) if branch.name.is_empty() => BRANCH_SETTINGS_TITLE.into(),
            Some(branch) => format!("{BRANCH_SETTINGS_TITLE}: {}", branch.name).into(),
            None => format!("{BRANCH_SETTINGS_TITLE}: removed").into(),
        }
    }

    fn can_split(&self) -> bool {
        true
    }

    fn clone_on_split(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<Entity<Self>> {
        let (setup, branch) = (self.setup.clone(), self.branch);
        Some(cx.new(|cx| Self::new(setup, branch, window, cx)))
    }
}

impl Render for BranchSettingsPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme::colors(cx);
        let title = self.tab_content_text(cx);
        // The title alone heads the page: the branch's name, or that it was
        // removed.
        let mut sections = Vec::new();
        let mut button = None;
        if let Some(branch) = self.shown_branch(cx).cloned() {
            sections.push(self.render_name(colors).into_any_element());
            sections.push(self.render_rows(&branch, cx).into_any_element());
            if self.removable(cx) {
                button = Some(
                    list_page::text_button("branch-settings-remove", REMOVE_BRANCH_LABEL, colors)
                        .debug_selector(|| "branch-settings-remove".into())
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            // The page keeps the focus as the button goes.
                            window.focus(&this.focus_handle, cx);
                            this.remove_branch(cx)
                        }))
                        .into_any_element(),
                );
            }
        }
        div()
            .id("branch-settings-page")
            .track_focus(&self.focus_handle)
            .size_full()
            .child(list_page::render_page(
                "branch-settings",
                title,
                None,
                button,
                sections,
                colors,
            ))
    }
}
