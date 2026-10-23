//! An analysis's settings page, such as "AI filter settings", which the cog
//! wheel on its box on an AI analysis row shows, as does the "…" menu's
//! item of the same name: the AI Classifiers added on the 🔬 page, the
//! prompts its AI Classifier rows include, each named by its heading over
//! the name of its row. They are listed by the group whose tab their row is
//! on, under the group's name, in the order of the groups and of the rows;
//! with only the default group, they are listed without a name. Each has
//! on its right a checkbox for each answer its prompt allows, which picks
//! the answers the AI filter keeps: a record is kept when each AI
//! Classifier gives it an answer picked, or any answer where none is. A
//! prompt whose answers are any text, or whole numbers in a range of more
//! than twenty, says instead that every answer is kept. The answers picked
//! live in the [`Analyses`] entity, by the row's id. Once the row no longer
//! runs the analysis, the page says so. Nothing here talks to the API.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use ui::{list_page, theme};
use workspace::{Item, Workspace};

use crate::{
    ai_classifiers::Classifications,
    analyses::{Analyses, Analysis, ClassifierId},
    level::LevelKind,
    setup::ProjectSetup,
};

/// What screen readers call the page's list, or each group's list in it.
pub const CLASSIFIERS_LABEL: &str = "AI Classifiers";
/// What the page says while no AI Classifier is added.
pub const NO_CLASSIFIERS_TEXT: &str = "No AI Classifiers added yet.";
/// What screen readers call an AI Classifier's checkboxes.
pub const KEEP_LABEL: &str = "Answers to keep";
/// What the page says over the AI Classifiers.
pub const KEEP_DESCRIPTION: &str = "Pick the answers to keep. A record is kept when each AI \
     Classifier gives it an answer picked, or any answer where none is.";

/// An AI Classifier on the 🔬 page: a prompt an AI Classifier row includes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Classifier {
    /// The id of the row that includes it.
    pub row: usize,
    pub row_name: SharedString,
    pub prompt: SharedString,
    /// Its prompt's heading, or the start of its text, as its box shows it.
    pub title: SharedString,
    /// Its prompt's answer type, such as `'yes' | 'no' | 'maybe'`.
    pub answer_type: Option<SharedString>,
    /// The answers to pick from, if it offers any (see
    /// [`Classifications::answers`]).
    pub answers: Option<Vec<SharedString>>,
}

impl Classifier {
    pub fn id(&self) -> ClassifierId {
        ClassifierId {
            row: self.row,
            prompt: self.prompt.clone(),
        }
    }

    /// What it says in place of checkboxes when it offers no answers to
    /// pick: what its answers are, and that every one is kept.
    pub fn every_answer_text(&self) -> String {
        let answer_type = self.answer_type.as_deref();
        let answers = match Classifications::parse(answer_type) {
            Some(Classifications::AnyText) => "Any text".to_string(),
            Some(Classifications::Range { from, to }) => match (from, to) {
                (Some(from), Some(to)) => {
                    format!("Whole numbers from {} to {}", from.min(to), from.max(to))
                }
                (Some(from), None) => format!("Whole numbers from {from}"),
                (None, Some(to)) => format!("Whole numbers up to {to}"),
                (None, None) => "Any whole number".into(),
            },
            _ => answer_type.unwrap_or_default().to_string(),
        };
        format!("{answers}: every answer is kept")
    }
}

/// The AI Classifiers whose rows are on one group's tab.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClassifierGroup {
    pub id: usize,
    pub name: SharedString,
    pub classifiers: Vec<Classifier>,
}

/// The AI Classifiers added on the 🔬 page, by the group whose tab their
/// row is on: the groups in their order, each holding any, and in each the
/// rows from the top, each row's in the AI Classifier page's order.
pub fn classifiers_by_group(setup: &ProjectSetup, cx: &App) -> Vec<ClassifierGroup> {
    let tree = setup.levels.read(cx).tree();
    let prompts = setup.ai_classifiers.read(cx);
    let mut groups: Vec<ClassifierGroup> = tree
        .groups()
        .into_iter()
        .map(|group| ClassifierGroup {
            id: group.id,
            name: group.name.clone(),
            classifiers: Vec::new(),
        })
        .collect();
    for level in tree.rows() {
        if level.kind != Some(LevelKind::AiClassifiers) {
            continue;
        }
        let Some(id) = tree.group_of_row(level.id).map(|group| group.id) else {
            continue;
        };
        let Some(group) = groups.iter_mut().find(|group| group.id == id) else {
            continue;
        };
        group
            .classifiers
            .extend(prompts.included_prompts(level.id).map(|prompt| Classifier {
                row: level.id,
                row_name: level.name.clone(),
                prompt: prompt.id.clone(),
                title: prompt.title(),
                answer_type: prompt.answer_type.clone(),
                answers: prompt.answers(),
            }));
    }
    groups.retain(|group| !group.classifiers.is_empty());
    groups
}

