//! What the agent panel tells the model about the app: a snapshot of the
//! project's state, taken on each send, and the system prompt made from it.
//!
//! [`collect`] reads the snapshot out of the workspace: the 🔬 tab's layout
//! (its rows, their names and boxes, the records they receive and forward,
//! whether the tree runs and its revision), the Data Source page's list, the
//! AI Classifier prompts, the Analysis or transformation page's analyses, the Settings and
//! Project Settings selections, and the open tabs and editor buffers.
//! [`render_context`] and
//! [`system_prompt`] turn it into Markdown; they are pure, so the tests can
//! check what the model is told.

use std::collections::{BTreeSet, HashMap};

use editor::Editor;
use gpui_kit::*;
use project::{
    ai_classifiers::{PromptGroup, Prompts},
    analyses::{
        Analysis,
        compare::{CompareProject, listed_for},
    },
    data_sources::ImportGroup,
    human_classifiers::{Decided, HumanKind, JudgeRow, count_line},
    layout::{Kept, Layout},
    level::LevelKind,
    records::{
        EUROPE_PMC_PREPRINTS_ROUTE, EUROPE_PMC_PUBMED_ROUTE, KeptAnswers, OPENALEX_ROUTE,
        RecordRow, format_count, record_counts, record_flow, source_records,
    },
    reviews::Reviews,
    setup::once_each,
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
    /// The 🔬 tab's layout, as its `{}` view shows it as TOML. None without
    /// a 🔬 tab.
    pub layout: Option<Layout>,
    /// Why the text in the 🔬 tab's TOML view doesn't apply, while it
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
    /// The new prompt being written on the AI Classifier page, not yet
    /// added.
    pub prompt_draft: Option<DraftSnapshot>,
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
    /// The projects a Compare row can compare with: the other project
    /// files.
    pub compare_projects: Vec<CompareProject>,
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
        snapshot.compare_projects = listed_for(&setup, cx);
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
                date_range: source
                    .date_range
                    .and(sources.date_range_anywhere(&source.route))
                    .map(|range| range.label().to_string()),
                on: sources.is_enabled_anywhere(&source.route),
            })
            .collect();
        snapshot.ai_classifier_prompts = prompts(setup.ai_classifiers.read(cx));
        snapshot.prompt_draft = setup
            .ai_classifiers
            .read(cx)
            .draft()
            .map(|draft| DraftSnapshot {
                heading: draft.heading.read(cx).value().to_string(),
                answer_type: draft
                    .allowed_answers
                    .read(cx)
                    .answer_type(None, cx)
                    .unwrap_or_default(),
                text: draft.text.read(cx).value().to_string(),
            })
            // The answers start picked, so a prompt is being written once
            // it has a heading or text.
            .filter(|draft| {
                [&draft.heading, &draft.text]
                    .iter()
                    .any(|part| !part.trim().is_empty())
            });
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
from its data sources down through rows of AI Classifiers and Analysis or transformation.

The user is looking at the app and asks about its data and content. Below is \
a snapshot of the app's state, taken when they sent their latest message; \
your earlier answers may describe an older state, so trust the snapshot.

