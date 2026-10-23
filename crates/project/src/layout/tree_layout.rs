//! The layout and the JSON views' text, kept by the 🔬 tab, and reading the text back into a layout.

use super::*;
use crate::analyses::{ClassifierId, Keep, KeepOptions, TextKeep};

/// The project's layout and the JSON views' text, which the 🔬 tab owns
/// with the rest of its setup. It reports each change to the layout,
/// however it was made.
pub struct TreeLayout {
    /// What the rows hold now.
    layout: Layout,
    /// The text every JSON view of the project shows.
    text: Entity<Buffer>,
    /// Why the text is not applied, while it isn't a layout.
    error: Option<SharedString>,
    /// The JSON views whose 🔬 pages are in a pane, by entity.
    open_views: HashSet<EntityId>,
    levels: Entity<Levels>,
    data_sources: Entity<DataSources>,
    ai_classifiers: Entity<Prompts>,
    analyses: Entity<Analyses>,
    _subscriptions: [Subscription; 5],
}

/// What a [`TreeLayout`] reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreeLayoutEvent {
    /// The layout changed: the rows, a row's name or kind, or the boxes.
    Changed,
}

impl EventEmitter<TreeLayoutEvent> for TreeLayout {}

impl TreeLayout {
    pub fn new(
        levels: Entity<Levels>,
        data_sources: Entity<DataSources>,
        ai_classifiers: Entity<Prompts>,
        analyses: Entity<Analyses>,
        cx: &mut Context<Self>,
    ) -> Self {
        let layout = read(
            levels.read(cx),
            data_sources.read(cx),
            ai_classifiers.read(cx),
            analyses.read(cx),
        );
        let text = cx.new(|cx| Buffer::new(&layout.to_json(), None, cx));
        let subscriptions = [
            cx.observe(&levels, |this, _, cx| this.refresh(cx)),
            cx.observe(&data_sources, |this, _, cx| this.refresh(cx)),
            cx.observe(&ai_classifiers, |this, _, cx| this.refresh(cx)),
            cx.observe(&analyses, |this, _, cx| this.refresh(cx)),
            // A view's edit, not the text written here.
            cx.subscribe(&text, |this, _, event: &BufferEvent, cx| {
                if let BufferEvent::Edited {
                    origin: Some(_), ..
                } = event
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
            analyses,
            _subscriptions: subscriptions,
        }
    }

    /// What the rows hold now.
    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    /// The text the JSON views show.
    pub fn text(&self) -> &Entity<Buffer> {
        &self.text
    }

    /// Why the text is not applied, while it isn't a layout.
    pub fn error(&self) -> Option<&SharedString> {
        self.error.as_ref()
    }

    /// Whether there is something to run: the layout can run, and the
    /// text is that layout, not JSON that doesn't apply.
    pub fn can_run(&self) -> bool {
        self.error.is_none() && self.layout.can_run()
    }

    /// Makes `layout` the project's, as an edit to the JSON that leaves it
    /// does: the rows and their groups, the data sources, the prompts, the
    /// analyses and what the AI filters keep, of what the project has (see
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

    /// Takes in a change to the rows, the data sources, the prompts or the
    /// analyses: if the layout changed, writes the text anew and reports
    /// it.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        let layout = read(
            self.levels.read(cx),
            self.data_sources.read(cx),
            self.ai_classifiers.read(cx),
            self.analyses.read(cx),
        );
        if layout != self.layout {
            self.layout = layout;
            self.write_text(cx);
            cx.emit(TreeLayoutEvent::Changed);
            cx.notify();
        }
    }

