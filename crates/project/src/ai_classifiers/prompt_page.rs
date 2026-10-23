//! A prompt's page, opened from its box on an AI Classifier row of the 🔬
//! page, "AI Classifier: <name>", titled by the kind of the row whose box
//! opened it, with the prompt to edit: its heading, its allowed answers
//! ([`ClassificationsEditor`]) and its text, all of it showing from the
//! start. Edits apply as they are typed, to the app's prompt library
//! through [`Prompts`], which writes the prompt's file (see
//! [`super::library`]), so every window shows them and a crash mid-typing
//! loses at most the last half second. There is nothing to save, and
//! nothing here talks to the API.

use gpui_kit::component::input::{Input, InputEvent, InputState, TextareaState};
use gpui_kit::*;
use ui::{list_page, textarea, theme};
use workspace::Item;

use crate::{
    ai_classifiers::{ALLOWED_ANSWERS_LABEL, ClassificationsEditor, Prompt, Prompts},
    level::LevelKind,
};

/// The tab title's prefix, before the prompt's name, by the kind of the row
/// whose box opened the page: "AI Classifier: ".
pub fn prompt_page_prefix(kind: LevelKind) -> String {
    format!("{}: ", kind.page_title())
}

pub struct PromptPage {
    id: SharedString,
    /// The id of the row whose box opened the page.
    row: usize,
    /// The row's kind, whose prompts these are.
    kind: LevelKind,
    /// The prompts of the row's kind.
    classifiers: Entity<Prompts>,
    focus_handle: FocusHandle,
    heading: Entity<InputState>,
    classifications: Entity<ClassificationsEditor>,
    text: Entity<TextareaState>,
    /// The prompt as this page last applied or showed it, to tell its own
    /// edits from another page's, such as a split's clone.
    synced: Option<Prompt>,
    _subscriptions: Vec<Subscription>,
}

