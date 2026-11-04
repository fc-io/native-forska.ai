//! A 🔬 row's Row Settings page, which the "Row Settings" item of the row's
//! "…" menu opens, or shows where it is open, as does a click on one of an
//! inserted row's add boxes, once it has made the row that type: "Row
//! Settings: <name>", with the row's name to change, under "Row Name", and,
//! on every row but the data sources', its type: AI Classifier, Human
//! classification or Analysis or transformation. An AI Classifier row's page
//! then shows what its AI Classifier page does: the new prompts being
//! written, with "Add Prompt" right of their heading, and the saved
//! prompts, each with a switch that includes it in the row; a human
//! classification row's what its Human classification page does: the kinds
//! of box, each with a switch that gives the row one; an Analysis or
//! transformation row's what its Analysis or transformation page does: the
//! analyses, each with a switch that makes the row run it. Changes
//! are the row's at once, and the tab's title follows its name. Once the
//! row is removed, the page is "Row Settings: removed", with nothing to
//! change.

use gpui_kit::component::IndexPath;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::select::{SearchableVec, Select, SelectEvent, SelectState};
use gpui_kit::*;
use ui::{list_page, select, theme};
use workspace::{Item, Workspace};

use crate::{
    ai_classifiers, analyses, human_classifiers,
    level::{Level, LevelKind, Levels},
    setup::ProjectSetup,
};

/// The menu item that opens the page, and its title's prefix.
pub const ROW_SETTINGS_TITLE: &str = "Row Settings";
/// The row's name field: its heading, what screen readers call it, and
/// what it shows while empty.
pub const ROW_NAME_FIELD_LABEL: &str = "Row Name";

/// The types the type select offers, by their pages' titles.
pub const ROW_TYPES: [LevelKind; 3] = [
    LevelKind::AiClassifiers,
    LevelKind::HumanClassifiers,
    LevelKind::AiAnalysis,
];

type TypeSelect = SelectState<SearchableVec<SharedString>>;

pub struct RowSettingsPage {
    setup: ProjectSetup,
    /// The id of the row the page is for.
    row: usize,
    focus_handle: FocusHandle,
    name: Entity<InputState>,
    row_type: Entity<TypeSelect>,
    _subscriptions: Vec<Subscription>,
}

impl RowSettingsPage {
    pub fn new(
        setup: ProjectSetup,
        row: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let levels = setup.levels.clone();
        let level = move |levels: &Entity<Levels>, cx: &App| {
            levels
                .read(cx)
                .level_by_id(row)
                .map(|level| (level.name.clone(), type_index(level.kind)))
        };
        let (value, picked) = level(&levels, cx).unwrap_or_default();
        let name = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(ROW_NAME_FIELD_LABEL)
                .default_value(value)
        });
        let titles = ROW_TYPES.map(|kind| SharedString::from(kind.page_title()));
        let row_type =
            cx.new(|cx| SelectState::new(SearchableVec::new(titles.to_vec()), picked, window, cx));
        if picked == type_index(Some(LevelKind::AiClassifiers)) {
            ensure_draft(&setup, window, cx);
        }
        let subscriptions = vec![
            // Typing renames the row.
            cx.subscribe(&name, |this, name, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    let value = name.read(cx).value();
                    let row = this.row;
                    this.setup
                        .levels
                        .update(cx, |levels, cx| levels.rename(row, value, cx));
                }
            }),
            // Picking a type makes the row one.
            cx.subscribe_in(
                &row_type,
                window,
                |this, _, event: &SelectEvent<SearchableVec<SharedString>>, window, cx| {
                    let SelectEvent::Confirm(Some(title)) = event else {
                        return;
                    };
                    let Some(kind) = ROW_TYPES
                        .into_iter()
                        .find(|kind| kind.page_title() == title.as_ref())
                    else {
                        return;
                    };
                    if kind == LevelKind::AiClassifiers {
                        ensure_draft(&this.setup, window, cx);
                    }
                    let row = this.row;
                    this.setup
                        .levels
                        .update(cx, |levels, cx| levels.set_kind(row, kind, cx));
                },
            ),
            // A change elsewhere, as on a split's clone of the page or an add
            // box on the 🔬 page, shows here too.
            cx.observe_in(&levels, window, move |this, levels, window, cx| {
                if let Some((value, picked)) = level(&levels, cx) {
                    if value != this.name.read(cx).value() {
                        this.name
                            .update(cx, |name, cx| name.set_value(value, window, cx));
                    }
                    if this.row_type.read(cx).selected_index(cx) != picked {
                        if picked == type_index(Some(LevelKind::AiClassifiers)) {
                            ensure_draft(&this.setup, window, cx);
                        }
                        this.row_type.update(cx, |select, cx| {
                            select.set_selected_index(picked, window, cx)
                        });
                    }
                }
                cx.notify();
            }),
            cx.observe(&setup.ai_classifiers, |_, _, cx| cx.notify()),
            cx.observe(&setup.human_classifiers, |_, _, cx| cx.notify()),
            cx.observe(&setup.analyses, |_, _, cx| cx.notify()),
        ];
        Self {
            setup,
            row,
            focus_handle: cx.focus_handle(),
            name,
            row_type,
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

    /// The row's type, as picked.
    pub fn row_type(&self) -> &Entity<TypeSelect> {
        &self.row_type
    }

    fn level<'a>(&self, cx: &'a App) -> Option<&'a Level> {
        self.setup.levels.read(cx).level_by_id(self.row)
    }

    /// The row's name, in a card under its heading.
    fn render_name(&self, colors: theme::ThemeColors) -> impl IntoElement + use<> {
        section(
            "row-settings-name",
            ROW_NAME_FIELD_LABEL,
            Input::new(&self.name)
                .aria_label(ROW_NAME_FIELD_LABEL)
                .into_any_element(),
            colors,
        )
    }

    /// The row's type, picked in a select in a card under its heading.
    fn render_type(&self, colors: theme::ThemeColors) -> impl IntoElement + use<> {
        section(
            "row-settings-type",
            "Type",
            div()
                .debug_selector(|| "row-settings-type-select".into())
                .w(select::WIDTH)
                .child(select::button(
                    Select::new(&self.row_type)
                        .accessibility_label("Type")
                        .placeholder("Pick a type"),
                    colors,
                ))
                .into_any_element(),
            colors,
        )
    }
}

