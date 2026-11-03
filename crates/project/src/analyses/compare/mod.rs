//! Compare: an analysis that sets the answers this project's AI
//! Classifiers give the records its row receives beside the judgments of
//! other forska.ai projects, as the web app's "Compare Project Judgments"
//! page does (`/compare-judgments/:id`), and passes every record on
//! unchanged.
//!
//! Every judgment compared comes from a project, whoever made it: an AI
//! project's model, two human reviewers screening in Covidence, or the
//! conflict resolutions that settled their disagreements. Each is a
//! [`CompareProject`] of its [`ProjectKind`], picked on the row's settings
//! page (see [`CompareSettingsPage`]) from a mock catalogue of the user's
//! projects ([`catalogue`]) or imported there from a file. What is picked,
//! and what was imported, lives in the [`Analyses`] entity by the row's id,
//! as what a Filter keeps does, and in the TOML as the row's
//! `compare_with` and `[[rows.imported_projects]]`.
//!
//! Nothing here talks to the API. The row's answer to an article is the
//! made-up one its AI Classifiers give it (see [`row_answer`]), and each
//! other project's answer is made up too, the same each time, agreeing with
//! the row's at the project's rate and missing for some articles (see
//! [`CompareProject::answer`]). The page (see [`ComparePage`]) shows the
//! statistics of each pair (see [`pair_stats`]) and the judgments
//! article by article.

mod page;
mod settings_page;
#[cfg(test)]
mod tests;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use gpui_kit::{Context, SharedString};
use serde::{Deserialize, Serialize};

use super::Analyses;
use crate::reviews::{AnswerFilter, Article, Reviews};

pub use page::{
    ARTICLES_LABEL, ComparePage, DIFFERENCE_LABEL, Difference, NO_PROJECTS_HEADING,
    OPEN_SETTINGS_LABEL, STATS_LABEL, stats_values,
};
pub use settings_page::{CompareSettingsPage, IMPORT_LABEL, PROJECTS_LABEL};

/// What made a project's judgments.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ProjectKind {
    /// A forska.ai project whose AI Classifiers judged the articles.
    #[serde(rename = "ai")]
    Ai,
    /// People screening the articles, such as two reviewers in Covidence.
    #[serde(rename = "human")]
    Human,
    /// The decisions that settled the human reviewers' conflicts.
    #[serde(rename = "conflict_resolution")]
    ConflictResolution,
}

impl ProjectKind {
    /// Every kind, in the order the settings page offers them.
    pub const ALL: [Self; 3] = [Self::Ai, Self::Human, Self::ConflictResolution];

    /// Its badge on a project's card, and its name.
    pub fn label(self) -> &'static str {
        match self {
            Self::Ai => "AI",
            Self::Human => "Human",
            Self::ConflictResolution => "Conflict resolution",
        }
    }

    /// How far its judgments serve as the reference another's are measured
    /// against: people's more than a model's, and a conflict resolution's
    /// most.
    fn rank(self) -> u8 {
        match self {
            Self::Ai => 0,
            Self::Human => 1,
            Self::ConflictResolution => 2,
        }
    }

    /// Whether its judgments are only yes or no, as a resolution's are.
    fn binary(self) -> bool {
        self == Self::ConflictResolution
    }

    /// How often an imported project of the kind agrees with the row, and
    /// how many of the articles it has an answer for, in thousandths: a
    /// conflict resolution settles only the conflicts, a few of them.
    fn imported_rates(self) -> (u32, u32) {
        match self {
            Self::Ai => (850, 950),
            Self::Human => (800, 900),
            Self::ConflictResolution => (880, 200),
        }
    }

    /// What kind of project the file at `path` holds, by its name: conflict
    /// resolutions if it says so, a human screening if it is a Covidence
    /// export or a table, and otherwise a forska.ai project export.
    pub fn of_file(path: &Path) -> Self {
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let extension = path
            .extension()
            .map(|extension| extension.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        if name.contains("resolution") || name.contains("conflict") {
            Self::ConflictResolution
        } else if name.contains("covidence") || matches!(extension.as_str(), "csv" | "ris" | "xml")
        {
            Self::Human
        } else {
            Self::Ai
        }
    }
}

