//! The layout and the TOML views' text, kept by the 🔬 tab, and reading the text back into a layout.

use super::*;
use crate::analyses::{
    ClassifierId, CompareSettings, Keep, KeepOptions, TextKeep, compare::current_id,
};

/// The project's layout and the TOML views' text, which the 🔬 tab owns
/// with the rest of its setup. It reports each change to the layout,
/// however it was made.
pub struct TreeLayout {
    /// What the rows hold now.
    layout: Layout,
    /// The text every TOML view of the project shows.
    text: Entity<Buffer>,
    /// Why the text is not applied, while it isn't a layout.
    error: Option<SharedString>,
    /// The TOML views whose 🔬 pages are in a pane, by entity.
    open_views: HashSet<EntityId>,
    levels: Entity<Levels>,
    data_sources: Entity<DataSources>,
    ai_classifiers: Entity<Prompts>,
    human_classifiers: Entity<HumanClassifiers>,
    analyses: Entity<Analyses>,
    _subscriptions: [Subscription; 6],
}

/// What a [`TreeLayout`] reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreeLayoutEvent {
    /// The layout changed: the project's name, the rows, a row's name or
    /// kind, or the boxes.
    Changed,
}

impl EventEmitter<TreeLayoutEvent> for TreeLayout {}

impl TreeLayout {
    /// The layout `levels` and the rest hold, kept in `text`, a project's
    /// text as it was kept (see [`Self::restore`]), or else a new text
    /// holding it.
    pub fn new(
        levels: Entity<Levels>,
        data_sources: Entity<DataSources>,
        ai_classifiers: Entity<Prompts>,
        human_classifiers: Entity<HumanClassifiers>,
        analyses: Entity<Analyses>,
        text: Option<Entity<Buffer>>,
        cx: &mut Context<Self>,
    ) -> Self {
        let layout = read(
            levels.read(cx),
            data_sources.read(cx),
            ai_classifiers.read(cx),
            human_classifiers.read(cx),
            analyses.read(cx),
        );
        let text = text.unwrap_or_else(|| cx.new(|cx| Buffer::new(&layout.to_toml(), None, cx)));
        let subscriptions = [
            cx.observe(&levels, |this, _, cx| this.refresh(cx)),
            cx.observe(&data_sources, |this, _, cx| this.refresh(cx)),
            cx.observe(&ai_classifiers, |this, _, cx| this.refresh(cx)),
            cx.observe(&human_classifiers, |this, _, cx| this.refresh(cx)),
            cx.observe(&analyses, |this, _, cx| this.refresh(cx)),
            // A view's edit, or the file's text read back, not the layout
            // written here.
            cx.subscribe(&text, |this, _, event: &BufferEvent, cx| {
                if let BufferEvent::Edited { origin, .. } = event
                    && *origin != Some(cx.entity_id())
                {
                    this.take_text(cx)
                }
            }),
        ];
        Self {
            layout,
            text,
            error: None,
            open_views: HashSet::new(),
            levels,
            data_sources,
            ai_classifiers,
            human_classifiers,
            analyses,
            _subscriptions: subscriptions,
        }
    }

    /// What the rows hold now.
    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    /// The text the TOML views show.
    pub fn text(&self) -> &Entity<Buffer> {
        &self.text
    }

    /// Why the text is not applied, while it isn't a layout.
    pub fn error(&self) -> Option<&SharedString> {
        self.error.as_ref()
    }

    /// Whether there is something to run: the layout can run, and the
    /// text is that layout, not TOML that doesn't apply.
    pub fn can_run(&self) -> bool {
        self.error.is_none() && self.layout.can_run()
    }

    /// Makes `layout` the project's, as an edit to the TOML that leaves it
    /// does: the rows and their branches, the data sources, the prompts, the
    /// analyses and what the Filters keep, of what the project has (see
    /// [`Self::resolve`]). Writes the text anew, as a project file opens.
    pub fn set_layout(&mut self, layout: Layout, cx: &mut Context<Self>) {
        let layout = self.resolve(layout, cx);
        if layout != self.layout {
            // Set first: the rows' changes are then no change.
            self.layout = layout;
            self.apply(cx);
            cx.emit(TreeLayoutEvent::Changed);
        }
        self.write_text(cx);
        cx.notify();
    }

