//! The analyses an Analysis or transformation row can run on the records it receives, as
//! its Analysis or transformation page offers them, one at a time: the Filter,
//! Deduplicate, Count records and Compare (see [`compare`]). The page lists them as the AI Classifier
//! page lists its prompts, each with a switch, and switching one on
//! switches off the one the row ran.
//!
//! Which analysis each row runs lives in an [`Analyses`] entity that the 🔬
//! tab owns, by the row's id, so it outlives the page, as do the answers of
//! each AI Classifier that the row's Filter keeps, picked on its settings
//! page, and how its Deduplicate finds duplicates, by identifiers as
//! forska.ai's Covidence import does, by title and abstract, or by an LLM
//! (see [`MatchBy`]), picked on its. On the 🔬 page the
//! row's box is named after it and holds three square buttons: an eye that
//! shows the analysis on its own page (see [`AnalysisPage`]), a cog wheel
//! that shows its settings page (see [`AnalysisSettingsPage`]), and a "…"
//! button with a menu of the analysis's actions; the boxes of Count records
//! and Deduplicate show counts of the records the row receives instead (see
//! [`Analysis::box_counts`]), and clicked, show their settings pages.
//! What the Filter keeps of each AI Classifier, the answers picked of a
//! list, the numbers of a range, or of any text those that include a text,
//! that a regex matches or that an LLM judges to meet criteria (see
//! [`Keep`]), narrows the records it forwards and its page's list alike
//! (see [`KeptAnswers`]). Nothing runs yet, and
//! nothing here talks to the API: the page lists mock articles, whose
//! answers are the sample's or made up (see [`crate::answers`]).

mod analysis_page;
pub mod compare;
mod deduplicate;
mod page;
mod settings_page;

use std::collections::{BTreeMap, HashMap, HashSet};

use gpui_kit::component::Icon;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use regex::Regex;
use serde::{Deserialize, Serialize};
use ui::{icons, list_page, theme};
use workspace::{Item, Workspace};

use crate::{
    answers::Allowed,
    level::LevelKind,
    records::{Keeps, KeptAnswers, RecordCounts},
    reviews::{AnswerFilter, ListedRecord, ReviewsEvent, ReviewsView, open_article_page},
    setup::{ProjectSetup, received_records, row_missing},
};

pub(crate) use analysis_page::notice;
pub use analysis_page::{AnalysisPage, answer_filters, kept_answers, open_analysis_page};
pub use compare::{ComparePage, CompareSettings, CompareSettingsPage};
pub use deduplicate::{Citation, MATCH_BY_LABEL, MatchBy};
pub use page::{render_page, render_sections};
pub use settings_page::{
    AnalysisSettingsPage, CLASSIFIERS_LABEL, CRITERIA_LABEL, Classifier, INCLUDES_LABEL,
    KEEP_DESCRIPTION, KEEP_LABEL, NO_CLASSIFIERS_TEXT, REGEX_LABEL, classifiers_above,
    open_analysis_settings,
};

/// The heading of the Analysis or transformation page's list, and what screen readers call
/// it.
pub const ANALYSES_LABEL: &str = "Analyses";
/// The item of an Analysis or transformation box's menu that takes the analysis out of
/// the row.
pub const REMOVE_ANALYSIS_LABEL: &str = "Remove Analysis";
/// The label of the count of duplicates on Deduplicate's box.
pub const DUPLICATES_LABEL: &str = "Duplicates";
/// The label of the count of records left on Deduplicate's box, once the
/// duplicates are removed.
pub const REMAINING_LABEL: &str = "Remaining";

/// An analysis an Analysis or transformation row can run, and in the TOML layout, the
/// row's `analysis`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Analysis {
    /// Keeps the records that meet the criteria and filters out the rest.
    #[serde(rename = "ai_filter")]
    AiFilter,
    /// Keeps one record of each study and filters out its duplicates, such
    /// as the same study from several data sources.
    #[serde(rename = "deduplicate")]
    Deduplicate,
    /// Counts the records and passes them all on.
    #[serde(rename = "count_records")]
    CountRecords,
    /// Compares the AI Classifiers' answers with other forska.ai projects'
    /// judgments, and passes every record on.
    #[serde(rename = "compare")]
    Compare,
}

impl Analysis {
    /// Every analysis, in the Analysis or transformation page's order.
    pub const ALL: [Self; 4] = [
        Self::AiFilter,
        Self::Deduplicate,
        Self::CountRecords,
        Self::Compare,
    ];

