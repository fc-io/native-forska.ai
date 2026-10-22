//! The prompts an AI Classifier screens records with, as the web app's project
//! creation page offers them: new prompts written here, then the existing
//! prompts and the prompts for systematic reviews, from Covidence projects,
//! each included or not.
//!
//! The list is local for now: [`SAMPLE_PROMPTS`] is a copy of the server's
//! `/api/prompts`, and what is included lives in a [`Prompts`] entity that
//! the 🔬 tab owns, so it outlives the AI Classifier page. The prompts are
//! the project's; which are included is each AI Classifier row's own, by
//! the row's id, as each row screens records against its own criteria. AI
//! analysis rows have prompts of their own in a second [`Prompts`], none
//! yet.

use std::collections::{HashMap, HashSet};

use gpui_kit::component::Icon;
use gpui_kit::component::input::{Input, InputState, Textarea, TextareaState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde::Deserialize;

use crate::{icons, list_page, theme};

/// The server's `/api/prompts` on 2026-10-17, newest first, with only the
/// fields the page shows.
pub const SAMPLE_PROMPTS: &str = include_str!("sample_prompts.json");

/// The answer type most prompts have. The list leaves it out and shows the
/// others.
pub const USUAL_ANSWER_TYPE: &str = "'yes' | 'no' | 'maybe'";

/// How much of a prompt's text a collapsed row lays out: more than its
/// three lines hold.
const PREVIEW_CHARS: usize = 400;
/// The lines of a prompt's text a collapsed row shows.
pub const PREVIEW_LINES: usize = 3;

/// A prompt as `/api/prompts` returns it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApiPrompt {
    id: String,
    original_text: String,
    prompt_heading: Option<String>,
    #[serde(rename = "type")]
    answer_type: Option<String>,
    created_at: Option<String>,
    #[serde(default)]
    linked_to_covidence_project: bool,
}

#[derive(Deserialize)]
struct ApiPrompts {
    data: Vec<ApiPrompt>,
}

/// A saved prompt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prompt {
    pub id: SharedString,
    pub heading: Option<SharedString>,
    /// The answers it asks for, such as `'yes' | 'no' | 'unsure'`.
    pub answer_type: Option<SharedString>,
    pub text: SharedString,
    /// The day it was saved, such as "2026-10-10".
    pub created: Option<SharedString>,
    /// Whether it belongs to a Covidence project.
    pub covidence: bool,
}

impl Prompt {
    fn from_api(prompt: ApiPrompt) -> Self {
        let present = |value: Option<String>| {
            value
                .filter(|value| !value.trim().is_empty())
                .map(SharedString::from)
        };
        Self {
            id: prompt.id.into(),
            heading: present(prompt.prompt_heading),
            answer_type: present(prompt.answer_type),
            text: prompt.original_text.into(),
            created: prompt
                .created_at
                .and_then(|at| at.get(..10).map(|day| day.to_string().into())),
            covidence: prompt.linked_to_covidence_project,
        }
    }

    /// The answer type to show: any but the usual yes, no or maybe.
    pub fn shown_answer_type(&self) -> Option<SharedString> {
        self.answer_type
            .clone()
            .filter(|answer_type| answer_type != USUAL_ANSWER_TYPE)
    }

    /// What screen readers call the row: the heading, else the text's first
    /// line.
    pub fn title(&self) -> SharedString {
        self.heading.clone().unwrap_or_else(|| {
            self.text
                .lines()
                .next()
                .unwrap_or_default()
                .to_string()
                .into()
        })
    }

    /// The start of the text on one line, its line breaks and runs of
    /// spaces made single spaces, for a collapsed row to wrap and clip.
    pub fn preview(&self) -> SharedString {
        let mut preview = String::new();
        for word in self.text.split_whitespace() {
            if preview.len() >= PREVIEW_CHARS {
                break;
            }
            if !preview.is_empty() {
                preview.push(' ');
            }
            preview.push_str(word);
        }
        preview.into()
    }
}

/// The web app's groups of saved prompts, in its order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PromptGroup {
    Existing,
    Covidence,
}

impl PromptGroup {
    const ORDER: [Self; 2] = [Self::Existing, Self::Covidence];

    pub fn of(prompt: &Prompt) -> Self {
        if prompt.covidence {
            Self::Covidence
        } else {
            Self::Existing
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Existing => "Prompts",
            Self::Covidence => "Prompts for Systematic reviews",
        }
    }
}