    /// Makes `layout` the project's as [`Self::set_layout`] does, but
    /// leaves the text as it is, as a project opens on its text as it was
    /// kept, typed and all: `layout` is the text's, or while the text isn't
    /// a layout, the last the rows held, and the text says why not.
    pub fn restore(&mut self, layout: Layout, cx: &mut Context<Self>) {
        let layout = self.resolve(layout, cx);
        if layout != self.layout {
            self.layout = layout;
            self.apply(cx);
            cx.emit(TreeLayoutEvent::Changed);
        }
        let text = self.text.read(cx).text().to_string();
        self.error = Layout::parse(&text).err().map(Into::into);
        cx.notify();
    }

    /// The project's name, if it has one.
    pub fn name(&self) -> Option<&str> {
        self.layout.name.as_deref()
    }

    /// Names the project `name`, as an edit to the TOML's `name` does:
    /// writes the text anew and reports the change.
    pub fn set_name(&mut self, name: String, cx: &mut Context<Self>) {
        if self.layout.name.as_ref() == Some(&name) {
            return;
        }
        self.layout.name = Some(name);
        self.write_text(cx);
        cx.emit(TreeLayoutEvent::Changed);
        cx.notify();
    }

    /// Takes in a change to the rows, the data sources, the prompts or the
    /// analyses: if the layout changed, writes the text anew and reports
    /// it.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        let mut layout = read(
            self.levels.read(cx),
            self.data_sources.read(cx),
            self.ai_classifiers.read(cx),
            self.human_classifiers.read(cx),
            self.analyses.read(cx),
        );
        layout.name = self.layout.name.clone();
        if layout != self.layout {
            self.layout = layout;
            self.write_text(cx);
            cx.emit(TreeLayoutEvent::Changed);
            cx.notify();
        }
    }

    /// Writes the layout into the text, which applies.
    fn write_text(&mut self, cx: &mut Context<Self>) {
        let toml = Rope::from_str(&self.layout.to_toml());
        // Made here, so that it isn't taken in again.
        let origin = cx.entity_id();
        self.text
            .update(cx, |text, cx| text.update_from_editor(&toml, origin, cx));
        self.error = None;
    }

    /// Takes in a view's edit to the text: applies the layout in it, if it
    /// is one, and otherwise says why not.
    fn take_text(&mut self, cx: &mut Context<Self>) {
        let text = self.text.read(cx).text().to_string();
        self.error = match Layout::parse(&text) {
            Ok(layout) => {
                let layout = self.resolve(layout, cx);
                if layout != self.layout {
                    // Set first: the rows' changes are then no change.
                    self.layout = layout;
                    self.apply(cx);
                    cx.emit(TreeLayoutEvent::Changed);
                }
                None
            }
            Err(error) => Some(error.into()),
        };
        cx.notify();
    }

    /// `layout` as the rows can hold it: each row's boxes those of the
    /// project's data sources or prompts that it lists, in their pages'
    /// order, then the routes and ids it lists that the project doesn't
    /// know, the analysis it names and the answers it keeps of the AI
    /// Classifiers the rows have.
    fn resolve(&self, layout: Layout, cx: &App) -> Layout {
        let (sources, classifiers) = (self.data_sources.read(cx), self.ai_classifiers.read(cx));
        let resolved = Layout {
            name: layout.name.clone(),
            tree: layout.tree.map(&mut |row: &LayoutRow| {
                let listed: HashSet<&String> = row
                    .data_sources
                    .iter()
                    .chain(&row.prompts)
                    .flatten()
                    .collect();
                let known = |key: &str| match row.kind {
                    Some(LevelKind::DataSources) => {
                        sources.sources().iter().any(|source| source.route == key)
                    }
                    _ => classifiers.prompt(key).is_some(),
                };
                let mut missing: Vec<String> = listed
                    .iter()
                    .filter(|key| !known(key))
                    .map(|key| key.to_string())
                    .collect();
                missing.sort();
                let mut resolved = layout_row(
                    row.id,
                    row.name.clone(),
                    row.kind,
                    sources,
                    classifiers,
                    |_, key| listed.iter().any(|listed| listed.as_str() == key),
                    missing,
                    row.analysis,
                );
                resolved.keep = row.keep.clone();
                if row.kind == Some(LevelKind::DataSources) {
                    // The date ranges it gives, in its sources' order.
                    let dates: Vec<SourceDates> = resolved
                        .data_sources
                        .iter()
                        .flatten()
                        .filter_map(|route| {
                            let given = row.date_ranges.iter().flatten();
                            given
                                .into_iter()
                                .find(|dates| dates.route == *route)
                                .cloned()
                        })
                        .collect();
                    resolved.date_ranges = (!dates.is_empty()).then_some(dates);
                }
                if row.kind == Some(LevelKind::AiClassifiers) {
                    resolved.model = row.model.clone();
                }
                if row.kind == Some(LevelKind::HumanClassifiers) {
                    resolved.human = row.human.clone();
                }
                if row.runs_deduplicate() {
                    resolved.match_by = match_by_field(row.match_by.unwrap_or_default());
                }
                if row.runs_compare() {
                    (resolved.compare_with, resolved.imported_projects) =
                        compare_fields(&compare_settings_of(row));
                }
                resolved
            }),
        };
        with_kept(resolved, classifiers, |row, classifier| {
            let mut keep = Keep::default();
            let listed = row.keep.iter().flatten().filter(|kept| {
                kept.row == classifier.row && kept.prompt == classifier.prompt.as_ref()
            });
            for kept in listed.map(keep_of) {
                keep.answers.extend(kept.answers);
                if kept.text != TextKeep::Every {
                    keep.text = kept.text;
                    keep.texts.extend(kept.texts);
                }
                keep.range = kept.range.or(keep.range);
            }
            keep
        })
    }

    /// Gives the rows, their branches, the data sources, the prompts and the
    /// analyses the layout, and the Filters what it keeps of the AI
    /// Classifiers it has.
    fn apply(&self, cx: &mut App) {
        let tree = self
            .layout
            .tree
            .map(&mut |row: &LayoutRow| (row.id, SharedString::from(row.name.clone()), row.kind));
        let classifiers: Vec<ClassifierId> =
            filter_classifiers(&self.layout, self.ai_classifiers.read(cx))
                .into_iter()
                .map(|(classifier, _)| classifier)
                .collect();
        self.levels
            .update(cx, |levels, cx| levels.set_tree(&tree, cx));
        for row in self.layout.rows() {
            let keys = || {
                row.data_sources
                    .iter()
                    .chain(&row.prompts)
                    .flatten()
                    .map(|key| SharedString::from(key.clone()))
                    .collect::<HashSet<_>>()
            };
            match row.kind {
                Some(LevelKind::DataSources) => self.data_sources.update(cx, |sources, cx| {
                    sources.set_enabled(row.id, keys(), cx);
                    let ranges = row
                        .date_ranges
                        .iter()
                        .flatten()
                        .filter_map(|dates| Some((dates.route.clone().into(), dates.range().ok()?)))
                        .collect();
                    sources.set_date_ranges(row.id, ranges, cx);
                }),
                Some(LevelKind::AiClassifiers) => self.ai_classifiers.update(cx, |prompts, cx| {
                    prompts.set_included(row.id, keys(), cx);
                    prompts.set_model(row.id, row.model.clone().map(Into::into), cx);
                }),
                Some(LevelKind::HumanClassifiers) => self
                    .human_classifiers
                    .update(cx, |humans, cx| humans.set(row.id, row.human.clone(), cx)),
                Some(LevelKind::AiAnalysis) => self.analyses.update(cx, |analyses, cx| {
                    analyses.set(row.id, row.analysis, cx);
                    if row.runs_deduplicate() {
                        analyses.set_match_by(row.id, row.match_by.unwrap_or_default(), cx);
                    }
                    if row.runs_compare() {
                        analyses.set_compare_settings(row.id, compare_settings_of(row), cx);
                    }
                    if row.runs_ai_filter() {
                        let kept = row
                            .keep
                            .iter()
                            .flatten()
                            .map(|kept| {
                                let classifier = ClassifierId {
                                    row: kept.row,
                                    prompt: kept.prompt.clone().into(),
                                };
                                (classifier, keep_of(kept))
                            })
                            .collect();
                        analyses.set_kept(row.id, &classifiers, kept, cx);
                    }
                }),
                None => {}
            }
        }
    }

    /// Takes in whether the TOML view `view` is on a 🔬 page in a pane.
    /// Once none is, the text is written anew from the layout.
    pub(crate) fn set_view_open(&mut self, view: EntityId, open: bool, cx: &mut Context<Self>) {
        let changed = if open {
            self.open_views.insert(view)
        } else {
            self.open_views.remove(&view)
        };
        if changed
            && self.open_views.is_empty()
            && *self.text.read(cx).text() != self.layout.to_toml()
        {
            self.write_text(cx);
            cx.notify();
        }
    }

    /// Forgets the TOML view `view`, gone with its window, leaving the text
    /// as it is: the project's text as typed, which the journal keeps.
    pub(crate) fn forget_view(&mut self, view: EntityId) {
        self.open_views.remove(&view);
    }
}