    /// Its name, on the Analysis or transformation page and on its box.
    pub fn name(self) -> &'static str {
        match self {
            Self::AiFilter => "Filter",
            Self::Deduplicate => "Deduplicate",
            Self::CountRecords => "Count records",
            Self::Compare => "Compare",
        }
    }

    /// What it does, under its name on the Analysis or transformation page.
    pub fn description(self) -> &'static str {
        match self {
            Self::AiFilter => "Keep the records that meet your criteria and filter out the rest.",
            Self::Deduplicate => "Keep one record of each study and filter out its duplicates.",
            Self::CountRecords => "Count the records and pass them all on.",
            Self::Compare => {
                "Compare the AI Classifiers' answers with other projects' judgments, AI, human \
                 or conflict resolutions, and pass every record on."
            }
        }
    }

    /// Whether it keeps answers of the AI Classifiers that feed its row,
    /// which its pages pick: only the Filter does.
    pub fn keeps_answers(self) -> bool {
        self == Self::AiFilter
    }

    /// Whether it works on the answers of the AI Classifiers that feed its
    /// row, so that its row needs one above it: the Filter keeps some, and
    /// Compare compares them.
    pub fn needs_classifier(self) -> bool {
        matches!(self, Self::AiFilter | Self::Compare)
    }

    /// Whether its box on the 🔬 page shows counts of records in place of
    /// the buttons (see [`Self::box_counts`]), and shows its settings page
    /// when clicked: Count records' and Deduplicate's do.
    pub fn shows_counts(self) -> bool {
        matches!(self, Self::CountRecords | Self::Deduplicate)
    }

    /// The counts its box on the 🔬 page shows under its name, one to a
    /// line, each after its label if it has one, from the `counts` of the
    /// records its row receives and keeps: for Count records how many it
    /// receives; for Deduplicate how many of those are duplicates, and how
    /// many remain once they are removed; none for the Filter, whose box
    /// has its buttons.
    pub fn box_counts(self, counts: RecordCounts) -> Vec<(Option<&'static str>, u64)> {
        let received = counts.received.unwrap_or_default();
        match self {
            Self::AiFilter | Self::Compare => Vec::new(),
            Self::CountRecords => vec![(None, received)],
            Self::Deduplicate => vec![
                (Some(DUPLICATES_LABEL), received.saturating_sub(counts.kept)),
                (Some(REMAINING_LABEL), counts.kept),
            ],
        }
    }

    /// What its settings page says while it has nothing to set: none for
    /// the Filter, Deduplicate and Compare, which have settings.
    pub fn nothing_to_set(self) -> Option<&'static str> {
        match self {
            Self::AiFilter | Self::Deduplicate | Self::Compare => None,
            Self::CountRecords => Some(
                "Nothing to set yet: Count records counts the records the row receives and \
                 passes them all on.",
            ),
        }
    }

    /// The title of its page, which its box's eye button shows.
    pub fn page_title(self) -> &'static str {
        match self {
            Self::AiFilter => "Filter analysis",
            Self::Deduplicate => "Deduplicate analysis",
            Self::CountRecords => "Count records analysis",
            Self::Compare => "Compare analysis",
        }
    }

    /// What screen readers call its box's eye button, and the item of its
    /// box's menu that does the same: show its page.
    pub fn show_label(self) -> &'static str {
        match self {
            Self::AiFilter => "Show Filter analysis",
            Self::Deduplicate => "Show Deduplicate analysis",
            Self::CountRecords => "Show Count records analysis",
            Self::Compare => "Show Compare analysis",
        }
    }

    /// The title of its settings page, which its box's cog wheel shows.
    pub fn settings_title(self) -> &'static str {
        match self {
            Self::AiFilter => "Filter settings",
            Self::Deduplicate => "Deduplicate settings",
            Self::CountRecords => "Count records settings",
            Self::Compare => "Compare settings",
        }
    }

    /// What screen readers call its box's cog wheel, and the item of its
    /// box's menu that does the same: show its settings page.
    pub fn settings_label(self) -> &'static str {
        match self {
            Self::AiFilter => "Show Filter settings",
            Self::Deduplicate => "Show Deduplicate settings",
            Self::CountRecords => "Show Count records settings",
            Self::Compare => "Show Compare settings",
        }
    }

    /// Its icon on the Analysis or transformation page.
    pub fn icon(self) -> &'static [u8] {
        match self {
            Self::AiFilter => icons::FILTER,
            Self::Deduplicate => icons::COPIES,
            Self::CountRecords => icons::HASH,
            Self::Compare => icons::COMPARE,
        }
    }
}