/// The settings page of the analysis an AI analysis row runs.
pub struct AnalysisSettingsPage {
    setup: ProjectSetup,
    /// The id of the row whose box opened the page.
    row: usize,
    analysis: Analysis,
    focus_handle: FocusHandle,
    _observe: [Subscription; 3],
}

impl AnalysisSettingsPage {
    pub fn new(
        setup: ProjectSetup,
        row: usize,
        analysis: Analysis,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            _observe: [
                cx.observe(&setup.levels, |_, _, cx| cx.notify()),
                cx.observe(&setup.analyses, |_, _, cx| cx.notify()),
                cx.observe(&setup.ai_classifiers, |_, _, cx| cx.notify()),
            ],
            setup,
            row,
            analysis,
            focus_handle: cx.focus_handle(),
        }
    }

    /// The id of the row the page is for.
    pub fn row(&self) -> usize {
        self.row
    }

    /// The analysis whose settings it shows.
    pub fn analysis(&self) -> Analysis {
        self.analysis
    }

    /// The row's name, while it is there and runs the analysis.
    fn row_name(&self, cx: &App) -> Option<SharedString> {
        let runs = self.setup.analyses.read(cx).analysis(self.row) == Some(self.analysis);
        let level = self.setup.levels.read(cx).level_by_id(self.row)?;
        runs.then(|| level.name.clone())
    }

    /// What the answers are for, then the AI Classifiers, a list for each
    /// group, its name over it while there are groups besides the default.
    fn render_classifiers(&self, cx: &App) -> Vec<AnyElement> {
        let colors = theme::colors(cx);
        let groups = classifiers_by_group(&self.setup, cx);
        if groups.is_empty() {
            return vec![
                div()
                    .debug_selector(|| "analysis-settings-empty".into())
                    .px_1()
                    .text_color(colors.text_muted)
                    .child(NO_CLASSIFIERS_TEXT)
                    .into_any_element(),
            ];
        }
        let named = self.setup.levels.read(cx).group_count() > 1;
        let analyses = &self.setup.analyses;
        let description = div()
            .debug_selector(|| "analysis-settings-description".into())
            .px_1()
            .text_size(theme::TEXT_UI_SM_SIZE)
            .text_color(colors.text_muted)
            .child(KEEP_DESCRIPTION)
            .into_any_element();
        let lists = groups.into_iter().enumerate().map(|(gx, group)| {
            let label: SharedString = if named {
                format!("{CLASSIFIERS_LABEL} in {}", group.name).into()
            } else {
                CLASSIFIERS_LABEL.into()
            };
            let last = group.classifiers.len() - 1;
            let rows = group
                .classifiers
                .into_iter()
                .enumerate()
                .map(|(ix, classifier)| {
                    let place = ClassifierPlace {
                        gx,
                        ix,
                        last: ix == last,
                    };
                    render_classifier(place, classifier, self.row, analyses, colors, cx)
                });
            div()
                .debug_selector(move || format!("analysis-settings-group-{gx}"))
                .flex()
                .flex_col()
                .gap_2()
                .when(named, |section| {
                    section.child(
                        list_page::group_label(group.name, colors)
                            .debug_selector(move || format!("analysis-settings-group-{gx}-name")),
                    )
                })
                .child(
                    list_page::group_rows(
                        format!("analysis-settings-group-{gx}-list").into(),
                        label,
                        colors,
                    )
                    .children(rows),
                )
                .into_any_element()
        });
        std::iter::once(description).chain(lists).collect()
    }
}

/// Where an AI Classifier is on the page: its group's index, its own in the
/// group and whether it is the group's last.
struct ClassifierPlace {
    gx: usize,
    ix: usize,
    last: bool,
}

/// An AI Classifier: its heading over the name of its row, and on its
/// right a checkbox for each answer to pick, checked while the AI filter of
/// the row `row` keeps it.
fn render_classifier(
    place: ClassifierPlace,
    classifier: Classifier,
    row: usize,
    analyses: &Entity<Analyses>,
    colors: theme::ThemeColors,
    cx: &App,
) -> impl IntoElement {
    let ClassifierPlace { gx, ix, last } = place;
    let selector = format!("analysis-settings-group-{gx}-classifier-{ix}");
    let answers = render_answers(&selector, &classifier, row, analyses, colors, cx);
    list_page::list_row(
        ElementId::NamedInteger(format!("analysis-settings-{gx}").into(), ix as u64),
        classifier.title.clone(),
        last,
        colors,
    )
    .debug_selector({
        let selector = selector.clone();
        move || selector
    })
    .aria_description(format!("Row Name: {}", classifier.row_name))
    .items_center()
    .child(
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_0p5()
            .child(
                div()
                    .debug_selector({
                        let selector = format!("{selector}-title");
                        move || selector
                    })
                    .text_color(colors.text)
                    .child(classifier.title),
            )
            .child(
                div()
                    .debug_selector(move || format!("{selector}-row"))
                    .text_size(theme::TEXT_UI_SM_SIZE)
                    .text_color(colors.text_muted)
                    .child(format!("Row Name: {}", classifier.row_name)),
            ),
    )
    .child(answers)
}