/// A project whose judgments a Compare row can compare its answers with:
/// one of the catalogue's or one imported on its settings page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompareProject {
    pub id: SharedString,
    pub name: SharedString,
    pub kind: ProjectKind,
    /// For an AI project, the model that judged, as its badge says.
    pub model: Option<SharedString>,
    /// What it judged: "Title + abstract" or "Full text".
    pub content: SharedString,
    /// Who judged, as its card says: "6 prompts" or "2 reviewers".
    pub judged_by: SharedString,
    pub notes: Option<SharedString>,
    /// For an imported project, the name of the file it came from.
    pub file: Option<SharedString>,
    /// How often its answer is the row's, in thousandths.
    agreement: u32,
    /// How many of the articles it has an answer for, in thousandths.
    coverage: u32,
}

impl CompareProject {
    /// Its answer to `article`, made up, the same each time: none for the
    /// articles it doesn't cover, and of the others, `reference`'s at its
    /// rate of agreement, else another answer. A conflict resolution
    /// answers yes or no, a maybe its yes. Where the row has no answer, the
    /// reference is one made up for the article alone.
    pub fn answer(&self, article: &Article, reference: Option<Answer>) -> Option<Answer> {
        if draw(article, &self.id, "covers") >= self.coverage {
            return None;
        }
        let reference = reference.unwrap_or_else(|| made_up_answer(article));
        let agrees = draw(article, &self.id, "agrees") < self.agreement;
        if self.kind.binary() {
            let includes = reference.includes() == agrees;
            return Some(if includes { Answer::Yes } else { Answer::No });
        }
        let other = draw(article, &self.id, "other") % 2;
        Some(match (agrees, reference) {
            (true, answer) => answer,
            (false, Answer::Yes) => [Answer::No, Answer::Maybe][other as usize],
            (false, Answer::No) => [Answer::Yes, Answer::Maybe][other as usize],
            (false, Answer::Maybe) => [Answer::No, Answer::Yes][other as usize],
        })
    }
}

/// A number from 0 to 999 made up from `article`, `project` and `salt`,
/// the same each time: FNV-1a, which unlike std's hasher never changes
/// between builds.
fn draw(article: &Article, project: &str, salt: &str) -> u32 {
    let bytes = [
        article.id.as_bytes(),
        &[0xff],
        project.as_bytes(),
        &[0xfe],
        salt.as_bytes(),
    ];
    let hash = bytes
        .concat()
        .into_iter()
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        });
    // The high bits, which FNV mixes best.
    ((hash >> 32) % 1000) as u32
}

/// An answer made up for `article` alone, for a project to agree with where
/// the row has none: no for most articles, as screening goes.
fn made_up_answer(article: &Article) -> Answer {
    match draw(article, "", "reference") {
        0..300 => Answer::Yes,
        300..450 => Answer::Maybe,
        _ => Answer::No,
    }
}

/// A screening decision on an article.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Answer {
    Yes,
    No,
    Maybe,
}

impl Answer {
    /// As the pages show it.
    pub fn label(self) -> &'static str {
        match self {
            Self::Yes => "yes",
            Self::No => "no",
            Self::Maybe => "maybe",
        }
    }

    /// Whether it includes the article: yes and maybe do, no excludes it.
    pub fn includes(self) -> bool {
        self != Self::No
    }

    /// The decision an AI Classifier's answer is: yes or include, no or
    /// exclude, maybe or unsure, whatever the case; none for other answers.
    pub fn of(answer: &str) -> Option<Self> {
        match answer.trim().to_lowercase().as_str() {
            "yes" | "include" => Some(Self::Yes),
            "no" | "exclude" => Some(Self::No),
            "maybe" | "unsure" => Some(Self::Maybe),
            _ => None,
        }
    }
}

/// The row's answer to `article`: what the AI Classifiers of `filters`
/// answer it (see [`Article::answer`]), together: no if one says no, else
/// maybe if one says maybe, else yes if one says yes; none while none
/// gives a decision.
pub fn row_answer(article: &Article, filters: &[AnswerFilter]) -> Option<Answer> {
    let answers: Vec<Answer> = filters
        .iter()
        .filter_map(|filter| article.answer(filter))
        .filter_map(|answer| Answer::of(answer))
        .collect();
    [Answer::No, Answer::Maybe, Answer::Yes]
        .into_iter()
        .find(|decision| answers.contains(decision))
}