/// An AI Classifier on the 🔬 page, whose answers a Filter keeps: an
/// AI Classifier row and a prompt it includes.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ClassifierId {
    pub row: usize,
    pub prompt: SharedString,
}

/// What a Filter offers to keep of an AI Classifier's answers, by what
/// they are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeepOptions {
    /// Answers to pick, one by one (see
    /// [`Classifications::answers`](crate::ai_classifiers::Classifications::answers)).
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
    /// What the Filter offers for a prompt whose answers are
    /// `answer_type`.
    pub fn of(answer_type: Option<&str>) -> Self {
        Self::allowing(&Allowed::of(answer_type))
    }

    /// What the Filter offers for a prompt that allows `allowed`.
    pub fn allowing(allowed: &Allowed) -> Self {
        match *allowed {
            Allowed::List(ref answers) => Self::Answers(answers.clone()),
            Allowed::AnyText => Self::AnyText,
            Allowed::Range {
                from: Some(from),
                to: Some(to),
            } if from != to => Self::Range {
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

/// Which answers that are any text a Filter keeps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TextKeep {
    /// Every one.
    #[default]
    Every,
    /// Those that include a text, as [`str::contains`] finds it, case and
    /// all, as JavaScript's `includes` does.
    Includes,
    /// Those a regex matches, anywhere in them.
    Regex,
    /// Those an LLM judges to meet criteria.
    Judge,
}

impl TextKeep {
    /// Every way, in the order the settings page offers them.
    pub const ALL: [Self; 4] = [Self::Every, Self::Includes, Self::Regex, Self::Judge];

    /// Its radio button's label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Every => "Keep every answer",
            Self::Includes => "Includes",
            Self::Regex => "Matches regex",
            Self::Judge => "LLM as a judge",
        }
    }
}

/// What a Filter keeps of an AI Classifier's answers.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Keep {
    /// The answers picked; with none, every answer is kept.
    pub answers: HashSet<SharedString>,
    /// For answers that are any text, which it keeps.
    pub text: TextKeep,
    /// The text each way but [`TextKeep::Every`] keeps them by: what they
    /// include, the regex that matches them or the criteria the LLM judges
    /// them against. Each stays while another way is picked, for when it is
    /// back; an empty one is left out.
    pub texts: HashMap<TextKeep, SharedString>,
    /// For answers that are whole numbers in a range, the numbers kept,
    /// from and to; with none, all of them.
    pub range: Option<(i64, i64)>,
}

impl Keep {
    /// The text `way` keeps answers that are any text by.
    pub fn text(&self, way: TextKeep) -> SharedString {
        self.texts.get(&way).cloned().unwrap_or_default()
    }

    /// Whether it keeps `answer`, an answer that is any text: every one,
    /// one that includes the text, or one the regex matches; none for a
    /// regex that isn't one, or for the LLM to judge.
    pub fn keeps_text(&self, answer: &str) -> Option<bool> {
        self.text_kept()?.keeps(answer)
    }

    /// Which answers that are any text it keeps, its regex made: none for a
    /// regex that isn't one.
    pub fn text_kept(&self) -> Option<TextKept> {
        let text = self.text(self.text);
        Some(match self.text {
            TextKeep::Every => TextKept::Every,
            TextKeep::Includes => TextKept::Includes(text),
            TextKeep::Regex => TextKept::Regex(Regex::new(&text).ok()?),
            TextKeep::Judge => TextKept::Judge(text),
        })
    }
}

/// Which answers that are any text a Filter keeps, ready to apply (see
/// [`Keep::text_kept`]).
#[derive(Clone, Debug)]
pub enum TextKept {
    Every,
    /// Those that include it.
    Includes(SharedString),
    /// Those it matches.
    Regex(Regex),
    /// Those an LLM judges to meet the criteria.
    Judge(SharedString),
}

impl PartialEq for TextKept {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Every, Self::Every) => true,
            (Self::Includes(a), Self::Includes(b)) | (Self::Judge(a), Self::Judge(b)) => a == b,
            (Self::Regex(a), Self::Regex(b)) => a.as_str() == b.as_str(),
            _ => false,
        }
    }
}

