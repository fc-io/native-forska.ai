//! Human classification: a row of decisions made by people rather than a
//! model, sitting where AI Classifiers sit. Its page offers two kinds of box
//! ([`HumanKind`]), one to a row: a **human screening**, the reviewers'
//! decision on each record, and a **conflict resolution**, the decisions
//! that settle where the judges above it disagree: the AI Classifier rows
//! and human screenings on its way through the tabs, those its settings
//! pick ([`HumanBox::settles`]), and who settled them.
//!
//! A box's decisions are the sample's until a file is imported on its
//! settings page ([`HumanSettingsPage`]): an export of the reviewers'
//! decisions or of the resolutions, from Covidence, as CSV or as RIS. The
//! sample's are those the local server holds for the sample articles (see
//! [`ArticleDetails::compared`]): the human screening of the project the
//! sample comes from, by its reviewers, and the resolutions of its
//! conflicts with the AI. A file isn't read yet: its decisions are made up,
//! the same each time, for as many reviewers as its settings say, who
//! sometimes disagree, leaving the record in conflict.
//!
//! What each row holds lives in a [`HumanClassifiers`] entity that the 🔬
//! tab owns, by the row's id, and in the TOML as the row's `[rows.human]`
//! table. On the 🔬 page the box is named for its kind, says under its name
//! how many decisions it holds or conflicts it settled, and has the
//! analyses' three square buttons: an eye that shows its decisions
//! ([`HumanPage`]), a cog wheel that shows its settings page, and a "…"
//! button whose menu does the same or takes the box out of the row.

mod decisions_page;
mod page;
mod settings_page;
#[cfg(test)]
mod tests;

use std::collections::HashMap;

use gpui_kit::{App, Context, SharedString};
use serde::{Deserialize, Serialize};
use ui::icons;

use crate::{
    analyses::compare::{Answer, draw, made_up_answer},
    layout::LayoutRow,
    level::{Level, LevelKind},
    reviews::{Article, ArticleDetails, Reviews},
    setup::ProjectSetup,
};

pub use decisions_page::{DECISIONS_LABEL, HumanPage, open_human_page};
pub use page::{KINDS_LABEL, render_page, render_sections};
pub use settings_page::{
    HumanSettingsPage, JUDGES_LABEL, RESOLVER_LABEL, REVIEWERS_LABEL, SOURCE_LABEL,
    open_human_settings,
};

/// The item of a human classification box's menu that takes the box out of
/// the row.
pub const REMOVE_HUMAN_LABEL: &str = "Remove Classification";
/// The ids the sample's decisions are kept by in [`ArticleDetails::compared`]:
/// the human screening, the conflict resolutions and the AI project that
/// judged with Claude Opus 5.5.
pub const SAMPLE_SCREENING: &str = "human-screening";
pub const SAMPLE_RESOLUTIONS: &str = "conflict-resolutions";
pub const SAMPLE_OPUS: &str = "cov8-opus";
/// The models the sample holds the answers of: the one the sample's project
/// judged with, which an AI Classifier row naming none stands for, and
/// Claude Opus 5.5, on the same prompts.
pub const SAMPLE_MODEL: &str = "GPT-6-Astra";
pub const SAMPLE_OPUS_MODEL: &str = "Claude Opus 5.5 (effort: high)";
/// How many reviewers decided in a file imported, unless its settings say.
pub const DEFAULT_REVIEWERS: u32 = 2;
/// The most reviewers the settings offer.
pub const MAX_REVIEWERS: u32 = 4;
/// What a made-up reviewer agrees with the record's made-up decision in, in
/// thousandths, and an AI Classifier with a model the sample doesn't have
/// with the sample's model.
const REVIEWER_AGREEMENT: u32 = 880;
const MODEL_AGREEMENT: u32 = 850;

/// What a human classification box holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum HumanKind {
    /// The reviewers' decision on each record.
    #[serde(rename = "screening")]
    Screening,
    /// The decisions that settle where the judges above disagree.
    #[serde(rename = "conflict_resolution")]
    ConflictResolution,
}

impl HumanKind {
    /// Every kind, in the order the Human classification page offers them.
    pub const ALL: [Self; 2] = [Self::Screening, Self::ConflictResolution];

