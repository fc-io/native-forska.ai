//! A human classification box's settings page, which the cog wheel on its
//! box shows: where its decisions come from, the sample's or a file's,
//! with the header's "Import Decisions…" or "Import Resolutions…" asking
//! for a file in the system's open dialog; for a human screening its
//! reviewers, with how each decided the records the row receives, and for
//! a conflict resolution the judges above it that it settles, a card each
//! to pick, and who settled them.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use ui::{list_page, theme};
use workspace::{Item, Workspace};

use super::{
    DEFAULT_REVIEWERS, HumanBox, HumanKind, JudgeRow, Judging, MAX_REVIEWERS, Resolver,
    judges_above,
};
use crate::{
    analyses::compare::Answer,
    reviews::Reviews,
    setup::{ProjectSetup, received_articles},
};

/// The headings of the page's sections, and what screen readers call them.
pub const SOURCE_LABEL: &str = "Decisions";
pub const REVIEWERS_LABEL: &str = "Reviewers";
pub const JUDGES_LABEL: &str = "Judges it settles";
pub const RESOLVER_LABEL: &str = "Resolved by";

/// Shows the settings page of the human classification box of the row
/// `row`, as its cog wheel does: the open one, or a new one.
pub fn open_human_settings(
    workspace: &mut Workspace,
    setup: ProjectSetup,
    row: usize,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    workspace.show_or_add_item(
        move |page: &HumanSettingsPage| page.row == row,
        move |window, cx| HumanSettingsPage::new(setup, row, window, cx),
        window,
        cx,
    );
}

/// The settings page of a human classification row's box.
pub struct HumanSettingsPage {
    setup: ProjectSetup,
    /// The id of the row whose box opened the page.
    row: usize,
    focus_handle: FocusHandle,
    _subscriptions: [Subscription; 3],
}