impl Eq for TextKept {}

impl TextKept {
    /// Whether it keeps `answer`: none for the LLM to judge.
    pub fn keeps(&self, answer: &str) -> Option<bool> {
        match self {
            Self::Every => Some(true),
            Self::Includes(text) => Some(answer.contains(text.as_ref())),
            Self::Regex(regex) => Some(regex.is_match(answer)),
            Self::Judge(_) => None,
        }
    }

    /// Whether it keeps every answer: every way, or a text that is empty.
    pub fn keeps_all(&self) -> bool {
        match self {
            Self::Every => true,
            Self::Includes(text) => text.is_empty(),
            Self::Regex(regex) => regex.as_str().is_empty(),
            Self::Judge(criteria) => criteria.trim().is_empty(),
        }
    }
}

/// Why `pattern` is no regex, the error's last line, such as "unclosed
/// group"; none if it is one.
pub fn regex_error(pattern: &str) -> Option<String> {
    let error = Regex::new(pattern).err()?.to_string();
    let reason = error.lines().last().unwrap_or_default();
    Some(reason.trim_start_matches("error: ").to_string())
}

/// The analysis each Analysis or transformation row runs, by the row's id: at most one;
/// the answers its Filter keeps; how its Deduplicate finds duplicates; and
/// what its Compare compares with.
#[derive(Default)]
pub struct Analyses {
    chosen: HashMap<usize, Analysis>,
    /// What each row's Filter keeps, by the row's id and then by AI
    /// Classifier. They stay while the row runs no analysis, or the AI
    /// Classifier is gone, for when it is back.
    kept: HashMap<usize, HashMap<ClassifierId, Keep>>,
    /// What each row's Compare compares with, by the row's id, kept as
    /// what its Filter keeps is (see [`compare`]).
    compare: HashMap<usize, CompareSettings>,
    /// How each row's Deduplicate finds duplicates, by the row's id, while
    /// not the default, kept as what its Filter keeps is.
    match_by: HashMap<usize, MatchBy>,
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

    /// How the Deduplicate of the row `row` finds duplicates.
    pub fn match_by(&self, row: usize) -> MatchBy {
        self.match_by.get(&row).copied().unwrap_or_default()
    }

    /// Makes the Deduplicate of the row `row` find duplicates `by`, as its
    /// settings page's radio buttons do.
    pub fn set_match_by(&mut self, row: usize, by: MatchBy, cx: &mut Context<Self>) {
        let was = if by == MatchBy::default() {
            self.match_by.remove(&row)
        } else {
            self.match_by.insert(row, by)
        };
        if was.unwrap_or_default() != by {
            cx.notify();
        }
    }

    /// What the Filter of the row `row` keeps of `classifier`, if
    /// anything is set.
    pub fn keep(&self, row: usize, classifier: &ClassifierId) -> Option<&Keep> {
        self.kept.get(&row).and_then(|kept| kept.get(classifier))
    }

    /// What the Filter of the row `row` keeps of `classifier`, to change.
    fn keep_mut(&mut self, row: usize, classifier: &ClassifierId) -> &mut Keep {
        self.kept
            .entry(row)
            .or_default()
            .entry(classifier.clone())
            .or_default()
    }

    /// Whether the Filter of the row `row` keeps `answer` of
    /// `classifier`: whether it is picked.
    pub fn is_kept(&self, row: usize, classifier: &ClassifierId, answer: &str) -> bool {
        self.keep(row, classifier)
            .is_some_and(|keep| keep.answers.contains(answer))
    }

    /// Picks `answer` of `classifier` for the Filter of the row `row` to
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

    /// Sets the answers the Filter of the row `row` keeps of each AI
    /// Classifier in `answers` to those picked, or with none, every one, as
    /// the Filter analysis page's "Save Configuration" does. The rest of
    /// what it keeps of them stays.
    pub fn set_kept_answers(
        &mut self,
        row: usize,
        answers: Vec<(ClassifierId, HashSet<SharedString>)>,
        cx: &mut Context<Self>,
    ) {
        let mut changed = false;
        for (classifier, picked) in answers {
            let kept = self.keep(row, &classifier).map(|keep| &keep.answers);
            if kept.map_or(picked.is_empty(), |kept| *kept == picked) {
                continue;
            }
            self.keep_mut(row, &classifier).answers = picked;
            changed = true;
        }
        if changed {
            cx.notify();
        }
    }