/// What `levels` hold, in their branches, with the data sources each data
/// sources row has on, the prompts each AI Classifier row includes, the
/// analysis each Analysis or transformation row runs and the answers its Filter keeps.
pub(crate) fn read(
    levels: &Levels,
    sources: &DataSources,
    classifiers: &Prompts,
    humans: &HumanClassifiers,
    analyses: &Analyses,
) -> Layout {
    let layout = Layout {
        name: None,
        tree: levels.tree().map(&mut |level| {
            let row = level.id;
            let missing = match level.kind {
                Some(LevelKind::DataSources) => sources.missing_routes(row),
                _ => classifiers.missing_ids(row),
            };
            let mut layout_row = layout_row(
                row,
                level.name.to_string(),
                level.kind,
                sources,
                classifiers,
                |kind, key| match kind {
                    LevelKind::DataSources => sources.is_enabled(row, key),
                    _ => classifiers.is_included(row, key),
                },
                missing.into_iter().map(String::from).collect(),
                analyses.analysis(row),
            );
            match level.kind {
                Some(LevelKind::AiClassifiers) => {
                    layout_row.model = classifiers.model(row).map(ToString::to_string)
                }
                Some(LevelKind::HumanClassifiers) => layout_row.human = humans.human(row).cloned(),
                _ => {}
            }
            if layout_row.runs_deduplicate() {
                layout_row.match_by = match_by_field(analyses.match_by(row));
            }
            if layout_row.runs_compare() {
                let settings = analyses.compare_settings(row).cloned().unwrap_or_default();
                (layout_row.compare_with, layout_row.imported_projects) = compare_fields(&settings);
            }
            layout_row
        }),
    };
    with_kept(layout, classifiers, |row, classifier| {
        analyses
            .keep(row.id, classifier)
            .cloned()
            .unwrap_or_default()
    })
}