/// A prompt being written: its heading, answer type and text.
pub struct PromptDraft {
    pub heading: Entity<InputState>,
    pub answer_type: Entity<InputState>,
    pub text: Entity<TextareaState>,
}

/// The saved prompts of one kind, AI Classifier or AI analysis, and
/// which each row includes, the groups that are open, the prompts shown
/// whole, and the new prompts being written.
pub struct Prompts {
    prompts: Vec<Prompt>,
    /// By the id of the row that includes them.
    included: HashMap<usize, HashSet<SharedString>>,
    open_groups: HashSet<PromptGroup>,
    expanded: HashSet<SharedString>,
    drafts: Vec<PromptDraft>,
}

impl Prompts {
    pub fn new(prompts: Vec<Prompt>) -> Self {
        Self {
            prompts,
            included: HashMap::default(),
            open_groups: HashSet::from([PromptGroup::Existing]),
            expanded: HashSet::default(),
            drafts: Vec::new(),
        }
    }

    /// [`SAMPLE_PROMPTS`], none included, the prompts open and the
    /// prompts for systematic reviews closed.
    pub fn sample() -> Self {
        let prompts: ApiPrompts =
            serde_json::from_str(SAMPLE_PROMPTS).expect("the sample prompts parse");
        Self::new(prompts.data.into_iter().map(Prompt::from_api).collect())
    }

    pub fn prompts(&self) -> &[Prompt] {
        &self.prompts
    }

    /// Adds a saved prompt, first, as the newest.
    pub fn add(&mut self, prompt: Prompt, cx: &mut Context<Self>) {
        self.prompts.insert(0, prompt);
        cx.notify();
    }

    /// The non-empty groups in the web app's order, each with its prompts
    /// and their indices.
    pub fn groups(&self) -> Vec<(PromptGroup, Vec<(usize, &Prompt)>)> {
        PromptGroup::ORDER
            .into_iter()
            .filter_map(|group| {
                let prompts: Vec<_> = self
                    .prompts
                    .iter()
                    .enumerate()
                    .filter(|(_, prompt)| PromptGroup::of(prompt) == group)
                    .collect();
                (!prompts.is_empty()).then_some((group, prompts))
            })
            .collect()
    }

    /// Whether the row `row` includes the prompt `id`.
    pub fn is_included(&self, row: usize, id: &str) -> bool {
        self.included
            .get(&row)
            .is_some_and(|included| included.contains(id))
    }

    /// How many prompts the row `row` includes.
    pub fn included_count(&self, row: usize) -> usize {
        self.included.get(&row).map_or(0, HashSet::len)
    }

    /// The prompts in the page's order: by group, then newest first.
    pub fn in_page_order(&self) -> impl Iterator<Item = &Prompt> {
        PromptGroup::ORDER.into_iter().flat_map(move |group| {
            self.prompts
                .iter()
                .filter(move |prompt| PromptGroup::of(prompt) == group)
        })
    }

    /// The prompts the row `row` includes, in the page's order.
    pub fn included_prompts(&self, row: usize) -> impl Iterator<Item = &Prompt> {
        self.in_page_order()
            .filter(move |prompt| self.is_included(row, &prompt.id))
    }

    /// The prompt whose id is `id`.
    pub fn prompt(&self, id: &str) -> Option<&Prompt> {
        self.prompts.iter().find(|prompt| prompt.id == id)
    }

    /// Changes a prompt's heading, answers and text, as its page saves
    /// them. Empty heading and answers become none.
    pub fn edit_prompt(
        &mut self,
        id: &str,
        heading: &str,
        answer_type: &str,
        text: &str,
        cx: &mut Context<Self>,
    ) {
        let present = |value: &str| {
            let value = value.trim();
            (!value.is_empty()).then(|| SharedString::from(value.to_string()))
        };
        if let Some(prompt) = self.prompts.iter_mut().find(|prompt| prompt.id == id) {
            prompt.heading = present(heading);
            prompt.answer_type = present(answer_type);
            prompt.text = text.to_string().into();
            cx.notify();
        }
    }

    /// Includes in the row `row` the prompts whose ids are `ids`, and
    /// leaves the others out.
    pub fn set_included(&mut self, row: usize, ids: HashSet<SharedString>, cx: &mut Context<Self>) {
        let included = self.included.entry(row).or_default();
        if *included != ids {
            *included = ids;
            cx.notify();
        }
    }

    /// Includes a prompt in the row `row`.
    pub fn include(&mut self, row: usize, id: &SharedString, cx: &mut Context<Self>) {
        if self.included.entry(row).or_default().insert(id.clone()) {
            cx.notify();
        }
    }

