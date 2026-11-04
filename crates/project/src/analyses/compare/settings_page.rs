//! The Compare settings page, which the cog wheel on a Compare box shows:
//! the forska.ai projects to compare the row's answers with, the project
//! files in `projects/` but the open one's, a card each to pick, in one
//! list whoever judged: AI projects with their models, human screenings and
//! conflict resolutions, then those imported by builds before. "Import
//! Project…" top right asks for a file in the system's open dialog, a
//! forska.ai project export or a table of reviewers' decisions, writes it
//! into `projects/` as a project of the kind its name says (see
//! [`super::import_project`]) and picks it. Without app folders, as in
//! tests, the list is the seeded projects', and an import is kept in the
//! row's TOML, as builds before kept it: its card offers its kind, as the
//! file's name suggested it, to change, and a button that takes it out
//! again.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use ui::{list_page, theme};
use workspace::Item;

use super::page::kind_badge;
use super::{CompareProject, ProjectKind, import_project, listed_for};
use crate::setup::ProjectSetup;
use crate::{analyses::Analysis, app_folders::AppFolders};

/// The header's button that imports a project from a file, and what screen
/// readers call it.
pub const IMPORT_LABEL: &str = "Import Project\u{2026}";
/// The heading of the list of projects, and what screen readers call it.
pub const PROJECTS_LABEL: &str = "Projects to compare with";

/// What the page says over the projects.
const PROJECTS_DESCRIPTION: &str = "The row's answers are compared with each project picked: \
     your other projects, AI projects, human screenings and conflict resolutions alike, each of \
     the kind its rows make it. Import Project\u{2026} adds one from a forska.ai project export \
     or a table of reviewers' decisions, as a project of its own.";

/// The settings page of the Compare a row runs.
pub struct CompareSettingsPage {
    setup: ProjectSetup,
    /// The id of the row whose box opened the page.
    row: usize,
    focus_handle: FocusHandle,
    _subscriptions: [Subscription; 2],
}

