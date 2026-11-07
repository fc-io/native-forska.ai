//! Where a project is kept ([`ProjectState`]): its text, an editor buffer
//! journaled as it changes and written to its file, while it is a layout,
//! the file named for the project's name and following it; its layout, its
//! revision and whether it is playing, beside the text in the journal; your
//! decisions on its human classification rows' records, by the text's id,
//! in the local database ([`db::human_decisions`]); and how a project opens
//! on them again ([`read_project`], [`TreeItem::for_project`]).

use std::{
    io,
    path::{Path, PathBuf},
    rc::Rc,
};

use db::{Db, HumanDecision};
use editor::{AUTOSAVE_DELAY, Buffer, BufferEvent, Document, WriteGuard};
use gpui_kit::*;
use serde::{Deserialize, Serialize};
pub use workspace::UNSAVED_LABEL;
use workspace::{Severity, TabIndicator, normalize_path};

use super::{
    folder::{is_named, new_project_path},
    name_dialog::open_name_dialog,
    new_project_layout, untitled_project_name,
};
use crate::{
    analyses::compare::Answer,
    app_folders::projects_directory,
    human_classifiers::{HumanClassifiers, HumanDecisionEvent},
    layout::{Layout, LayoutRow, TreeLayout, TreeLayoutEvent},
    level::Levels,
    setup::{Revision, Run},
    tree::TreeItem,
};

/// What the ids of the projects' texts in the journal start with.
const DOCUMENT_PREFIX: &str = "project:";
/// What the keys of the projects' layouts and revisions start with, before
/// their texts' ids.
const STATE_PREFIX: &str = "state:";

/// Which project: the launch window's, kept in the journal alone until
/// Save or Save As gives it a file, or the one in the file at a path.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ProjectKey {
    Untitled,
    File(PathBuf),
}

impl ProjectKey {
    /// The project in the file at `path`, as the app resolves paths.
    pub fn file(path: &Path) -> Self {
        Self::File(normalize_path(path))
    }

    /// The project's file, unless it is the untitled project.
    pub fn path(&self) -> Option<&Path> {
        match self {
            Self::Untitled => None,
            Self::File(path) => Some(path),
        }
    }

    /// The id the journal keeps the project's text under, named for its
    /// file.
    pub fn document_id(&self) -> SharedString {
        match self {
            Self::Untitled => format!("{DOCUMENT_PREFIX}untitled").into(),
            Self::File(path) => format!("{DOCUMENT_PREFIX}{}", path.display()).into(),
        }
    }

    /// The key the journal keeps the project's layout and revision under.
    fn state_key(&self) -> String {
        format!("{STATE_PREFIX}{}", self.document_id())
    }
}

/// Whether the journal's document `id` is a project's text, which its 🔬
/// tab shows, rather than an editor.
pub fn is_project_document(id: &str) -> bool {
    id.starts_with(DOCUMENT_PREFIX)
}

/// A project's layout, revision and run as the journal keeps them, beside
/// its text.
#[derive(Serialize, Deserialize)]
struct SavedState {
    /// The layout the rows hold, as TOML: the text's, or while the text
    /// isn't a layout, the last it was.
    layout: String,
    /// The revision, once the tree has run.
    revision: Option<SavedRevision>,
    /// Whether the tree was playing; not kept before it was.
    #[serde(default)]
    playing: bool,
}

#[derive(Serialize, Deserialize)]
struct SavedRevision {
    number: usize,
    hash: String,
    /// The layout it is of, as TOML.
    layout: String,
}

/// A project read to open, on its latest state (see [`read_project`]).
pub struct ProjectSource {
    key: ProjectKey,
    document: Document,
    saved: Option<SavedState>,
    /// Your decisions on its human classification rows' records.
    decisions: Vec<HumanDecision>,
}

impl ProjectSource {
    pub fn key(&self) -> &ProjectKey {
        &self.key
    }
}