impl HumanSettingsPage {
    pub fn new(setup: ProjectSetup, row: usize, _: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            _subscriptions: [
                cx.observe(&setup.levels, |_, _, cx| cx.notify()),
                cx.observe(&setup.ai_classifiers, |_, _, cx| cx.notify()),
                cx.observe(&setup.human_classifiers, |_, _, cx| cx.notify()),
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

    /// The row's box, while it has one.
    fn human(&self, cx: &App) -> Option<HumanBox> {
        self.setup
            .human_classifiers
            .read(cx)
            .human(self.row)
            .cloned()
    }

    /// Changes the row's box.
    fn edit(&self, cx: &mut App, change: impl FnOnce(&mut HumanBox)) {
        let row = self.row;
        self.setup
            .human_classifiers
            .update(cx, |humans, cx| humans.edit(row, change, cx));
    }

    /// Makes the file at `path` the one the box's decisions come from, as
    /// its import button does.
    pub fn import_file(&self, path: &std::path::Path, cx: &mut App) {
        let file = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned());
        self.edit(cx, |human| human.file = file);
    }

    /// Asks for the file the box's decisions come from in the system's open
    /// dialog, and imports it.
    pub fn import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Import".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let Some(path) = picked
                .await
                .ok()
                .and_then(Result::ok)
                .flatten()
                .and_then(|paths| paths.into_iter().next())
            else {
                return;
            };
            this.update(cx, |this, cx| this.import_file(&path, cx)).ok();
        })
        .detach();
    }

    /// Where the decisions come from: the sample, or the file imported,
    /// with a button that goes back to the sample.
    fn render_source(&self, human: &HumanBox, cx: &App) -> AnyElement {
        let colors = theme::colors(cx);
        let (name, detail) = match (&human.file, human.kind) {
            (None, HumanKind::Screening) => (
                "Sample decisions".to_string(),
                "The local server's human screening of the sample articles, about a third \
                 of them left to screen.",
            ),
            (None, HumanKind::ConflictResolution) => (
                "Sample resolutions".to_string(),
                "The local server's resolutions of where the AI and the human screening \
                 disagreed, none for the records left to screen.",
            ),
            (Some(file), _) => (
                format!("Imported from {file}"),
                "Not read yet: its decisions are made up, the same each time.",
            ),
        };
        let reset = human.file.is_some().then(|| {
            let (humans, row) = (self.setup.human_classifiers.clone(), self.row);
            list_page::text_button("human-settings-sample", "Use Sample", colors)
                .debug_selector(|| "human-settings-sample".into())
                .on_click(move |_, _, cx| {
                    humans.update(cx, |humans, cx| {
                        humans.edit(row, |human| human.file = None, cx)
                    })
                })
        });
        let card = card_text(name, detail.into(), colors)
            .debug_selector(|| "human-settings-source".into());
        section(
            SOURCE_LABEL,
            list_page::group_rows("human-settings-source".into(), SOURCE_LABEL, colors).child(
                div()
                    .flex()
                    .items_start()
                    .gap_3()
                    .px_3()
                    .py_2p5()
                    .child(card)
                    .children(reset),
            ),
            colors,
        )
    }

    /// A human screening's reviewers, you among them once you have decided
    /// any record, each with how they decided the records the row receives,
    /// each article once, and for a file, how many there are, to pick.
    fn render_reviewers(&self, human: &HumanBox, cx: &App) -> AnyElement {
        let colors = theme::colors(cx);
        let list =
            list_page::group_rows("human-settings-reviewers".into(), REVIEWERS_LABEL, colors);
        let articles = received_articles(&self.setup, self.row, cx);
        let decided = self.setup.human_classifiers.read(cx).decided(self.row);
        let sample = &Reviews::sample().articles;
        let decisions: Vec<_> = articles
            .iter()
            .map(|&ix| human.decisions(&decided, &sample[ix]))
            .collect();
        let names = human.reviewers(&decided, &articles);
        let last = names.len().saturating_sub(1);
        let rows = names.into_iter().enumerate().map(|(ix, name)| {
            let answers: Vec<Answer> = decisions
                .iter()
                .filter_map(|decided| decided.iter().find(|(who, _)| *who == name))
                .map(|(_, answer)| *answer)
                .collect();
            let count = |answer| answers.iter().filter(|a| **a == answer).count();
            let tally = format!(
                "{} of {} decided: {} yes, {} no",
                answers.len(),
                articles.len(),
                count(Answer::Yes) + count(Answer::Maybe),
                count(Answer::No)
            );
            list_page::list_row(
                ElementId::NamedInteger("human-reviewer".into(), ix as u64),
                name.clone(),
                ix == last,
                colors,
            )
            .debug_selector(move || format!("human-reviewer-{ix}"))
            .child(card_text(name.to_string(), tally.into(), colors))
        });
        let list = match &human.file {
            None => list.children(rows),
            Some(_) => {
                let count = human.reviewers.unwrap_or(DEFAULT_REVIEWERS);
                let radios = (1..=MAX_REVIEWERS).map(|n| {
                    let (humans, row) = (self.setup.human_classifiers.clone(), self.row);
                    let label = if n == 1 {
                        "1 reviewer".to_string()
                    } else {
                        format!("{n} reviewers")
                    };
                    list_page::radio(
                        ElementId::NamedInteger("human-reviewers".into(), n as u64),
                        label.into(),
                        count == n,
                        colors,
                    )
                    .debug_selector(move || format!("human-reviewers-{n}"))
                    .on_click(move |_, _, cx| {
                        humans.update(cx, |humans, cx| {
                            humans.edit(row, |human| human.reviewers = Some(n), cx)
                        })
                    })
                });
                list.child(
                    div()
                        .id("human-reviewers")
                        .role(Role::RadioGroup)
                        .aria_label(REVIEWERS_LABEL)
                        .flex()
                        .flex_wrap()
                        .gap_x_4()
                        .gap_y_1()
                        .px_3()
                        .py_2p5()
                        .border_b_1()
                        .border_color(colors.border_variant)
                        .children(radios),
                )
                .children(rows)
            }
        };
        section(REVIEWERS_LABEL, list, colors)
    }

    /// A conflict resolution's judges: a card each for the AI Classifier
    /// rows and human screenings above it, to pick, those it settles
    /// checked.
    fn render_judges(&self, human: &HumanBox, cx: &App) -> AnyElement {
        let colors = theme::colors(cx);
        let judges = judges_above(&self.setup, self.row, cx);
        let settled: Vec<usize> = human
            .settled(&judges)
            .iter()
            .map(|judge| judge.row)
            .collect();
        let list = list_page::group_rows("human-settings-judges".into(), JUDGES_LABEL, colors);
        let list = if judges.is_empty() {
            list.child(
                div()
                    .debug_selector(|| "human-settings-no-judges".into())
                    .px_3()
                    .py_2p5()
                    .text_color(colors.text_muted)
                    .child("No AI Classifier or human screening is above this row."),
            )
        } else {
            let last = judges.len() - 1;
            let all: Vec<usize> = judges.iter().map(|judge| judge.row).collect();
            list.children(judges.into_iter().enumerate().map(|(ix, judge)| {
                let on = settled.contains(&judge.row);
                let (humans, row, all) =
                    (self.setup.human_classifiers.clone(), self.row, all.clone());
                let id = judge.row;
                judge_card(ix, &judge, on, ix == last, colors).on_click(move |_, _, cx| {
                    let all = all.clone();
                    humans.update(cx, |humans, cx| {
                        humans.edit(
                            row,
                            |human| {
                                let mut rows = human.settles.clone().unwrap_or(all);
                                if on {
                                    rows.retain(|settled| *settled != id);
                                } else if !rows.contains(&id) {
                                    rows.push(id);
                                }
                                human.settles = Some(rows);
                            },
                            cx,
                        )
                    })
                })
            }))
        };
        section(JUDGES_LABEL, list, colors)
    }

    /// Who settled a conflict resolution's conflicts, to pick.
    fn render_resolver(&self, human: &HumanBox, cx: &App) -> AnyElement {
        let colors = theme::colors(cx);
        let picked = human.resolved_by.unwrap_or_default();
        let radios = Resolver::ALL.into_iter().enumerate().map(|(ix, resolver)| {
            let (humans, row) = (self.setup.human_classifiers.clone(), self.row);
            list_page::radio(
                ElementId::NamedInteger("human-resolver".into(), ix as u64),
                resolver.label().into(),
                picked == resolver,
                colors,
            )
            .debug_selector(move || format!("human-resolver-{ix}"))
            .on_click(move |_, _, cx| {
                humans.update(cx, |humans, cx| {
                    humans.edit(row, |human| human.resolved_by = Some(resolver), cx)
                })
            })
        });
        let list = list_page::group_rows("human-settings-resolver".into(), RESOLVER_LABEL, colors)
            .child(
                div()
                    .id("human-resolvers")
                    .role(Role::RadioGroup)
                    .aria_label(RESOLVER_LABEL)
                    .flex()
                    .flex_wrap()
                    .gap_x_4()
                    .gap_y_1()
                    .px_3()
                    .py_2p5()
                    .children(radios),
            );
        section(RESOLVER_LABEL, list, colors)
    }
}