/// What a pair of judges agree on, over the articles both judged: those
/// with an answer from each.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PairStats {
    /// The articles both answered.
    pub overlap: usize,
    /// Those whose answers differ.
    pub conflicts: usize,
    /// Those one includes and the other excludes: yes against maybe is a
    /// conflict but not a true one.
    pub true_conflicts: usize,
    /// Cohen's kappa of their Include and Exclude decisions: none without
    /// articles, or while chance alone would have them agree on each.
    pub kappa: Option<f64>,
    /// Of the articles the reference includes, the share the other does:
    /// none while it includes none.
    pub sensitivity: Option<f64>,
    /// Of the articles the reference excludes, the share the other does:
    /// none while it excludes none.
    pub specificity: Option<f64>,
}

/// The statistics of a pair of judges from their answers to each article,
/// the judge's and the reference's: the reference is the second.
pub fn pair_stats(
    answers: impl IntoIterator<Item = (Option<Answer>, Option<Answer>)>,
) -> PairStats {
    let (mut both_include, mut both_exclude, mut only_judge, mut only_reference) = (0, 0, 0, 0);
    let mut stats = PairStats::default();
    for (judge, reference) in answers {
        let (Some(judge), Some(reference)) = (judge, reference) else {
            continue;
        };
        stats.overlap += 1;
        stats.conflicts += usize::from(judge != reference);
        match (judge.includes(), reference.includes()) {
            (true, true) => both_include += 1,
            (false, false) => both_exclude += 1,
            (true, false) => only_judge += 1,
            (false, true) => only_reference += 1,
        }
    }
    stats.true_conflicts = only_judge + only_reference;
    let share = |part: usize, whole: usize| (whole > 0).then(|| part as f64 / whole as f64);
    stats.sensitivity = share(both_include, both_include + only_reference);
    stats.specificity = share(both_exclude, both_exclude + only_judge);
    if stats.overlap > 0 {
        let n = stats.overlap as f64;
        let observed = (both_include + both_exclude) as f64 / n;
        let judge_includes = (both_include + only_judge) as f64 / n;
        let reference_includes = (both_include + only_reference) as f64 / n;
        let chance =
            judge_includes * reference_includes + (1. - judge_includes) * (1. - reference_includes);
        stats.kappa = (chance < 1.).then(|| (observed - chance) / (1. - chance));
    }
    stats
}

/// A judge on the Compare page: the row, or a project picked, by its place
/// among those picked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Judge {
    Row,
    Project(usize),
}

/// An article's judgments: the row's answer and each project's picked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArticleJudgments {
    /// The article, by its index among the sample's.
    pub article: usize,
    pub row: Option<Answer>,
    pub projects: Vec<Option<Answer>>,
}

/// Whether an article's judges agree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Agreement {
    /// Two or more answered, all alike.
    Agree,
    /// Two answered differently.
    Conflict,
}

impl ArticleJudgments {
    /// `judge`'s answer.
    pub fn answer(&self, judge: Judge) -> Option<Answer> {
        match judge {
            Judge::Row => self.row,
            Judge::Project(ix) => self.projects.get(ix).copied().flatten(),
        }
    }

    /// Whether its judges agree: none while fewer than two answered.
    pub fn agreement(&self) -> Option<Agreement> {
        let mut answers = std::iter::once(self.row)
            .chain(self.projects.iter().copied())
            .flatten();
        let first = answers.next()?;
        let mut others = answers.peekable();
        others.peek()?;
        Some(if others.all(|answer| answer == first) {
            Agreement::Agree
        } else {
            Agreement::Conflict
        })
    }
}

/// A pair of judges the page compares, the second the reference, and their
/// statistics.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Comparison {
    pub judge: Judge,
    pub reference: Judge,
    pub stats: PairStats,
}

/// What a Compare row's page shows: the projects picked, each article's
/// judgments and the comparisons of the pairs.
#[derive(Clone, Debug, PartialEq)]
pub struct Judgments {
    pub projects: Vec<CompareProject>,
    pub articles: Vec<ArticleJudgments>,
}

