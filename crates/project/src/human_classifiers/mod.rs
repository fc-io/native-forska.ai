//! Human classification: a row of decisions made by people rather than a
//! model, sitting where AI Classifiers sit. Its page offers two kinds of box
//! ([`HumanKind`]), one to a row: a **human screening**, the reviewers'
//! decision on each record, and a **conflict resolution**, the decisions
//! that settle where the judges above it disagree: the AI Classifier rows
//! and human screenings on its way through the tabs, those its settings
//! pick ([`HumanBox::settles`]), and who settled them. Either works on the
//! records its row receives through the rows above it, each article once
//! (see [`received_articles`](crate::setup::received_articles)).
//!
//! A box's decisions are the sample's until a file is imported on its
//! settings page ([`HumanSettingsPage`]): an export of the reviewers'
//! decisions or of the resolutions, from Covidence, as CSV or as RIS. The
//! sample's are those the local server holds for the sample articles (see
//! [`ArticleDetails::compared`]): the human screening of the project the
//! sample comes from, by its reviewers, and the resolutions of its
//! conflicts with the AI; but about a third of the articles are left to
//! screen, with no decision from its reviewers and so no resolution either
//! ([`sample_pending`]). A file isn't read yet: its decisions are made up,
//! the same each time, for every record, for as many reviewers as its
//! settings say, who sometimes disagree, leaving the record in conflict.
//!
//! Beside them are yours ([`Decided`]), made at random on the box's page, a
//! record at a time, of those left to decide ([`Left`]): in a screening the
//! records no reviewer has decided, and in a conflict resolution the
//! conflicts it has no resolution of. In a screening you are a reviewer
//! more, the screening's decision combining yours with theirs
//! ([`combine`]), and in a conflict resolution yours is the record's
//! resolution, in place of any it had. A conflict resolution sees a
//! screening it settles with your decisions in it, so screening a record
//! left to screen into conflict with the AI leaves it to resolve.
//!
//! What each row holds lives in a [`HumanClassifiers`] entity that the 🔬
//! tab owns, by the row's id, and in the TOML as the row's `[rows.human]`
//! table; your decisions live in the entity too, but in the local database
//! rather than the TOML, so a decision neither pauses the run nor makes a
//! revision (see [`HumanDecisionEvent`]). On the 🔬 page the box is named
//! for its kind, says under its name how many of its records are decided,
//! or of their conflicts settled ([`count_line`]), and has the analyses'
//! three square buttons: an eye that shows its decisions ([`HumanPage`]), a
//! cog wheel that shows its settings page, and a "…" button whose menu does
//! the same, shows its page at random, or takes the box out of the row.

mod at_random;
mod decisions_page;
mod page;
mod settings_page;
#[cfg(test)]
mod tests;

use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
};

use gpui_kit::{App, Context, EventEmitter, SharedString};
use serde::{Deserialize, Serialize};
use ui::icons;

use crate::{
    analyses::compare::{Answer, draw, made_up_answer},
    layout::LayoutRow,
    level::{Level, LevelKind},
    reviews::{Article, ArticleDetails, Reviews},
    setup::ProjectSetup,
};