    /// Its box's name.
    pub fn name(self) -> &'static str {
        match self {
            Self::Screening => "Human screening",
            Self::ConflictResolution => "Conflict resolution",
        }
    }

    /// What it is, on the Human classification page.
    pub fn description(self) -> &'static str {
        match self {
            Self::Screening => {
                "The reviewers' decision on each record, such as two reviewers screening \
                 titles and abstracts, imported from Covidence, a CSV or a RIS export."
            }
            Self::ConflictResolution => {
                "Decisions that settle where the judges above disagree: the AI Classifiers \
                 and the human screening, and who settled them."
            }
        }
    }

    /// Its icon on the Human classification page.
    pub fn icon(self) -> &'static [u8] {
        match self {
            Self::Screening => icons::USERS,
            Self::ConflictResolution => icons::SCALE,
        }
    }

    /// The title of its page, which its box's eye button shows.
    pub fn page_title(self) -> &'static str {
        match self {
            Self::Screening => "Human screening decisions",
            Self::ConflictResolution => "Conflict resolutions",
        }
    }

    /// What screen readers call its box's eye button, and the item of its
    /// box's menu that does the same.
    pub fn show_label(self) -> &'static str {
        match self {
            Self::Screening => "Show Human screening decisions",
            Self::ConflictResolution => "Show Conflict resolutions",
        }
    }

    /// The title of its settings page, which its box's cog wheel shows.
    pub fn settings_title(self) -> &'static str {
        match self {
            Self::Screening => "Human screening settings",
            Self::ConflictResolution => "Conflict resolution settings",
        }
    }

    /// What screen readers call its box's cog wheel, and the item of its
    /// box's menu that does the same.
    pub fn settings_label(self) -> &'static str {
        match self {
            Self::Screening => "Show Human screening settings",
            Self::ConflictResolution => "Show Conflict resolution settings",
        }
    }

    /// Its settings page's button that imports its decisions from a file.
    pub fn import_label(self) -> &'static str {
        match self {
            Self::Screening => "Import Decisions\u{2026}",
            Self::ConflictResolution => "Import Resolutions\u{2026}",
        }
    }
}

/// Who settles a conflict resolution's conflicts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Resolver {
    #[default]
    #[serde(rename = "third_reviewer")]
    ThirdReviewer,
    #[serde(rename = "reviewers_together")]
    ReviewersTogether,
    #[serde(rename = "senior_reviewer")]
    SeniorReviewer,
}

impl Resolver {
    /// Every resolver, in the order the settings page offers them.
    pub const ALL: [Self; 3] = [
        Self::ThirdReviewer,
        Self::ReviewersTogether,
        Self::SeniorReviewer,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::ThirdReviewer => "A third reviewer",
            Self::ReviewersTogether => "The reviewers together",
            Self::SeniorReviewer => "A senior reviewer",
        }
    }
}

/// A human classification row's box, the row's `[rows.human]` table in the
/// TOML: its `kind`, and for a human screening how many `reviewers` decided
/// in the file imported, or for a conflict resolution the rows of the
/// judges it `settles`, every judge above it while left out, and who it was
/// `resolved_by`; and the `file` its decisions were imported from, the
/// sample's while left out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HumanBox {
    pub kind: HumanKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reviewers: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settles: Option<Vec<usize>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolved_by: Option<Resolver>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
}

impl HumanBox {
    /// A box of `kind` with the sample's decisions.
    pub fn new(kind: HumanKind) -> Self {
        Self {
            kind,
            reviewers: None,
            settles: None,
            resolved_by: None,
            file: None,
        }
    }

    /// What is wrong with it, as the TOML has it: a field of the other
    /// kind's, or a number of reviewers the settings don't offer.
    pub fn check(&self) -> Result<(), String> {
        let screening = self.kind == HumanKind::Screening;
        if !screening && self.reviewers.is_some() {
            return Err("only a human screening has `reviewers`".into());
        }
        if screening && (self.settles.is_some() || self.resolved_by.is_some()) {
            return Err("only a conflict resolution has `settles` and `resolved_by`".into());
        }
        match self.reviewers {
            Some(count) if !(1..=MAX_REVIEWERS).contains(&count) => Err(format!(
                "a human screening has 1 to {MAX_REVIEWERS} `reviewers`"
            )),
            _ => Ok(()),
        }
    }