impl Judgments {
    /// The judgments of the sample articles `articles`, once each, in
    /// their order: the row's answers, given by the AI Classifiers of
    /// `filters`, and those of `projects`.
    pub fn new(
        articles: &[usize],
        filters: &[AnswerFilter],
        projects: Vec<CompareProject>,
    ) -> Self {
        let sample = &Reviews::sample().articles;
        let mut seen = HashSet::new();
        let articles = articles
            .iter()
            .filter(|ix| seen.insert(**ix))
            .map(|&ix| {
                let article = &sample[ix];
                let row = row_answer(article, filters);
                ArticleJudgments {
                    article: ix,
                    row,
                    projects: projects
                        .iter()
                        .map(|project| project.answer(article, row))
                        .collect(),
                }
            })
            .collect();
        Self { projects, articles }
    }

    /// The pairs to compare: the row against each project, then each pair
    /// of projects whose reference people judged, a human screening or a
    /// conflict resolution, as the web page compares an LLM and a human
    /// with a resolution. Of a pair, the reference is the project of the
    /// kind ranked higher, or the one picked later.
    pub fn comparisons(&self) -> Vec<Comparison> {
        let projects = self.projects.len();
        let mut pairs: Vec<(Judge, Judge)> = (0..projects)
            .map(|ix| (Judge::Row, Judge::Project(ix)))
            .collect();
        for first in 0..projects {
            for second in first + 1..projects {
                let (a, b) = (self.projects[first].kind, self.projects[second].kind);
                let (judge, reference) = if a.rank() > b.rank() {
                    (second, first)
                } else {
                    (first, second)
                };
                if self.projects[reference].kind != ProjectKind::Ai {
                    pairs.push((Judge::Project(judge), Judge::Project(reference)));
                }
            }
        }
        pairs
            .into_iter()
            .map(|(judge, reference)| Comparison {
                judge,
                reference,
                stats: pair_stats(
                    self.articles
                        .iter()
                        .map(|article| (article.answer(judge), article.answer(reference))),
                ),
            })
            .collect()
    }

    /// What `judge` is called: "This row" or the project's name.
    pub fn name(&self, judge: Judge) -> SharedString {
        match judge {
            Judge::Row => ROW_JUDGE.into(),
            Judge::Project(ix) => self.projects[ix].name.clone(),
        }
    }
}

/// What the page calls the row's answers.
pub const ROW_JUDGE: &str = "This row";

/// A project imported on a Compare row's settings page, from a file: a
/// forska.ai project export, or a Covidence export of the reviewers'
/// decisions or of their conflicts' resolutions. In the TOML, a
/// `[[rows.imported_projects]]` table.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImportedProject {
    /// "imported-1" and so on, the row's own.
    pub id: String,
    pub name: String,
    pub kind: ProjectKind,
    /// The name of the file it came from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
}

impl ImportedProject {
    /// The project in the file at `path`, called `id`: named for the file,
    /// of the kind its name says (see [`ProjectKind::of_file`]).
    pub fn from_file(id: String, path: &Path) -> Self {
        let name = path
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .filter(|stem| !stem.trim().is_empty())
            .unwrap_or_else(|| "Imported project".into());
        Self {
            id,
            name,
            kind: ProjectKind::of_file(path),
            file: path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned()),
        }
    }

    /// The project as the pages show and compare it.
    pub fn project(&self) -> CompareProject {
        let (agreement, coverage) = self.kind.imported_rates();
        CompareProject {
            id: self.id.clone().into(),
            name: self.name.clone().into(),
            kind: self.kind,
            model: None,
            content: "Title + abstract".into(),
            judged_by: match self.kind {
                ProjectKind::Ai => "Project export",
                ProjectKind::Human => "Reviewers' decisions",
                ProjectKind::ConflictResolution => "Resolved conflicts",
            }
            .into(),
            notes: None,
            file: self.file.clone().map(Into::into),
            agreement,
            coverage,
        }
    }
}

/// What a Compare row compares with: the projects picked, by id, and those
/// imported on its settings page.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CompareSettings {
    /// The ids of the projects picked, the catalogue's or imported; also
    /// those of projects the app doesn't know, which the TOML keeps.
    pub selected: HashSet<SharedString>,
    pub imported: Vec<ImportedProject>,
}