pub use at_random::{CAUGHT_UP, Left, draw_from};
pub use decisions_page::{DECISIONS_LABEL, HumanPage, HumanView, open_human_page};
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
/// What your column is called, beside the reviewers', once you have decided
/// any record.
pub const YOU: &str = "You";
/// How many reviewers decided in a file imported, unless its settings say.
pub const DEFAULT_REVIEWERS: u32 = 2;
/// The most reviewers the settings offer.
pub const MAX_REVIEWERS: u32 = 4;
/// What a made-up reviewer agrees with the record's made-up decision in, in
/// thousandths, and an AI Classifier with a model the sample doesn't have
/// with the sample's model.
const REVIEWER_AGREEMENT: u32 = 880;
const MODEL_AGREEMENT: u32 = 850;
/// How many of the sample articles the sample's reviewer left undecided,
/// in thousandths (see [`sample_pending`]).
const SAMPLE_PENDING: u32 = 333;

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

    /// The item of its box's menu that shows its page at random, a record
    /// at a time.
    pub fn at_random_label(self) -> &'static str {
        match self {
            Self::Screening => "Screen at Random",
            Self::ConflictResolution => "Resolve at Random",
        }
    }

    /// The answers you can give a record at random: yes, no or maybe in a
    /// screening; yes or no in a resolution, which settles a conflict.
    pub fn answers(self) -> &'static [Answer] {
        match self {
            Self::Screening => &[Answer::Yes, Answer::No, Answer::Maybe],
            Self::ConflictResolution => &[Answer::Yes, Answer::No],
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
    /// sample's, none for an article the sample leaves undecided (see
    /// [`sample_pending`]), or for a file, made up, the same each time.
    pub fn reviewer_decisions(&self, article: &Article) -> Vec<(SharedString, Answer)> {
        let Some(file) = &self.file else {
            let details = ArticleDetails::sample(&article.id);
            let Some(details) = details.filter(|_| !sample_pending(article)) else {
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

    /// Who decided a human screening's `articles`, by their index among the
    /// sample's: its reviewers (see [`Self::reviewer_names`]), then you,
    /// once you have `decided` any of them.
    pub fn reviewers(&self, decided: &Decided, articles: &[usize]) -> Vec<SharedString> {
        let mut names = self.reviewer_names();
        let sample = &Reviews::sample().articles;
        if articles
            .iter()
            .any(|&ix| decided.contains_key(&sample[ix].id))
        {
            names.push(YOU.into());
        }
        names
    }

    /// Each reviewer's decision on `article`, in a human screening (see
    /// [`Self::reviewer_decisions`]), then yours, if you `decided` it.
    pub fn decisions(&self, decided: &Decided, article: &Article) -> Vec<(SharedString, Answer)> {
        let mut decisions = self.reviewer_decisions(article);
        if let Some(answer) = decided.get(&article.id) {
            decisions.push((YOU.into(), *answer));
        }
        decisions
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

/// Whether the sample's human screening leaves `article` undecided, left to
/// screen: about a third of the sample articles, the same each time, on
/// which its reviewer has no decision, and so its conflict resolution, which
/// can't come before the screening, none either. What the local server
/// holds of them is left out.
pub fn sample_pending(article: &Article) -> bool {
    draw(article, SAMPLE_SCREENING, "pending") < SAMPLE_PENDING
}

/// The sample's human reviewers, by name, in the order they first decide.
fn sample_reviewers() -> Vec<SharedString> {
    let mut names: Vec<SharedString> = Vec::new();
    for article in &Reviews::sample().articles {
        let details = ArticleDetails::sample(&article.id);
        let Some(details) = details.filter(|_| !sample_pending(article)) else {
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

/// Your decisions on a human classification row's records, by the id of
/// the article each is of: yes, no or maybe in a screening, yes or no in a
/// conflict resolution.
pub type Decided = Arc<BTreeMap<SharedString, Answer>>;

/// How a judge decides: an AI Classifier row, with the model its TOML
/// names and how many prompts it includes, or a human classification box,
/// with your decisions on its records, none where only its layout is known.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Judging {
    Ai {
        model: Option<SharedString>,
        prompts: usize,
    },
    Human(HumanBox, Decided),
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

/// What decisions on a record come to, as a human screening's reviewers'
/// do: none without any; the decision, while they all include the record,
/// yes once any said yes and else maybe, or all exclude it; and a split
/// where some include it and others exclude it.
pub fn combine(answers: impl IntoIterator<Item = Answer>) -> Option<Verdict> {
    let answers: Vec<Answer> = answers.into_iter().collect();
    let first = answers.first()?;
    if answers
        .iter()
        .any(|answer| answer.includes() != first.includes())
    {
        return Some(Verdict::Split);
    }
    Some(Verdict::Decided(if !first.includes() {
        Answer::No
    } else if answers.contains(&Answer::Yes) {
        Answer::Yes
    } else {
        Answer::Maybe
    }))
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
    /// human classification row with a box, on which you `decided` some
    /// records.
    pub fn of(
        row: usize,
        name: SharedString,
        kind: Option<LevelKind>,
        model: Option<SharedString>,
        prompts: usize,
        human: Option<HumanBox>,
        decided: Decided,
    ) -> Option<Self> {
        let judging = match kind? {
            LevelKind::AiClassifiers => Judging::Ai { model, prompts },
            LevelKind::HumanClassifiers => Judging::Human(human?, decided),
            _ => return None,
        };
        Some(Self { row, name, judging })
    }

    /// The judge a layout's `row` is, if it is one: without your decisions,
    /// which the layout doesn't hold.
    pub fn of_layout(row: &LayoutRow) -> Option<Self> {
        Self::of(
            row.id,
            row.name.clone().into(),
            row.kind,
            row.model.clone().map(Into::into),
            row.prompts.as_ref().map_or(0, Vec::len),
            row.human.clone(),
            Decided::default(),
        )
    }

    /// The judge the box `human` of the row `row` is, on which you
    /// `decided` some records, named for its kind.
    pub fn human(row: usize, human: &HumanBox, decided: &Decided) -> Self {
        Self {
            row,
            name: human.kind.name().into(),
            judging: Judging::Human(human.clone(), decided.clone()),
        }
    }

    /// Whether a conflict resolution can settle its decisions: an AI
    /// Classifier row's or a human screening's.
    pub fn is_settleable(&self) -> bool {
        !matches!(&self.judging, Judging::Human(human, _) if human.kind == HumanKind::ConflictResolution)
    }

    /// What it says of `article`, given the judges above it, `above`, of
    /// which a conflict resolution settles some. An AI Classifier row says
    /// the sample's answer for its model, which is the sample project's
    /// while it names none, once it includes a prompt, or for a model the
    /// sample doesn't have, one made up. A human screening says
    /// its reviewers' decision, the sample's, or a file's while they agree,
    /// with yours beside theirs once you have decided the record, a split
    /// where you disagree (see [`combine`]). A conflict resolution says
    /// yours where you resolved the record, else the sample's, or for a
    /// file, a made-up resolution where its judges disagree and their
    /// decision where they don't. The sample's screening and resolutions
    /// say nothing of the records they leave undecided (see
    /// [`sample_pending`]).
    pub fn verdict(&self, above: &[JudgeRow], article: &Article) -> Option<Verdict> {
        let details = ArticleDetails::sample(&article.id);
        let compared = |id: &str| Answer::of(details?.compared.get(id)?);
        let sample_human = |id: &str| {
            let decided = !sample_pending(article);
            decided.then(|| compared(id)).flatten()
        };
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
            Judging::Human(human, decided) => match (human.kind, &human.file) {
                (HumanKind::Screening, file) => {
                    let theirs = match file {
                        None => sample_human(SAMPLE_SCREENING).map(Verdict::Decided),
                        Some(_) => combine(
                            human
                                .reviewer_decisions(article)
                                .into_iter()
                                .map(|(_, answer)| answer),
                        ),
                    };
                    match (theirs, decided.get(&article.id)) {
                        (theirs, None) => theirs,
                        (None, Some(yours)) => Some(Verdict::Decided(*yours)),
                        (Some(Verdict::Split), Some(_)) => Some(Verdict::Split),
                        (Some(Verdict::Decided(theirs)), Some(yours)) => combine([theirs, *yours]),
                    }
                }
                (HumanKind::ConflictResolution, _) if decided.contains_key(&article.id) => {
                    decided.get(&article.id).copied().map(Verdict::Decided)
                }
                (HumanKind::ConflictResolution, None) => {
                    sample_human(SAMPLE_RESOLUTIONS).map(Verdict::Decided)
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

/// Whether the judges a conflict resolution settles, `settled`, disagree on
/// `article` (see [`in_conflict`]).
pub(super) fn disagree(settled: &[&JudgeRow], article: &Article) -> bool {
    let verdicts: Vec<Option<Verdict>> = settled
        .iter()
        .map(|judge| judge.verdict(&[], article))
        .collect();
    in_conflict(&verdicts)
}

/// What a human classification box's line under its name says, over the
/// sample `articles` its row receives, by their index among the sample's,
/// once each (see [`received_articles`](crate::setup::received_articles)),
/// on which you `decided` some: how many of them a human screening has a
/// decision on and by how many reviewers, you among them once you decided
/// any ("67 of 100 decided · 1 reviewer"), or how many of the conflicts
/// among them a conflict resolution settled ("41 of 42 conflicts
/// settled"), so that what is left to decide at random shows.
pub fn count_line(
    human: &HumanBox,
    decided: &Decided,
    above: &[JudgeRow],
    articles: &[usize],
) -> String {
    let sample = &Reviews::sample().articles;
    let received = articles.iter().map(|&ix| &sample[ix]);
    match human.kind {
        HumanKind::Screening => {
            let held = received
                .filter(|article| !human.decisions(decided, article).is_empty())
                .count();
            let reviewers = human.reviewers(decided, articles).len();
            let plural = if reviewers == 1 { "" } else { "s" };
            format!(
                "{held} of {} decided \u{b7} {reviewers} reviewer{plural}",
                articles.len()
            )
        }
        HumanKind::ConflictResolution => {
            let me = JudgeRow::human(0, human, decided);
            let settled = human.settled(above);
            let (mut conflicts, mut resolved) = (0, 0);
            for article in received.filter(|article| disagree(&settled, article)) {
                conflicts += 1;
                resolved += usize::from(me.verdict(above, article).is_some());
            }
            let plural = if conflicts == 1 { "" } else { "s" };
            format!("{resolved} of {conflicts} conflict{plural} settled")
        }
    }
}

/// The box of each human classification row, by the row's id, which the 🔬
/// tab owns, so it outlives the pages, and your decisions on its records.
/// Your decisions go with the box: taking it out, or making it the other
/// kind, forgets them.
#[derive(Default)]
pub struct HumanClassifiers {
    boxes: HashMap<usize, HumanBox>,
    decided: HashMap<usize, Decided>,
}

/// What [`HumanClassifiers`] reports of your decisions, which the project
/// keeps beside its layout, in the local database (see
/// [`ProjectState`](crate::file::ProjectState)).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HumanDecisionEvent {
    /// You decided `answer` on the article `article` of the row `row`.
    Decided {
        row: usize,
        article: SharedString,
        answer: Answer,
    },
    /// Your decisions on the row `row` went with its box.
    Forgot { row: usize },
}

impl EventEmitter<HumanDecisionEvent> for HumanClassifiers {}

impl HumanClassifiers {
    /// The box of the row `row`, if it has one.
    pub fn human(&self, row: usize) -> Option<&HumanBox> {
        self.boxes.get(&row)
    }

    /// The kind of the box of the row `row`, if it has one.
    pub fn kind(&self, row: usize) -> Option<HumanKind> {
        self.human(row).map(|human| human.kind)
    }

    /// Your decisions on the records of the row `row`.
    pub fn decided(&self, row: usize) -> Decided {
        self.decided.get(&row).cloned().unwrap_or_default()
    }

    /// Decides `answer` on the article `article` of the row `row`, while it
    /// has a box, in place of what you decided before, as a button at
    /// random does.
    pub fn decide(
        &mut self,
        row: usize,
        article: SharedString,
        answer: Answer,
        cx: &mut Context<Self>,
    ) {
        if !self.boxes.contains_key(&row) {
            return;
        }
        let decided = Arc::make_mut(self.decided.entry(row).or_default());
        if decided.insert(article.clone(), answer) == Some(answer) {
            return;
        }
        cx.emit(HumanDecisionEvent::Decided {
            row,
            article,
            answer,
        });
        cx.notify();
    }

    /// Brings back your decisions as the project opens, each on an article
    /// of a row, those of the rows with a box. Returns the rows of the
    /// others, whose boxes have gone, as rows that are no more have.
    pub fn restore_decisions(
        &mut self,
        decisions: impl IntoIterator<Item = (usize, SharedString, Answer)>,
        cx: &mut Context<Self>,
    ) -> Vec<usize> {
        let mut gone = Vec::new();
        for (row, article, answer) in decisions {
            if self.boxes.contains_key(&row) {
                Arc::make_mut(self.decided.entry(row).or_default()).insert(article, answer);
            } else if !gone.contains(&row) {
                gone.push(row);
            }
        }
        cx.notify();
        gone
    }

    /// Gives the row `row` the box `human`, or none, as the TOML says. Your
    /// decisions on its records go once it has no box, or one of the other
    /// kind.
    pub fn set(&mut self, row: usize, human: Option<HumanBox>, cx: &mut Context<Self>) {
        let kind = self.kind(row);
        let changed = match human {
            Some(human) => self.boxes.insert(row, human.clone()) != Some(human),
            None => self.boxes.remove(&row).is_some(),
        };
        if self.kind(row) != kind && self.decided.remove(&row).is_some() {
            cx.emit(HumanDecisionEvent::Forgot { row });
        }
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
    /// does: the box alone, without your decisions.
    pub fn copy_row(&mut self, from: usize, to: usize, cx: &mut Context<Self>) {
        if let Some(human) = self.boxes.get(&from).cloned() {
            self.boxes.insert(to, human);
            cx.notify();
        }
    }
}

/// The judges above the row `row` on its way through the tabs, from the
/// top, whose decisions a conflict resolution there can settle: its AI
/// Classifier rows and human screenings, with your decisions. Branches
/// never merge, so every way through the row has the same rows above it.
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
                humans.decided(level.id),
            )
        })
        .filter(JudgeRow::is_settleable)
        .collect()
}
