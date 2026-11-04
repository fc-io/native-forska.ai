//! The prompts an AI Classifier screens records with, as the web app's project
//! creation page offers them: new prompts written here, then the existing
//! prompts and the prompts for systematic reviews, from Covidence projects,
//! each included or not.
//!
//! The prompts are the app's, one [`PromptLibrary`] that every window and
//! every 🔬 tab shows, kept as a TOML file each in the app folders'
//! `classification_prompts/` ([`library`], [`prompt_file`]), and first
//! filled from [`SAMPLE_PROMPTS`], a copy of the server's `/api/prompts`.
//! Which are included is each project's: a [`Prompts`] entity that the 🔬
//! tab owns, so it outlives the AI Classifier page, holds it for each AI
//! Classifier row, by the row's id, as each row screens records against its
//! own criteria, with the groups open, the prompts shown whole and the new
//! prompt being written. A row keeps the ids of prompts the library doesn't
//! have, such as one whose file is gone, and its boxes don't show them. AI
//! analysis rows have prompts of their own in a second [`Prompts`], none
//! yet.

mod classifications;
pub mod library;
mod page;
pub mod prompt_file;
mod prompt_page;

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use gpui_kit::component::Icon;
use gpui_kit::component::input::{Input, InputState, TextareaState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use ui::{icons, list_page, textarea, theme};

pub use classifications::{
    ADD_CLASSIFICATION_LABEL, ALLOWED_ANSWERS_LABEL, ClassificationKind, Classifications,
    ClassificationsEditor,
};
pub use library::PromptLibrary;
pub(crate) use page::icon_button;
pub use page::{render_page, render_sections};
pub use prompt_page::{PromptPage, prompt_page_prefix};

/// The server's `/api/prompts` on 2026-10-17, newest first, with only the
/// fields the page shows: what the prompt library starts with.
pub const SAMPLE_PROMPTS: &str = include_str!("sample_prompts.json");

/// The answer type most prompts have. The list leaves it out and shows the
/// others.
pub const USUAL_ANSWER_TYPE: &str = "'yes' | 'no' | 'maybe'";

/// How much of a prompt's text a collapsed row lays out: more than its
/// three lines hold.
const PREVIEW_CHARS: usize = 400;
/// The lines of a prompt's text a collapsed row shows.
pub const PREVIEW_LINES: usize = 3;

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

/// The outbox's kind for an edit to a saved prompt, keyed by its id, as
/// the app queued them before there were prompt files: the first launch
/// with prompt files applies them (see [`library`]).
pub const PROMPT_EDIT: &str = "prompt.edit";
/// The outbox's kind for a prompt added with "Add Prompt", keyed by the id
/// it was given, as the app queued them before there were prompt files.
pub const PROMPT_CREATE: &str = "prompt.create";

/// A prompt being written: its heading, allowed answers and text.
pub struct PromptDraft {
    pub heading: Entity<InputState>,
    pub allowed_answers: Entity<ClassificationsEditor>,
    pub text: Entity<TextareaState>,
}

/// The saved prompts of one kind, AI Classifier or Analysis or transformation, as a
/// project shows them: which each row includes, the groups that are open,
/// the prompts shown whole, and the new prompt being written. The prompts
/// themselves are the app's [`PromptLibrary`]'s.
pub struct Prompts {
    library: Entity<PromptLibrary>,
    /// The library's prompts, as it last changed.
    prompts: Arc<Vec<Prompt>>,
    /// By the id of the row that includes them, with those of prompts the
    /// library doesn't have.
    included: HashMap<usize, HashSet<SharedString>>,
    /// By the id of the row, the model that judges with its prompts, as its
    /// TOML's `model` names it: none for the model Project Settings picks.
    models: HashMap<usize, SharedString>,
    open_groups: HashSet<PromptGroup>,
    expanded: HashSet<SharedString>,
    /// Made when a page first shows it, as its fields need a window.
    draft: Option<PromptDraft>,
    _library: Subscription,
}

impl Prompts {
    /// The prompts of `library`, none included, the prompts open and the
    /// prompts for systematic reviews closed.
    pub fn new(library: Entity<PromptLibrary>, cx: &mut Context<Self>) -> Self {
        let observe = cx.observe(&library, |this, _, cx| this.sync(cx));
        Self {
            prompts: library.read(cx).prompts().clone(),
            library,
            included: HashMap::default(),
            models: HashMap::default(),
            open_groups: HashSet::from([PromptGroup::Existing]),
            expanded: HashSet::default(),
            draft: None,
            _library: observe,
        }
    }

    /// Takes in the library's prompts, once they changed.
    fn sync(&mut self, cx: &mut Context<Self>) {
        let prompts = self.library.read(cx).prompts();
        if !Arc::ptr_eq(prompts, &self.prompts) {
            self.prompts = prompts.clone();
            cx.notify();
        }
    }

    /// The library the prompts are of.
    pub fn library(&self) -> &Entity<PromptLibrary> {
        &self.library
    }

    pub fn prompts(&self) -> &[Prompt] {
        &self.prompts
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

    /// How many of the library's prompts the row `row` includes.
    pub fn included_count(&self, row: usize) -> usize {
        self.included_prompts(row).count()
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

    /// The ids the row `row` includes of prompts the library doesn't have,
    /// such as one whose file is gone, in order.
    pub fn missing_ids(&self, row: usize) -> Vec<SharedString> {
        let mut ids: Vec<_> = self
            .included
            .get(&row)
            .into_iter()
            .flatten()
            .filter(|id| self.prompt(id).is_none())
            .cloned()
            .collect();
        ids.sort();
        ids
    }

    /// The prompt whose id is `id`.
    pub fn prompt(&self, id: &str) -> Option<&Prompt> {
        self.prompts.iter().find(|prompt| prompt.id == id)
    }

    /// Changes a prompt's heading, answers and text, as its page does while
    /// they are typed, in the library, which writes its file. Empty heading
    /// and answers become none.
    pub fn edit_prompt(
        &mut self,
        id: &str,
        heading: &str,
        answer_type: &str,
        text: &str,
        cx: &mut Context<Self>,
    ) {
        self.library.update(cx, |library, cx| {
            library.edit(id, heading, answer_type, text, cx)
        });
        self.sync(cx);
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
        if let Some(model) = self.models.get(&from).cloned() {
            self.models.insert(to, model);
            cx.notify();
        }
    }

    /// The model the row `row` judges with, if its TOML names one.
    pub fn model(&self, row: usize) -> Option<&SharedString> {
        self.models.get(&row)
    }

    /// Makes `model` the one the row `row` judges with, or with none, the
    /// one Project Settings picks, as its TOML's `model` says.
    pub fn set_model(&mut self, row: usize, model: Option<SharedString>, cx: &mut Context<Self>) {
        let changed = match model {
            Some(model) => self.models.insert(row, model.clone()) != Some(model),
            None => self.models.remove(&row).is_some(),
        };
        if changed {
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

    /// The new prompt being written, once a page has shown it.
    pub fn draft(&self) -> Option<&PromptDraft> {
        self.draft.as_ref()
    }

    /// Makes sure there is a prompt to write, as the web app starts with one.
    pub fn ensure_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.draft.is_none() {
            self.draft = Some(Self::new_draft(window, cx));
            cx.notify();
        }
    }

    /// An empty prompt to write, its allowed answers the usual ones.
    fn new_draft(window: &mut Window, cx: &mut Context<Self>) -> PromptDraft {
        PromptDraft {
            heading: cx.new(|cx| InputState::new(window, cx).placeholder("Heading")),
            allowed_answers: cx
                .new(|cx| ClassificationsEditor::new(Some(USUAL_ANSWER_TYPE), window, cx).titled()),
            text: cx.new(|cx| {
                TextareaState::new(window, cx)
                    .placeholder("Prompt")
                    .auto_grow(4, 16)
            }),
        }
    }

    /// Whether the new prompt has text to add.
    pub fn can_add_draft(&self, cx: &App) -> bool {
        self.draft
            .as_ref()
            .is_some_and(|draft| !draft.text.read(cx).value().trim().is_empty())
    }

    /// "Add Prompt" on the page of the row `row`: adds the new prompt to
    /// the library, first, as the newest, which writes its file, includes it
    /// in the row, its group open to show it, and empties the fields for the
    /// next. Returns its id, or nothing while it
    /// has no text.
    pub fn add_draft(
        &mut self,
        row: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<SharedString> {
        if !self.can_add_draft(cx) {
            return None;
        }
        let draft = self.draft.replace(Self::new_draft(window, cx))?;
        let heading = draft.heading.read(cx).value().trim().to_string();
        let prompt = Prompt {
            id: uuid::Uuid::now_v7().to_string().into(),
            heading: (!heading.is_empty()).then(|| heading.into()),
            answer_type: draft
                .allowed_answers
                .read(cx)
                .answer_type(None, cx)
                .map(Into::into),
            text: draft.text.read(cx).value().trim().to_string().into(),
            created: None,
            covidence: false,
        };
        let id = prompt.id.clone();
        let created = chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false);
        self.open_groups.insert(PromptGroup::of(&prompt));
        self.library
            .update(cx, |library, cx| library.add(prompt, created, cx));
        self.sync(cx);
        self.include(row, &id, cx);
        Some(id)
    }
}
