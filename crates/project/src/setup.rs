//! What the tree's pages share: the project's setup, its run and its
//! revision, and the records each row receives through the rows above it
//! ([`received_records`]), or what keeps it from receiving any
//! ([`row_missing`]). The project's state, its layout, its revision and
//! whether it is playing, is kept in the journal as it changes (see
//! [`crate::file`]); a project that was playing plays again as it opens,
//! unless Settings turns that off.

use std::{collections::HashSet, time::Instant};

use gpui_kit::*;

use crate::{
    ai_classifiers::Prompts,
    analyses::{Analyses, Analysis, Missing, PathRow, kept_answers, missing},
    data_sources::DataSources,
    human_classifiers::{HumanClassifiers, HumanKind},
    layout::{Layout, TreeLayout, TreeLayoutEvent},
    level::{Level, LevelKind, Levels},
    records::{Record, RecordRow, record_flow},
    reviews::ListedRecord,
};

/// What a project is set up with: the tree's rows, its layout, whether it
/// runs, its revision, and on the level pages its data sources, the
/// prompts of its AI Classifiers, the boxes of its human classification
/// rows and the analyses of its Analysis or transformation rows.
/// The 🔬 tab owns it, so it outlives the pages.
#[derive(Clone)]
pub struct ProjectSetup {
    pub levels: Entity<Levels>,
    /// What the rows hold, as the JSON shows it.
    pub layout: Entity<TreeLayout>,
    pub run: Entity<Run>,
    pub revision: Entity<Revision>,
    pub data_sources: Entity<DataSources>,
    pub ai_classifiers: Entity<Prompts>,
    pub human_classifiers: Entity<HumanClassifiers>,
    pub analyses: Entity<Analyses>,
}

impl ProjectSetup {
    /// The prompts of the rows of `kind`: the AI Classifiers' only.
    pub fn prompts(&self, kind: LevelKind) -> Option<&Entity<Prompts>> {
        (kind == LevelKind::AiClassifiers).then_some(&self.ai_classifiers)
    }
}

/// Whether the project's tree runs, its AI Classifiers and Analysis or transformation taking
/// in its data sources' records. A run is of the layout it started on: any
/// change to the layout pauses it, made on the 🔬 page, a level's or a
/// row's page or in the JSON, and it starts again only from the play
/// button, or as the project opens again, if it was playing when it closed
/// ([`Self::resume`]).
pub struct Run {
    running: bool,
    /// When the play button last started the run, or the project opened
    /// on it.
    since: Option<Instant>,
    /// Whether there has been something to run, since when the play button
    /// shows, if only as a stop sign.
    shown: bool,
    layout: Entity<TreeLayout>,
    _subscriptions: [Subscription; 2],
}

/// What a [`Run`] reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunEvent {
    /// The play button started a run.
    Started,
}

impl EventEmitter<RunEvent> for Run {}

impl Run {
    pub fn new(layout: Entity<TreeLayout>, cx: &mut Context<Self>) -> Self {
        let subscriptions = [
            cx.subscribe(&layout, |this, _, _: &TreeLayoutEvent, cx| {
                if this.running {
                    this.running = false;
                    cx.notify();
                }
            }),
            // A run stops when nothing is left to run: the last source
            // switched off, the boxes under the sources gone, or JSON that
            // doesn't apply. The button shows once there is something.
            cx.observe(&layout, |this, _, cx| {
                let can_run = this.can_run(cx);
                if (this.running && !can_run) || (can_run && !this.shown) {
                    this.running &= can_run;
                    this.shown |= can_run;
                    cx.notify();
                }
            }),
        ];
        Self {
            running: false,
            since: None,
            shown: layout.read(cx).can_run(),
            layout,
            _subscriptions: subscriptions,
        }
    }

    /// Whether there is something to run: a data source that is on, and
    /// under it, connected by the arrows, boxes on the next row, AI Classifiers
    /// or Analysis or transformation; and no JSON shown holding text that doesn't apply.
    pub fn can_run(&self, cx: &App) -> bool {
        self.layout.read(cx).can_run()
    }

    /// Whether the play button shows: once there has been something to run,
    /// it stays, a stop sign while there is nothing.
    pub fn is_shown(&self) -> bool {
        self.shown
    }

    pub fn is_running(&self) -> bool {
        self.running
    }

    /// While the tree runs, when the play button started it.
    pub fn running_since(&self) -> Option<Instant> {
        self.since.filter(|_| self.running)
    }

    /// Runs the tree, if there is something to run, or pauses it.
    pub fn toggle(&mut self, cx: &mut Context<Self>) {
        if self.running {
            self.running = false;
        } else if self.can_run(cx) {
            self.running = true;
            self.since = Some(cx.background_executor().now());
            cx.emit(RunEvent::Started);
        } else {
            return;
        }
        cx.notify();
    }

    /// Runs the tree again as the project opens, if there is something to
    /// run: the run it was left on, of the revision's layout, so it makes
    /// no new revision.
    pub fn resume(&mut self, cx: &mut Context<Self>) {
        if self.running || !self.can_run(cx) {
            return;
        }
        self.running = true;
        self.since = Some(cx.background_executor().now());
        cx.notify();
    }
}

