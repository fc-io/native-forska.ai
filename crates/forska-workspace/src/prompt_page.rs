//! A prompt's page, opened from its box on an AI filter or AI data
//! extraction row of the 🔬 page: "AI filter: <name>" or "AI data
//! extraction: <name>", with what is known about its prompt, the prompt to
//! edit, and a button that takes it out of its row or puts it back.
//! Leaving a prompt out keeps it among the saved prompts. Edits are saved
//! as a file is in Zed: ⌘S or Save, a dot on the tab while there are
//! some, and a prompt to save them on closing. They stay in [`Prompts`]:
//! nothing here talks to the API.

use std::io;

use gpui_kit::component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::{
    ai_filters::{Prompt, PromptGroup, Prompts},
    item::Item,
    list_page, theme,
    tree::LevelKind,
};

/// The tab title's prefix, before the prompt's name: "AI filter: " or "AI
/// data extraction: ", by the kind of the row whose box opened the page.
pub fn prompt_page_prefix(kind: LevelKind) -> String {
    format!("{}: ", kind.page_title())
}

pub struct PromptPage {
    id: SharedString,
    /// The id of the row whose box opened the page.
    row: usize,
    /// The row's kind: AI filter or AI data extraction.
    kind: LevelKind,
    /// The prompts of the row's kind.
    filters: Entity<Prompts>,
    focus_handle: FocusHandle,
    heading: Entity<InputState>,
    answer_type: Entity<InputState>,
    text: Entity<TextareaState>,
    _subscriptions: Vec<Subscription>,
}