    /// Leaves a prompt out of the row `row`.
    pub fn exclude(&mut self, row: usize, id: &str, cx: &mut Context<Self>) {
        if self
            .included
            .get_mut(&row)
            .is_some_and(|included| included.remove(id))
        {
            cx.notify();
        }
    }

    /// Includes in the row `to` the prompts the row `from` includes, as a
    /// copy of the row does.
    pub fn copy_row(&mut self, from: usize, to: usize, cx: &mut Context<Self>) {
        if let Some(ids) = self.included.get(&from).cloned() {
            self.included.insert(to, ids);
            cx.notify();
        }
    }

    /// Includes a prompt in the row `row`, or leaves it out.
    pub fn toggle(&mut self, row: usize, id: &SharedString, cx: &mut Context<Self>) {
        let included = self.included.entry(row).or_default();
        if !included.remove(id) {
            included.insert(id.clone());
        }
        cx.notify();
    }

    pub fn is_open(&self, group: PromptGroup) -> bool {
        self.open_groups.contains(&group)
    }

    pub fn toggle_group(&mut self, group: PromptGroup, cx: &mut Context<Self>) {
        if !self.open_groups.remove(&group) {
            self.open_groups.insert(group);
        }
        cx.notify();
    }

    /// Whether a prompt's row shows all its text rather than its first lines.
    pub fn is_expanded(&self, id: &str) -> bool {
        self.expanded.contains(id)
    }

    pub fn toggle_expanded(&mut self, id: &SharedString, cx: &mut Context<Self>) {
        if !self.expanded.remove(id) {
            self.expanded.insert(id.clone());
        }
        cx.notify();
    }

    pub fn drafts(&self) -> &[PromptDraft] {
        &self.drafts
    }

    /// Adds an empty prompt to write, after the others.
    pub fn add_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let heading = cx.new(|cx| InputState::new(window, cx).placeholder("Heading"));
        let answer_type = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Answers, such as 'yes' | 'no' | 'maybe'")
        });
        let text = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder("Prompt")
                .auto_grow(4, 16)
        });
        self.drafts.push(PromptDraft {
            heading,
            answer_type,
            text,
        });
        cx.notify();
    }

    /// Makes sure there is a prompt to write, as the web app starts with one.
    pub fn ensure_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.drafts.is_empty() {
            self.add_draft(window, cx);
        }
    }

    /// Removes the prompt being written at `ix`, unless it is the last one.
    pub fn remove_draft(&mut self, ix: usize, cx: &mut Context<Self>) {
        if self.drafts.len() > 1 && ix < self.drafts.len() {
            self.drafts.remove(ix);
            cx.notify();
        }
    }
}

/// The AI Classifier page of the row `row`: a header, then [`render_sections`].
pub fn render_page<V: 'static>(
    classifiers: &Entity<Prompts>,
    row: usize,
    cx: &mut Context<V>,
) -> impl IntoElement + use<V> {
    let colors = theme::colors(cx);
    list_page::render_page(
        "ai-classifiers",
        "AI Classifiers",
        Some(summary(classifiers, row, cx)),
        None,
        render_sections(classifiers, row, cx),
        colors,
    )
}

/// How many prompts the row `row` includes, of how many: "2 of 51
/// included".
fn summary(classifiers: &Entity<Prompts>, row: usize, cx: &App) -> String {
    let model = classifiers.read(cx);
    format!(
        "{} of {} included",
        model.included_count(row),
        model.prompts().len()
    )
}

/// The button that adds a new prompt to write.
fn add_prompt_button(classifiers: &Entity<Prompts>, colors: theme::ThemeColors) -> Stateful<Div> {
    let weak = classifiers.downgrade();
    list_page::header_button("add-prompt-button", "Add Prompt", colors).on_click(
        move |_, window, cx| {
            weak.update(cx, |classifiers, cx| classifiers.add_draft(window, cx))
                .ok();
        },
    )
}

/// The new prompts being written, under a heading with the "Add Prompt"
/// button on its right, then the saved prompts by group, each with a
/// switch that includes it in the row `row`.
pub fn render_sections(classifiers: &Entity<Prompts>, row: usize, cx: &App) -> Vec<AnyElement> {
    let colors = theme::colors(cx);
    let model = classifiers.read(cx);
    let mut sections = vec![render_drafts(classifiers, model, colors).into_any_element()];
    sections.extend(model.groups().into_iter().map(|(group, rows)| {
        render_group(classifiers, model, row, group, rows, colors).into_any_element()
    }));
    sections
}