/// Reads the project `key` from the journal `db` and its file, off the main
/// thread if need be, to open on its latest state: the journal's where it
/// holds changes the file doesn't, else the file's. Fails, saying why, when
/// there is nothing to open: the file can't be read, or its text isn't a
/// layout, and the journal holds nothing of the project.
pub fn read_project(key: ProjectKey, db: Option<Db>) -> Result<ProjectSource, String> {
    let saved = db
        .as_ref()
        .and_then(|db| db.session(&key.state_key()))
        .and_then(|json| serde_json::from_str(&json).ok());
    let decisions = db
        .as_ref()
        .map(|db| db.human_decisions(&key.document_id()))
        .unwrap_or_default();
    let path = key.path().map(Path::to_path_buf);
    let document =
        Document::read(Some(key.document_id()), path, db).map_err(|err| err.to_string())?;
    let source = ProjectSource {
        key,
        document,
        saved,
        decisions,
    };
    // The untitled project always opens, anew if need be.
    if source.key != ProjectKey::Untitled {
        let file_text = source.document.file_text();
        let text = source.document.text();
        opening_layout(&text, source.saved.as_ref(), file_text.as_deref(), false)?;
    }
    Ok(source)
}

/// Forgets what the journal `db` keeps of the project `key`, as a new
/// project is made in its file's place.
pub fn forget_project(key: &ProjectKey, db: &Db) {
    db.delete_document(&key.document_id());
    db.delete_session(&key.state_key());
    db.forget_human_decisions(&key.document_id(), None);
}

/// Keeps what the journal `db` holds of the project in the file at `from`
/// under the file at `to`, where it has moved: its text, with the edits not
/// yet written, its layout, its revision and your decisions.
pub fn move_project(from: &Path, to: &Path, db: &Db) {
    let (from, to) = (ProjectKey::File(from.into()), ProjectKey::File(to.into()));
    db.rename_document(&from.document_id(), &to.document_id());
    db.set_document_path(&to.document_id(), to.path());
    db.move_human_decisions(&from.document_id(), &to.document_id());
    match db.session(&from.state_key()) {
        Some(state) => {
            db.put_session(&to.state_key(), state);
            db.delete_session(&from.state_key());
        }
        None => db.delete_session(&to.state_key()),
    }
}

impl ProjectSource {
    /// Whether it is the untitled project, and the journal holds nothing of
    /// it.
    fn is_new(&self) -> bool {
        self.key == ProjectKey::Untitled && !self.document.is_journaled()
    }
}

/// The layout a project opens with, its text being `text`: the text's, or
/// while the text isn't a layout, the last the rows held, or the file's,
/// or with `new`, a fresh 🔬 tab's. Fails with why the text isn't a layout
/// when there is none of those.
fn opening_layout(
    text: &str,
    saved: Option<&SavedState>,
    file_text: Option<&str>,
    new: bool,
) -> Result<Layout, String> {
    Layout::parse(text).or_else(|err| {
        saved
            .and_then(|saved| Layout::parse(&saved.layout).ok())
            .or_else(|| file_text.and_then(|text| Layout::parse(text).ok()))
            .or_else(|| new.then(new_project_layout))
            .ok_or(err)
    })
}