/// The AI Classifiers of `layout` a Filter has something to set for,
/// those of its AI Classifier rows from the top, each with what it offers,
/// or none for a prompt the library doesn't have, whose settings are kept
/// as they are.
fn filter_classifiers(
    layout: &Layout,
    prompts: &Prompts,
) -> Vec<(ClassifierId, Option<KeepOptions>)> {
    layout
        .rows()
        .into_iter()
        .filter(|row| row.kind == Some(LevelKind::AiClassifiers))
        .flat_map(|row| row.prompts.iter().flatten().map(move |id| (row.id, id)))
        .filter_map(|(row, id)| {
            let options = prompts
                .prompt(id)
                .map(|prompt| KeepOptions::of(prompt.answer_type.as_deref()));
            let prompt = id.clone().into();
            (options != Some(KeepOptions::Every)).then_some((ClassifierId { row, prompt }, options))
        })
        .collect()
}

/// What a row running Compare with `settings` holds: the ids of the
/// projects picked, in their order (see [`CompareSettings::selected_ids`]),
/// and the projects imported, each none while empty.
fn compare_fields(
    settings: &CompareSettings,
) -> (Option<Vec<String>>, Option<Vec<ImportedProject>>) {
    let ids = settings.selected_ids();
    let imported = &settings.imported;
    (
        (!ids.is_empty()).then_some(ids),
        (!imported.is_empty()).then(|| imported.clone()),
    )
}