impl PromptPage {
    pub fn new(
        id: SharedString,
        row: usize,
        kind: LevelKind,
        classifiers: Entity<Prompts>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let prompt = classifiers.read(cx).prompt(&id).cloned();
        let (heading, answer_type, text) = match &prompt {
            Some(prompt) => (
                prompt.heading.clone().unwrap_or_default(),
                prompt.answer_type.clone(),
                prompt.text.clone(),
            ),
            None => Default::default(),
        };
        let heading = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Heading")
                .default_value(heading)
        });
        let classifications =
            cx.new(|cx| ClassificationsEditor::new(answer_type.as_deref(), window, cx));
        // All of the text shows, so the page scrolls rather than the
        // textarea.
        let text = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder("Prompt")
                .auto_grow(8, usize::MAX)
                .default_value(text)
        });
        // Each edit applies as it is made, and another page's shows here.
        let subscriptions = vec![
            cx.observe_in(&classifiers, window, |page, _, window, cx| {
                page.show_others_edits(window, cx);
                cx.notify();
            }),
            cx.subscribe(&heading, |page, _, event: &InputEvent, cx| {
                if let InputEvent::Change = event {
                    page.apply_edits(cx);
                }
            }),
            cx.observe(&classifications, |page, _, cx| page.apply_edits(cx)),
            cx.subscribe(&text, |page, _, event: &InputEvent, cx| {
                if let InputEvent::Change = event {
                    page.apply_edits(cx);
                }
            }),
        ];
        Self {
            id,
            row,
            kind,
            classifiers,
            focus_handle: cx.focus_handle(),
            heading,
            classifications,
            text,
            synced: prompt,
            _subscriptions: subscriptions,
        }
    }

    /// The id of the prompt the page shows.
    pub fn id(&self) -> &SharedString {
        &self.id
    }

    /// The id of the row whose box opened the page.
    pub fn row(&self) -> usize {
        self.row
    }

    /// The kind of the row, whose prompts these are.
    pub fn kind(&self) -> LevelKind {
        self.kind
    }

    pub fn heading(&self) -> &Entity<InputState> {
        &self.heading
    }

    pub fn classifications(&self) -> &Entity<ClassificationsEditor> {
        &self.classifications
    }

    pub fn text(&self) -> &Entity<TextareaState> {
        &self.text
    }

    fn prompt(&self, cx: &App) -> Option<Prompt> {
        self.classifiers.read(cx).prompt(&self.id).cloned()
    }

    /// The edits, as heading, answer type and text, when they differ from
    /// the prompt.
    fn edits(&self, cx: &App) -> Option<(SharedString, String, SharedString)> {
        let prompt = self.prompt(cx)?;
        let saved = prompt.answer_type.as_deref();
        let classifications = self.classifications.read(cx);
        let edits = (
            self.heading.read(cx).value(),
            classifications.answer_type(saved, cx).unwrap_or_default(),
            self.text.read(cx).value(),
        );
        let unchanged = edits.0.trim() == prompt.heading.as_deref().unwrap_or_default()
            && !classifications.is_edited(saved, cx)
            && edits.2 == prompt.text;
        (!unchanged).then_some(edits)
    }

    /// Applies what the editor holds to the prompt, where it differs. The
    /// editor stays as typed: a range's bounds out of order, or an empty
    /// row of custom text, apply as the prompt's type has them.
    fn apply_edits(&mut self, cx: &mut Context<Self>) {
        if let Some((heading, answer_type, text)) = self.edits(cx) {
            let id = self.id.clone();
            self.classifiers.update(cx, |classifiers, cx| {
                classifiers.edit_prompt(&id, &heading, &answer_type, &text, cx)
            });
            self.synced = self.prompt(cx);
        }
        cx.notify();
    }

    /// Shows the prompt as another page left it, field by field, so this
    /// page's next edit doesn't put back what that one changed.
    fn show_others_edits(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let prompt = self.prompt(cx);
        if prompt == self.synced {
            return;
        }
        self.synced = prompt.clone();
        let Some(prompt) = prompt else {
            return;
        };
        let heading = prompt.heading.as_deref().unwrap_or_default();
        if self.heading.read(cx).value().trim() != heading {
            self.heading
                .update(cx, |input, cx| input.set_value(heading, window, cx));
        }
        if self.text.read(cx).value() != prompt.text {
            self.text.update(cx, |input, cx| {
                input.set_value(prompt.text.as_ref(), window, cx)
            });
        }
        let answer_type = prompt.answer_type.as_deref();
        if self.classifications.read(cx).is_edited(answer_type, cx) {
            self.classifications.update(cx, |editor, cx| {
                editor.set_answer_type(answer_type, window, cx)
            });
        }
    }

    /// The prompt to edit: its heading, allowed answers and text,
    /// each under a heading in the style of the pages' section headings.
    fn render_editor(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        let field = |name: &'static str, label: &'static str, input: AnyElement| {
            div()
                .debug_selector(move || format!("prompt-page-{name}"))
                .flex()
                .flex_col()
                .gap_2()
                .child(list_page::section_heading(label, None, colors))
                .child(input)
        };
        div()
            .debug_selector(|| "prompt-page-editor".into())
            .flex()
            .flex_col()
            .gap_5()
            .child(field(
                "heading",
                "Heading",
                Input::new(&self.heading)
                    .aria_label("Heading")
                    .into_any_element(),
            ))
            .child(field(
                "classifications",
                ALLOWED_ANSWERS_LABEL,
                self.classifications.clone().into_any_element(),
            ))
            .child(field(
                "text",
                "Prompt",
                textarea::auto_grow(&self.text, |textarea| textarea.aria_label("Prompt"))
                    .into_any_element(),
            ))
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
        let (id, row, kind, classifiers) = (
            self.id.clone(),
            self.row,
            self.kind,
            self.classifiers.clone(),
        );
        Some(cx.new(|cx| Self::new(id, row, kind, classifiers, window, cx)))
    }
}

impl Render for PromptPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme::colors(cx);
        let title = self.tab_content_text(cx);
        let sections = match self.prompt(cx) {
            Some(_) => vec![self.render_editor(cx).into_any_element()],
            None => Vec::new(),
        };
        div()
            .id("prompt-page")
            .track_focus(&self.focus_handle)
            .size_full()
            .child(list_page::render_page(
                "prompt-page",
                title,
                None,
                None,
                sections,
                colors,
            ))
    }
}
