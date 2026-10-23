//! The AI Classifier page: the new prompts to write, then the saved prompts in groups, each with a switch to include it.

use super::*;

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
                                .child(textarea::auto_grow(&draft.text, |textarea| {
                                    textarea.aria_label("Prompt")
                                })),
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