/// What a row running Deduplicate that finds duplicates `by` holds in
/// `match_by`: none for the default.
fn match_by_field(by: MatchBy) -> Option<MatchBy> {
    (by != MatchBy::default()).then_some(by)
}

/// What the `compare_with` and `imported_projects` of `row` set.
fn compare_settings_of(row: &LayoutRow) -> CompareSettings {
    CompareSettings {
        selected: row
            .compare_with
            .iter()
            .flatten()
            .map(|id| SharedString::from(current_id(id).to_string()))
            .collect(),
        imported: row.imported_projects.clone().unwrap_or_default(),
    }
}

/// What a `keep` entry says to keep: its answers, its text way and its
/// range, a missing end of which is open.
pub(super) fn keep_of(kept: &Kept) -> Keep {
    let range = (kept.from.is_some() || kept.to.is_some())
        .then(|| (kept.from.unwrap_or(i64::MIN), kept.to.unwrap_or(i64::MAX)));
    let way = [
        (TextKeep::Includes, &kept.includes),
        (TextKeep::Regex, &kept.regex),
        (TextKeep::Judge, &kept.judge),
    ]
    .into_iter()
    .find_map(|(way, text)| Some((way, SharedString::from(text.clone()?))));
    Keep {
        answers: kept.answers.iter().cloned().map(Into::into).collect(),
        text: way.as_ref().map(|(way, _)| *way).unwrap_or_default(),
        texts: way
            .into_iter()
            .filter(|(_, text)| !text.is_empty())
            .collect(),
        range,
    }
}

/// `layout` with each row running the Filter keeping of the AI
/// Classifiers of `layout` (see [`filter_classifiers`]) what `keep` says,
/// in their order: the answers picked of those that offer some, the text
/// way of those whose answers are any text, and the numbers of a range,
/// while narrower than it; and for a prompt the library doesn't have, what
/// is set, as it is. It has no `keep` while it keeps every answer.
fn with_kept(
    layout: Layout,
    prompts: &Prompts,
    keep: impl Fn(&LayoutRow, &ClassifierId) -> Keep,
) -> Layout {
    let classifiers = filter_classifiers(&layout, prompts);
    Layout {
        name: layout.name.clone(),
        tree: layout.tree.map(&mut |row: &LayoutRow| {
            let keep: Vec<Kept> = classifiers
                .iter()
                .filter(|_| row.runs_ai_filter())
                .filter_map(|(classifier, options)| {
                    let keep = keep(row, classifier);
                    let mut kept = Kept {
                        row: classifier.row,
                        prompt: classifier.prompt.to_string(),
                        ..Kept::default()
                    };
                    let Some(options) = options else {
                        return kept_as_is(kept, &keep);
                    };
                    match options {
                        KeepOptions::Answers(answers) => {
                            kept.answers = answers
                                .iter()
                                .filter(|answer| keep.answers.contains(*answer))
                                .map(ToString::to_string)
                                .collect();
                            (!kept.answers.is_empty()).then_some(kept)
                        }
                        KeepOptions::AnyText => {
                            let text = Some(keep.text(keep.text).to_string());
                            match keep.text {
                                TextKeep::Every => return None,
                                TextKeep::Includes => kept.includes = text,
                                TextKeep::Regex => kept.regex = text,
                                TextKeep::Judge => kept.judge = text,
                            }
                            Some(kept)
                        }
                        &KeepOptions::Range { low, high } => {
                            let (from, to) = KeepOptions::kept_range(low, high, keep.range);
                            (kept.from, kept.to) = (Some(from), Some(to));
                            ((from, to) != (low, high)).then_some(kept)
                        }
                        _ => None,
                    }
                })
                .collect();
            LayoutRow {
                keep: (!keep.is_empty()).then_some(keep),
                ..row.clone()
            }
        }),
    }
}