impl TreeItem {
    /// A 🔬 tab on the project `source` read, on its latest state: its text
    /// as it was kept, typed and all, the layout the rows held and its
    /// revision, and your decisions on the records of its human
    /// classification rows that have a box, those of the others forgotten;
    /// playing, if it was when it closed and Settings' "Continue playing on
    /// open" is on, unless the layout isn't the revision's any more, as when
    /// its file changed meanwhile, which pauses it as any change does. Its
    /// changes are kept from then on (see [`ProjectState`]).
    pub fn for_project(source: ProjectSource, cx: &mut Context<Self>) -> Self {
        let new = source.is_new();
        let ProjectSource {
            key,
            document,
            saved,
            decisions,
        } = source;
        let file_text = document.file_text();
        // Only a layout goes to the file.
        let guard: WriteGuard = Rc::new(|text: &str| Layout::parse(text).is_ok());
        let text = Buffer::open_read(document, Some(guard), cx);
        let typed = text.read(cx).text().to_string();
        let layout = opening_layout(&typed, saved.as_ref(), file_text.as_deref(), true)
            .unwrap_or_else(|_| new_project_layout());
        let rows = layout
            .tree
            .map(&mut |row: &LayoutRow| (row.id, SharedString::from(row.name.clone()), row.kind));
        let mut item = Self::with_levels(Levels::from_tree(&rows), Some(text), cx);
        let (tree_layout, revision) = (item.layout().clone(), item.revision().clone());
        tree_layout.update(cx, |tree_layout, cx| {
            // A new project's text starts as its layout.
            if new && typed.trim().is_empty() {
                tree_layout.set_layout(layout, cx)
            } else {
                tree_layout.restore(layout, cx)
            }
        });
        let (playing, last_run) =
            saved.map_or((false, None), |saved| (saved.playing, saved.revision));
        if let Some(last_run) = last_run
            && let Ok(layout) = Layout::parse(&last_run.layout)
        {
            revision.update(cx, |revision, cx| {
                revision.restore(last_run.number, last_run.hash.into(), layout, cx)
            });
        }
        let humans = item.setup().human_classifiers.clone();
        let decisions = decisions.into_iter().filter_map(|decision| {
            let answer = Answer::of(&decision.answer)?;
            Some((decision.row, decision.article.into(), answer))
        });
        let gone = humans.update(cx, |humans, cx| humans.restore_decisions(decisions, cx));
        if let Some(db) = Db::global(cx) {
            for row in gone {
                db.forget_human_decisions(&key.document_id(), Some(row));
            }
        }
        let run = item.run().clone();
        let unchanged = revision.read(cx).layout_run() == Some(tree_layout.read(cx).layout());
        if playing && unchanged && settings::continue_playing(cx) {
            // After the change the layout just reported as it opened, which
            // would pause it.
            let run = run.downgrade();
            cx.defer(move |cx| {
                run.update(cx, |run, cx| run.resume(cx)).ok();
            });
        }
        let state = cx.new(|cx| ProjectState::new(key, tree_layout, revision, run, humans, cx));
        item.set_project_state(Some(state), cx);
        item
    }

    /// Save and Save As on the untitled project's 🔬 tab: asks for its
    /// name in the name dialog, titled "Save Project", offering the name
    /// its TOML has, or else "Untitled Project", or "Untitled Project 2" and
    /// so on while a project in the app folders' `projects/` has that
    /// name, and gives the project its
    /// first file there, named for it ([`ProjectState::save_named`]). Only
    /// a layout goes to a file: while the text isn't one, an alert says
    /// why, as the TOML view does, and nothing is written. A failed write
    /// says why.
    pub fn save_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(state) = self.project_state().cloned() else {
            return;
        };
        if state.read(cx).path(cx).is_some() {
            return;
        }
        if let Some(error) = state.read(cx).error(cx) {
            alert(UNPARSED_MESSAGE, &error, window, cx);
            return;
        }
        // A name typed in the TOML, or the next untitled one free.
        let name = state
            .read(cx)
            .name(cx)
            .unwrap_or_else(|| untitled_project_name(&projects_directory(cx)));
        let on_save = move |name: String, window: &mut Window, cx: &mut App| {
            let saved = state.update(cx, |state, cx| state.save_named(name, cx));
            let Some((saved, path)) = saved else {
                return;
            };
            window
                .spawn(cx, async move |cx| {
                    let Err(err) = saved.await else {
                        return;
                    };
                    let message = format!("Couldn't save the project to “{}”", file_name(&path));
                    cx.update(|window, cx| alert(&message, &err.to_string(), window, cx))
                        .ok();
                })
                .detach();
        };
        open_name_dialog("Save Project", "Save", &name, on_save, window, cx);
    }
}

