//! The analyses an AI analysis row can run on the records it receives, as
//! its AI analysis page offers them, one at a time: so far the AI filter.
//! The page lists them as the AI Classifier page lists its prompts, each
//! with a switch, and switching one on switches off the one the row ran.
//!
//! Which analysis each row runs lives in an [`Analyses`] entity that the 🔬
//! tab owns, by the row's id, so it outlives the page, as do the answers of
//! each AI Classifier that the row's AI filter keeps, picked on its settings
//! page. On the 🔬 page the
//! row's box is named after it and holds three square buttons: an eye that
//! shows the analysis on its own page (see [`AnalysisPage`]), a cog wheel
//! that shows its settings page (see [`AnalysisSettingsPage`]), and a "…"
//! button with a menu of the analysis's actions. Nothing runs yet, and
//! nothing here talks to the API: the page lists mock articles.

mod analysis_page;
mod page;
mod settings_page;

use std::collections::{HashMap, HashSet};

use gpui_kit::component::Icon;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde::{Deserialize, Serialize};
use ui::{icons, list_page, theme};
use workspace::{Item, Workspace};

use crate::{
    ai_classifiers::Classifications,
    level::LevelKind,
    reviews::ReviewsView,
    setup::{ProjectSetup, box_count},
};

pub use analysis_page::{AnalysisPage, open_analysis_page};
pub use page::{render_page, render_sections};
pub use settings_page::{
    AnalysisSettingsPage, CLASSIFIERS_LABEL, CRITERIA_LABEL, Classifier, ClassifierGroup,
    EVERY_ANSWER_LABEL, JUDGE_LABEL, KEEP_DESCRIPTION, KEEP_LABEL, NO_CLASSIFIERS_TEXT,
    classifiers_by_group, open_analysis_settings,
};

/// The heading of the AI analysis page's list, and what screen readers call
/// it.
pub const ANALYSES_LABEL: &str = "Analyses";
/// The item of an AI analysis box's menu that takes the analysis out of
/// the row.
pub const REMOVE_ANALYSIS_LABEL: &str = "Remove Analysis";

/// An analysis an AI analysis row can run, and in the JSON layout, the
/// row's `"analysis"`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Analysis {
    /// Keeps the records that meet the criteria and filters out the rest.
    #[serde(rename = "ai_filter")]
    AiFilter,
}

impl Analysis {
    /// Every analysis, in the AI analysis page's order.
    pub const ALL: [Self; 1] = [Self::AiFilter];

    /// Its name, on the AI analysis page and on its box.
    pub fn name(self) -> &'static str {
        match self {
            Self::AiFilter => "AI filter",
        }
    }

    /// What it does, under its name on the AI analysis page.
    pub fn description(self) -> &'static str {
        match self {
            Self::AiFilter => "Keep the records that meet your criteria and filter out the rest.",
        }
    }

    /// The title of its page, which its box's eye button shows.
    pub fn page_title(self) -> &'static str {
        match self {
            Self::AiFilter => "AI filter analysis",
        }
    }

    /// What screen readers call its box's eye button, and the item of its
    /// box's menu that does the same: show its page.
    pub fn show_label(self) -> &'static str {
        match self {
            Self::AiFilter => "Show AI filter analysis",
        }
    }

    /// The title of its settings page, which its box's cog wheel shows.
    pub fn settings_title(self) -> &'static str {
        match self {
            Self::AiFilter => "AI filter settings",
        }
    }

    /// What screen readers call its box's cog wheel, and the item of its
    /// box's menu that does the same: show its settings page.
    pub fn settings_label(self) -> &'static str {
        match self {
            Self::AiFilter => "Show AI filter settings",
        }
    }

    /// Its icon on the AI analysis page.
    pub fn icon(self) -> &'static [u8] {
        match self {
            Self::AiFilter => icons::FILTER,
        }
    }
}

/// An AI Classifier on the 🔬 page, whose answers an AI filter keeps: an
/// AI Classifier row and a prompt it includes.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ClassifierId {
    pub row: usize,
    pub prompt: SharedString,
}