/// The project's revision, shown right of the play button once it has
/// first been clicked: a number and a hash for the layout the tree runs, as
/// a commit's for a tree of files. The first click makes the first, 1,
/// from the layout it runs. From then on, a click that runs a layout other
/// than the revision's, with rows added, removed, moved, renamed or made
/// the other type, or boxes added or taken away, makes a new one, the
/// number one up and a new hash picked at random; one that runs the same
/// layout leaves it. Changes between clicks make none.
pub struct Revision {
    number: usize,
    hash: SharedString,
    /// The layout the revision is of, once the tree has run.
    layout_run: Option<Layout>,
    layout: Entity<TreeLayout>,
    _subscription: Subscription,
}

impl Revision {
    /// The first revision, 1, which `run` makes of the layout it first
    /// runs.
    pub fn new(layout: Entity<TreeLayout>, run: &Entity<Run>, cx: &mut Context<Self>) -> Self {
        Self {
            number: 1,
            hash: new_hash(),
            layout_run: None,
            layout,
            _subscription: cx.subscribe(run, |this, _, _: &RunEvent, cx| this.run(cx)),
        }
    }

    /// Whether the tree has run, so that the revision shows.
    pub fn is_shown(&self) -> bool {
        self.layout_run.is_some()
    }

    /// One for the first revision, and one up for each after it.
    pub fn number(&self) -> usize {
        self.number
    }

    /// Seven hex digits, as git shortens a commit's hash.
    pub fn hash(&self) -> &SharedString {
        &self.hash
    }

    /// The layout the revision is of, once the tree has run.
    pub fn layout_run(&self) -> Option<&Layout> {
        self.layout_run.as_ref()
    }

    /// Brings back the revision a project had, number `number` and hash
    /// `hash`, of `layout_run`, as it opens again.
    pub fn restore(
        &mut self,
        number: usize,
        hash: SharedString,
        layout_run: Layout,
        cx: &mut Context<Self>,
    ) {
        self.number = number;
        self.hash = hash;
        self.layout_run = Some(layout_run);
        cx.notify();
    }

    /// Takes in a run of the layout as it is now: a new revision if the
    /// layout isn't the revision's.
    fn run(&mut self, cx: &mut Context<Self>) {
        let layout = self.layout.read(cx).layout().clone();
        match &self.layout_run {
            Some(run) if *run == layout => return,
            Some(_) => {
                self.number += 1;
                self.hash = new_hash();
            }
            None => {}
        }
        self.layout_run = Some(layout);
        cx.notify();
    }
}

/// A new revision's hash, picked at random: seven hex digits.
fn new_hash() -> SharedString {
    format!("{:07x}", fastrand::u32(..1 << 28)).into()
}

/// Something a level's page has chosen, shown as a box on the level: a data
/// source that is on, a prompt that is included, a human classification
/// box, or the analysis the row runs.
pub(crate) struct Chosen {
    /// The source's route, the prompt's id, or the box's or the analysis's
    /// name.
    pub(crate) key: SharedString,
    pub(crate) name: SharedString,
    /// On an Analysis or transformation row, the analysis.
    pub(crate) analysis: Option<Analysis>,
    /// On a human classification row, the box's kind.
    pub(crate) human: Option<HumanKind>,
    /// On a data sources row, the records the source imports for the row,
    /// such as "2026-01-01–today", which its box shows under its name.
    pub(crate) range: Option<SharedString>,
}

/// Each of `levels` as records flow down through it (see
/// [`crate::records::record_flow`]): its boxes, a data sources row's
/// sources, an Analysis or transformation row's analysis, how its
/// Deduplicate finds duplicates and a Filter's answers kept (see
/// [`kept_answers`]).
pub fn record_rows<'a>(
    levels: impl IntoIterator<Item = &'a Level>,
    setup: &ProjectSetup,
    cx: &App,
) -> Vec<RecordRow> {
    let analyses = setup.analyses.read(cx);
    levels
        .into_iter()
        .map(|level| {
            let chosen = level
                .kind
                .map(|kind| chosen(kind, level.id, setup, cx))
                .unwrap_or_default();
            let sources = match level.kind {
                Some(LevelKind::DataSources) => {
                    chosen.iter().map(|chosen| chosen.key.clone()).collect()
                }
                _ => Vec::new(),
            };
            let analysis = analyses.analysis(level.id);
            let filters =
                level.kind == Some(LevelKind::AiAnalysis) && analysis == Some(Analysis::AiFilter);
            RecordRow {
                kind: level.kind,
                boxes: chosen.len(),
                sources,
                analysis,
                match_by: analyses.match_by(level.id),
                kept: if filters {
                    kept_answers(setup, level.id, cx)
                } else {
                    Vec::new()
                },
            }
        })
        .collect()
}