/// What the alert says when Save meets a project whose text isn't a layout.
pub const UNPARSED_MESSAGE: &str = "Couldn't save the project";

/// Shows `message` and `detail` in an alert over `window`.
fn alert(message: &str, detail: &str, window: &mut Window, cx: &mut App) {
    let answer = window.prompt(PromptLevel::Critical, message, Some(detail), &["OK"], cx);
    cx.background_executor()
        .spawn(async move { answer.await.ok() })
        .detach();
}

/// The name of the file at `path`.
fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

/// Where a project is kept, as an app window's 🔬 tab shows it: its text,
/// its layout, its revision and whether it is playing go to the journal as
/// they change, your decisions on its human classification rows' records to
/// the local database as you make them, and its text to its file, if it has
/// one, while it is a layout (see the module's docs). The file is named for the project's
/// name, and follows it ([`Self::follow_name`]). The tab shows its dot
/// ([`Self::indicator`]).
pub struct ProjectState {
    key: ProjectKey,
    layout: Entity<TreeLayout>,
    revision: Entity<Revision>,
    run: Entity<Run>,
    /// Whether the tree was playing, as last kept.
    playing: bool,
    /// The project's name, as last reported.
    name: Option<String>,
    /// The move to the file named for a new name, once changes stop.
    follow: Option<Task<()>>,
    _subscriptions: [Subscription; 6],
}

/// What a [`ProjectState`] reports.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProjectStateEvent {
    /// The project is kept in another file: its first, after Save or Save
    /// As, or the one named for its new name. It was `from`.
    Saved { from: ProjectKey },
    /// The project's name changed.
    Named,
}

impl EventEmitter<ProjectStateEvent> for ProjectState {}

impl ProjectState {
    /// Keeps the project `key`, whose layout and text `layout` holds, whose
    /// revision `revision` is, whose run `run` is and whose human
    /// classification rows' boxes, with your decisions, `humans` holds, from
    /// now on.
    pub fn new(
        key: ProjectKey,
        layout: Entity<TreeLayout>,
        revision: Entity<Revision>,
        run: Entity<Run>,
        humans: Entity<HumanClassifiers>,
        cx: &mut Context<Self>,
    ) -> Self {
        let text = layout.read(cx).text().clone();
        // A buffer an editor had open on the file goes on as the project's.
        text.update(cx, |text, cx| text.set_id(key.document_id(), cx));
        let subscriptions = [
            cx.subscribe(&layout, |this, _, _: &TreeLayoutEvent, cx| {
                this.save(cx);
                this.take_name(cx);
            }),
            cx.observe(&revision, |this, _, cx| this.save(cx)),
            cx.observe(&run, |this, run, cx| {
                let playing = run.read(cx).is_running();
                if playing != this.playing {
                    this.playing = playing;
                    this.save(cx);
                }
            }),
            cx.subscribe(&text, |this, _, event: &BufferEvent, cx| {
                if let BufferEvent::FileChanged = event {
                    this.took_file(cx)
                }
            }),
            // The dot follows the file's state.
            cx.observe(&text, |_, _, cx| cx.notify()),
            cx.subscribe(&humans, |this, _, event: &HumanDecisionEvent, cx| {
                this.keep_decision(event, cx)
            }),
        ];
        let name = layout.read(cx).name().map(String::from);
        let playing = run.read(cx).is_running();
        let state = Self {
            key,
            layout,
            revision,
            run,
            playing,
            name,
            follow: None,
            _subscriptions: subscriptions,
        };
        state.save(cx);
        state
    }

    /// Which project it is.
    pub fn key(&self) -> &ProjectKey {
        &self.key
    }