impl PromptPage {
    pub fn new(
        id: SharedString,
        row: usize,
        kind: LevelKind,
        filters: Entity<Prompts>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let prompt = filters.read(cx).prompt(&id).cloned();
        let value = |field: Option<SharedString>| field.unwrap_or_default();
        let (heading, answer_type, text) = match &prompt {
            Some(prompt) => (
                value(prompt.heading.clone()),
                value(prompt.answer_type.clone()),
                prompt.text.clone(),
            ),
            None => Default::default(),
        };
        let heading = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Heading")
                .default_value(heading)
        });
        let answer_type = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Answers, such as 'yes' | 'no' | 'maybe'")
                .default_value(answer_type)
        });
        let text = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder("Prompt")
                .auto_grow(8, 24)
                .default_value(text)
        });
        // Typing changes whether there is anything to save.
        let subscriptions = vec![
            cx.observe(&filters, |_, _, cx| cx.notify()),
            cx.subscribe(&heading, |_, _, _: &InputEvent, cx| cx.notify()),
            cx.subscribe(&answer_type, |_, _, _: &InputEvent, cx| cx.notify()),
            cx.subscribe(&text, |_, _, _: &InputEvent, cx| cx.notify()),
        ];
        Self {
            id,
            row,
            kind,
            filters,
            focus_handle: cx.focus_handle(),
            heading,
            answer_type,
            text,
            _subscriptions: subscriptions,
        }
    }

    /// The id of the prompt the page shows.
    pub fn id(&self) -> &SharedString {
        &self.id
    }

    /// The id of the row it is in or out of.
    pub fn row(&self) -> usize {
        self.row
    }

    /// The kind of the row: AI filter or AI data extraction.
    pub fn kind(&self) -> LevelKind {
        self.kind
    }

    pub fn heading(&self) -> &Entity<InputState> {
        &self.heading
    }

    pub fn answer_type(&self) -> &Entity<InputState> {
        &self.answer_type
    }

    pub fn text(&self) -> &Entity<TextareaState> {
        &self.text
    }

    fn prompt(&self, cx: &App) -> Option<Prompt> {
        self.filters.read(cx).prompt(&self.id).cloned()
    }

    /// The edits, as heading, answers and text, when they differ from the
    /// prompt.
    fn edits(&self, cx: &App) -> Option<(SharedString, SharedString, SharedString)> {
        let prompt = self.prompt(cx)?;
        let edits = (
            self.heading.read(cx).value(),
            self.answer_type.read(cx).value(),
            self.text.read(cx).value(),
        );
        let unchanged = edits.0.trim() == prompt.heading.as_deref().unwrap_or_default()
            && edits.1.trim() == prompt.answer_type.as_deref().unwrap_or_default()
            && edits.2 == prompt.text;
        (!unchanged).then_some(edits)
    }

    /// Whether the editor holds changes that aren't saved.
    pub fn has_edits(&self, cx: &App) -> bool {
        self.edits(cx).is_some()
    }

    /// Saves the edits to the prompt.
    pub fn save_edits(&mut self, cx: &mut Context<Self>) {
        if let Some((heading, answer_type, text)) = self.edits(cx) {
            let id = self.id.clone();
            self.filters.update(cx, |filters, cx| {
                filters.edit_prompt(&id, &heading, &answer_type, &text, cx)
            });
        }
    }

    /// Puts the prompt back in the editor.
    pub fn discard_edits(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(prompt) = self.prompt(cx) else {
            return;
        };
        self.heading.update(cx, |input, cx| {
            input.set_value(prompt.heading.as_deref().unwrap_or_default(), window, cx)
        });
        self.answer_type.update(cx, |input, cx| {
            input.set_value(
                prompt.answer_type.as_deref().unwrap_or_default(),
                window,
                cx,
            )
        });
        self.text.update(cx, |input, cx| {
            input.set_value(prompt.text.as_ref(), window, cx)
        });
        cx.notify();
    }

    /// Takes the prompt out of its row, or puts it back.
    pub fn toggle_included(&mut self, cx: &mut Context<Self>) {
        let (id, row) = (self.id.clone(), self.row);
        self.filters.update(cx, |filters, cx| {
            if filters.is_included(row, &id) {
                filters.exclude(row, &id, cx)
            } else {
                filters.include(row, &id, cx)
            }
        });
    }

    /// What is known about the prompt, beside its text.
    fn render_details(prompt: &Prompt, colors: theme::ThemeColors) -> impl IntoElement + use<> {
        let group = match PromptGroup::of(prompt) {
            PromptGroup::Existing => "Existing prompt",
            PromptGroup::Covidence => "Covidence project prompt",
        };
        let rows = [
            ("Group", SharedString::from(group)),
            (
                "Saved",
                prompt.created.clone().unwrap_or_else(|| "-".into()),
            ),
            ("ID", prompt.id.clone()),
            (
                "Length",
                format!("{} characters", prompt.text.chars().count()).into(),
            ),
        ];
        let last = rows.len() - 1;
        div()
            .debug_selector(|| "prompt-page-details".into())
            .flex()
            .flex_col()
            .gap_2()
            .child(list_page::section_heading("Details", None, colors))
            .child(
                list_page::group_rows("prompt-page-details-rows".into(), "Details", colors)
                    .children(rows.into_iter().enumerate().map(|(ix, (key, value))| {
                        div()
                            .flex()
                            .gap_3()
                            .px_3()
                            .py_1p5()
                            .when(ix != last, |row| {
                                row.border_b_1().border_color(colors.border_variant)
                            })
                            .child(
                                div()
                                    .w(px(96.))
                                    .flex_none()
                                    .text_color(colors.text_muted)
                                    .child(key),
                            )
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_color(colors.text)
                                    .child(value),
                            )
                    })),
            )
    }

    /// The prompt to edit: its heading, answers and text, each under a
    /// small label, then Save and Discard changes.
    fn render_editor(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        let changed = self.has_edits(cx);
        let field = |name: &'static str, label: &'static str, input: AnyElement| {
            div()
                .debug_selector(move || format!("prompt-page-{name}"))
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .px_1()
                        .text_size(theme::TEXT_UI_SM_SIZE)
                        .text_color(colors.text_muted)
                        .child(label),
                )
                .child(input)
        };
        let button = |id: &'static str, label: &'static str| {
            list_page::text_button(id, label, colors)
                .debug_selector(move || id.into())
                .when(!changed, |button| button.opacity(0.5).cursor_default())
        };
        div()
            .debug_selector(|| "prompt-page-editor".into())
            .flex()
            .flex_col()
            .gap_2()
            .child(list_page::section_heading(
                "Prompt",
                Some("Edits stay in this app for now."),
                colors,
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .p_3()
                    .rounded(px(6.))
                    .border_1()
                    .border_color(colors.border_variant)
                    .child(field(
                        "heading",
                        "Heading",
                        Input::new(&self.heading)
                            .aria_label("Heading")
                            .into_any_element(),
                    ))
                    .child(field(
                        "answers",
                        "Answers",
                        Input::new(&self.answer_type)
                            .aria_label("Answers")
                            .into_any_element(),
                    ))
                    .child(field(
                        "text",
                        "Prompt",
                        Textarea::new(&self.text)
                            .aria_label("Prompt")
                            .into_any_element(),
                    ))
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap_2()
                            .child(button("prompt-page-discard", "Discard changes").on_click(
                                cx.listener(|this, _: &ClickEvent, window, cx| {
                                    this.discard_edits(window, cx)
                                }),
                            ))
                            .child(button("prompt-page-save", "Save").on_click(
                                cx.listener(|this, _: &ClickEvent, _, cx| this.save_edits(cx)),
                            )),
                    ),
            )
    }
}