impl CompareSettings {
    /// The projects to pick from: the catalogue's, then those imported.
    pub fn projects(&self) -> Vec<CompareProject> {
        catalogue()
            .iter()
            .cloned()
            .chain(self.imported.iter().map(ImportedProject::project))
            .collect()
    }

    /// The projects picked, in [`Self::projects`]' order.
    pub fn compared(&self) -> Vec<CompareProject> {
        self.projects()
            .into_iter()
            .filter(|project| self.selected.contains(&project.id))
            .collect()
    }

    /// The ids picked, as the TOML lists them: those of [`Self::projects`]
    /// in its order, then those the app doesn't know, sorted.
    pub fn selected_ids(&self) -> Vec<String> {
        let projects = self.projects();
        let mut unknown: Vec<String> = self
            .selected
            .iter()
            .filter(|id| !projects.iter().any(|project| project.id == **id))
            .map(ToString::to_string)
            .collect();
        unknown.sort();
        projects
            .iter()
            .filter(|project| self.selected.contains(&project.id))
            .map(|project| project.id.to_string())
            .chain(unknown)
            .collect()
    }

    /// The id of the next project imported: "imported-" and a number one
    /// above any imported before.
    fn next_imported_id(&self) -> String {
        let highest = self
            .imported
            .iter()
            .filter_map(|project| project.id.strip_prefix("imported-")?.parse::<usize>().ok())
            .max()
            .unwrap_or(0);
        format!("imported-{}", highest + 1)
    }
}

/// The user's other forska.ai projects, mock for now: AI projects that
/// screened the sample articles with other models and prompts, two human
/// screenings imported from Covidence and the resolutions of the first's
/// conflicts.
pub fn catalogue() -> &'static [CompareProject] {
    static CATALOGUE: LazyLock<Vec<CompareProject>> = LazyLock::new(|| {
        let project = |id: &'static str,
                       name: &'static str,
                       kind,
                       model: Option<&'static str>,
                       content: &'static str,
                       judged_by: &'static str,
                       notes: Option<&'static str>,
                       (agreement, coverage)| CompareProject {
            id: id.into(),
            name: name.into(),
            kind,
            model: model.map(Into::into),
            content: content.into(),
            judged_by: judged_by.into(),
            notes: notes.map(Into::into),
            file: None,
            agreement,
            coverage,
        };
        use ProjectKind::*;
        vec![
            project(
                "stewardship-opus",
                "Stewardship screening | Opus 5.5",
                Ai,
                Some("Claude Opus 5.5 (effort: high)"),
                "Title + abstract",
                "6 prompts",
                Some("The protocol's criteria as six prompts, screening_v5."),
                (880, 970),
            ),
            project(
                "stewardship-gpt",
                "Stewardship screening | GPT-5.5",
                Ai,
                Some("GPT-5.5 (thinking: xhigh)"),
                "Title + abstract",
                "6 prompts",
                None,
                (840, 950),
            ),
            project(
                "stewardship-full-text",
                "Stewardship full text | Sonnet 5.5",
                Ai,
                Some("Claude Sonnet 5.5"),
                "Full text",
                "4 prompts",
                Some("Full texts only where an open-access PDF was found."),
                (790, 600),
            ),
            project(
                "stewardship-pilot",
                "Stewardship pilot | DeepSeek V4 Flash",
                Ai,
                Some("DeepSeek-V4-Flash (thinking: xhigh)"),
                "Title + abstract",
                "1 prompt",
                None,
                (720, 900),
            ),
            project(
                "covidence-dual-screening",
                "Covidence: dual screening",
                Human,
                None,
                "Title + abstract",
                "2 reviewers",
                Some("Covidence review 412: the two reviewers' consensus decisions."),
                (820, 920),
            ),
            project(
                "covidence-full-text-review",
                "Covidence: full-text review",
                Human,
                None,
                "Full text",
                "2 reviewers",
                None,
                (850, 380),
            ),
            project(
                "covidence-resolutions",
                "Covidence: conflict resolutions",
                ConflictResolution,
                None,
                "Title + abstract",
                "1 senior reviewer",
                Some("The decisions that settled the dual screening's conflicts."),
                (900, 180),
            ),
        ]
    });
    &CATALOGUE
}