impl CompareSettingsPage {
    pub fn new(setup: ProjectSetup, row: usize, _: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            _subscriptions: [
                cx.observe(&setup.levels, |_, _, cx| cx.notify()),
                cx.observe(&setup.analyses, |_, _, cx| cx.notify()),
            ],
            setup,
            row,
            focus_handle: cx.focus_handle(),
        }
    }

    /// The id of the row the page is for.
    pub fn row(&self) -> usize {
        self.row
    }

    /// Imports the files at `paths` as projects, each picked: into
    /// `projects/` as project files (see [`import_project`]), or without
    /// app folders into the row's TOML (see
    /// [`Analyses::import_projects`](crate::analyses::Analyses::import_projects)).
    pub fn import_paths(&self, paths: &[std::path::PathBuf], cx: &mut App) {
        let (analyses, row) = (self.setup.analyses.clone(), self.row);
        let Some(dir) = AppFolders::global(cx).map(AppFolders::projects) else {
            analyses.update(cx, |analyses, cx| {
                analyses.import_projects(row, paths, cx);
            });
            return;
        };
        for path in paths {
            match import_project(&dir, path) {
                Ok(file) => {
                    let id = crate::file::file_stem(&file).into();
                    analyses.update(cx, |analyses, cx| analyses.pick_compared(row, id, cx));
                }
                Err(err) => eprintln!("forska: couldn't import {}: {err}", path.display()),
            }
        }
    }

    /// Asks for the files of projects to import in the system's open
    /// dialog, and imports each, picked (see [`Self::import_paths`]).
    pub fn import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Import".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let Some(paths) = picked.await.ok().and_then(Result::ok).flatten() else {
                return;
            };
            this.update(cx, |this, cx| this.import_paths(&paths, cx))
                .ok();
        })
        .detach();
    }

    /// What the page says at the top, beside its title, while the row is
    /// there and runs Compare: the row's name.
    fn summary(&self, cx: &App) -> Option<String> {
        let runs = self.setup.analyses.read(cx).analysis(self.row) == Some(Analysis::Compare);
        let level = self.setup.levels.read(cx).level_by_id(self.row)?;
        runs.then(|| format!("Row Name: {}", level.name))
    }

    /// What the page says over the list, then the list's heading with how
    /// many are picked, then a card for each project.
    fn render_projects(&self, cx: &App) -> Vec<AnyElement> {
        let colors = theme::colors(cx);
        let listed = listed_for(&self.setup, cx);
        let analyses = self.setup.analyses.read(cx);
        let projects = analyses.compare_projects(self.row, listed);
        let picked = projects
            .iter()
            .filter(|project| analyses.is_compared(self.row, &project.id))
            .count();
        let description = div()
            .debug_selector(|| "compare-settings-description".into())
            .px_1()
            .text_size(theme::TEXT_UI_SM_SIZE)
            .text_color(colors.text_muted)
            .child(PROJECTS_DESCRIPTION);
        let heading = div()
            .flex()
            .items_center()
            .justify_between()
            .px_1()
            .text_size(theme::TEXT_UI_SM_SIZE)
            .text_color(colors.text_muted)
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(PROJECTS_LABEL),
            )
            .child(
                div()
                    .debug_selector(|| "compare-settings-count".into())
                    .child(format!("{picked} selected")),
            );
        let last = projects.len().saturating_sub(1);
        let cards: Vec<AnyElement> = projects
            .into_iter()
            .enumerate()
            .map(|(ix, project)| {
                let on = analyses.is_compared(self.row, &project.id);
                self.render_card(ix, project, on, ix == last, colors)
                    .into_any_element()
            })
            .collect();
        let list =
            list_page::group_rows("compare-settings-projects".into(), PROJECTS_LABEL, colors)
                .debug_selector(|| "compare-settings-projects".into())
                .children(cards);
        vec![
            description.into_any_element(),
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(heading)
                .child(list)
                .into_any_element(),
        ]
    }

    /// A project's card, a checkbox as a whole that picks it: its name and
    /// badges, what it judged and by whom, and any notes; for one imported,
    /// the file it came from, its kind to pick and a button that removes
    /// it.
    fn render_card(
        &self,
        ix: usize,
        project: CompareProject,
        on: bool,
        last: bool,
        colors: theme::ThemeColors,
    ) -> impl IntoElement + use<> {
        let (analyses, row) = (self.setup.analyses.clone(), self.row);
        let imported = project.file.is_some() || project.id.starts_with("imported-");
        let id = project.id.clone();
        let toggle = {
            let (analyses, id) = (analyses.clone(), id.clone());
            move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                analyses.update(cx, |analyses, cx| analyses.toggle_compared(row, &id, cx))
            }
        };
        let details = format!("Content: {} \u{b7} {}", project.content, project.judged_by);
        let kinds = imported.then(|| {
            let radios = ProjectKind::ALL.into_iter().enumerate().map(|(k, kind)| {
                let (analyses, id) = (analyses.clone(), id.clone());
                list_page::radio(
                    ElementId::NamedInteger(format!("compare-project-{ix}-kind").into(), k as u64),
                    kind.label().into(),
                    project.kind == kind,
                    colors,
                )
                .debug_selector(move || format!("compare-project-{ix}-kind-{k}"))
                .text_size(theme::TEXT_UI_SM_SIZE)
                .on_click(move |_, _, cx| {
                    // The card under the radio button would take the
                    // click too, and pick or unpick the project.
                    cx.stop_propagation();
                    analyses.update(cx, |analyses, cx| {
                        analyses.set_imported_kind(row, &id, kind, cx)
                    })
                })
            });
            div()
                .id(ElementId::NamedInteger(
                    "compare-project-kinds".into(),
                    ix as u64,
                ))
                .role(Role::RadioGroup)
                .aria_label("Kind of project")
                .flex()
                .flex_wrap()
                .items_center()
                .gap_x_4()
                .gap_y_1()
                .pt_1()
                .children(radios)
        });
        let remove = imported.then(|| {
            let (analyses, id) = (analyses.clone(), id.clone());
            list_page::text_button(
                ElementId::NamedInteger("compare-project-remove".into(), ix as u64),
                "Remove",
                colors,
            )
            .debug_selector(move || format!("compare-project-{ix}-remove"))
            .on_click(move |_, _, cx| {
                cx.stop_propagation();
                analyses.update(cx, |analyses, cx| analyses.remove_imported(row, &id, cx))
            })
        });
        div()
            .id(ElementId::NamedInteger("compare-project".into(), ix as u64))
            .debug_selector(move || format!("compare-project-{ix}"))
            .role(Role::CheckBox)
            .aria_label(project.name.clone())
            .aria_description(SharedString::from(format!(
                "{}, {details}",
                project.kind.label()
            )))
            .aria_toggled(if on { Toggled::True } else { Toggled::False })
            .focusable()
            .flex()
            .items_start()
            .gap_3()
            .px_3()
            .py_2p5()
            .cursor_pointer()
            .when(!last, |card| {
                card.border_b_1().border_color(colors.border_variant)
            })
            .hover(|style| style.bg(colors.ghost_element_hover))
            .focus_visible(|style| style.bg(colors.ghost_element_hover))
            .on_click(toggle)
            .child(
                div()
                    .debug_selector(move || format!("compare-project-{ix}-check"))
                    .pt(rems(0.1875))
                    .child(list_page::check_box(
                        if on { Toggled::True } else { Toggled::False },
                        colors,
                    )),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_x_2()
                            .gap_y_1()
                            .child(
                                div()
                                    .debug_selector(move || format!("compare-project-{ix}-name"))
                                    .text_color(colors.text)
                                    .child(project.name.clone()),
                            )
                            .child(
                                kind_badge(project.kind, colors)
                                    .debug_selector(move || format!("compare-project-{ix}-kind")),
                            )
                            .children(project.model.clone().map(|model| {
                                div()
                                    .flex_none()
                                    .px_2()
                                    .py(rems(0.0625))
                                    .rounded_full()
                                    .border_1()
                                    .border_color(colors.border)
                                    .text_size(theme::TEXT_UI_XS_SIZE)
                                    .text_color(colors.text_muted)
                                    .whitespace_nowrap()
                                    .child(model)
                            })),
                    )
                    .child(
                        div()
                            .text_size(theme::TEXT_UI_SM_SIZE)
                            .text_color(colors.text_muted)
                            .child(details),
                    )
                    .children(project.file.clone().map(|file| {
                        div()
                            .debug_selector(move || format!("compare-project-{ix}-file"))
                            .text_size(theme::TEXT_UI_SM_SIZE)
                            .text_color(colors.text_muted)
                            .child(format!("Imported from {file}"))
                    }))
                    .children(project.notes.clone().map(|notes| {
                        div()
                            .text_size(theme::TEXT_UI_SM_SIZE)
                            .text_color(colors.text_placeholder)
                            .child(notes)
                    }))
                    .children(kinds),
            )
            .children(remove)
    }
}