/// What an AI filter offers to keep of an AI Classifier's answers, by what
/// they are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeepOptions {
    /// Answers to pick, one by one (see [`Classifications::answers`]).
    Answers(Vec<SharedString>),
    /// Any text: every answer, or those an LLM judges to meet criteria.
    AnyText,
    /// Whole numbers from `low` to `high`, of which a range is kept, `low`
    /// below `high`.
    Range { low: i64, high: i64 },
    /// Nothing to set, as for whole numbers with no lower or upper bound:
    /// every answer is kept.
    Every,
}

impl KeepOptions {
    /// What the AI filter offers for a prompt whose answers are
    /// `answer_type`.
    pub fn of(answer_type: Option<&str>) -> Self {
        let classifications = Classifications::parse(answer_type);
        if let Some(answers) = classifications.as_ref().and_then(Classifications::answers) {
            return Self::Answers(answers);
        }
        match classifications {
            Some(Classifications::AnyText) => Self::AnyText,
            Some(Classifications::Range {
                from: Some(from),
                to: Some(to),
            }) if from != to => Self::Range {
                low: from.min(to),
                high: from.max(to),
            },
            _ => Self::Every,
        }
    }

    /// The numbers kept of a range, `range` within its bounds, or with
    /// none, all of them.
    pub fn kept_range(low: i64, high: i64, range: Option<(i64, i64)>) -> (i64, i64) {
        let (from, to) = range.unwrap_or((low, high));
        let (from, to) = (from.min(to), from.max(to));
        (from.clamp(low, high), to.clamp(low, high))
    }
}

/// What an AI filter keeps of an AI Classifier's answers.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Keep {
    /// The answers picked; with none, every answer is kept.
    pub answers: HashSet<SharedString>,
    /// For answers that are any text, whether an LLM judges them, keeping
    /// those that meet `criteria`, rather than keeping every one.
    pub judged: bool,
    /// What the LLM judges the answers against. It stays while `judged` is
    /// off, for when it is back on.
    pub criteria: SharedString,
    /// For answers that are whole numbers in a range, the numbers kept,
    /// from and to; with none, all of them.
    pub range: Option<(i64, i64)>,
}

/// The analysis each AI analysis row runs, by the row's id: at most one;
/// and the answers its AI filter keeps.
#[derive(Default)]
pub struct Analyses {
    chosen: HashMap<usize, Analysis>,
    /// What each row's AI filter keeps, by the row's id and then by AI
    /// Classifier. They stay while the row runs no analysis, or the AI
    /// Classifier is gone, for when it is back.
    kept: HashMap<usize, HashMap<ClassifierId, Keep>>,
}

impl Analyses {
    /// The analysis the row `row` runs.
    pub fn analysis(&self, row: usize) -> Option<Analysis> {
        self.chosen.get(&row).copied()
    }

    /// Makes the row `row` run `analysis`, in place of the one it ran, or
    /// with none, none.
    pub fn set(&mut self, row: usize, analysis: Option<Analysis>, cx: &mut Context<Self>) {
        let ran = match analysis {
            Some(analysis) => self.chosen.insert(row, analysis),
            None => self.chosen.remove(&row),
        };
        if ran != analysis {
            cx.notify();
        }
    }

    /// Switches `analysis` on for the row `row`, switching off the one it
    /// ran, or, if the row runs it, off, as its switch does.
    pub fn toggle(&mut self, row: usize, analysis: Analysis, cx: &mut Context<Self>) {
        let on = self.analysis(row) != Some(analysis);
        self.set(row, on.then_some(analysis), cx);
    }

    /// What the AI filter of the row `row` keeps of `classifier`, if
    /// anything is set.
    pub fn keep(&self, row: usize, classifier: &ClassifierId) -> Option<&Keep> {
        self.kept.get(&row).and_then(|kept| kept.get(classifier))
    }

    /// What the AI filter of the row `row` keeps of `classifier`, to change.
    fn keep_mut(&mut self, row: usize, classifier: &ClassifierId) -> &mut Keep {
        self.kept
            .entry(row)
            .or_default()
            .entry(classifier.clone())
            .or_default()
    }

    /// Whether the AI filter of the row `row` keeps `answer` of
    /// `classifier`: whether it is picked.
    pub fn is_kept(&self, row: usize, classifier: &ClassifierId, answer: &str) -> bool {
        self.keep(row, classifier)
            .is_some_and(|keep| keep.answers.contains(answer))
    }