impl Analyses {
    /// What the Compare of the row `row` compares with, if anything is set.
    pub fn compare_settings(&self, row: usize) -> Option<&CompareSettings> {
        self.compare.get(&row)
    }

    /// The projects the Compare of the row `row` can compare with: the
    /// catalogue's, then those imported on its settings page.
    pub fn compare_projects(&self, row: usize) -> Vec<CompareProject> {
        self.compare_settings(row)
            .map(CompareSettings::projects)
            .unwrap_or_else(|| catalogue().to_vec())
    }

    /// The projects the Compare of the row `row` compares with, in the
    /// settings page's order.
    pub fn compared_projects(&self, row: usize) -> Vec<CompareProject> {
        self.compare_settings(row)
            .map(CompareSettings::compared)
            .unwrap_or_default()
    }

    /// Whether the Compare of the row `row` compares with the project `id`.
    pub fn is_compared(&self, row: usize, id: &str) -> bool {
        self.compare_settings(row)
            .is_some_and(|settings| settings.selected.iter().any(|picked| picked == id))
    }

    /// Picks the project `id` for the Compare of the row `row` to compare
    /// with, or if it is picked, unpicks it, as its card does.
    pub fn toggle_compared(&mut self, row: usize, id: &SharedString, cx: &mut Context<Self>) {
        let selected = &mut self.compare.entry(row).or_default().selected;
        if !selected.remove(id) {
            selected.insert(id.clone());
        }
        cx.notify();
    }

    /// Imports the projects in the files at `paths` for the Compare of the
    /// row `row`, each picked, as its settings page's "Import Project…"
    /// does: a file imported before is picked again rather than imported
    /// twice. Returns their ids.
    pub fn import_projects(
        &mut self,
        row: usize,
        paths: &[PathBuf],
        cx: &mut Context<Self>,
    ) -> Vec<SharedString> {
        let settings = self.compare.entry(row).or_default();
        let mut ids = Vec::new();
        for path in paths {
            let file = path.file_name().map(|name| name.to_string_lossy());
            let before = settings
                .imported
                .iter()
                .find(|project| project.file.as_deref() == file.as_deref());
            let id = match before {
                Some(project) => project.id.clone(),
                None => {
                    let project = ImportedProject::from_file(settings.next_imported_id(), path);
                    let id = project.id.clone();
                    settings.imported.push(project);
                    id
                }
            };
            let id = SharedString::from(id);
            settings.selected.insert(id.clone());
            ids.push(id);
        }
        if !ids.is_empty() {
            cx.notify();
        }
        ids
    }

    /// Makes the project `id` imported for the Compare of the row `row` one
    /// of `kind`, as its card's radio buttons do.
    pub fn set_imported_kind(
        &mut self,
        row: usize,
        id: &str,
        kind: ProjectKind,
        cx: &mut Context<Self>,
    ) {
        let project = self.compare.get_mut(&row).and_then(|settings| {
            settings
                .imported
                .iter_mut()
                .find(|project| project.id == id)
        });
        if let Some(project) = project
            && project.kind != kind
        {
            project.kind = kind;
            cx.notify();
        }
    }

    /// Takes the project `id` imported for the Compare of the row `row` out
    /// of its list, unpicked.
    pub fn remove_imported(&mut self, row: usize, id: &str, cx: &mut Context<Self>) {
        let Some(settings) = self.compare.get_mut(&row) else {
            return;
        };
        let count = settings.imported.len();
        settings.imported.retain(|project| project.id != id);
        if settings.imported.len() != count {
            settings.selected.retain(|picked| picked != id);
            cx.notify();
        }
    }

    /// Sets what the Compare of the row `row` compares with, as the TOML
    /// says.
    pub fn set_compare_settings(
        &mut self,
        row: usize,
        settings: CompareSettings,
        cx: &mut Context<Self>,
    ) {
        if self.compare.get(&row).cloned().unwrap_or_default() != settings {
            self.compare.insert(row, settings);
            cx.notify();
        }
    }
}
