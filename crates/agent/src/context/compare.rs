//! What the model is told of a row running Compare: the projects it compares
//! with and the statistics of each pair, as the row's Compare analysis page
//! shows them.

use project::{
    analyses::compare::{CompareSettings, Judgments, ROW_JUDGE, current_id, stats_values},
    answers::Allowed,
    layout::LayoutRow,
    level::LevelKind,
    records::Record,
    reviews::AnswerFilter,
};

use super::{AppSnapshot, PromptSnapshot, prompt_title};

/// The lines of the Compare row `row`, under `above`, the rows over it
/// from the top, receiving `received`: the projects it compares with, those
/// imported, and each pair's statistics.
pub(super) fn render_compare(
    row: &LayoutRow,
    above: &[LayoutRow],
    received: &[Record],
    snapshot: &AppSnapshot,
    out: &mut String,
) {
    let settings = CompareSettings {
        selected: row
            .compare_with
            .iter()
            .flatten()
            .map(|id| current_id(id).to_string().into())
            .collect(),
        imported: row.imported_projects.clone().unwrap_or_default(),
    };
    for project in &settings.imported {
        let file = project
            .file
            .as_ref()
            .map(|file| format!(", from {file}"))
            .unwrap_or_default();
        out.push_str(&format!(
            "   - Imported project \"{}\" (id {}, {}{file})\n",
            project.name,
            project.id,
            project.kind.label()
        ));
    }
    let projects = settings.compared(snapshot.compare_projects.clone());
    if projects.is_empty() {
        out.push_str("   - Compares with no project yet: its Compare settings page picks them.\n");
        return;
    }
    let names: Vec<String> = projects
        .iter()
        .map(|project| match &project.model {
            Some(model) => format!("\"{}\" ({}, {model})", project.name, project.kind.label()),
            None => format!("\"{}\" ({})", project.name, project.kind.label()),
        })
        .collect();
    out.push_str(&format!(
        "   - Compares this row's answers with {}\n",
        names.join(", ")
    ));
    let articles: Vec<usize> = received.iter().map(|record| record.article).collect();
    let judgments = Judgments::new(&articles, &answer_filters(above, snapshot), projects);
    out.push_str(&format!(
        "   - Project stats over the {} articles the row receives (the sample's, made up \
         where it has none; yes and maybe count as Include, no as Exclude; the second of a \
         pair is the reference):\n",
        judgments.articles.len()
    ));
    for comparison in judgments.comparisons() {
        let [
            overlap,
            conflicts,
            true_conflicts,
            kappa,
            sensitivity,
            specificity,
        ] = stats_values(&comparison.stats);
        let name = |judge| match judgments.name(judge) {
            name if name == ROW_JUDGE => name.to_string(),
            name => format!("\"{name}\""),
        };
        out.push_str(&format!(
            "     - {} vs {}: overlap {overlap}, conflicts {conflicts}, true conflicts \
             {true_conflicts}, Cohen's kappa {kappa}, sensitivity {sensitivity}, specificity \
             {specificity}\n",
            name(comparison.judge),
            name(comparison.reference),
        ));
    }
}

/// The answer filters of the AI Classifier rows of `above`, whose answers
/// the row's are: of each prompt they include that allows a list of
/// answers.
fn answer_filters(above: &[LayoutRow], snapshot: &AppSnapshot) -> Vec<AnswerFilter> {
    above
        .iter()
        .filter(|row| row.kind == Some(LevelKind::AiClassifiers))
        .flat_map(|row| row.prompts.iter().flatten().map(move |id| (row, id)))
        .filter_map(|(row, id)| {
            let prompt = snapshot
                .ai_classifier_prompts
                .iter()
                .find(|prompt| prompt.id == *id)?;
            let filter = prompt_filter(row, prompt);
            (!filter.answers().is_empty()).then_some(filter)
        })
        .collect()
}

/// The answer filter of `prompt` in the AI Classifier row `row`, whatever
/// it allows: its answers are those every page gives (see
/// [`project::answers`]), by the row's model.
pub(super) fn prompt_filter(row: &LayoutRow, prompt: &PromptSnapshot) -> AnswerFilter {
    AnswerFilter {
        key: format!("{}/{}", row.id, prompt.id).into(),
        prompt: prompt.id.clone().into(),
        label: prompt_title(prompt).into(),
        heading: prompt.heading.clone().map(Into::into),
        model: row.model.clone().map(Into::into),
        allowed: Allowed::of(prompt.answer_type.as_deref()),
    }
}