/// The prompts being written under "New prompt" and, on its right, the
/// button that adds another; each a heading, an answer type and the prompt
/// in a card, with a button to remove all but the last one.
fn render_drafts(
    classifiers: &Entity<Prompts>,
    model: &Prompts,
    colors: theme::ThemeColors,
) -> impl IntoElement + use<> {
    let removable = model.drafts().len() > 1;
    let cards: Vec<AnyElement> = model
        .drafts()
        .iter()
        .enumerate()
        .map(|(ix, draft)| {
            let weak = classifiers.downgrade();
            div()
                .id(ElementId::NamedInteger("prompt-draft".into(), ix as u64))
                .debug_selector(move || format!("prompt-draft-{ix}"))
                .role(Role::Group)
                .aria_label(SharedString::from(format!("New prompt {}", ix + 1)))
                .flex()
                .items_start()
                .gap_2()
                .p_3()
                .rounded(rems(0.375))
                .border_1()
                .border_color(colors.border_variant)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(
                            div()
                                .debug_selector(move || format!("prompt-draft-{ix}-heading"))
                                .child(Input::new(&draft.heading).aria_label("Heading")),
                        )
                        .child(
                            div()
                                .debug_selector(move || format!("prompt-draft-{ix}-answers"))
                                .child(Input::new(&draft.answer_type).aria_label("Answers")),
                        )
                        .child(
                            div()
                                .debug_selector(move || format!("prompt-draft-{ix}-text"))
                                .child(Textarea::new(&draft.text).aria_label("Prompt")),
                        ),
                )
                .when(removable, |card| {
                    card.child(
                        icon_button(
                            ElementId::NamedInteger("prompt-draft-remove".into(), ix as u64),
                            icons::CLOSE,
                            SharedString::from(format!("Remove new prompt {}", ix + 1)),
                            colors,
                        )
                        .debug_selector(move || format!("prompt-draft-{ix}-remove"))
                        .on_click(move |_, _, cx| {
                            weak.update(cx, |classifiers, cx| classifiers.remove_draft(ix, cx))
                                .ok();
                        }),
                    )
                })
                .into_any_element()
        })
        .collect();
    div()
        .debug_selector(|| "prompt-drafts".into())
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .px_1()
                        .text_size(theme::TEXT_UI_SM_SIZE)
                        .text_color(colors.text_muted)
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("New prompt"),
                )
                .child(add_prompt_button(classifiers, colors)),
        )
        .children(cards)
}

/// A group: a heading that opens and closes it, and when open its prompts.
fn render_group(
    classifiers: &Entity<Prompts>,
    model: &Prompts,
    row: usize,
    group: PromptGroup,
    rows: Vec<(usize, &Prompt)>,
    colors: theme::ThemeColors,
) -> impl IntoElement + use<> {
    let open = model.is_open(group);
    let on = rows
        .iter()
        .filter(|(_, prompt)| model.is_included(row, &prompt.id))
        .count();
    let total = rows.len();
    let last = total.saturating_sub(1);
    let gx = PromptGroup::ORDER
        .iter()
        .position(|g| *g == group)
        .unwrap_or_default();
    let weak = classifiers.downgrade();
    let heading = list_page::group_heading(group.label(), on, total, colors);
    let heading = div()
        .id(ElementId::NamedInteger("prompt-group".into(), gx as u64))
        .debug_selector(move || format!("prompt-group-{gx}-heading"))
        .role(Role::Button)
        .aria_label(group.label())
        .aria_expanded(open)
        .focusable()
        .flex()
        .items_center()
        .gap_1()
        .rounded(rems(0.25))
        .cursor_pointer()
        .hover(|style| style.bg(colors.ghost_element_hover))
        .focus_visible(|style| style.bg(colors.ghost_element_hover))
        .on_click(move |_, _, cx| {
            weak.update(cx, |classifiers, cx| classifiers.toggle_group(group, cx))
                .ok();
        })
        .child(
            Icon::default()
                .data(if open {
                    icons::CHEVRON_DOWN
                } else {
                    icons::CHEVRON_RIGHT
                })
                .size(rems(0.875))
                .text_color(colors.icon),
        )
        .child(heading.flex_1());
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(heading)
        .when(open, |column| {
            let rows: Vec<AnyElement> = rows
                .into_iter()
                .enumerate()
                .map(|(position, (ix, prompt))| {
                    render_row(
                        classifiers,
                        model,
                        row,
                        ix,
                        prompt,
                        position == last,
                        colors,
                    )
                    .into_any_element()
                })
                .collect();
            let id = SharedString::from(format!("prompt-group-{}", group.label()));
            column.child(list_page::group_rows(id, group.label(), colors).children(rows))
        })
}