- Answer questions about the project and its data from the snapshot only. \
When it doesn't hold the answer, say so plainly, without guessing, and \
mention what the app does show that is related.
- Answer questions about how the app works from the guide below, and use the \
snapshot to make it concrete: this project's rows, sources and prompts.
- You cannot change anything in the app or run anything. When asked to set \
something up, give the steps to do it, numbered, with what to pick and type \
in each: the data sources to switch on, the prompts to write (a heading, \
the allowed answers and the prompt's text) and the analyses to run.
- Call things by the names the app shows: row names, data source names, \
prompt headings, tab titles.
- Keep answers short. Use Markdown: lists, and tables where they help.

<guide>
- A project is a tree of rows on its 🔬 tab. Records flow down it: a Data \
Source row's sources feed it, AI Classifier rows judge the records, and \
Analysis or transformation rows act on them. \"Edit Rows\" adds, moves \
and removes rows, and a row's \"Branch From Here\" splits the tree into \
tabs that each take the records their own way. File > Create New Project… starts a project.
- Data sources: \"Add Data Source\" on a Data Source row opens the Data \
Source page, a switch for each source (Europe PMC preprints, Europe PMC \
PubMed Mirror and OpenAlex, each covering 2026-01-01 to today). The row \
takes the records of those switched on; an article two sources hold comes \
twice until a Deduplicate row keeps one.
- AI Classifier: a row includes prompts, from the AI Classifier page \
(\"Add AI Classifier\"). Each prompt is a question asked of every record \
the row receives by the model Project Settings \
picks as the Default AI Classifier model. Its allowed answers constrain the \
answer: Yes or No; Yes, No or Maybe; Yes, No or Unsure; custom labels; any \
text; or a whole number in a range. The page has a new prompt to write \
(heading, allowed answers, text, then \"Add Prompt\", which includes it in \
the row) and the saved prompts, one library every project shares, each \
with a switch to include it. A prompt's page edits it. The answers are \
the row's; it passes every record on with them.
- Analysis or transformation: a row runs one analysis, picked on its page. \
Filter keeps the records whose answers its settings pick (answers to keep \
per prompt; for text, includes, a regex or an LLM judging against \
criteria; for a range, the numbers kept). Deduplicate keeps one record of \
each study, finding duplicates the way its settings pick: by identifiers \
(DOI, else PMID, else title, year and first author; the default), by \
title and abstract word for word, or by \
an LLM that looks past formatting and abstract headings. Count records counts them. Compare (below). Each box has an \
eye button for the analysis's page and a cog wheel for its settings.
- Compare sets the row's answers beside other forska.ai projects' \
judgments on the same articles: AI projects (their model's), human \
screenings and conflict resolutions. Its settings page picks the projects \
from those saved in the app, or imports one (\"Import Project…\": a \
forska.ai project export, or a CSV, RIS or XML table of reviewers' \
decisions). Its analysis page shows Project Stats for each pair (the row \
against each project, then each project against each human screening or \
conflict resolution): the articles both answered, those they answer \
differently, true conflicts (Include against Exclude; yes and maybe count \
as Include), Cohen's kappa, and sensitivity and specificity against the \
second, the reference. Under it, Article Judgments lists each article \
with every judge's answer, conflicts in red and agreements in green, \
filtered to all, conflicts or agreements.
- Settings holds the model providers; Project Settings picks the models: \
AI suggestions, the Default AI Classifier model and the Default Analysis or \
transformation model.
</guide>";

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
    render_draft(snapshot, &mut out);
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
            + usize::from(row.analysis.is_some())
    };
    // With branches, the rows of each set's first branch: the TOML below
    // has every branch.
    let rows = layout.first_tabs();
    // What a Filter row keeps of the answers of the AI Classifiers above
    // it, as the 🔬 page counts them: of each it keeps less than every
    // answer of, the answers picked of a list, the numbers of a range, or
    // the texts it keeps of any text.
    let kept = |ix: usize, row: &project::layout::LayoutRow| -> Vec<KeptAnswers> {
        if row.analysis != Some(Analysis::AiFilter) {
            return Vec::new();
        }
        row.keep
            .iter()
            .flatten()
            .filter_map(|kept| {
                let above = rows[..ix].iter().find(|above| {
                    above.id == kept.row
                        && above.kind == Some(LevelKind::AiClassifiers)
                        && above.prompts.iter().flatten().any(|id| *id == kept.prompt)
                })?;
                let prompt = snapshot
                    .ai_classifier_prompts
                    .iter()
                    .find(|prompt| prompt.id == kept.prompt)?;
                KeptAnswers::of(compare::prompt_filter(above, prompt), &kept.keep())
            })
            .collect()
    };
    let record_rows: Vec<RecordRow> = rows
        .iter()
        .enumerate()
        .map(|(ix, row)| RecordRow {
            kind: row.kind,
            boxes: boxes(row),
            sources: row
                .data_sources
                .iter()
                .flatten()
                .map(|route| route.clone().into())
                .collect(),
            analysis: row.analysis,
            match_by: row.match_by.unwrap_or_default(),
            kept: kept(ix, row),
        })
        .collect();
    let counts = record_counts(&record_rows);
    let flow = record_flow(&record_rows);
    let held = |route: &str| format_count(source_records(route).len() as u64);
    out.push_str(&format!(
        "Rows from the top. Records flow down from the data sources, through each \
         row to the next. The records are this prototype's sample, as the 🔬 \
         page counts them: articles on antibiotic stewardship, spread over the \
         sources, each source sending its own real record of an article, so that an \
         article two or three sources hold comes down as two or three records, and \
         OpenAlex sends a few twice, as other works of a study (a preprint or a \
         conference abstract). Europe PMC preprints hold {} records, \
         Europe PMC PubMed Mirror {} and OpenAlex {}, together {} articles; other \
         sources hold none. An AI Classifier row and an \
         Analysis or transformation row forward all the records they receive, but one running \
         Deduplicate keeps the first record of each study it finds, the way it is set to, \
         and forwards those (PubMed Mirror's abstracts carry markup, OpenAlex's are \
         rebuilt from their words, a preprint has a DOI of its own; the LLM's verdicts \
         are Claude's on the sample, copied), and one running \
         the Filter forwards those whose articles give, to each AI Classifier prompt it \
         keeps less than every answer of, an answer it keeps: one picked of a list, a \
         whole number in the range kept, or a text that includes the text, that the \
         regex matches or that an LLM judges to meet the criteria (a regex that isn't \
         one keeps every answer; the LLM's verdicts are made up, the same each time). \
         Every page gives an article the same answer to a prompt: for an AI Classifier \
         row with GPT-6-Astra or no model, the real answer of the project \"cov 8 | ai \
         revision 26-10-21\" to its prompt of the same heading (Population, \
         Intervention, Comparison, Outcome, Study Design or Other Criteria), as the \
         article page shows it; otherwise made up, the same each time, of the prompt's \
         type: one of its list, a whole number from its range's From to its To, or a \
         short text. One running Compare forwards all it receives, and compares the \
         decisions of the AI Classifier row above it, by its model (for GPT-6-Astra or \
         no model those \"cov 8 | ai revision 26-10-21\" made on the articles, for \
         Claude Opus 5.5 those of \"cov 8 | opus 5.5 load test 26-10-23\", for another \
         model made up), with the judgments of \
         other forska.ai projects: the project \"cov 8 | opus 5.5 load test 26-10-23\" \
         (Claude Opus 5.5) on the same six prompts, the human screening, and the \
         resolutions of the conflicts between the AI and the humans, all copied from \
         the server; the projects imported from files answer made up. Those projects \
         are project files of their own, in the app folders' projects/ (Compare lists \
         every other project there), seeded once from the sample. A human \
         classification row forwards all it receives too: its box is a human \
         screening, the reviewers' decision on each article, or a conflict \
         resolution, the decisions that settle where the judges above it (AI \
         Classifier rows and human screenings) disagree; their decisions are the \
         sample's (the server's human screening and conflict resolutions), or made up \
         for a file imported on the box's settings page.\n\n",
        held(EUROPE_PMC_PREPRINTS_ROUTE),
        held(EUROPE_PMC_PUBMED_ROUTE),
        held(OPENALEX_ROUTE),
        format_count(Reviews::sample().articles.len() as u64),
    ));
    if layout.tree.branches().len() > 1 {
        out.push_str(
            "The rows fork into branches, shown as tabs on the 🔬 page, one at a time; \
             each branch has rows of its own, and branches never merge again. Below are \
             the rows of each set of branches' first branch, as the TOML at the end of \
             this section has every branch (its `branches`).\n\n",
        );
    }
    for (ix, (row, counts)) in rows.iter().zip(&counts).enumerate() {
        let kind = match row.kind {
            Some(LevelKind::DataSources) => "data sources",
            Some(LevelKind::AiClassifiers) => "AI Classifier",
            Some(LevelKind::HumanClassifiers) => "human classification",
            Some(LevelKind::AiAnalysis) => "Analysis or transformation",
            None => {
                "new row, type not picked yet (AI Classifier, human classification, or \
                 Analysis or transformation)"
            }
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
                        format_count(source_records(route).len() as u64)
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
                if let Some(model) = &row.model {
                    out.push_str(&format!("   - Judges with the model \"{model}\"\n"));
                }
            }
            Some(LevelKind::HumanClassifiers) => match &row.human {
                Some(human) => {
                    let above: Vec<JudgeRow> = rows[..ix]
                        .iter()
                        .filter_map(JudgeRow::of_layout)
                        .filter(JudgeRow::is_settleable)
                        .collect();
                    let source = match &human.file {
                        Some(file) => format!("imported from {file}, made up"),
                        None => "the sample's".into(),
                    };
                    // Over the records it receives, each article once.
                    let received = once_each(flow[ix].received.iter().map(|record| record.article));
                    out.push_str(&format!(
                        "   - Box \"{}\": {}; decisions {source}; its box shows, without your \
                         decisions: {}; its page at random draws from the records left \
                         undecided\n",
                        human.kind.name(),
                        human.kind.description(),
                        count_line(human, &Decided::default(), &above, &received)
                    ));
                    if human.kind == HumanKind::Screening {
                        let names: Vec<String> =
                            human.reviewer_names().iter().map(|n| format!("\"{n}\"")).collect();
                        out.push_str(&format!("   - Reviewers: {}\n", names.join(", ")));
                    } else {
                        let settled: Vec<String> = human
                            .settled(&above)
                            .iter()
                            .map(|judge| format!("\"{}\" (id {})", judge.name, judge.row))
                            .collect();
                        out.push_str(&format!(
                            "   - Settles: {}; resolved by {}\n",
                            if settled.is_empty() { "no judge above yet".into() } else { settled.join(", ") },
                            human.resolved_by.unwrap_or_default().label().to_lowercase()
                        ));
                    }
                }
                None => out.push_str(
                    "   - No box yet: its page offers a human screening or a conflict resolution.\n",
                ),
            },
            Some(LevelKind::AiAnalysis) => match row.analysis {
                Some(analysis) => {
                    out.push_str(&format!(
                        "   - Analysis \"{}\": {}\n",
                        analysis.name(),
                        analysis.description()
                    ));
                    if analysis == Analysis::Deduplicate {
                        let by = row.match_by.unwrap_or_default();
                        let by = format!("{}: {}", by.label(), by.description());
                        out.push_str(&format!("   - Finds duplicates by {by}\n"));
                    }
                    if analysis == Analysis::AiFilter {
                        render_kept(row.keep.as_deref().unwrap_or_default(), &prompt_names, out);
                    }
                    if analysis == Analysis::Compare {
                        let received = &flow[ix].received;
                        compare::render_compare(row, &rows[..ix], received, snapshot, out);
                    }
                    let shown: Vec<String> = analysis
                        .box_counts(*counts)
                        .into_iter()
                        .map(|(label, count)| match label {
                            Some(label) => format!("{label} {}", format_count(count)),
                            None => format!("{} records", format_count(count)),
                        })
                        .collect();
                    if !shown.is_empty() {
                        out.push_str(&format!("   - Its box shows: {}\n", shown.join(", ")));
                    }
                }
                None => out.push_str("   - No analysis picked yet.\n"),
            },
            None => {}
        }
        if ix == 0 {
            out.push_str(&format!(
                "   - Total records: {}\n",
                format_count(counts.kept)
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
            "The 🔬 page's TOML view holds text that doesn't apply: {error}\n"
        ));
    }
    out.push_str("\nThe layout as the 🔬 page's `{}` view shows it as TOML:\n\n");
    out.push_str(&fenced("toml", &layout.to_toml()));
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

fn render_draft(snapshot: &AppSnapshot, out: &mut String) {
    let Some(draft) = &snapshot.prompt_draft else {
        return;
    };
    out.push_str("# AI Classifier page: a new prompt being written, not added\n\n");
    out.push_str(&format!(
        "- Heading \"{}\", answers \"{}\":\n\n",
        draft.heading, draft.answer_type
    ));
    out.push_str(&fenced("text", &draft.text));
    out.push('\n');
}

/// The answers a Filter keeps, as its settings page sets them: those
/// of each AI Classifier with any picked or an LLM judging them, and every
/// answer of the others.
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
            let answers = match (kept, kept.from, kept.to) {
                (
                    Kept {
                        includes: Some(text),
                        ..
                    },
                    ..,
                ) => format!("that include \"{text}\""),
                (
                    Kept {
                        regex: Some(regex), ..
                    },
                    ..,
                ) => {
                    format!("that the regex \"{regex}\" matches")
                }
                (
                    Kept {
                        judge: Some(criteria),
                        ..
                    },
                    ..,
                ) => {
                    format!("an LLM judges to meet \"{criteria}\"")
                }
                (_, Some(from), Some(to)) => format!("from {from} to {to}"),
                _ => {
                    let answers: Vec<String> = kept
                        .answers
                        .iter()
                        .map(|answer| format!("\"{answer}\""))
                        .collect();
                    answers.join(" or ")
                }
            };
            format!(
                "the answers {answers} of prompt \"{name}\" in row id {}",
                kept.row
            )
        })
        .collect();
    out.push_str(&format!(
        "   - Keeps {}; every answer of the others\n",
        kept.join(", ")
    ));
}

/// The analyses the Analysis or transformation page offers, each with the rows that run
/// it.
fn render_analyses(snapshot: &AppSnapshot, out: &mut String) {
    out.push_str("# Analysis or transformation page: analyses\n\n");
    out.push_str("An Analysis or transformation row runs one of these at a time.\n\n");
    for analysis in Analysis::ALL {
        let rows: Vec<String> = snapshot
            .layout
            .iter()
            .flat_map(Layout::rows)
            .filter(|row| row.analysis == Some(analysis))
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
            .unwrap_or_else(|| ", untitled, with no file yet".into());
        out.push_str(&format!("## {}{path}\n\n", document.title));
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

mod compare;
#[cfg(test)]
mod tests;