    /// Writes the layout into the text, which applies.
    fn write_text(&mut self, cx: &mut Context<Self>) {
        let json = self.layout.to_json();
        self.text.update(cx, |text, cx| text.set_text(&json, cx));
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
    /// order, the analysis it names and the answers it keeps of the AI
    /// Classifiers the rows have.
    fn resolve(&self, layout: Layout, cx: &App) -> Layout {
        let (sources, classifiers) = (self.data_sources.read(cx), self.ai_classifiers.read(cx));
        let resolved = Layout {
            tree: layout.tree.map(&mut |row: &LayoutRow| {
                let listed: HashSet<&String> = row
                    .data_sources
                    .iter()
                    .chain(&row.prompts)
                    .flatten()
                    .collect();
                let mut resolved = layout_row(
                    row.id,
                    row.name.clone(),
                    row.kind,
                    sources,
                    classifiers,
                    |_, key| listed.iter().any(|listed| listed.as_str() == key),
                    row.analysis.flatten(),
                );
                resolved.keep = row.keep.clone();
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

    /// Gives the rows, their groups, the data sources, the prompts and the
    /// analyses the layout, and the AI filters what it keeps of the AI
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
                Some(LevelKind::DataSources) => self
                    .data_sources
                    .update(cx, |sources, cx| sources.set_enabled(row.id, keys(), cx)),
                Some(LevelKind::AiClassifiers) => self
                    .ai_classifiers
                    .update(cx, |prompts, cx| prompts.set_included(row.id, keys(), cx)),
                Some(LevelKind::AiAnalysis) => self.analyses.update(cx, |analyses, cx| {
                    analyses.set(row.id, row.analysis.flatten(), cx);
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

    /// Takes in whether the JSON view `view` is on a 🔬 page in a pane.
    /// Once none is, the text is written anew from the layout.
    pub(crate) fn set_view_open(&mut self, view: EntityId, open: bool, cx: &mut Context<Self>) {
        let changed = if open {
            self.open_views.insert(view)
        } else {
            self.open_views.remove(&view)
        };
        if changed
            && self.open_views.is_empty()
            && *self.text.read(cx).text() != self.layout.to_json()
        {
            self.write_text(cx);
            cx.notify();
        }
    }
}

/// What `levels` hold, in their groups, with the data sources each data
/// sources row has on, the prompts each AI Classifier row includes, the
/// analysis each AI analysis row runs and the answers its AI filter keeps.
pub(crate) fn read(
    levels: &Levels,
    sources: &DataSources,
    classifiers: &Prompts,
    analyses: &Analyses,
) -> Layout {
    let layout = Layout {
        tree: levels.tree().map(&mut |level| {
            let row = level.id;
            layout_row(
                row,
                level.name.to_string(),
                level.kind,
                sources,
                classifiers,
                |kind, key| match kind {
                    LevelKind::DataSources => sources.is_enabled(row, key),
                    _ => classifiers.is_included(row, key),
                },
                analyses.analysis(row),
            )
        }),
    };
    with_kept(layout, classifiers, |row, classifier| {
        analyses
            .keep(row.id, classifier)
            .cloned()
            .unwrap_or_default()
    })
}

/// The AI Classifiers of `layout` an AI filter has something to set for,
/// those of its AI Classifier rows from the top, each with what it offers.
fn filter_classifiers(layout: &Layout, prompts: &Prompts) -> Vec<(ClassifierId, KeepOptions)> {
    layout
        .rows()
        .into_iter()
        .filter(|row| row.kind == Some(LevelKind::AiClassifiers))
        .flat_map(|row| row.prompts.iter().flatten().map(move |id| (row.id, id)))
        .filter_map(|(row, id)| {
            let options = KeepOptions::of(prompts.prompt(id)?.answer_type.as_deref());
            let prompt = id.clone().into();
            (options != KeepOptions::Every).then_some((ClassifierId { row, prompt }, options))
        })
        .collect()
}

/// What a `"keep"` entry says to keep: its answers, its text way and its
/// range, a missing end of which is open.
fn keep_of(kept: &Kept) -> Keep {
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

/// `layout` with each row running the AI filter keeping of the AI
/// Classifiers of `layout` (see [`filter_classifiers`]) what `keep` says,
/// in their order: the answers picked of those that offer some, the text
/// way of those whose answers are any text, and the numbers of a range,
/// while narrower than it. It has no `"keep"` while it keeps every answer.
fn with_kept(
    layout: Layout,
    prompts: &Prompts,
    keep: impl Fn(&LayoutRow, &ClassifierId) -> Keep,
) -> Layout {
    let classifiers = filter_classifiers(&layout, prompts);
    Layout {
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

/// A row of a layout: its boxes those of its kind's data sources or
/// prompts that are `chosen`, in their pages' order, or on an AI analysis
/// row, `analysis`.
fn layout_row(
    id: usize,
    name: String,
    kind: Option<LevelKind>,
    sources: &DataSources,
    classifiers: &Prompts,
    chosen: impl Fn(LevelKind, &str) -> bool,
    analysis: Option<Analysis>,
) -> LayoutRow {
    let mut row = LayoutRow {
        id,
        name,
        kind,
        data_sources: None,
        prompts: None,
        analysis: None,
        keep: None,
    };
    match kind {
        Some(LevelKind::DataSources) => {
            row.data_sources = Some(
                sources
                    .sources()
                    .iter()
                    .filter(|source| chosen(LevelKind::DataSources, &source.route))
                    .map(|source| source.route.to_string())
                    .collect(),
            )
        }
        Some(LevelKind::AiClassifiers) => {
            row.prompts = Some(
                classifiers
                    .in_page_order()
                    .filter(|prompt| chosen(LevelKind::AiClassifiers, &prompt.id))
                    .map(|prompt| prompt.id.to_string())
                    .collect(),
            )
        }
        Some(LevelKind::AiAnalysis) => row.analysis = Some(analysis),
        None => {}
    }
    row
}
