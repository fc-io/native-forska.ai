//! An analysis's settings page, such as "AI filter settings", which the cog
//! wheel on its box on an AI analysis row shows, as does the "…" menu's
//! item of the same name: the AI Classifiers that feed its row, the
//! prompts of the AI Classifier rows above it on a way through the tabs
//! that holds it, each named by its heading; those of rows on other tabs,
//! or under it, never send it records, and are left out. They are listed
//! by the group whose tab their row is on, under the names of
//! the groups from the outermost in to that one, such as "Group 1 » Group
//! 4", in the order of the groups and of the rows; with only the default
//! group, they are listed without a name. Beside the row's name at the
//! top, the page says the same of the analysis's own row.
//!
//! Under each heading, one to a line, is what the AI filter keeps of its
//! answers: a checkbox for each answer its prompt allows, which picks it.
//! A record is kept when each AI Classifier gives it an answer picked, or
//! any answer where none is. A prompt whose answers are any text offers
//! instead radio buttons, to keep every answer, those that include a text,
//! those a regex matches, or those an LLM judges to meet criteria, and
//! under the one picked, a field for its text: the text, the regex, which
//! says why it isn't one if it isn't, or a textarea for the criteria. One
//! whose answers are whole numbers in a range offers a
//! range slider instead, from the range's lowest to its highest, whose two
//! ends pick the numbers kept, which a line over it says. One whose
//! numbers have no lower or upper bound, or a type the select doesn't
//! offer, says every answer is kept. What is set lives in the
//! [`Analyses`](super::Analyses) entity, by the row's id. Once the row no
//! longer runs the analysis, the page says so. Nothing here talks to the
//! API.

use std::collections::{HashMap, HashSet};

use gpui_kit::component::input::{Input, InputEvent, InputState, TextareaState};
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState, SliderValue};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use ui::{list_page, textarea, theme};
use workspace::{Item, Workspace};

use crate::{
    ai_classifiers::Classifications,
    analyses::{Analysis, ClassifierId, KeepOptions, TextKeep, regex_error},
    groups::Group,
    level::{Level, LevelKind},
    setup::ProjectSetup,
};

/// What screen readers call the page's list, or each group's list in it.
pub const CLASSIFIERS_LABEL: &str = "AI Classifiers";
/// What the page says while no AI Classifier feeds the row.
pub const NO_CLASSIFIERS_TEXT: &str = "No AI Classifiers above this row yet.";
/// What screen readers call an AI Classifier's checkboxes or radio buttons.
pub const KEEP_LABEL: &str = "Answers to keep";
/// What the page says over the AI Classifiers.
pub const KEEP_DESCRIPTION: &str = "Pick the answers to keep. A record is kept when each AI \
     Classifier gives it an answer picked, or any answer where none is.";
/// What screen readers call the field of the text the answers kept
/// include.
pub const INCLUDES_LABEL: &str = "Text the answers include";
/// What screen readers call the field of the regex that matches the
/// answers kept.
pub const REGEX_LABEL: &str = "Regex the answers match";
/// What screen readers call the textarea of the criteria the LLM judges
/// the answers against.
pub const CRITERIA_LABEL: &str = "Criteria for the LLM judge";

/// The criteria textarea's lines, at its fewest and most.
const CRITERIA_LINES: (usize, usize) = (2, 8);
/// How far the criteria sit in, under the radio buttons' labels: a radio
/// button and its gap.
const RADIO_INDENT: Rems = rems(1.375);

/// An AI Classifier on the 🔬 page: a prompt an AI Classifier row includes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Classifier {
    /// The id of the row that includes it.
    pub row: usize,
    pub prompt: SharedString,
    /// Its prompt's heading, or the start of its text, as its box shows it.
    pub title: SharedString,
    /// Its prompt's answer type, such as `'yes' | 'no' | 'maybe'`.
    pub answer_type: Option<SharedString>,
    /// What the AI filter offers to keep of its answers.
    pub options: KeepOptions,
}