/// Where a select picks a type: its row in [`ROW_TYPES`], if it has one of
/// them.
fn type_index(kind: Option<LevelKind>) -> Option<IndexPath> {
    let ix = ROW_TYPES
        .iter()
        .position(|row_type| Some(*row_type) == kind)?;
    Some(IndexPath::default().row(ix))
}

/// Makes sure there is a prompt to write, as the AI Classifier page does.
fn ensure_draft(setup: &ProjectSetup, window: &mut Window, cx: &mut App) {
    setup
        .ai_classifiers
        .update(cx, |classifiers, cx| classifiers.ensure_draft(window, cx));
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

/// Shows the Row Settings page of the row `row`: the open one, in the
/// active pane first, else a new one after the active pane's active tab.
pub fn open_row_settings(
    workspace: &mut Workspace,
    setup: ProjectSetup,
    row: usize,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    workspace.show_or_add_item(
        |page: &RowSettingsPage| page.row == row,
        |window, cx| RowSettingsPage::new(setup, row, window, cx),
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
        let (setup, row) = (self.setup.clone(), self.row);
        Some(cx.new(|cx| Self::new(setup, row, window, cx)))
    }
}

impl Render for RowSettingsPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme::colors(cx);
        let title = self.tab_content_text(cx);
        let classifiers = &self.setup.ai_classifiers;
        // The title alone heads the page: the row's name, or that it was
        // removed.
        let mut sections = Vec::new();
        if let Some(kind) = self.level(cx).map(|level| level.kind) {
            sections.push(self.render_name(colors).into_any_element());
            if kind != Some(LevelKind::DataSources) {
                sections.push(self.render_type(colors).into_any_element());
            }
            match kind {
                Some(LevelKind::AiClassifiers) => {
                    sections.extend(ai_classifiers::render_sections(classifiers, self.row, cx))
                }
                Some(LevelKind::HumanClassifiers) => sections.extend(
                    human_classifiers::render_sections(&self.setup.human_classifiers, self.row, cx),
                ),
                Some(LevelKind::AiAnalysis) => sections.extend(analyses::render_sections(
                    &self.setup.analyses,
                    self.row,
                    cx,
                )),
                _ => {}
            }
        }
        div()
            .id("row-settings-page")
            .track_focus(&self.focus_handle)
            .size_full()
            .child(list_page::render_page(
                "row-settings",
                title,
                None,
                None,
                sections,
                colors,
            ))
    }
}