    /// Sets which answers of `classifier`, answers that are any text, the
    /// Filter of the row `row` keeps, as its radio buttons do.
    pub fn set_text_keep(
        &mut self,
        row: usize,
        classifier: &ClassifierId,
        way: TextKeep,
        cx: &mut Context<Self>,
    ) {
        let keep = self.keep_mut(row, classifier);
        if keep.text != way {
            keep.text = way;
            cx.notify();
        }
    }

    /// Sets the text `way` keeps the answers of `classifier` by, for the AI
    /// filter of the row `row`: what they include, the regex that matches
    /// them or the criteria the LLM judges them against.
    pub fn set_text(
        &mut self,
        row: usize,
        classifier: &ClassifierId,
        way: TextKeep,
        text: SharedString,
        cx: &mut Context<Self>,
    ) {
        let texts = &mut self.keep_mut(row, classifier).texts;
        let old = if text.is_empty() {
            texts.remove(&way)
        } else {
            texts.insert(way, text.clone())
        };
        if old.unwrap_or_default() != text {
            cx.notify();
        }
    }

    /// Sets the numbers the Filter of the row `row` keeps of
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

    /// Sets what the Filter of the row `row` keeps of each of
    /// `classifiers` to what `kept` holds of it, and to every answer for
    /// those it leaves out, keeping the texts of the ways it doesn't pick.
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
            let mut texts = old.texts.clone();
            if keep.text != TextKeep::Every {
                match keep
                    .texts
                    .remove(&keep.text)
                    .filter(|text| !text.is_empty())
                {
                    Some(text) => texts.insert(keep.text, text),
                    None => texts.remove(&keep.text),
                };
            }
            keep.texts = texts;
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
    /// answers, finding duplicates the same way and comparing with the same
    /// projects, as a copy of the row does.
    pub fn copy_row(&mut self, from: usize, to: usize, cx: &mut Context<Self>) {
        if let Some(by) = self.match_by.get(&from).copied() {
            self.match_by.insert(to, by);
            cx.notify();
        }
        if let Some(kept) = self.kept.get(&from).cloned() {
            self.kept.insert(to, kept);
            cx.notify();
        }
        if let Some(compare) = self.compare.get(&from).cloned() {
            self.compare.insert(to, compare);
            cx.notify();
        }
        if let Some(analysis) = self.analysis(from) {
            self.set(to, Some(analysis), cx);
        }
    }
}

/// A row on a way through the tabs, down to an analysis row or a human
/// classification row: its kind, how many boxes it shows and its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PathRow {
    pub kind: Option<LevelKind>,
    pub boxes: usize,
    pub name: SharedString,
}