impl Focusable for CompareSettingsPage {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Item for CompareSettingsPage {
    fn tab_content_text(&self, _: &App) -> SharedString {
        Analysis::Compare.settings_title().into()
    }

    fn can_split(&self) -> bool {
        true
    }

    fn clone_on_split(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<Entity<Self>> {
        let (setup, row) = (self.setup.clone(), self.row);
        Some(cx.new(|cx| Self::new(setup, row, window, cx)))
    }
}

impl Render for CompareSettingsPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme::colors(cx);
        let title = Analysis::Compare.settings_title();
        let page = match self.summary(cx) {
            Some(summary) => {
                let import =
                    list_page::header_button("compare-settings-import", IMPORT_LABEL, colors)
                        .on_click(
                            cx.listener(|this, _: &ClickEvent, window, cx| this.import(window, cx)),
                        );
                list_page::render_page(
                    "compare-settings",
                    title,
                    Some(summary),
                    Some(import.into_any_element()),
                    self.render_projects(cx),
                    colors,
                )
            }
            None => list_page::render_page(
                "compare-settings",
                title,
                None,
                None,
                vec![
                    div()
                        .debug_selector(|| "compare-settings-removed".into())
                        .px_1()
                        .text_color(colors.text_muted)
                        .child(format!(
                            "The row no longer runs {}.",
                            Analysis::Compare.name()
                        ))
                        .into_any_element(),
                ],
                colors,
            ),
        };
        div()
            .id("compare-settings-page")
            .track_focus(&self.focus_handle)
            .size_full()
            .child(page)
    }
}