/// What `keep` holds, all of it, in `kept`: the answers picked, in order,
/// the text way picked and the numbers of a range; none while it keeps
/// every answer.
fn kept_as_is(mut kept: Kept, keep: &Keep) -> Option<Kept> {
    let mut answers: Vec<String> = keep.answers.iter().map(ToString::to_string).collect();
    answers.sort();
    kept.answers = answers;
    let text = Some(keep.text(keep.text).to_string());
    match keep.text {
        TextKeep::Every => {}
        TextKeep::Includes => kept.includes = text,
        TextKeep::Regex => kept.regex = text,
        TextKeep::Judge => kept.judge = text,
    }
    (kept.from, kept.to) = keep
        .range
        .map_or((None, None), |(from, to)| (Some(from), Some(to)));
    let keeps_all = kept.answers.is_empty() && keep.text == TextKeep::Every && keep.range.is_none();
    (!keeps_all).then_some(kept)
}

/// The layout a fresh 🔬 tab on `levels` has: its rows with nothing chosen
/// on them.
pub(crate) fn fresh(levels: &Levels) -> Layout {
    Layout {
        name: None,
        tree: levels.tree().map(&mut |level| LayoutRow {
            id: level.id,
            name: level.name.to_string(),
            kind: level.kind,
            data_sources: (level.kind == Some(LevelKind::DataSources)).then(Vec::new),
            date_ranges: None,
            prompts: (level.kind == Some(LevelKind::AiClassifiers)).then(Vec::new),
            model: None,
            analysis: None,
            match_by: None,
            compare_with: None,
            keep: None,
            imported_projects: None,
            human: None,
        }),
    }
}

/// A row of a layout: its boxes those of its kind's data sources or
/// prompts that are `chosen`, in their pages' order, then the `missing`
/// routes or ids the project doesn't know, or on an Analysis or transformation row,
/// `analysis`.
#[allow(clippy::too_many_arguments)]
fn layout_row(
    id: usize,
    name: String,
    kind: Option<LevelKind>,
    sources: &DataSources,
    classifiers: &Prompts,
    chosen: impl Fn(LevelKind, &str) -> bool,
    missing: Vec<String>,
    analysis: Option<Analysis>,
) -> LayoutRow {
    let mut row = LayoutRow {
        id,
        name,
        kind,
        data_sources: None,
        date_ranges: None,
        prompts: None,
        model: None,
        analysis: None,
        match_by: None,
        compare_with: None,
        keep: None,
        imported_projects: None,
        human: None,
    };
    match kind {
        Some(LevelKind::DataSources) => {
            let routes: Vec<String> = sources
                .sources()
                .iter()
                .filter(|source| chosen(LevelKind::DataSources, &source.route))
                .map(|source| source.route.to_string())
                .chain(missing)
                .collect();
            let dates: Vec<SourceDates> = routes
                .iter()
                .filter_map(|route| {
                    Some(SourceDates::of(
                        route,
                        sources.set_date_range_of(id, route)?,
                    ))
                })
                .collect();
            row.date_ranges = (!dates.is_empty()).then_some(dates);
            row.data_sources = Some(routes);
        }
        Some(LevelKind::AiClassifiers) => {
            row.prompts = Some(
                classifiers
                    .in_page_order()
                    .filter(|prompt| chosen(LevelKind::AiClassifiers, &prompt.id))
                    .map(|prompt| prompt.id.to_string())
                    .chain(missing)
                    .collect(),
            )
        }
        Some(LevelKind::AiAnalysis) => row.analysis = analysis,
        Some(LevelKind::HumanClassifiers) | None => {}
    }
    row
}