/// What keeps an analysis row or a human classification row from receiving
/// records to work on: a data source's, passed down through an AI
/// Classifier for the Filter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Missing {
    /// The data sources row has no source on.
    DataSource,
    /// No AI Classifier row is above it, though its analysis keeps their
    /// answers.
    Classifier,
    /// A row above it, called `name`, has nothing chosen, so it passes no
    /// records on: an inserted row with no type yet, an AI Classifier that
    /// includes no prompt, a human classification row without a box or an
    /// Analysis or transformation row that runs nothing.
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
                "Make \u{201c}{name}\u{201d} an AI Classifier or Analysis or transformation row: \
                 it passes no records on yet."
            ),
            Self::Empty {
                name,
                kind: Some(LevelKind::AiClassifiers),
            } => format!("Include a prompt in the AI Classifier row \u{201c}{name}\u{201d}."),
            Self::Empty {
                name,
                kind: Some(LevelKind::HumanClassifiers),
            } => format!(
                "Pick a human screening or a conflict resolution for the human classification \
                 row \u{201c}{name}\u{201d}: it passes no records on yet."
            ),
            Self::Empty {
                name,
                kind: Some(LevelKind::AiAnalysis),
            } => format!(
                "Pick an analysis for the Analysis or transformation row \u{201c}{name}\u{201d}: it passes \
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
/// receive records to work on: none once the data sources row has a source
/// on and every row between passes records on, and when it
/// `needs_classifier`, as an analysis that works on AI Classifiers'
/// answers does, the Filter and Compare (see
/// [`Analysis::needs_classifier`]), at least one of them an AI Classifier.
/// The others, the other analyses and a human classification row, take
/// the records as the data sources send them, or through any rows between,
/// Analysis or transformation rows too.
/// Records flow as the 🔬 page counts them (see
/// [`record_counts`](crate::records::record_counts)): a row passes on what it receives only while it has
/// boxes.
pub fn missing(path: &[PathRow], needs_classifier: bool) -> Vec<Missing> {
    let Some((sources, between)) = path.split_first() else {
        return vec![Missing::DataSource];
    };
    let between = &between[..between.len().saturating_sub(1)];
    let mut missing = Vec::new();
    if sources.boxes == 0 {
        missing.push(Missing::DataSource);
    }
    if needs_classifier
        && !between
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
    use super::{Analysis, Keep, LevelKind, Missing, PathRow, RecordCounts, TextKeep, regex_error};

    /// What the Filter at the end of `path` lacks.
    fn missing(path: &[PathRow]) -> Vec<Missing> {
        super::missing(path, Analysis::AiFilter.needs_classifier())
    }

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
    fn an_analysis_that_keeps_no_answers_wants_no_classifier() {
        let count =
            |path: &[PathRow]| super::missing(path, Analysis::CountRecords.needs_classifier());
        let counter = row(ANALYSIS, 1, "3 Count");
        // Right under the data sources, it counts what they send.
        assert_eq!(count(&[row(SOURCES, 1, "1"), counter.clone()]), []);
        assert_eq!(
            count(&[row(SOURCES, 0, "1"), counter.clone()]),
            [Missing::DataSource]
        );
        // Under another analysis, it counts what that passes on.
        assert_eq!(
            count(&[row(SOURCES, 1, "1"), row(ANALYSIS, 1, "2"), counter.clone()]),
            []
        );
        assert_eq!(
            count(&[row(SOURCES, 1, "1"), row(ANALYSIS, 0, "2"), counter.clone()]),
            [Missing::Empty {
                name: "2".into(),
                kind: ANALYSIS
            }]
        );
        // So does Deduplicate.
        assert_eq!(
            super::missing(
                &[row(SOURCES, 1, "1"), counter],
                Analysis::Deduplicate.needs_classifier()
            ),
            []
        );
    }

    #[test]
    fn a_box_counts_the_records_its_row_receives() {
        let counts = |received, kept| RecordCounts {
            received: Some(received),
            forwarded: None,
            kept,
        };
        assert_eq!(
            Analysis::CountRecords.box_counts(counts(130, 130)),
            [(None, 130)]
        );
        // Deduplicate's are the records it removed and those it kept.
        assert_eq!(
            Analysis::Deduplicate.box_counts(counts(130, 100)),
            [(Some("Duplicates"), 30), (Some("Remaining"), 100)]
        );
        assert_eq!(
            Analysis::Deduplicate.box_counts(RecordCounts::default()),
            [(Some("Duplicates"), 0), (Some("Remaining"), 0)]
        );
        assert_eq!(Analysis::AiFilter.box_counts(counts(130, 130)), []);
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

    #[test]
    fn answers_that_are_any_text_are_kept_by_what_they_include_or_match() {
        let keep = |text: TextKeep, by: &str| Keep {
            text,
            texts: [(text, by.into())].into(),
            ..Keep::default()
        };
        let answer = "Adults aged 18 to 65";
        assert_eq!(Keep::default().keeps_text(answer), Some(true));
        // As JavaScript's `includes`: case and all.
        assert_eq!(
            keep(TextKeep::Includes, "aged 18").keeps_text(answer),
            Some(true)
        );
        assert_eq!(
            keep(TextKeep::Includes, "adults").keeps_text(answer),
            Some(false)
        );
        // A regex matches anywhere, unless anchored.
        assert_eq!(
            keep(TextKeep::Regex, r"\d+ to \d+").keeps_text(answer),
            Some(true)
        );
        assert_eq!(
            keep(TextKeep::Regex, "(?i)^adults").keeps_text(answer),
            Some(true)
        );
        assert_eq!(
            keep(TextKeep::Regex, "^aged").keeps_text(answer),
            Some(false)
        );
        assert_eq!(keep(TextKeep::Regex, "(aged").keeps_text(answer), None);
        assert_eq!(keep(TextKeep::Judge, "adults").keeps_text(answer), None);
        assert_eq!(regex_error("(aged").as_deref(), Some("unclosed group"));
        assert_eq!(regex_error(r"^\d+$"), None);
    }
}