impl Classifier {
    pub fn id(&self) -> ClassifierId {
        ClassifierId {
            row: self.row,
            prompt: self.prompt.clone(),
        }
    }

    /// What it says when it offers nothing to set: what its answers are,
    /// and that every one is kept.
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
    /// The names of the groups from the outermost in to it, joined: "Group
    /// 1 » Group 4".
    pub path: SharedString,
    pub classifiers: Vec<Classifier>,
}

/// The names of `groups`, from the outermost in, as one: "Group 1 » Group
/// 4".
pub fn group_path_label(groups: &[&Group<Level>]) -> SharedString {
    let names: Vec<&str> = groups.iter().map(|group| group.name.as_ref()).collect();
    names.join(" \u{bb} ").into()
}

/// The AI Classifiers that feed the row `row`, those of the AI Classifier
/// rows above it on a way through the tabs that holds it, by the group
/// whose tab their row is on: the groups in their order, each holding any,
/// and in each the rows from the top, each row's in the AI Classifier
/// page's order.
pub fn classifiers_by_group(setup: &ProjectSetup, row: usize, cx: &App) -> Vec<ClassifierGroup> {
    let tree = setup.levels.read(cx).tree();
    let prompts = setup.ai_classifiers.read(cx);
    let above: HashSet<usize> = tree
        .paths()
        .into_iter()
        .filter_map(|path| {
            let at = path.iter().position(|level| level.id == row)?;
            Some(path[..at].iter().map(|level| level.id).collect::<Vec<_>>())
        })
        .flatten()
        .collect();
    let mut groups: Vec<ClassifierGroup> = tree
        .groups()
        .into_iter()
        .map(|group| ClassifierGroup {
            id: group.id,
            name: group.name.clone(),
            path: group_path_label(&tree.groups_around_group(group.id)),
            classifiers: Vec::new(),
        })
        .collect();
    for level in tree.rows() {
        if level.kind != Some(LevelKind::AiClassifiers) || !above.contains(&level.id) {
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
                prompt: prompt.id.clone(),
                title: prompt.title(),
                answer_type: prompt.answer_type.clone(),
                options: KeepOptions::of(prompt.answer_type.as_deref()),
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
    /// The criteria the LLM judges each AI Classifier's answers against,
    /// for those whose answers are any text.
    criteria: HashMap<ClassifierId, Entity<TextareaState>>,
    /// For those, the text the answers kept include and the regex that
    /// matches them, by AI Classifier and way.
    fields: HashMap<(ClassifierId, TextKeep), Entity<InputState>>,
    /// The range slider of each AI Classifier whose answers are whole
    /// numbers in a range.
    sliders: HashMap<ClassifierId, RangeSlider>,
    focus_handle: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

/// A range slider over a range's numbers, from its lowest to its highest,
/// which sets the numbers kept as its ends move.
struct RangeSlider {
    /// The range's lowest and highest numbers.
    bounds: (i64, i64),
    state: Entity<SliderState>,
    _subscription: Subscription,
}

impl AnalysisSettingsPage {
    pub fn new(
        setup: ProjectSetup,
        row: usize,
        analysis: Analysis,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let observe = |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
            this.sync_texts(window, cx);
            this.sync_sliders(window, cx);
            cx.notify();
        };
        let subscriptions = vec![
            cx.observe_in(&setup.levels, window, move |this, _, window, cx| {
                observe(this, window, cx)
            }),
            cx.observe_in(&setup.analyses, window, move |this, _, window, cx| {
                observe(this, window, cx)
            }),
            cx.observe_in(&setup.ai_classifiers, window, move |this, _, window, cx| {
                observe(this, window, cx)
            }),
        ];
        let mut page = Self {
            setup,
            row,
            analysis,
            criteria: HashMap::new(),
            fields: HashMap::new(),
            sliders: HashMap::new(),
            focus_handle: cx.focus_handle(),
            _subscriptions: subscriptions,
        };
        page.sync_texts(window, cx);
        page.sync_sliders(window, cx);
        page
    }

    /// The id of the row the page is for.
    pub fn row(&self) -> usize {
        self.row
    }

    /// The analysis whose settings it shows.
    pub fn analysis(&self) -> Analysis {
        self.analysis
    }

    /// The textarea of the criteria the LLM judges the answers of
    /// `classifier` against, once it has answers that are any text.
    pub fn criteria(&self, classifier: &ClassifierId) -> Option<&Entity<TextareaState>> {
        self.criteria.get(classifier)
    }

    /// The field of the text `way` keeps the answers of `classifier` by,
    /// [`TextKeep::Includes`] or [`TextKeep::Regex`], once its answers are
    /// any text.
    pub fn field(&self, classifier: &ClassifierId, way: TextKeep) -> Option<&Entity<InputState>> {
        self.fields.get(&(classifier.clone(), way))
    }

    /// The range slider of `classifier`, once its answers are whole numbers
    /// in a range.
    pub fn slider(&self, classifier: &ClassifierId) -> Option<&Entity<SliderState>> {
        self.sliders.get(classifier).map(|slider| &slider.state)
    }

    /// Gives each AI Classifier whose answers are whole numbers in a range
    /// a range slider over them, anew when the range changes, and each
    /// slider the numbers kept, if they differ, as when the TOML sets them.
    /// Moving an end of one sets them.
    fn sync_sliders(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ranges: Vec<(ClassifierId, i64, i64)> = classifiers_by_group(&self.setup, self.row, cx)
            .into_iter()
            .flat_map(|group| group.classifiers)
            .filter_map(|classifier| match classifier.options {
                KeepOptions::Range { low, high } => Some((classifier.id(), low, high)),
                _ => None,
            })
            .collect();
        for (id, low, high) in ranges {
            let kept = self.setup.analyses.read(cx).keep(self.row, &id);
            let (from, to) = KeepOptions::kept_range(low, high, kept.and_then(|keep| keep.range));
            let value = SliderValue::Range(from as f32, to as f32);
            if let Some(slider) = self.sliders.get(&id)
                && slider.bounds == (low, high)
            {
                if slider.state.read(cx).value() != value {
                    slider
                        .state
                        .update(cx, |state, cx| state.set_value(value, window, cx));
                }
                continue;
            }
            let state = cx.new(|_| {
                SliderState::new()
                    .min(low as f32)
                    .max(high as f32)
                    .step(1.)
                    .default_value(value)
            });
            let classifier = id.clone();
            let subscription = cx.subscribe(&state, move |this, _, event: &SliderEvent, cx| {
                let (SliderEvent::Change(value) | SliderEvent::Release(value)) = event;
                let range = (value.start().round() as i64, value.end().round() as i64);
                let row = this.row;
                this.setup.analyses.update(cx, |analyses, cx| {
                    analyses.set_range(row, &classifier, range, cx)
                });
            });
            let slider = RangeSlider {
                bounds: (low, high),
                state,
                _subscription: subscription,
            };
            self.sliders.insert(id, slider);
        }
    }

    /// Gives each AI Classifier whose answers are any text a field of the
    /// text the answers kept include, one of the regex that matches them
    /// and a textarea of the criteria the LLM judges them against, and each
    /// the text set, if it differs, as when the TOML sets it. Typing in one
    /// sets it.
    fn sync_texts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let classifiers: Vec<ClassifierId> = classifiers_by_group(&self.setup, self.row, cx)
            .into_iter()
            .flat_map(|group| group.classifiers)
            .filter(|classifier| classifier.options == KeepOptions::AnyText)
            .map(|classifier| classifier.id())
            .collect();
        for id in classifiers {
            let keep = self.setup.analyses.read(cx).keep(self.row, &id).cloned();
            let text = |way| keep.as_ref().map(|keep| keep.text(way)).unwrap_or_default();
            for way in [TextKeep::Includes, TextKeep::Regex] {
                let text = text(way);
                let key = (id.clone(), way);
                if let Some(field) = self.fields.get(&key) {
                    if field.read(cx).value() != text {
                        field.update(cx, |field, cx| field.set_value(text, window, cx));
                    }
                    continue;
                }
                let placeholder = match way {
                    TextKeep::Includes => "Text the answer includes",
                    _ => "A regex, such as (?i)\\badults?\\b",
                };
                let field = cx.new(|cx| {
                    InputState::new(window, cx)
                        .placeholder(placeholder)
                        .default_value(text)
                });
                let classifier = id.clone();
                self._subscriptions.push(cx.subscribe(
                    &field,
                    move |this, field, event: &InputEvent, cx| {
                        if matches!(event, InputEvent::Change) {
                            let text = field.read(cx).value();
                            let row = this.row;
                            this.setup.analyses.update(cx, |analyses, cx| {
                                analyses.set_text(row, &classifier, way, text, cx)
                            });
                        }
                    },
                ));
                self.fields.insert(key, field);
            }
            let criteria = text(TextKeep::Judge);
            if let Some(textarea) = self.criteria.get(&id) {
                if textarea.read(cx).value() != criteria {
                    textarea.update(cx, |textarea, cx| textarea.set_value(criteria, window, cx));
                }
                continue;
            }
            let textarea = cx.new(|cx| {
                TextareaState::new(window, cx)
                    .placeholder("Describe the answers to keep")
                    .auto_grow(CRITERIA_LINES.0, CRITERIA_LINES.1)
                    .default_value(criteria)
            });
            let classifier = id.clone();
            self._subscriptions.push(cx.subscribe(
                &textarea,
                move |this, textarea, event: &InputEvent, cx| {
                    if matches!(event, InputEvent::Change) {
                        let criteria = textarea.read(cx).value();
                        let row = this.row;
                        this.setup.analyses.update(cx, |analyses, cx| {
                            analyses.set_text(row, &classifier, TextKeep::Judge, criteria, cx)
                        });
                    }
                },
            ));
            self.criteria.insert(id, textarea);
        }
    }

    /// What the page says at the top, beside its title, while the row is
    /// there and runs the analysis: the row's name, and while there are
    /// groups besides the default, the names of those around it, from the
    /// outermost in: "Row Name: 4 Phylloquinone Sydney · Group 1 » Group 4".
    pub fn summary(&self, cx: &App) -> Option<String> {
        let runs = self.setup.analyses.read(cx).analysis(self.row) == Some(self.analysis);
        let levels = self.setup.levels.read(cx);
        let level = levels.level_by_id(self.row)?;
        let mut summary = format!("Row Name: {}", level.name);
        if levels.group_count() > 1 {
            let groups = levels.tree().groups_around_row(self.row);
            summary.push_str(&format!(" \u{b7} {}", group_path_label(&groups)));
        }
        runs.then_some(summary)
    }

    /// What the answers are for, then the AI Classifiers, a list for each
    /// group, the names of the groups around it from the outermost in over
    /// it, while there are groups besides the default.
    fn render_classifiers(&self, cx: &App) -> Vec<AnyElement> {
        let colors = theme::colors(cx);
        let groups = classifiers_by_group(&self.setup, self.row, cx);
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
        let description = div()
            .debug_selector(|| "analysis-settings-description".into())
            .px_1()
            .text_size(theme::TEXT_UI_SM_SIZE)
            .text_color(colors.text_muted)
            .child(KEEP_DESCRIPTION)
            .into_any_element();
        let lists = groups.into_iter().enumerate().map(|(gx, group)| {
            let label: SharedString = if named {
                format!("{CLASSIFIERS_LABEL} in {}", group.path).into()
            } else {
                CLASSIFIERS_LABEL.into()
            };
            let last = group.classifiers.len() - 1;
            let rows = group
                .classifiers
                .into_iter()
                .enumerate()
                .map(|(ix, classifier)| {
                    let selector = format!("analysis-settings-group-{gx}-classifier-{ix}");
                    let options = self.render_options(&selector, &classifier, colors, cx);
                    list_page::list_row(
                        ElementId::NamedInteger(
                            format!("analysis-settings-{gx}").into(),
                            ix as u64,
                        ),
                        classifier.title.clone(),
                        ix == last,
                        colors,
                    )
                    .debug_selector({
                        let selector = selector.clone();
                        move || selector
                    })
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .debug_selector(move || format!("{selector}-title"))
                            .text_color(colors.text)
                            .child(classifier.title),
                    )
                    .child(options)
                });
            div()
                .debug_selector(move || format!("analysis-settings-group-{gx}"))
                .flex()
                .flex_col()
                .gap_2()
                .when(named, |section| {
                    section.child(
                        list_page::group_label(group.path, colors)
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

    /// What the AI filter keeps of an AI Classifier's answers, under its
    /// heading, one to a line: a checkbox for each answer to pick; for any
    /// text, the radio buttons and, while an LLM judges them, the criteria;
    /// for a range, the numbers kept over a range slider between its lowest
    /// and highest; or a line saying every answer is kept.
    fn render_options(
        &self,
        selector: &str,
        classifier: &Classifier,
        colors: theme::ThemeColors,
        cx: &App,
    ) -> AnyElement {
        let (row, analyses, id) = (self.row, &self.setup.analyses, classifier.id());
        let keep = analyses
            .read(cx)
            .keep(row, &id)
            .cloned()
            .unwrap_or_default();
        let options = div().flex().flex_col().items_start().gap_1p5();
        match &classifier.options {
            KeepOptions::Answers(answers) => {
                let checkboxes = answers.iter().enumerate().map(|(ax, answer)| {
                    let state = if keep.answers.contains(answer) {
                        Toggled::True
                    } else {
                        Toggled::False
                    };
                    let (analyses, id, answer) = (analyses.clone(), id.clone(), answer.clone());
                    let selector = format!("{selector}-answers-{ax}");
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
                });
                let selector = format!("{selector}-answers");
                options
                    .id("analysis-settings-answers")
                    .debug_selector(move || selector)
                    .role(Role::Group)
                    .aria_label(KEEP_LABEL)
                    .children(checkboxes.collect::<Vec<_>>())
                    .into_any_element()
            }
            KeepOptions::AnyText => {
                let mut ways: Vec<AnyElement> = Vec::new();
                for way in TextKeep::ALL {
                    let name = way_name(way);
                    let picked = keep.text == way;
                    let field = self.fields.get(&(id.clone(), way)).cloned();
                    let criteria = self
                        .criteria
                        .get(&id)
                        .cloned()
                        .filter(|_| way == TextKeep::Judge);
                    let radio = {
                        let (analyses, id) = (analyses.clone(), id.clone());
                        let (field, criteria) = (field.clone(), criteria.clone());
                        let selector = format!("{selector}-{name}");
                        list_page::radio(
                            SharedString::from(format!("analysis-settings-{name}")),
                            way.label().into(),
                            picked,
                            colors,
                        )
                        .debug_selector(move || selector)
                        .on_click(move |_, window, cx| {
                            analyses.update(cx, |analyses, cx| {
                                analyses.set_text_keep(row, &id, way, cx)
                            });
                            // Picking a way that keeps by a text goes on to
                            // its field.
                            if let Some(field) = &field {
                                field.update(cx, |field, cx| field.focus(window, cx));
                            }
                            if let Some(criteria) = &criteria {
                                criteria.update(cx, |criteria, cx| criteria.focus(window, cx));
                            }
                        })
                    };
                    ways.push(radio.into_any_element());
                    if !picked {
                        continue;
                    }
                    let control = match (field, criteria) {
                        (Some(field), _) => {
                            let label = match way {
                                TextKeep::Includes => INCLUDES_LABEL,
                                _ => REGEX_LABEL,
                            };
                            let error = (way == TextKeep::Regex)
                                .then(|| regex_error(&keep.text(way)))
                                .flatten();
                            let field_selector = format!("{selector}-{name}-field");
                            let error_selector = format!("{selector}-regex-error");
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .debug_selector(move || field_selector)
                                        .child(Input::new(&field).aria_label(label)),
                                )
                                .children(error.map(|error| {
                                    div()
                                        .debug_selector(move || error_selector)
                                        .text_size(theme::TEXT_UI_SM_SIZE)
                                        .text_color(colors.error)
                                        .child(format!("Not a regex: {error}"))
                                }))
                                .into_any_element()
                        }
                        (None, Some(criteria)) => {
                            let selector = format!("{selector}-criteria");
                            div()
                                .debug_selector(move || selector)
                                .child(textarea::auto_grow(&criteria, |textarea| {
                                    textarea.aria_label(CRITERIA_LABEL)
                                }))
                                .into_any_element()
                        }
                        (None, None) => continue,
                    };
                    ways.push(
                        div()
                            .w_full()
                            .pl(RADIO_INDENT)
                            .child(control)
                            .into_any_element(),
                    );
                }
                let selector = format!("{selector}-answers");
                options
                    .id("analysis-settings-answers")
                    .debug_selector(move || selector)
                    .role(Role::RadioGroup)
                    .aria_label(KEEP_LABEL)
                    .w_full()
                    .children(ways)
                    .into_any_element()
            }
            &KeepOptions::Range { low, high } => {
                let (from, to) = KeepOptions::kept_range(low, high, keep.range);
                let bound = |n: i64| {
                    div()
                        .flex_none()
                        .text_size(theme::TEXT_UI_SM_SIZE)
                        .text_color(colors.text_muted)
                        .child(n.to_string())
                };
                let slider = self.sliders.get(&id).map(|slider| {
                    let selector = format!("{selector}-range-slider");
                    div().debug_selector(move || selector).flex_1().child(
                        Slider::new(&slider.state)
                            .horizontal()
                            .bg(colors.switch_on_background),
                    )
                });
                let text = format!("{selector}-range-text");
                let selector = format!("{selector}-range");
                options
                    .id("analysis-settings-range")
                    .debug_selector(move || selector)
                    .role(Role::Group)
                    .aria_label(KEEP_LABEL)
                    .w_full()
                    .child(
                        div()
                            .debug_selector(move || text)
                            .text_size(theme::TEXT_UI_SM_SIZE)
                            .text_color(colors.text)
                            .child(format!("Keep answers from {from} to {to}")),
                    )
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(bound(low))
                            .children(slider)
                            .child(bound(high)),
                    )
                    .into_any_element()
            }
            KeepOptions::Every => {
                let selector = format!("{selector}-note");
                div()
                    .debug_selector(move || selector)
                    .text_size(theme::TEXT_UI_SM_SIZE)
                    .text_color(colors.text_muted)
                    .child(classifier.every_answer_text())
                    .into_any_element()
            }
        }
    }
}

/// The name in the selectors of the radio button of `way`.
fn way_name(way: TextKeep) -> &'static str {
    match way {
        TextKeep::Every => "every",
        TextKeep::Includes => "includes",
        TextKeep::Regex => "regex",
        TextKeep::Judge => "judge",
    }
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
        |window, cx| AnalysisSettingsPage::new(setup, row, analysis, window, cx),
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

    fn clone_on_split(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<Entity<Self>> {
        let (setup, row, analysis) = (self.setup.clone(), self.row, self.analysis);
        Some(cx.new(|cx| Self::new(setup, row, analysis, window, cx)))
    }
}

impl Render for AnalysisSettingsPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme::colors(cx);
        let title = self.analysis.settings_title();
        let (summary, sections) = match self.summary(cx) {
            Some(summary) => (Some(summary), self.render_classifiers(cx)),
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