    /// Picks `answer` of `classifier` for the AI filter of the row `row` to
    /// keep, or if it is picked, unpicks it, as its checkbox does.
    pub fn toggle_kept(
        &mut self,
        row: usize,
        classifier: &ClassifierId,
        answer: &SharedString,
        cx: &mut Context<Self>,
    ) {
        let answers = &mut self.keep_mut(row, classifier).answers;
        if !answers.remove(answer) {
            answers.insert(answer.clone());
        }
        cx.notify();
    }

    /// Makes an LLM judge the answers of `classifier` for the AI filter of
    /// the row `row`, or keep every one, as its radio buttons do.
    pub fn set_judged(
        &mut self,
        row: usize,
        classifier: &ClassifierId,
        judged: bool,
        cx: &mut Context<Self>,
    ) {
        let keep = self.keep_mut(row, classifier);
        if keep.judged != judged {
            keep.judged = judged;
            cx.notify();
        }
    }

    /// Sets what the LLM judges the answers of `classifier` against, for
    /// the AI filter of the row `row`.
    pub fn set_criteria(
        &mut self,
        row: usize,
        classifier: &ClassifierId,
        criteria: SharedString,
        cx: &mut Context<Self>,
    ) {
        let keep = self.keep_mut(row, classifier);
        if keep.criteria != criteria {
            keep.criteria = criteria;
            cx.notify();
        }
    }

    /// Sets the numbers the AI filter of the row `row` keeps of
    /// `classifier`, from and to, as its range slider does.
    pub fn set_range(
        &mut self,
        row: usize,
        classifier: &ClassifierId,
        range: (i64, i64),
        cx: &mut Context<Self>,
    ) {
        let keep = self.keep_mut(row, classifier);
        if keep.range != Some(range) {
            keep.range = Some(range);
            cx.notify();
        }
    }

    /// Sets what the AI filter of the row `row` keeps of each of
    /// `classifiers` to what `kept` holds of it, and to every answer for
    /// those it leaves out, keeping the criteria of those it doesn't judge.
    /// The AI Classifiers not among `classifiers` keep theirs.
    pub fn set_kept(
        &mut self,
        row: usize,
        classifiers: &[ClassifierId],
        mut kept: HashMap<ClassifierId, Keep>,
        cx: &mut Context<Self>,
    ) {
        let set = self.kept.entry(row).or_default();
        let mut changed = false;
        for classifier in classifiers {
            let old = set.get(classifier).cloned().unwrap_or_default();
            let mut keep = kept.remove(classifier).unwrap_or_default();
            if !keep.judged {
                keep.criteria = old.criteria.clone();
            }
            if keep != old {
                changed = true;
                set.insert(classifier.clone(), keep);
            }
        }
        if changed {
            cx.notify();
        }
    }

    /// Makes the row `to` run what the row `from` runs, keeping the same
    /// answers, as a copy of the row does.
    pub fn copy_row(&mut self, from: usize, to: usize, cx: &mut Context<Self>) {
        if let Some(kept) = self.kept.get(&from).cloned() {
            self.kept.insert(to, kept);
            cx.notify();
        }
        if let Some(analysis) = self.analysis(from) {
            self.set(to, Some(analysis), cx);
        }
    }
}

/// A row on a way through the tabs, down to an analysis row: its kind,
/// how many boxes it shows and its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PathRow {
    pub kind: Option<LevelKind>,
    pub boxes: usize,
    pub name: SharedString,
}

/// What keeps an analysis row from receiving records to work on: a data
/// source's, passed down through an AI Classifier.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Missing {
    /// The data sources row has no source on.
    DataSource,
    /// No AI Classifier row is above it.
    Classifier,
    /// A row above it, called `name`, has nothing chosen, so it passes no
    /// records on: an inserted row with no type yet, an AI Classifier that
    /// includes no prompt or an AI analysis row that runs nothing.
    Empty {
        name: SharedString,
        kind: Option<LevelKind>,
    },
}

impl Missing {
    /// What to do about it, as the analysis page says.
    pub fn text(&self) -> String {
        match self {
            Self::DataSource => "Turn on a data source in the data sources row.".into(),
            Self::Classifier => "Add an AI Classifier row above this row, with a prompt.".into(),
            Self::Empty { name, kind: None } => format!(
                "Make \u{201c}{name}\u{201d} an AI Classifier or AI analysis row: \
                 it passes no records on yet."
            ),
            Self::Empty {
                name,
                kind: Some(LevelKind::AiClassifiers),
            } => format!("Include a prompt in the AI Classifier row \u{201c}{name}\u{201d}."),
            Self::Empty {
                name,
                kind: Some(LevelKind::AiAnalysis),
            } => format!(
                "Pick an analysis for the AI analysis row \u{201c}{name}\u{201d}: it passes \
                 no records on yet."
            ),
            Self::Empty {
                name,
                kind: Some(LevelKind::DataSources),
            } => format!("Turn on a data source in \u{201c}{name}\u{201d}."),
        }
    }
}

