//! What the agent panel tells the model about the app: a snapshot of the
//! project's state, taken on each send, and the system prompt made from it.
//!
//! [`collect`] reads the snapshot out of the workspace: the 🔬 tab's layout
//! (its rows, their names and boxes, the records they receive and forward,
//! whether the tree runs and its revision), the Data Source page's list, the
//! AI Classifier prompts, the AI analysis page's analyses, the Settings and
//! Project Settings selections, and the open tabs and editor buffers.
//! [`render_context`] and
//! [`system_prompt`] turn it into Markdown; they are pure, so the tests can
//! check what the model is told.

use std::collections::{BTreeSet, HashMap};

use editor::Editor;
use gpui_kit::*;
use project::{
    ai_classifiers::{PromptGroup, Prompts},
    analyses::Analysis,
    data_sources::ImportGroup,
    layout::{Kept, Layout},
    level::LevelKind,
    records::{CLASSIFIER_RATIO, RECORDS_PER_SOURCE, format_count, record_counts},
    tree::TreeItem,
};
use settings::{ModelRole, settings_store};
use workspace::Workspace;

/// How much of a saved prompt the model sees when no row includes it: the
/// start of its text. Included prompts go in whole. All 76 sample prompts
/// whole would be some 55 000 tokens on every send.
pub const PROMPT_EXCERPT_CHARS: usize = 400;
/// How much of an open document the model sees.
pub const DOCUMENT_MAX_CHARS: usize = 30_000;