    /// Who decided a human screening's records: the sample's reviewers, by
    /// name, or for a file "Reviewer 1" and on, as many as it says.
    pub fn reviewer_names(&self) -> Vec<SharedString> {
        match &self.file {
            None => sample_reviewers(),
            Some(_) => (1..=self.reviewers.unwrap_or(DEFAULT_REVIEWERS))
                .map(|n| SharedString::from(format!("Reviewer {n}")))
                .collect(),
        }
    }

    /// Each reviewer's decision on `article`, in a human screening: the
    /// sample's, or for a file, made up, the same each time.
    pub fn reviewer_decisions(&self, article: &Article) -> Vec<(SharedString, Answer)> {
        let Some(file) = &self.file else {
            let Some(details) = ArticleDetails::sample(&article.id) else {
                return Vec::new();
            };
            return details
                .human_assessments_by_user
                .iter()
                .filter_map(|user| {
                    let answer = user.judgments.first()?.answer.as_deref()?;
                    Some((user.user_name.clone(), Answer::of(answer)?))
                })
                .collect();
        };
        let includes = made_up_answer(article).includes();
        self.reviewer_names()
            .into_iter()
            .enumerate()
            .map(|(n, name)| {
                let agrees = draw(article, file, &format!("reviewer-{n}")) < REVIEWER_AGREEMENT;
                (name, yes_or_no(includes == agrees))
            })
            .collect()
    }

    /// The rows of the judges among `above` it settles, if a conflict
    /// resolution: those its settings pick, or while it picks none, all.
    pub fn settled<'a>(&self, above: &'a [JudgeRow]) -> Vec<&'a JudgeRow> {
        above
            .iter()
            .filter(|judge| match &self.settles {
                Some(rows) => rows.contains(&judge.row),
                None => true,
            })
            .collect()
    }
}

/// A decision as yes or no, as people screen.
fn yes_or_no(includes: bool) -> Answer {
    if includes { Answer::Yes } else { Answer::No }
}

/// The sample's human reviewers, by name, in the order they first decide.
fn sample_reviewers() -> Vec<SharedString> {
    let mut names: Vec<SharedString> = Vec::new();
    for article in &Reviews::sample().articles {
        let Some(details) = ArticleDetails::sample(&article.id) else {
            continue;
        };
        for user in &details.human_assessments_by_user {
            if !names.contains(&user.user_name) {
                names.push(user.user_name.clone());
            }
        }
    }
    names
}

/// How a judge decides: an AI Classifier row, with the model its TOML
/// names and how many prompts it includes, or a human classification box.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Judging {
    Ai {
        model: Option<SharedString>,
        prompts: usize,
    },
    Human(HumanBox),
}

/// A row whose decisions a conflict resolution can settle, or a project's
/// answers come from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JudgeRow {
    pub row: usize,
    pub name: SharedString,
    pub judging: Judging,
}

/// What a judge says of a record: a decision, or for a human screening
/// whose reviewers disagree, none, as they split.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Decided(Answer),
    Split,
}

impl Verdict {
    pub fn answer(self) -> Option<Answer> {
        match self {
            Self::Decided(answer) => Some(answer),
            Self::Split => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Decided(answer) => answer.label(),
            Self::Split => "split",
        }
    }
}

/// Whether `verdicts` disagree: a human screening split, or two judges
/// that decided, one including the record and the other excluding it.
pub fn in_conflict(verdicts: &[Option<Verdict>]) -> bool {
    let decided: Vec<Answer> = verdicts
        .iter()
        .flatten()
        .filter_map(|v| v.answer())
        .collect();
    verdicts.iter().flatten().any(|v| *v == Verdict::Split)
        || decided
            .iter()
            .any(|answer| answer.includes() != decided[0].includes())
}