impl Focusable for PromptPage {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Item for PromptPage {
    fn tab_content_text(&self, cx: &App) -> SharedString {
        let name = self
            .prompt(cx)
            .map_or_else(|| "removed".into(), |prompt| prompt.title());
        format!("{}{name}", prompt_page_prefix(self.kind)).into()
    }

    fn can_split(&self) -> bool {
        true
    }

    fn clone_on_split(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<Entity<Self>> {
        let (id, row, kind, filters) = (self.id.clone(), self.row, self.kind, self.filters.clone());
        Some(cx.new(|cx| Self::new(id, row, kind, filters, window, cx)))
    }

    fn is_dirty(&self, cx: &App) -> bool {
        self.has_edits(cx)
    }

    fn can_save(&self, _: &App) -> bool {
        true
    }

    fn save(&mut self, _: &mut Window, cx: &mut Context<Self>) -> Task<io::Result<()>> {
        self.save_edits(cx);
        Task::ready(Ok(()))
    }

    fn discard_changes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.discard_edits(window, cx)
    }
}

impl Render for PromptPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme::colors(cx);
        let title = self.tab_content_text(cx);
        let included = self.filters.read(cx).is_included(self.row, &self.id);
        let label = self.kind.label();
        let summary = if included {
            format!("in this row's {label}")
        } else {
            format!("not in this row's {label}")
        };
        let action = match (self.kind, included) {
            (LevelKind::AiDataExtraction, true) => "Remove from AI data extraction",
            (LevelKind::AiDataExtraction, false) => "Add to AI data extraction",
            (_, true) => "Remove from AI filters",
            (_, false) => "Add to AI filters",
        };
        let button = list_page::text_button("prompt-page-include", action, colors)
            .debug_selector(|| "prompt-page-include".into())
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_included(cx)))
            .into_any_element();
        let sections = match self.prompt(cx) {
            Some(prompt) => vec![
                Self::render_details(&prompt, colors).into_any_element(),
                self.render_editor(cx).into_any_element(),
            ],
            None => Vec::new(),
        };
        div()
            .id("prompt-page")
            .track_focus(&self.focus_handle)
            .size_full()
            .child(list_page::render_page(
                "prompt-page",
                title,
                Some(summary),
                Some(button),
                sections,
                colors,
            ))
    }
}