/// An AI Classifier's checkboxes, one for each answer to pick, which picks
/// it for the AI filter of the row `row` to keep, or unpicks it; or with no
/// answers to pick, a line saying that every answer is kept.
fn render_answers(
    selector: &str,
    classifier: &Classifier,
    row: usize,
    analyses: &Entity<Analyses>,
    colors: theme::ThemeColors,
    cx: &App,
) -> AnyElement {
    let selector = format!("{selector}-answers");
    let Some(answers) = &classifier.answers else {
        return div()
            .debug_selector(move || format!("{selector}-every"))
            .flex_none()
            .max_w(relative(0.5))
            .text_size(theme::TEXT_UI_SM_SIZE)
            .text_color(colors.text_muted)
            .child(classifier.every_answer_text())
            .into_any_element();
    };
    let id = classifier.id();
    let kept = analyses.read(cx);
    let checkboxes: Vec<_> = answers
        .iter()
        .enumerate()
        .map(|(ax, answer)| {
            let state = if kept.is_kept(row, &id, answer) {
                Toggled::True
            } else {
                Toggled::False
            };
            let (analyses, id, answer) = (analyses.clone(), id.clone(), answer.clone());
            let selector = format!("{selector}-{ax}");
            list_page::checkbox(
                ElementId::NamedInteger("analysis-settings-answer".into(), ax as u64),
                answer.clone(),
                state,
                true,
                colors,
            )
            .debug_selector(move || selector)
            .on_click(move |_, _, cx| {
                analyses.update(cx, |analyses, cx| {
                    analyses.toggle_kept(row, &id, &answer, cx)
                })
            })
        })
        .collect();
    div()
        .id("analysis-settings-answers")
        .debug_selector(move || selector)
        .role(Role::Group)
        .aria_label(KEEP_LABEL)
        .flex()
        .flex_none()
        .flex_wrap()
        .justify_end()
        .items_center()
        .gap_x_4()
        .gap_y_1()
        .max_w(relative(0.6))
        .children(checkboxes)
        .into_any_element()
}

/// Shows the settings page of `analysis` for the row `row`, as its box's
/// cog wheel does: the open one, in the active pane first, else a new one
/// after the active pane's active tab.
pub fn open_analysis_settings(
    workspace: &mut Workspace,
    setup: ProjectSetup,
    row: usize,
    analysis: Analysis,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    workspace.show_or_add_item(
        |page: &AnalysisSettingsPage| page.row == row && page.analysis == analysis,
        |_, cx| AnalysisSettingsPage::new(setup, row, analysis, cx),
        window,
        cx,
    );
}

impl Focusable for AnalysisSettingsPage {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Item for AnalysisSettingsPage {
    fn tab_content_text(&self, _: &App) -> SharedString {
        self.analysis.settings_title().into()
    }

    fn can_split(&self) -> bool {
        true
    }

    fn clone_on_split(&self, _: &mut Window, cx: &mut Context<Self>) -> Option<Entity<Self>> {
        let (setup, row, analysis) = (self.setup.clone(), self.row, self.analysis);
        Some(cx.new(|cx| Self::new(setup, row, analysis, cx)))
    }
}

impl Render for AnalysisSettingsPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme::colors(cx);
        let title = self.analysis.settings_title();
        let (summary, sections) = match self.row_name(cx) {
            Some(row) => (
                Some(format!("Row Name: {row}")),
                self.render_classifiers(cx),
            ),
            None => (
                None,
                vec![
                    div()
                        .debug_selector(|| "analysis-settings-removed".into())
                        .px_1()
                        .text_color(colors.text_muted)
                        .child(format!(
                            "The row no longer runs the {}.",
                            self.analysis.name()
                        ))
                        .into_any_element(),
                ],
            ),
        };
        div()
            .id("analysis-settings-page")
            .track_focus(&self.focus_handle)
            .size_full()
            .child(list_page::render_page(
                "analysis-settings",
                title,
                summary,
                None,
                sections,
                colors,
            ))
    }
}