impl JudgeRow {
    /// A judge for a row of `kind`, if it is one: an AI Classifier row, or a
    /// human classification row with a box.
    pub fn of(
        row: usize,
        name: SharedString,
        kind: Option<LevelKind>,
        model: Option<SharedString>,
        prompts: usize,
        human: Option<HumanBox>,
    ) -> Option<Self> {
        let judging = match kind? {
            LevelKind::AiClassifiers => Judging::Ai { model, prompts },
            LevelKind::HumanClassifiers => Judging::Human(human?),
            _ => return None,
        };
        Some(Self { row, name, judging })
    }

    /// The judge a layout's `row` is, if it is one.
    pub fn of_layout(row: &LayoutRow) -> Option<Self> {
        Self::of(
            row.id,
            row.name.clone().into(),
            row.kind,
            row.model.clone().map(Into::into),
            row.prompts.as_ref().map_or(0, Vec::len),
            row.human.clone(),
        )
    }

    /// Whether a conflict resolution can settle its decisions: an AI
    /// Classifier row's or a human screening's.
    pub fn is_settleable(&self) -> bool {
        !matches!(&self.judging, Judging::Human(human) if human.kind == HumanKind::ConflictResolution)
    }

    /// What it says of `article`, given the judges above it, `above`, of
    /// which a conflict resolution settles some. An AI Classifier row says
    /// the sample's answer for its model, which is the sample project's
    /// while it names none, once it includes a prompt, or for a model the
    /// sample doesn't have, one made up. A human screening says
    /// its reviewers' decision, the sample's, or a file's while they agree.
    /// A conflict resolution says the sample's, or for a file, a made-up
    /// resolution where its judges disagree and their decision where they
    /// don't.
    pub fn verdict(&self, above: &[JudgeRow], article: &Article) -> Option<Verdict> {
        let details = ArticleDetails::sample(&article.id);
        let compared = |id: &str| Answer::of(details?.compared.get(id)?);
        let sample_model = || Answer::of(details?.llm_summary_answer.as_deref()?);
        match &self.judging {
            Judging::Ai { model, prompts } => match model.as_deref() {
                None | Some(SAMPLE_MODEL | SAMPLE_OPUS_MODEL) if *prompts == 0 => None,
                None | Some(SAMPLE_MODEL) => sample_model(),
                Some(SAMPLE_OPUS_MODEL) => compared(SAMPLE_OPUS),
                Some(other) => {
                    let reference = sample_model().unwrap_or_else(|| made_up_answer(article));
                    let agrees = draw(article, other, "agrees") < MODEL_AGREEMENT;
                    Some(if agrees {
                        reference
                    } else {
                        yes_or_no(!reference.includes())
                    })
                }
            }
            .map(Verdict::Decided),
            Judging::Human(human) => match (human.kind, &human.file) {
                (HumanKind::Screening, None) => compared(SAMPLE_SCREENING).map(Verdict::Decided),
                (HumanKind::Screening, Some(_)) => {
                    let decisions = human.reviewer_decisions(article);
                    let (_, first) = decisions.first()?;
                    Some(if decisions.iter().all(|(_, answer)| answer == first) {
                        Verdict::Decided(*first)
                    } else {
                        Verdict::Split
                    })
                }
                (HumanKind::ConflictResolution, None) => {
                    compared(SAMPLE_RESOLUTIONS).map(Verdict::Decided)
                }
                (HumanKind::ConflictResolution, Some(file)) => {
                    let verdicts: Vec<Option<Verdict>> = human
                        .settled(above)
                        .into_iter()
                        .map(|judge| judge.verdict(&[], article))
                        .collect();
                    let agreed = verdicts.iter().flatten().find_map(|v| v.answer());
                    let includes = match agreed {
                        _ if in_conflict(&verdicts) => draw(article, file, "resolves") < 500,
                        Some(answer) => answer.includes(),
                        None => made_up_answer(article).includes(),
                    };
                    Some(Verdict::Decided(yes_or_no(includes)))
                }
            },
        }
    }
}