/// The records the row `row` receives as they flow down the rows above it
/// (see [`record_flow`]): on the first way through the tabs that holds it,
/// as every way through it has the same rows above it.
pub fn row_records(setup: &ProjectSetup, row: usize, cx: &App) -> Vec<Record> {
    let paths = setup.levels.read(cx).tree().paths();
    let Some(above) = paths.iter().find_map(|path| {
        let at = path.iter().position(|level| level.id == row)?;
        Some(&path[..=at])
    }) else {
        return Vec::new();
    };
    let rows = record_rows(above.iter().copied(), setup, cx);
    record_flow(&rows)
        .pop()
        .map(|records| records.received)
        .unwrap_or_default()
}

/// The records the row `row` receives (see [`row_records`]), each with
/// the name of the source that sent it.
pub fn received_records(setup: &ProjectSetup, row: usize, cx: &App) -> Vec<ListedRecord> {
    let sources = setup.data_sources.read(cx).sources();
    let name = |route: &SharedString| {
        sources
            .iter()
            .find(|source| source.route == *route)
            .map_or_else(|| route.clone(), |source| source.display_name())
    };
    row_records(setup, row, cx)
        .into_iter()
        .map(|record| ListedRecord {
            article: record.article,
            source: Some(name(&record.source)),
        })
        .collect()
}

/// The sample articles the row `row` receives records of (see
/// [`received_records`]), by their index among the sample's: once each,
/// though two sources send a record of it, in the order their first records
/// come.
pub fn received_articles(setup: &ProjectSetup, row: usize, cx: &App) -> Vec<usize> {
    once_each(
        received_records(setup, row, cx)
            .into_iter()
            .map(|record| record.article),
    )
}

/// `articles` without those that came before, in their order.
pub fn once_each(articles: impl IntoIterator<Item = usize>) -> Vec<usize> {
    let mut seen = HashSet::new();
    articles
        .into_iter()
        .filter(|article| seen.insert(*article))
        .collect()
}

/// What keeps the row `row` from receiving records to work on, an AI
/// Classifier's answers too when it `needs_classifier` (see [`missing`]):
/// nothing once any way through the tabs that holds it feeds it, else what
/// the way that lacks least lacks, the first such.
pub fn row_missing(
    setup: &ProjectSetup,
    row: usize,
    needs_classifier: bool,
    cx: &App,
) -> Vec<Missing> {
    let paths = setup.levels.read(cx).tree().paths();
    let mut lacks = paths.iter().filter_map(|path| {
        let at = path.iter().position(|level| level.id == row)?;
        let rows: Vec<PathRow> = path[..=at]
            .iter()
            .map(|level| PathRow {
                kind: level.kind,
                boxes: level
                    .kind
                    .map_or(0, |kind| box_count(kind, level.id, setup, cx)),
                name: level.name.clone(),
            })
            .collect();
        Some(missing(&rows, needs_classifier))
    });
    let first = lacks.next().unwrap_or_default();
    lacks.fold(first, |least, lack| {
        if lack.len() < least.len() {
            lack
        } else {
            least
        }
    })
}

/// How many boxes the row `row`, of `kind`, shows: what it has chosen on
/// its page (see [`chosen`]).
pub fn box_count(kind: LevelKind, row: usize, setup: &ProjectSetup, cx: &App) -> usize {
    chosen(kind, row, setup, cx).len()
}

/// What the row `row`, of `kind`, has chosen on its page, in the page's
/// order: the data sources that are on, by name, the prompts it includes,
/// by heading, its human classification box, by its kind's name, or the
/// analysis it runs, by name.
pub(crate) fn chosen(kind: LevelKind, row: usize, setup: &ProjectSetup, cx: &App) -> Vec<Chosen> {
    match kind {
        LevelKind::DataSources => {
            let sources = setup.data_sources.read(cx);
            sources
                .enabled_sources(row)
                .map(|source| Chosen {
                    key: source.route.clone(),
                    name: source.display_name(),
                    analysis: None,
                    human: None,
                    range: source
                        .date_range
                        .and(sources.date_range(row, &source.route))
                        .map(|range| range.compact_label()),
                })
                .collect()
        }
        LevelKind::AiClassifiers => setup
            .ai_classifiers
            .read(cx)
            .included_prompts(row)
            .map(|prompt| Chosen {
                key: prompt.id.clone(),
                name: prompt.title(),
                analysis: None,
                human: None,
                range: None,
            })
            .collect(),
        LevelKind::HumanClassifiers => setup
            .human_classifiers
            .read(cx)
            .kind(row)
            .map(|kind| Chosen {
                key: kind.name().into(),
                name: kind.name().into(),
                analysis: None,
                human: Some(kind),
                range: None,
            })
            .into_iter()
            .collect(),
        LevelKind::AiAnalysis => setup
            .analyses
            .read(cx)
            .analysis(row)
            .map(|analysis| Chosen {
                key: analysis.name().into(),
                name: analysis.name().into(),
                analysis: Some(analysis),
                human: None,
                range: None,
            })
            .into_iter()
            .collect(),
    }
}