/// A saved prompt: its heading, any unusual answer type and the day it was
/// saved on the first line, then its text in the buffer font, its first
/// lines or, expanded, all of it; on the right, a button to expand it and
/// the switch that includes it.
fn render_row(
    classifiers: &Entity<Prompts>,
    model: &Prompts,
    row: usize,
    ix: usize,
    prompt: &Prompt,
    last: bool,
    colors: theme::ThemeColors,
) -> impl IntoElement + use<> {
    let included = model.is_included(row, &prompt.id);
    let expanded = model.is_expanded(&prompt.id);
    let (toggle, expand) = (classifiers.downgrade(), classifiers.downgrade());
    let (id, expand_id) = (prompt.id.clone(), prompt.id.clone());
    let text = if expanded {
        div().child(prompt.text.clone())
    } else {
        div()
            .line_clamp(PREVIEW_LINES)
            .text_ellipsis()
            .child(prompt.preview())
    };
    list_page::switch_row(
        ElementId::NamedInteger("prompt".into(), ix as u64),
        prompt.title(),
        included,
        last,
        colors,
    )
    .debug_selector(move || format!("prompt-{ix}"))
    .items_start()
    .on_click(move |_, _, cx| {
        toggle
            .update(cx, |classifiers, cx| classifiers.toggle(row, &id, cx))
            .ok();
    })
    .child(
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .when_some(prompt.heading.clone(), |line, heading| {
                        line.child(
                            div()
                                .debug_selector(move || format!("prompt-{ix}-heading"))
                                .min_w_0()
                                .truncate()
                                .text_color(colors.text)
                                .child(heading),
                        )
                    })
                    .when_some(prompt.shown_answer_type(), |line, answers| {
                        line.child(
                            div()
                                .debug_selector(move || format!("prompt-{ix}-answers"))
                                .flex_none()
                                .px_1p5()
                                .rounded(rems(0.25))
                                .bg(colors.element_background)
                                .font_family(theme::BUFFER_FONT_FAMILY)
                                .text_size(theme::TEXT_UI_SM_SIZE)
                                .text_color(colors.text_muted)
                                .child(answers),
                        )
                    })
                    .child(div().flex_1())
                    .when_some(prompt.created.clone(), |line, day| {
                        line.child(
                            div()
                                .flex_none()
                                .text_size(theme::TEXT_UI_SM_SIZE)
                                .text_color(colors.text_muted)
                                .child(day),
                        )
                    }),
            )
            .child(
                text.debug_selector(move || format!("prompt-{ix}-text"))
                    .w_full()
                    .font_family(theme::BUFFER_FONT_FAMILY)
                    .text_size(theme::TEXT_UI_SM_SIZE)
                    .text_color(colors.text_muted),
            ),
    )
    .child(
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap_2()
            .child(
                icon_button(
                    ElementId::NamedInteger("prompt-expand".into(), ix as u64),
                    if expanded {
                        icons::CHEVRON_DOWN
                    } else {
                        icons::CHEVRON_RIGHT
                    },
                    if expanded {
                        "Show less of the prompt"
                    } else {
                        "Show all of the prompt"
                    }
                    .into(),
                    colors,
                )
                .aria_expanded(expanded)
                .debug_selector(move || format!("prompt-{ix}-expand"))
                .on_click(move |_, _, cx| {
                    // The row would take the click as a switch.
                    cx.stop_propagation();
                    expand
                        .update(cx, |classifiers, cx| {
                            classifiers.toggle_expanded(&expand_id, cx)
                        })
                        .ok();
                }),
            )
            .child(list_page::render_switch(
                format!("prompt-{ix}").into(),
                included,
                colors,
            )),
    )
}

/// A small square button holding an icon, in Zed's ghost style.
pub(crate) fn icon_button(
    id: ElementId,
    icon: &'static [u8],
    label: SharedString,
    colors: theme::ThemeColors,
) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .focusable()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(rems(1.25))
        .rounded(rems(0.25))
        .text_color(colors.icon)
        .cursor_pointer()
        .hover(|style| style.bg(colors.ghost_element_hover))
        .focus_visible(|style| style.bg(colors.ghost_element_hover))
        .child(Icon::default().data(icon).size(rems(0.875)))
}