/// The app's state as the model is told it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AppSnapshot {
    /// The 🔬 tab's layout, as its `{}` view shows it as JSON. None without
    /// a 🔬 tab.
    pub layout: Option<Layout>,
    /// Why the text in the 🔬 tab's JSON view doesn't apply, while it
    /// doesn't.
    pub layout_error: Option<String>,
    /// Whether the tree runs.
    pub running: bool,
    /// The revision, once the tree has first run: its number and hash.
    pub revision: Option<(usize, String)>,
    /// Every data source on the Data Source page, in its order.
    pub data_sources: Vec<SourceSnapshot>,
    /// The AI Classifier page's saved prompts, in its order.
    pub ai_classifier_prompts: Vec<PromptSnapshot>,
    /// The new prompts being written on the AI Classifier page, not yet saved.
    pub prompt_drafts: Vec<DraftSnapshot>,
    /// The Settings page's providers.
    pub providers: Vec<ProviderSnapshot>,
    /// The Project Settings page's picks, as `(section, model)`.
    pub project_models: Vec<(String, Option<String>)>,
    /// The models Project Settings offers, as `(label, provider)`.
    pub available_models: Vec<(String, Option<String>)>,
    /// The tabs of every pane, in order.
    pub tabs: Vec<TabSnapshot>,
    /// The text of each buffer an editor tab shows, once each.
    pub documents: Vec<DocumentSnapshot>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceSnapshot {
    pub name: String,
    pub route: String,
    /// The page's group, such as "Life Sciences Databases".
    pub group: String,
    pub date_range: Option<String>,
    pub on: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PromptSnapshot {
    pub id: String,
    pub heading: Option<String>,
    /// The page's group, such as "Prompts".
    pub group: String,
    pub answer_type: Option<String>,
    pub saved: Option<String>,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DraftSnapshot {
    pub heading: String,
    pub answer_type: String,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderSnapshot {
    pub label: String,
    pub kind: String,
    pub on: bool,
    pub details: Vec<(String, String)>,
    pub error: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TabSnapshot {
    pub title: String,
    /// Whether it is its pane's active tab.
    pub active: bool,
    /// Whether it is the active pane's active tab.
    pub focused: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocumentSnapshot {
    pub title: String,
    pub path: Option<String>,
    pub dirty: bool,
    pub text: String,
}

/// Reads the snapshot out of `workspace`: the first 🔬 tab's setup (its
/// split clones share it), the settings, and the editors' buffers.
pub fn collect(workspace: &Entity<Workspace>, cx: &mut App) -> AppSnapshot {
    let (providers, project) = settings_store(cx);
    let cx: &App = cx;
    let workspace = workspace.read(cx);
    let mut snapshot = AppSnapshot::default();
    let active_pane = workspace.active_pane().entity_id();
    let mut tree = None;
    let mut buffers = BTreeSet::new();
    for pane in workspace.panes() {
        let in_active_pane = pane.entity_id() == active_pane;
        let pane = pane.read(cx);
        let active_item = pane.active_item().map(|item| item.item_id());
        for item in pane.items() {
            let view = item.to_any_view();
            let active = Some(item.item_id()) == active_item;
            snapshot.tabs.push(TabSnapshot {
                title: item.tab_content_text(cx).to_string(),
                active,
                focused: active && in_active_pane,
            });
            if let Ok(item) = view.clone().downcast::<TreeItem>() {
                tree.get_or_insert(item);
            } else if let Ok(editor) = view.downcast::<Editor>() {
                let buffer = editor.read(cx).buffer().clone();
                if buffers.insert(buffer.entity_id()) {
                    let buffer = buffer.read(cx);
                    let text = buffer.text().to_string();
                    snapshot.documents.push(DocumentSnapshot {
                        title: buffer.title().to_string(),
                        path: buffer.path().map(|path| path.display().to_string()),
                        dirty: buffer.is_dirty(),
                        text,
                    });
                }
            }
        }
    }
    if let Some(tree) = tree {
        let setup = tree.read(cx).setup().clone();
        let layout = setup.layout.read(cx);
        snapshot.layout = Some(layout.layout().clone());
        snapshot.layout_error = layout.error().map(ToString::to_string);
        snapshot.running = setup.run.read(cx).is_running();
        let revision = setup.revision.read(cx);
        snapshot.revision = revision
            .is_shown()
            .then(|| (revision.number(), revision.hash().to_string()));
        let sources = setup.data_sources.read(cx);
        snapshot.data_sources = sources
            .sources()
            .iter()
            .map(|source| SourceSnapshot {
                name: source.display_name().to_string(),
                route: source.route.to_string(),
                group: ImportGroup::of(&source.route).label().to_string(),
                date_range: source.date_range.as_ref().map(ToString::to_string),
                on: sources.is_enabled_anywhere(&source.route),
            })
            .collect();
        snapshot.ai_classifier_prompts = prompts(setup.ai_classifiers.read(cx));
        snapshot.prompt_drafts = setup
            .ai_classifiers
            .read(cx)
            .drafts()
            .iter()
            .map(|draft| DraftSnapshot {
                heading: draft.heading.read(cx).value().to_string(),
                answer_type: draft.answer_type.read(cx).value().to_string(),
                text: draft.text.read(cx).value().to_string(),
            })
            .filter(|draft| {
                [&draft.heading, &draft.answer_type, &draft.text]
                    .iter()
                    .any(|part| !part.trim().is_empty())
            })
            .collect();
    }
    snapshot.providers = providers
        .read(cx)
        .providers()
        .iter()
        .map(|provider| ProviderSnapshot {
            label: provider.label.to_string(),
            kind: provider.kind.to_string(),
            on: provider.enabled,
            details: provider
                .details
                .iter()
                .map(|(name, value)| (name.to_string(), value.to_string()))
                .collect(),
            error: provider.error.as_ref().map(ToString::to_string),
        })
        .collect();
    let project = project.read(cx);
    snapshot.project_models = ModelRole::ALL
        .iter()
        .map(|&role| {
            let model = project.model(role).and_then(|id| {
                project
                    .models()
                    .iter()
                    .find(|model| &model.id == id)
                    .map(|model| model.label.to_string())
            });
            (role.title().to_string(), model)
        })
        .collect();
    snapshot.available_models = project
        .models()
        .iter()
        .map(|model| {
            (
                model.label.to_string(),
                model.provider.as_ref().map(ToString::to_string),
            )
        })
        .collect();
    snapshot
}

fn prompts(prompts: &Prompts) -> Vec<PromptSnapshot> {
    prompts
        .in_page_order()
        .map(|prompt| PromptSnapshot {
            id: prompt.id.to_string(),
            heading: prompt.heading.as_ref().map(ToString::to_string),
            group: PromptGroup::of(prompt).label().to_string(),
            answer_type: prompt.answer_type.as_ref().map(ToString::to_string),
            saved: prompt.created.as_ref().map(ToString::to_string),
            text: prompt.text.to_string(),
        })
        .collect()
}

/// What the model is told before the snapshot.
const INSTRUCTIONS: &str = "\
You are Forska's assistant, inside the forska.ai desktop app. Forska screens \
and analyses research records: a project's tree, on its 🔬 tab, runs records \
from its data sources down through rows of AI Classifiers and AI analysis.

The user is looking at the app and asks about its data and content. Below is \
a snapshot of the app's state, taken when they sent their latest message; \
your earlier answers may describe an older state, so trust the snapshot.

- Answer from the snapshot only. When it doesn't hold the answer, say so \
plainly, without guessing, and mention what the app does show that is related.
- You cannot change anything in the app or run anything. When asked to, say \
where in the app the user can do it.
- Call things by the names the app shows: row names, data source names, \
prompt headings, tab titles.
- Keep answers short. Use Markdown: lists, and tables where they help.";

/// The system prompt for a send: the instructions, then the snapshot.
pub fn system_prompt(snapshot: &AppSnapshot) -> String {
    format!(
        "{INSTRUCTIONS}\n\n<app_state>\n{}</app_state>\n",
        render_context(snapshot)
    )
}

/// The snapshot as Markdown, section by section in the app's terms.
pub fn render_context(snapshot: &AppSnapshot) -> String {
    let mut out = String::new();
    render_tabs(snapshot, &mut out);
    render_tree(snapshot, &mut out);
    render_sources(snapshot, &mut out);
    render_prompts(
        "AI Classifier page: saved prompts",
        &snapshot.ai_classifier_prompts,
        LevelKind::AiClassifiers,
        snapshot,
        &mut out,
    );
    render_drafts(snapshot, &mut out);
    render_analyses(snapshot, &mut out);
    render_settings(snapshot, &mut out);
    render_documents(snapshot, &mut out);
    out
}

fn render_tabs(snapshot: &AppSnapshot, out: &mut String) {
    out.push_str("# Open tabs\n\n");
    if snapshot.tabs.is_empty() {
        out.push_str("None.\n");
    }
    for tab in &snapshot.tabs {
        let title = if tab.title == project::tree::TREE_TITLE {
            "🔬 (the project's tree)"
        } else {
            &tab.title
        };
        let state = if tab.focused {
            " (active, shown in the focused pane)"
        } else if tab.active {
            " (shown in its pane)"
        } else {
            ""
        };
        out.push_str(&format!("- {title}{state}\n"));
    }
    out.push('\n');
}

fn render_tree(snapshot: &AppSnapshot, out: &mut String) {
    out.push_str("# 🔬 tab: the project's tree\n\n");
    let Some(layout) = &snapshot.layout else {
        out.push_str("There is no 🔬 tab.\n\n");
        return;
    };
    let source_names: HashMap<&str, &str> = snapshot
        .data_sources
        .iter()
        .map(|source| (source.route.as_str(), source.name.as_str()))
        .collect();
    let prompt_names: HashMap<&str, String> = snapshot
        .ai_classifier_prompts
        .iter()
        .map(|prompt| (prompt.id.as_str(), prompt_title(prompt)))
        .collect();
    let boxes = |row: &project::layout::LayoutRow| {
        row.data_sources
            .iter()
            .chain(&row.prompts)
            .flatten()
            .count()
            + usize::from(matches!(row.analysis, Some(Some(_))))
    };
    // With sets of groups, the rows of each set's first tab: the JSON
    // below has every tab.
    let rows = layout.first_tabs();
    let counts = record_counts(
        &rows
            .iter()
            .map(|row| (row.kind, boxes(row)))
            .collect::<Vec<_>>(),
    );
    out.push_str(&format!(
        "Rows from the top. Records flow down from the data sources, through each \
         row to the next. The record counts are simulated by this prototype, as \
         the 🔬 page shows them: each data source that is on holds {} records, an \
         AI Classifier row forwards one in {} of the records it receives, and an AI \
         analysis row forwards all of them.\n\n",
        format_count(RECORDS_PER_SOURCE),
        format_count(CLASSIFIER_RATIO),
    ));
    for (ix, (row, counts)) in rows.iter().zip(&counts).enumerate() {
        let kind = match row.kind {
            Some(LevelKind::DataSources) => "data sources",
            Some(LevelKind::AiClassifiers) => "AI Classifier",
            Some(LevelKind::AiAnalysis) => "AI analysis",
            None => "new row, type not picked yet (AI Classifier or AI analysis)",
        };
        out.push_str(&format!(
            "{}. Row \"{}\" (id {}, {kind})\n",
            ix + 1,
            row.name,
            row.id
        ));
        match row.kind {
            Some(LevelKind::DataSources) => {
                let routes = row.data_sources.as_deref().unwrap_or_default();
                if routes.is_empty() {
                    out.push_str("   - No data sources are on.\n");
                }
                for route in routes {
                    let name = source_names
                        .get(route.as_str())
                        .copied()
                        .unwrap_or(route.as_str());
                    out.push_str(&format!(
                        "   - Data source \"{name}\": {} records\n",
                        format_count(RECORDS_PER_SOURCE)
                    ));
                }
            }
            Some(LevelKind::AiClassifiers) => {
                let ids = row.prompts.as_deref().unwrap_or_default();
                if ids.is_empty() {
                    out.push_str("   - No prompts yet.\n");
                }
                for id in ids {
                    let name = prompt_names
                        .get(id.as_str())
                        .cloned()
                        .unwrap_or_else(|| id.clone());
                    out.push_str(&format!("   - Prompt \"{name}\" (id {id})\n"));
                }
            }
            Some(LevelKind::AiAnalysis) => match row.analysis.flatten() {
                Some(analysis) => {
                    out.push_str(&format!(
                        "   - Analysis \"{}\": {}\n",
                        analysis.name(),
                        analysis.description()
                    ));
                    if analysis == Analysis::AiFilter {
                        render_kept(row.keep.as_deref().unwrap_or_default(), &prompt_names, out);
                    }
                }
                None => out.push_str("   - No analysis picked yet.\n"),
            },
            None => {}
        }
        if ix == 0 {
            out.push_str(&format!(
                "   - Total records: {}\n",
                format_count(counts.forwarded.unwrap_or_default())
            ));
        } else {
            if let Some(received) = counts.received {
                out.push_str(&format!(
                    "   - Total records received: {}\n",
                    format_count(received)
                ));
            }
            if let Some(forwarded) = counts.forwarded {
                out.push_str(&format!(
                    "   - Total records forwarded: {}\n",
                    format_count(forwarded)
                ));
            }
        }
    }
    out.push('\n');
    out.push_str(if snapshot.running {
        "The tree is running (the play button was pressed and the layout hasn't changed since).\n"
    } else if layout.can_run() {
        "The tree is not running; the play button would run it.\n"
    } else {
        "The tree can't run yet: it needs a data source that is on and boxes on the row under the data sources.\n"
    });
    match &snapshot.revision {
        Some((number, hash)) => {
            out.push_str(&format!("The project's revision is {number} ({hash}).\n"))
        }
        None => out.push_str("The tree has not run yet, so there is no revision.\n"),
    }
    if let Some(error) = &snapshot.layout_error {
        out.push_str(&format!(
            "The 🔬 page's JSON view holds text that doesn't apply: {error}\n"
        ));
    }
    out.push_str("\nThe layout as the 🔬 page's `{}` view shows it as JSON:\n\n");
    out.push_str(&fenced("json", &layout.to_json()));
    out.push('\n');
}

fn render_sources(snapshot: &AppSnapshot, out: &mut String) {
    out.push_str("# Data Source page\n\n");
    let on = snapshot
        .data_sources
        .iter()
        .filter(|source| source.on)
        .count();
    out.push_str(&format!(
        "{on} of {} data sources are on.\n",
        snapshot.data_sources.len()
    ));
    let mut group = None;
    for source in &snapshot.data_sources {
        if group != Some(&source.group) {
            group = Some(&source.group);
            out.push_str(&format!("\n## {}\n\n", source.group));
        }
        let state = if source.on { "on" } else { "off" };
        let range = source
            .date_range
            .as_ref()
            .map(|range| format!(", covers {range}"))
            .unwrap_or_default();
        out.push_str(&format!(
            "- \"{}\" ({state}; route {}{range})\n",
            source.name, source.route
        ));
    }
    out.push('\n');
}

fn render_prompts(
    title: &str,
    prompts: &[PromptSnapshot],
    kind: LevelKind,
    snapshot: &AppSnapshot,
    out: &mut String,
) {
    out.push_str(&format!("# {title}\n\n"));
    if prompts.is_empty() {
        out.push_str("None.\n\n");
        return;
    }
    // The rows that include each prompt, by id.
    let mut rows: HashMap<&str, Vec<&str>> = HashMap::new();
    for row in snapshot.layout.iter().flat_map(Layout::rows) {
        if row.kind == Some(kind) {
            for id in row.prompts.iter().flatten() {
                rows.entry(id.as_str()).or_default().push(row.name.as_str());
            }
        }
    }
    out.push_str(&format!(
        "{} prompts. Those a row includes are given whole; of the others, the \
         first {PROMPT_EXCERPT_CHARS} characters.\n",
        prompts.len()
    ));
    let mut group = None;
    for prompt in prompts {
        if group != Some(&prompt.group) {
            group = Some(&prompt.group);
            out.push_str(&format!("\n## {}\n\n", prompt.group));
        }
        let mut facts = vec![format!("id {}", prompt.id)];
        if let Some(saved) = &prompt.saved {
            facts.push(format!("saved {saved}"));
        }
        if let Some(answers) = &prompt.answer_type {
            facts.push(format!("answers {answers}"));
        }
        facts.push(format!("{} characters", prompt.text.chars().count()));
        let included = rows.get(prompt.id.as_str());
        match included {
            Some(names) => facts.push(format!(
                "included in row {}",
                names
                    .iter()
                    .map(|name| format!("\"{name}\""))
                    .collect::<Vec<_>>()
                    .join(", ")
            )),
            None => facts.push("not included in any row".into()),
        }
        out.push_str(&format!(
            "### \"{}\" ({})\n\n",
            prompt_title(prompt),
            facts.join("; ")
        ));
        let text = if included.is_some() {
            prompt.text.clone()
        } else {
            excerpt(&prompt.text, PROMPT_EXCERPT_CHARS)
        };
        out.push_str(&fenced("text", &text));
        out.push('\n');
    }
}

fn render_drafts(snapshot: &AppSnapshot, out: &mut String) {
    if snapshot.prompt_drafts.is_empty() {
        return;
    }
    out.push_str("# AI Classifier page: new prompts being written, not saved\n\n");
    for draft in &snapshot.prompt_drafts {
        out.push_str(&format!(
            "- Heading \"{}\", answers \"{}\":\n\n",
            draft.heading, draft.answer_type
        ));
        out.push_str(&fenced("text", &draft.text));
        out.push('\n');
    }
}

/// The answers an AI filter keeps, as its settings page picks them: those
/// of each AI Classifier with any picked, and every answer of the others.
fn render_kept(kept: &[Kept], prompt_names: &HashMap<&str, String>, out: &mut String) {
    if kept.is_empty() {
        out.push_str("   - Keeps every answer: none is picked on its settings page\n");
        return;
    }
    let kept: Vec<String> = kept
        .iter()
        .map(|kept| {
            let name = prompt_names
                .get(kept.prompt.as_str())
                .cloned()
                .unwrap_or_else(|| kept.prompt.clone());
            let answers: Vec<String> = kept
                .answers
                .iter()
                .map(|answer| format!("\"{answer}\""))
                .collect();
            format!(
                "the answers {} of prompt \"{name}\" in row id {}",
                answers.join(" or "),
                kept.row
            )
        })
        .collect();
    out.push_str(&format!(
        "   - Keeps {}; every answer of the others\n",
        kept.join(", ")
    ));
}

/// The analyses the AI analysis page offers, each with the rows that run
/// it.
fn render_analyses(snapshot: &AppSnapshot, out: &mut String) {
    out.push_str("# AI analysis page: analyses\n\n");
    out.push_str("An AI analysis row runs one of these at a time.\n\n");
    for analysis in Analysis::ALL {
        let rows: Vec<String> = snapshot
            .layout
            .iter()
            .flat_map(Layout::rows)
            .filter(|row| row.analysis.flatten() == Some(analysis))
            .map(|row| format!("\"{}\"", row.name))
            .collect();
        let runs = if rows.is_empty() {
            "no row runs it".to_string()
        } else {
            format!("run by row {}", rows.join(", "))
        };
        out.push_str(&format!(
            "- \"{}\" ({runs}): {}\n",
            analysis.name(),
            analysis.description()
        ));
    }
    out.push('\n');
}

fn render_settings(snapshot: &AppSnapshot, out: &mut String) {
    out.push_str("# Settings page: providers\n\n");
    for provider in &snapshot.providers {
        let state = if provider.on { "on" } else { "off" };
        out.push_str(&format!(
            "- \"{}\" ({}, {state})\n",
            provider.label, provider.kind
        ));
        for (name, value) in &provider.details {
            out.push_str(&format!("  - {name}: {value}\n"));
        }
        if let Some(error) = &provider.error {
            out.push_str(&format!("  - Last error: {error}\n"));
        }
    }
    out.push_str("\n# Project Settings page: models\n\n");
    for (section, model) in &snapshot.project_models {
        let model = model.as_deref().unwrap_or("none picked");
        out.push_str(&format!("- {section}: using model \"{model}\"\n"));
    }
    out.push_str("\nThe models each section can pick from:\n\n");
    for (label, provider) in &snapshot.available_models {
        let provider = provider
            .as_ref()
            .map(|provider| format!(" ({provider})"))
            .unwrap_or_default();
        out.push_str(&format!("- \"{label}\"{provider}\n"));
    }
    out.push('\n');
}

fn render_documents(snapshot: &AppSnapshot, out: &mut String) {
    out.push_str("# Open documents (editor tabs)\n\n");
    if snapshot.documents.is_empty() {
        out.push_str("None.\n");
    }
    for document in &snapshot.documents {
        let path = document
            .path
            .as_ref()
            .map(|path| format!(", {path}"))
            .unwrap_or_else(|| ", not saved to a file yet".into());
        let dirty = if document.dirty {
            ", with unsaved changes"
        } else {
            ""
        };
        out.push_str(&format!("## {}{path}{dirty}\n\n", document.title));
        let chars = document.text.chars().count();
        if chars > DOCUMENT_MAX_CHARS {
            out.push_str(&format!(
                "The first {DOCUMENT_MAX_CHARS} of its {chars} characters:\n\n"
            ));
        }
        let language = if document.title.ends_with(".md") {
            "markdown"
        } else {
            "text"
        };
        out.push_str(&fenced(
            language,
            &excerpt(&document.text, DOCUMENT_MAX_CHARS),
        ));
        out.push('\n');
    }
}

/// A prompt's heading, else the start of its first line.
fn prompt_title(prompt: &PromptSnapshot) -> String {
    match &prompt.heading {
        Some(heading) => heading.clone(),
        None => excerpt(prompt.text.lines().next().unwrap_or_default(), 80),
    }
}

/// The first `max` characters of `text`, with "…" when it goes on.
pub fn excerpt(text: &str, max: usize) -> String {
    match text.char_indices().nth(max) {
        Some((end, _)) => format!("{}…", text[..end].trim_end()),
        None => text.to_string(),
    }
}

/// `text` in a fenced code block, its fence longer than any run of
/// backticks in it, so no text closes it early.
pub fn fenced(language: &str, text: &str) -> String {
    let longest = text
        .split(|ch| ch != '`')
        .map(str::len)
        .max()
        .unwrap_or_default();
    let fence = "`".repeat(longest.max(2) + 1);
    let newline = if text.ends_with('\n') { "" } else { "\n" };
    format!("{fence}{language}\n{text}{newline}{fence}\n")
}

#[cfg(test)]
mod tests {
    // `gpui_kit::*` has a `test` attribute of its own.
    use core::prelude::v1::test;

    use super::*;
    use project::{
        groups::{Item, Tree},
        layout::{Kept, LayoutRow},
    };

    const PUBMED: &str = "/api/datasources/import/pubmed";
    const PREPRINTS: &str = "/api/datasources/import/europe-pmc-ppr";

    fn source(name: &str, route: &str, on: bool) -> SourceSnapshot {
        SourceSnapshot {
            name: name.into(),
            route: route.into(),
            group: ImportGroup::of(route).label().into(),
            date_range: route
                .starts_with("/api/")
                .then(|| "2026-01-01 to today".into()),
            on,
        }
    }

    fn prompt(id: &str, heading: &str, text: &str) -> PromptSnapshot {
        PromptSnapshot {
            id: id.into(),
            heading: Some(heading.into()),
            group: "Prompts".into(),
            answer_type: Some("'yes' | 'no' | 'maybe'".into()),
            saved: Some("2026-10-10".into()),
            text: text.into(),
        }
    }

    /// Two sources on, an AI Classifier row that includes one of two prompts,
    /// an AI analysis row that runs the AI filter, and Welcome.md open.
    fn snapshot() -> AppSnapshot {
        AppSnapshot {
            layout: Some(Layout {
                tree: Tree::new(vec![
                    LayoutRow {
                        id: 1,
                        name: "1 Ascorbic Karolinska".into(),
                        kind: Some(LevelKind::DataSources),
                        data_sources: Some(vec![PREPRINTS.into(), PUBMED.into()]),
                        prompts: None,
                        analysis: None,
                        keep: None,
                    },
                    LayoutRow {
                        id: 2,
                        name: "2 Retinol Uppsala".into(),
                        kind: Some(LevelKind::AiClassifiers),
                        data_sources: None,
                        prompts: Some(vec!["p1".into()]),
                        analysis: None,
                        keep: None,
                    },
                    LayoutRow {
                        id: 3,
                        name: "3 Thiamine Sorbonne".into(),
                        kind: Some(LevelKind::AiAnalysis),
                        data_sources: None,
                        prompts: None,
                        analysis: Some(Some(Analysis::AiFilter)),
                        keep: Some(vec![Kept {
                            row: 2,
                            prompt: "p1".into(),
                            answers: vec!["yes".into(), "maybe".into()],
                        }]),
                    },
                ]),
            }),
            layout_error: None,
            running: false,
            revision: Some((2, "1f0c7a2".into())),
            data_sources: vec![
                source("Europe PMC preprints", PREPRINTS, true),
                source("Europe PMC PubMed Mirror", PUBMED, true),
                source("cov 6", "covidence:5cc79008", false),
            ],
            ai_classifier_prompts: vec![
                prompt("p1", "RCTs only", "Is this a randomised controlled trial?"),
                prompt("p2", "Adults", &"Are the participants adults? ".repeat(40)),
            ],
            prompt_drafts: vec![],
            providers: vec![ProviderSnapshot {
                label: "Claude Code".into(),
                kind: "Claude Code".into(),
                on: true,
                details: vec![("Auth".into(), "claude-cli".into())],
                error: None,
            }],
            project_models: vec![
                (
                    "AI suggestions".into(),
                    Some("Claude Opus 5.5 (effort: high)".into()),
                ),
                ("Default AI Classifier model".into(), None),
            ],
            available_models: vec![(
                "Claude Opus 5.5 (effort: high)".into(),
                Some("claude-code".into()),
            )],
            tabs: vec![
                TabSnapshot {
                    title: "🔬".into(),
                    active: true,
                    focused: true,
                },
                TabSnapshot {
                    title: "Welcome.md".into(),
                    active: false,
                    focused: false,
                },
            ],
            documents: vec![DocumentSnapshot {
                title: "Welcome.md".into(),
                path: Some("/tmp/forska-demo/Welcome.md".into()),
                dirty: true,
                text: "# Welcome\n\nUse ```code``` here.\n".into(),
            }],
        }
    }

    #[test]
    fn the_tree_lists_each_row_with_its_boxes_and_records() {
        let context = render_context(&snapshot());
        assert!(context.contains("1. Row \"1 Ascorbic Karolinska\" (id 1, data sources)"));
        assert!(context.contains("   - Data source \"Europe PMC preprints\": 100 000 records"));
        assert!(context.contains("   - Data source \"Europe PMC PubMed Mirror\": 100 000 records"));
        assert!(context.contains("   - Total records: 200 000"));
        assert!(context.contains("2. Row \"2 Retinol Uppsala\" (id 2, AI Classifier)"));
        assert!(context.contains("   - Prompt \"RCTs only\" (id p1)"));
        assert!(context.contains("   - Total records received: 200 000"));
        assert!(context.contains("   - Total records forwarded: 200"));
        // The AI analysis row runs the AI filter, which takes in what the
        // AI Classifier row forwards.
        assert!(context.contains("3. Row \"3 Thiamine Sorbonne\" (id 3, AI analysis)"));
        assert!(context.contains(
            "   - Analysis \"AI filter\": Keep the records that meet your criteria and filter \
             out the rest.\n   - Keeps the answers \"yes\" or \"maybe\" of prompt \"RCTs only\" \
             in row id 2; every answer of the others\n   - Total records received: 200\n"
        ));
        assert!(context.contains("The project's revision is 2 (1f0c7a2)."));
        assert!(context.contains("The tree is not running; the play button would run it."));
        // With no analysis, it takes in nothing.
        let mut snapshot = snapshot();
        if let Some(Item::Row(row)) = snapshot
            .layout
            .as_mut()
            .and_then(|layout| layout.tree.top.groups[0].items.get_mut(2))
        {
            row.analysis = Some(None);
            row.keep = None;
        }
        let context = render_context(&snapshot);
        assert!(context.contains("   - No analysis picked yet.\n   - Total records received: 0\n"));
        assert!(context.contains("- \"AI filter\" (no row runs it): "));
    }

    #[test]
    fn the_analyses_say_which_rows_run_them() {
        let context = render_context(&snapshot());
        assert!(context.contains(
            "# AI analysis page: analyses\n\nAn AI analysis row runs one of these at a time.\n\n\
             - \"AI filter\" (run by row \"3 Thiamine Sorbonne\"): Keep the records that meet \
             your criteria and filter out the rest.\n"
        ));
        assert!(!context.contains("AI analysis page: saved prompts"));
    }

    #[test]
    fn the_tree_includes_the_layout_json() {
        let snapshot = snapshot();
        let json = snapshot.layout.as_ref().unwrap().to_json();
        assert!(render_context(&snapshot).contains(&format!("```json\n{json}```\n")));
    }

    #[test]
    fn the_data_sources_are_grouped_and_say_whether_they_are_on() {
        let context = render_context(&snapshot());
        assert!(context.contains("2 of 3 data sources are on."));
        assert!(context.contains("## Life Sciences Databases"));
        assert!(context.contains(
            "- \"Europe PMC PubMed Mirror\" (on; route /api/datasources/import/pubmed, covers 2026-01-01 to today)"
        ));
        assert!(context.contains("## Covidence imports"));
        assert!(context.contains("- \"cov 6\" (off; route covidence:5cc79008)"));
    }

    #[test]
    fn included_prompts_go_in_whole_and_the_others_cut_short() {
        let snapshot = snapshot();
        let context = render_context(&snapshot);
        assert!(context.contains(
            "### \"RCTs only\" (id p1; saved 2026-10-10; answers 'yes' | 'no' | 'maybe'; \
             38 characters; included in row \"2 Retinol Uppsala\")"
        ));
        assert!(context.contains("Is this a randomised controlled trial?"));
        assert!(context.contains("not included in any row"));
        let long = &snapshot.ai_classifier_prompts[1].text;
        assert!(!context.contains(long.as_str()));
        assert!(context.contains(&excerpt(long, PROMPT_EXCERPT_CHARS)));
    }

    #[test]
    fn settings_tabs_and_documents_are_listed() {
        let context = render_context(&snapshot());
        assert!(context.contains("- \"Claude Code\" (Claude Code, on)\n  - Auth: claude-cli"));
        assert!(
            context.contains("- AI suggestions: using model \"Claude Opus 5.5 (effort: high)\"")
        );
        assert!(context.contains("- Default AI Classifier model: using model \"none picked\""));
        assert!(context.contains("- 🔬 (the project's tree) (active, shown in the focused pane)"));
        assert!(context.contains("- Welcome.md\n"));
        assert!(
            context.contains("## Welcome.md, /tmp/forska-demo/Welcome.md, with unsaved changes")
        );
        // The document's own backticks don't close its block.
        assert!(context.contains("````markdown\n# Welcome\n\nUse ```code``` here.\n````\n"));
    }

    #[test]
    fn without_a_tree_tab_the_snapshot_says_so() {
        let snapshot = AppSnapshot::default();
        let context = render_context(&snapshot);
        assert!(context.contains("There is no 🔬 tab."));
        assert!(context.contains("0 of 0 data sources are on."));
        assert!(context.contains("# Open documents (editor tabs)\n\nNone."));
    }

    #[test]
    fn the_system_prompt_frames_the_snapshot() {
        let snapshot = snapshot();
        let prompt = system_prompt(&snapshot);
        assert!(
            prompt.starts_with("You are Forska's assistant, inside the forska.ai desktop app.")
        );
        assert!(
            prompt
                .contains("Answer from the snapshot only. When it doesn't hold the answer, say so")
        );
        assert!(prompt.contains(&format!(
            "<app_state>\n{}</app_state>\n",
            render_context(&snapshot)
        )));
    }

    #[test]
    fn excerpts_cut_on_characters() {
        assert_eq!(excerpt("short", 10), "short");
        assert_eq!(excerpt("åäö and more", 3), "åäö…");
        assert_eq!(excerpt("two words", 4), "two…");
    }
}