    /// The project's text, which its TOML views show.
    pub fn text<'a>(&self, cx: &'a App) -> &'a Entity<Buffer> {
        self.layout.read(cx).text()
    }

    /// The project's file, unless it has none yet.
    pub fn path(&self, cx: &App) -> Option<PathBuf> {
        self.text(cx).read(cx).path().map(Path::to_path_buf)
    }

    /// Whether the file holds the project's text.
    pub fn is_written(&self, cx: &App) -> bool {
        !self.text(cx).read(cx).has_unwritten_edits()
    }

    /// Keeps the layout, the revision and whether the tree is playing in
    /// the journal, beside the text.
    fn save(&self, cx: &App) {
        let Some(db) = Db::global(cx) else {
            return;
        };
        let revision = self.revision.read(cx);
        let saved = SavedState {
            layout: self.layout.read(cx).layout().to_toml(),
            revision: revision.layout_run().map(|layout| SavedRevision {
                number: revision.number(),
                hash: revision.hash().to_string(),
                layout: layout.to_toml(),
            }),
            playing: self.run.read(cx).is_running(),
        };
        match serde_json::to_string(&saved) {
            Ok(json) => db.put_session(&self.key.state_key(), json),
            Err(err) => eprintln!("forska: couldn't keep the project's state: {err}"),
        }
    }

    /// Keeps a decision of yours in the local database, by the project's
    /// text's id, or forgets a row's, as its box goes.
    fn keep_decision(&self, event: &HumanDecisionEvent, cx: &App) {
        let Some(db) = Db::global(cx) else {
            return;
        };
        let project = self.key.document_id();
        match event {
            HumanDecisionEvent::Decided {
                row,
                article,
                answer,
            } => db.put_human_decision(&project, *row, article, answer.label()),
            HumanDecisionEvent::Forgot { row } => db.forget_human_decisions(&project, Some(*row)),
        }
    }

    /// Why the text isn't a layout, as the TOML view says, while it isn't.
    pub fn error(&self, cx: &App) -> Option<SharedString> {
        self.layout.read(cx).error().cloned()
    }

    /// Takes in the text's file, after Save or Save As: the project is kept
    /// under it from now on, your decisions too, and the untitled project
    /// starts anew.
    fn took_file(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.path(cx) else {
            return;
        };
        let key = ProjectKey::File(path);
        if key == self.key {
            return;
        }
        let id = key.document_id();
        self.text(cx)
            .clone()
            .update(cx, |text, cx| text.set_id(id, cx));
        if let Some(db) = Db::global(cx) {
            db.delete_session(&self.key.state_key());
            db.move_human_decisions(&self.key.document_id(), &key.document_id());
        }
        let from = std::mem::replace(&mut self.key, key);
        self.save(cx);
        cx.emit(ProjectStateEvent::Saved { from });
        cx.notify();
    }

    /// Gives the untitled project its first file, at `path`, and writes it
    /// there (see [`Buffer::save_as`]).
    pub fn save_as(&mut self, path: PathBuf, cx: &mut Context<Self>) -> Task<io::Result<()>> {
        self.text(cx)
            .clone()
            .update(cx, |text, cx| text.save_as(path, cx))
    }

    /// The project's name: its layout's, while it has one.
    pub fn name(&self, cx: &App) -> Option<String> {
        self.layout.read(cx).name().map(String::from)
    }

    /// Names the project `name`, as Rename Project… does: the TOML's `name`
    /// is it, and the file follows ([`Self::follow_name`]).
    pub fn rename(&mut self, name: String, cx: &mut Context<Self>) {
        self.layout
            .update(cx, |layout, cx| layout.set_name(name, cx));
    }

    /// Save on the untitled project, once its name is picked: names it
    /// `name` and gives it its first file, named for it in the user
    /// folder's `projects/`. Returns the write and the file, unless the
    /// project has one.
    pub fn save_named(
        &mut self,
        name: String,
        cx: &mut Context<Self>,
    ) -> Option<(Task<io::Result<()>>, PathBuf)> {
        if self.path(cx).is_some() {
            return None;
        }
        let path = new_project_path(&projects_directory(cx), &name, None);
        self.rename(name, cx);
        Some((self.save_as(path.clone(), cx), path))
    }

    /// Takes in a change to the layout: a new name is reported, and the
    /// file follows it once changes stop.
    fn take_name(&mut self, cx: &mut Context<Self>) {
        let name = self.name(cx);
        if name == self.name {
            return;
        }
        self.name = name;
        cx.emit(ProjectStateEvent::Named);
        self.follow = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(AUTOSAVE_DELAY).await;
            this.update(cx, |this, cx| this.follow_name(cx)).ok();
        }));
    }

    /// Moves the project to the file named for its name, in its file's
    /// folder, if the one it is in isn't: writes it there, numbered on
    /// while another file has the name, then removes the old one. What the
    /// journal keeps of it moves with it ([`Self::took_file`]).
    pub fn follow_name(&mut self, cx: &mut Context<Self>) {
        self.follow = None;
        let (Some(name), Some(from)) = (self.name(cx), self.path(cx)) else {
            return;
        };
        if is_named(&from, &name) || self.error(cx).is_some() {
            return;
        }
        let dir = from.parent().unwrap_or(Path::new(".")).to_path_buf();
        let to = new_project_path(&dir, &name, Some(&from));
        // Only the case differs: one file, renamed, on systems that don't
        // tell cases apart.
        let same_file = to.as_os_str().eq_ignore_ascii_case(from.as_os_str());
        if same_file && let Err(err) = std::fs::rename(&from, &to) {
            eprintln!("forska: couldn't rename {}: {err}", from.display());
            return;
        }
        let written = self.save_as(to, cx);
        cx.background_spawn(async move {
            match written.await {
                Ok(()) if !same_file => {
                    if let Err(err) = std::fs::remove_file(&from) {
                        eprintln!("forska: couldn't remove {}: {err}", from.display());
                    }
                }
                Ok(()) => {}
                Err(err) => eprintln!("forska: couldn't move {}: {err}", from.display()),
            }
        })
        .detach();
    }

    /// Writes the file now if it doesn't hold the text, and it is a
    /// layout, as the window closes or the app quits. Resolves once it has
    /// landed, or failed.
    pub fn flush(&mut self, cx: &mut Context<Self>) -> Task<()> {
        let flush = self.text(cx).clone().update(cx, |text, cx| text.flush(cx));
        cx.background_spawn(flush)
    }

    /// Writes the file if the text is ahead of it, as the window goes to the
    /// back, or looks for changes made to it, as the window comes to the
    /// front, as an editor does.
    pub fn window_activated(&mut self, active: bool, cx: &mut Context<Self>) {
        self.text(cx).clone().update(cx, |text, cx| {
            if active {
                text.check_file(cx)
            } else {
                text.write_now(cx)
            }
        });
    }

    /// The tab's dot: Zed's unsaved one while the project has no file, kept
    /// in the journal alone; its conflict dot while the file changed on
    /// disk under changes not yet written to it; and a red one while
    /// writing the file fails. None while the file is written as usual.
    pub fn indicator(&self, cx: &App) -> Option<TabIndicator> {
        let text = self.text(cx).read(cx);
        let Some(path) = text.path() else {
            return Some(TabIndicator::unsaved());
        };
        let name = file_name(path);
        if text.has_conflict() {
            return Some(TabIndicator {
                severity: Severity::Warning,
                tooltip: format!(
                    "{name} changed on disk since you started editing it. Click to keep \
                     one version."
                )
                .into(),
            });
        }
        let err = text.write_error()?;
        Some(TabIndicator {
            severity: Severity::Error,
            tooltip: format!("Couldn't write {name}: {err}. Retrying; click to retry now.").into(),
        })
    }

    /// Settles a conflict, asking which version to keep, or tries a failed
    /// write again now.
    pub fn indicator_clicked(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.text(cx).clone();
        if text.read(cx).has_conflict() {
            editor::resolve_conflict(&text, window, cx);
        } else {
            text.update(cx, |text, cx| text.retry_write(cx));
        }
    }
}