/// A section: its heading over `list`.
fn section(label: &'static str, list: Stateful<Div>, colors: theme::ThemeColors) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(list_page::group_label(label, colors))
        .child(list)
        .into_any_element()
}

/// A card's text: its name over a muted line.
fn card_text(name: String, detail: SharedString, colors: theme::ThemeColors) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap_0p5()
        .child(div().text_color(colors.text).child(name))
        .child(
            div()
                .text_size(theme::TEXT_UI_SM_SIZE)
                .text_color(colors.text_muted)
                .child(detail),
        )
}

/// What a judge is, under its name: the AI Classifiers with their prompts
/// and model, or a human screening with its reviewers, you among them once
/// you have decided any record.
pub(super) fn judge_detail(judge: &JudgeRow) -> String {
    match &judge.judging {
        Judging::Ai { model, prompts } => {
            let plural = if *prompts == 1 { "" } else { "s" };
            let model = model.as_deref().unwrap_or("the Project Settings model");
            format!("AI Classifiers \u{b7} {prompts} prompt{plural} \u{b7} {model}")
        }
        Judging::Human(human, decided) => {
            let reviewers = human.reviewer_names().len() + usize::from(!decided.is_empty());
            let plural = if reviewers == 1 { "" } else { "s" };
            format!("{} \u{b7} {reviewers} reviewer{plural}", human.kind.name())
        }
    }
}

/// A judge's card, a checkbox as a whole that picks it.
fn judge_card(
    ix: usize,
    judge: &JudgeRow,
    on: bool,
    last: bool,
    colors: theme::ThemeColors,
) -> Stateful<Div> {
    let toggled = if on { Toggled::True } else { Toggled::False };
    let detail = judge_detail(judge);
    div()
        .id(ElementId::NamedInteger("human-judge".into(), ix as u64))
        .debug_selector(move || format!("human-judge-{ix}"))
        .role(Role::CheckBox)
        .aria_label(judge.name.clone())
        .aria_description(SharedString::from(detail.clone()))
        .aria_toggled(toggled)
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
        .child(
            div()
                .pt(rems(0.1875))
                .child(list_page::check_box(toggled, colors)),
        )
        .child(card_text(judge.name.to_string(), detail.into(), colors))
}

impl Focusable for HumanSettingsPage {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Item for HumanSettingsPage {
    fn tab_content_text(&self, cx: &App) -> SharedString {
        self.human(cx)
            .map_or("Human classification settings", |human| {
                human.kind.settings_title()
            })
            .into()
    }

    fn can_split(&self) -> bool {
        true
    }

    fn clone_on_split(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<Entity<Self>> {
        let (setup, row) = (self.setup.clone(), self.row);
        Some(cx.new(|cx| Self::new(setup, row, window, cx)))
    }
}

impl Render for HumanSettingsPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme::colors(cx);
        let title = self.tab_content_text(cx);
        let level = self.setup.levels.read(cx).level_by_id(self.row).cloned();
        let page = match (self.human(cx), level) {
            (Some(human), Some(level)) => {
                let import = list_page::header_button(
                    "human-settings-import",
                    human.kind.import_label(),
                    colors,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.import(window, cx)));
                let mut sections = vec![self.render_source(&human, cx)];
                match human.kind {
                    HumanKind::Screening => sections.push(self.render_reviewers(&human, cx)),
                    HumanKind::ConflictResolution => {
                        sections.push(self.render_judges(&human, cx));
                        sections.push(self.render_resolver(&human, cx));
                    }
                }
                list_page::render_page(
                    "human-settings",
                    title,
                    Some(format!("Row Name: {}", level.name)),
                    Some(import.into_any_element()),
                    sections,
                    colors,
                )
            }
            _ => list_page::render_page(
                "human-settings",
                title,
                None,
                None,
                vec![
                    div()
                        .debug_selector(|| "human-settings-removed".into())
                        .px_1()
                        .text_color(colors.text_muted)
                        .child("The row no longer holds a human classification.")
                        .into_any_element(),
                ],
                colors,
            ),
        };
        div()
            .id("human-settings-page")
            .track_focus(&self.focus_handle)
            .size_full()
            .child(page)
    }
}