/// What the last row of `path`, from the data sources row down, lacks to
/// receive records to analyse: none once the data sources row has a source
/// on and every row between passes records on, at least one of them an AI
/// Classifier. Records flow as the 🔬 page counts them (see
/// [`record_counts`](crate::records::record_counts)): a row passes on what it receives only while it has
/// boxes.
pub fn missing(path: &[PathRow]) -> Vec<Missing> {
    let Some((sources, between)) = path.split_first() else {
        return vec![Missing::DataSource];
    };
    let between = &between[..between.len().saturating_sub(1)];
    let mut missing = Vec::new();
    if sources.boxes == 0 {
        missing.push(Missing::DataSource);
    }
    if !between
        .iter()
        .any(|row| row.kind == Some(LevelKind::AiClassifiers))
    {
        missing.push(Missing::Classifier);
    }
    missing.extend(
        between
            .iter()
            .filter(|row| row.boxes == 0)
            .map(|row| Missing::Empty {
                name: row.name.clone(),
                kind: row.kind,
            }),
    );
    missing
}

#[cfg(test)]
mod tests {
    use super::{LevelKind, Missing, PathRow, missing};

    fn row(kind: Option<LevelKind>, boxes: usize, name: &'static str) -> PathRow {
        PathRow {
            kind,
            boxes,
            name: name.into(),
        }
    }

    const SOURCES: Option<LevelKind> = Some(LevelKind::DataSources);
    const CLASSIFIER: Option<LevelKind> = Some(LevelKind::AiClassifiers);
    const ANALYSIS: Option<LevelKind> = Some(LevelKind::AiAnalysis);

    #[test]
    fn an_analysis_row_wants_a_source_fed_through_a_classifier() {
        let filter = row(ANALYSIS, 1, "3 Filter");
        assert_eq!(
            missing(&[
                row(SOURCES, 1, "1"),
                row(CLASSIFIER, 2, "2"),
                filter.clone()
            ]),
            []
        );
        assert_eq!(
            missing(&[
                row(SOURCES, 0, "1"),
                row(CLASSIFIER, 0, "2"),
                filter.clone()
            ]),
            [
                Missing::DataSource,
                Missing::Empty {
                    name: "2".into(),
                    kind: CLASSIFIER
                }
            ]
        );
        // Right under the data sources, it has no AI Classifier to feed it.
        assert_eq!(
            missing(&[row(SOURCES, 1, "1"), filter.clone()]),
            [Missing::Classifier]
        );
        // A row between with nothing chosen passes nothing on.
        assert_eq!(
            missing(&[
                row(SOURCES, 1, "1"),
                row(CLASSIFIER, 1, "2"),
                row(None, 0, "4 New"),
                filter.clone()
            ]),
            [Missing::Empty {
                name: "4 New".into(),
                kind: None
            }]
        );
        // Another analysis between passes on all it receives.
        assert_eq!(
            missing(&[
                row(SOURCES, 1, "1"),
                row(CLASSIFIER, 1, "2"),
                row(ANALYSIS, 1, "4"),
                filter.clone()
            ]),
            []
        );
        // Its own boxes don't count: what it receives does.
        assert_eq!(
            missing(&[
                row(SOURCES, 1, "1"),
                row(CLASSIFIER, 1, "2"),
                row(ANALYSIS, 0, "3")
            ]),
            []
        );
    }

    #[test]
    fn what_is_missing_says_what_to_do() {
        assert_eq!(
            Missing::Empty {
                name: "4 Retinol Oxford".into(),
                kind: CLASSIFIER
            }
            .text(),
            "Include a prompt in the AI Classifier row \u{201c}4 Retinol Oxford\u{201d}."
        );
        assert!(Missing::DataSource.text().contains("data source"));
        assert!(Missing::Classifier.text().contains("AI Classifier"));
    }
}