/// What a human classification box's line under its name says, over the
/// sample articles: how many decisions a human screening holds and by how
/// many reviewers, or how many conflicts a conflict resolution settled.
pub fn count_line(human: &HumanBox, above: &[JudgeRow]) -> String {
    let articles = &Reviews::sample().articles;
    let me = JudgeRow {
        row: 0,
        name: SharedString::default(),
        judging: Judging::Human(human.clone()),
    };
    match human.kind {
        HumanKind::Screening => {
            let decided = articles
                .iter()
                .filter(|article| !human.reviewer_decisions(article).is_empty())
                .count();
            let reviewers = human.reviewer_names().len();
            let plural = if reviewers == 1 { "" } else { "s" };
            format!("{decided} decisions \u{b7} {reviewers} reviewer{plural}")
        }
        HumanKind::ConflictResolution => {
            let settled = human.settled(above);
            let conflicts = articles
                .iter()
                .filter(|article| {
                    let verdicts: Vec<Option<Verdict>> = settled
                        .iter()
                        .map(|judge| judge.verdict(&[], article))
                        .collect();
                    in_conflict(&verdicts) && me.verdict(above, article).is_some()
                })
                .count();
            let plural = if conflicts == 1 { "" } else { "s" };
            format!("{conflicts} conflict{plural} settled")
        }
    }
}

/// The box of each human classification row, by the row's id, which the 🔬
/// tab owns, so it outlives the pages.
#[derive(Default)]
pub struct HumanClassifiers {
    boxes: HashMap<usize, HumanBox>,
}

impl HumanClassifiers {
    /// The box of the row `row`, if it has one.
    pub fn human(&self, row: usize) -> Option<&HumanBox> {
        self.boxes.get(&row)
    }

    /// The kind of the box of the row `row`, if it has one.
    pub fn kind(&self, row: usize) -> Option<HumanKind> {
        self.human(row).map(|human| human.kind)
    }

    /// Gives the row `row` the box `human`, or none, as the TOML says.
    pub fn set(&mut self, row: usize, human: Option<HumanBox>, cx: &mut Context<Self>) {
        let changed = match human {
            Some(human) => self.boxes.insert(row, human.clone()) != Some(human),
            None => self.boxes.remove(&row).is_some(),
        };
        if changed {
            cx.notify();
        }
    }

    /// Gives the row `row` a box of `kind`, with the sample's decisions, in
    /// place of the one it had, or takes it out if it is of `kind`, as the
    /// Human classification page's switches do.
    pub fn toggle(&mut self, row: usize, kind: HumanKind, cx: &mut Context<Self>) {
        let human = (self.kind(row) != Some(kind)).then(|| HumanBox::new(kind));
        self.set(row, human, cx);
    }

    /// Changes the box of the row `row`, if it has one, as its settings
    /// page does.
    pub fn edit(&mut self, row: usize, change: impl FnOnce(&mut HumanBox), cx: &mut Context<Self>) {
        if let Some(human) = self.boxes.get_mut(&row) {
            let before = human.clone();
            change(human);
            if *human != before {
                cx.notify();
            }
        }
    }

    /// Gives the row `to` the box the row `from` has, as a copy of the row
    /// does.
    pub fn copy_row(&mut self, from: usize, to: usize, cx: &mut Context<Self>) {
        if let Some(human) = self.boxes.get(&from).cloned() {
            self.boxes.insert(to, human);
            cx.notify();
        }
    }
}

/// The judges above the row `row` on its way through the tabs, from the
/// top, whose decisions a conflict resolution there can settle: its AI
/// Classifier rows and human screenings. Branches never merge, so every way
/// through the row has the same rows above it.
pub fn judges_above(setup: &ProjectSetup, row: usize, cx: &App) -> Vec<JudgeRow> {
    let tree = setup.levels.read(cx).tree();
    let above: Vec<&Level> = tree
        .paths()
        .into_iter()
        .find_map(|path| {
            let at = path.iter().position(|level| level.id == row)?;
            Some(path[..at].to_vec())
        })
        .unwrap_or_default();
    let (prompts, humans) = (
        setup.ai_classifiers.read(cx),
        setup.human_classifiers.read(cx),
    );
    above
        .into_iter()
        .filter_map(|level| {
            JudgeRow::of(
                level.id,
                level.name.clone(),
                level.kind,
                prompts.model(level.id).cloned(),
                prompts.included_count(level.id),
                humans.human(level.id).cloned(),
            )
        })
        .filter(JudgeRow::is_settleable)
        .collect()
}
