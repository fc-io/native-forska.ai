//! Project files: a 🔬 project kept as its layout's JSON, the text the `{}`
//! view shows (see [`crate::layout`]). File > Create New Project… writes a
//! new project's ([`create_project_file`]), the layout a fresh 🔬 tab starts
//! with, and Open Project… reads one ([`read_project_file`]); each opens in
//! a window of its own, whose 🔬 tab is the project built from the file's
//! layout ([`TreeItem::for_project`]): its rows and groups, the data sources
//! on, the prompts included, the analyses run and what the AI filters keep.
//! A file whose text isn't a layout opens nothing, and the reason says why.
//!
//! There is no Save: each change to the project's layout writes the file
//! again by itself ([`ProjectFile`]), on the background executor, at most
//! once every [`WRITE_INTERVAL`] while changes keep coming, so that typing
//! in the JSON view doesn't write at each keystroke. Nothing is written
//! while the JSON view holds text that doesn't parse, when the layout stays
//! as it was; as the window closes or the app quits, the file gets the
//! layout the rows hold, as that text then goes. A write goes to a
//! temporary file renamed over the project file, as an editor's does, and
//! one that fails is tried again after 1, 2, 4… seconds, up to a minute
//! apart. Routes and prompt ids that aren't the project's are left out of
//! the layout, as the JSON view leaves them out, and so out of the file the
//! next time it is written.

#[cfg(test)]
mod tests;

use std::{
    io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

use editor::atomic_write;
use gpui_kit::*;

use crate::{
    ai_classifiers::Prompts,
    analyses::Analyses,
    data_sources::DataSources,
    layout::{self, Layout, LayoutRow, TreeLayout},
    level::Levels,
    tree::TreeItem,
};

/// The name the save dialog suggests for a new project file.
pub const UNTITLED_PROJECT_NAME: &str = "Untitled Project.json";
/// The most often a project file is written while its layout keeps
/// changing.
pub const WRITE_INTERVAL: Duration = Duration::from_millis(500);
/// How long a failed write waits before it is tried again, at first and at
/// the most.
const FIRST_RETRY: Duration = Duration::from_secs(1);
const MAX_RETRY: Duration = Duration::from_secs(60);

/// The layout a new project starts with: a fresh 🔬 tab's, its three rows
/// with nothing chosen on them.
pub fn new_project_layout() -> Layout {
    layout::read(
        &Levels::new(),
        &DataSources::sample(),
        &Prompts::sample(),
        &Analyses::default(),
    )
}

/// Writes a new project's layout ([`new_project_layout`]) to `path`,
/// replacing what was there, and returns it.
pub fn create_project_file(path: &Path) -> io::Result<Layout> {
    let layout = new_project_layout();
    atomic_write(path, layout.to_json().as_bytes())?;
    Ok(layout)
}

/// The layout the project file at `path` holds, or why it holds none: it
/// can't be read, or its text doesn't parse or doesn't fit the schema.
pub fn read_project_file(path: &Path) -> Result<Layout, String> {
    let text = std::fs::read_to_string(path).map_err(|err| err.to_string())?;
    Layout::parse(&text)
}

impl TreeItem {
    /// A 🔬 tab on the project kept in the file at `path`, set up as
    /// `layout`, the file's: its rows, none of them new, and everything on
    /// them. Each change to the layout writes the file again (see
    /// [`ProjectFile`]).
    pub fn for_project(path: PathBuf, layout: Layout, cx: &mut Context<Self>) -> Self {
        let rows = layout
            .tree
            .map(&mut |row: &LayoutRow| (row.id, SharedString::from(row.name.clone()), row.kind));
        let mut item = Self::with_levels(Levels::from_tree(&rows), cx);
        let tree_layout = item.layout().clone();
        tree_layout.update(cx, |tree_layout, cx| tree_layout.set_layout(layout, cx));
        item.file = Some(cx.new(|cx| ProjectFile::new(path, tree_layout, cx)));
        item
    }
}

/// The file a project window's project is kept in, written again by itself
/// as the project's layout changes.
pub struct ProjectFile {
    path: PathBuf,
    layout: Entity<TreeLayout>,
    writer: Arc<Writer>,
    /// The number of the last write started, and of the last that landed.
    started: u64,
    landed: u64,
    /// The JSON the file holds, as far as is known: the layout it was
    /// opened with, or the last written.
    written: String,
    /// The wait for the next write, then the write.
    write: Option<Task<()>>,
    /// After a write failed, how long the next waits.
    retry: Option<Duration>,
    _subscriptions: [Subscription; 2],
}

/// Writes a project file, one write at a time and in the order they were
/// started: one started before another that has landed is dropped, so that
/// it can't land over it.
struct Writer {
    path: PathBuf,
    landed: Mutex<u64>,
}

impl Writer {
    fn write(&self, number: u64, json: &str) -> io::Result<()> {
        let mut landed = self.landed.lock().unwrap_or_else(|err| err.into_inner());
        if number <= *landed {
            return Ok(());
        }
        atomic_write(&self.path, json.as_bytes())?;
        *landed = number;
        Ok(())
    }
}

impl ProjectFile {
    /// Keeps `layout` in the file at `path`, which holds it now.
    pub fn new(path: PathBuf, layout: Entity<TreeLayout>, cx: &mut Context<Self>) -> Self {
        let written = layout.read(cx).layout().to_json();
        let subscriptions = [
            cx.observe(&layout, |this, _, cx| this.changed(cx)),
            // A quit the app didn't start, as from the Dock, still writes
            // what is pending, within GPUI's shutdown time.
            cx.on_app_quit(|this, cx| {
                this.write_on_quit(cx);
                async {}
            }),
        ];
        let writer = Arc::new(Writer {
            path: path.clone(),
            landed: Mutex::new(0),
        });
        Self {
            path,
            layout,
            writer,
            started: 0,
            landed: 0,
            written,
            write: None,
            retry: None,
            _subscriptions: subscriptions,
        }
    }

    /// Where the project is kept.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Whether the file holds the project's layout.
    pub fn is_written(&self, cx: &App) -> bool {
        self.unwritten(cx).is_none()
    }

    /// The layout's JSON, while the file doesn't hold it.
    fn unwritten(&self, cx: &App) -> Option<String> {
        let json = self.layout.read(cx).layout().to_json();
        (json != self.written).then_some(json)
    }

    /// What the next write writes: the layout's JSON while the file doesn't
    /// hold it, unless the JSON view holds text that doesn't parse.
    fn due(&self, cx: &App) -> Option<String> {
        if self.layout.read(cx).error().is_some() {
            return None;
        }
        self.unwritten(cx)
    }

    /// Takes in a change to the layout or the JSON view's text: unless a
    /// write is waiting already, one waits [`WRITE_INTERVAL`], or after a
    /// failure longer, then writes what is due by then.
    fn changed(&mut self, cx: &mut Context<Self>) {
        if self.write.is_some() || self.due(cx).is_none() {
            return;
        }
        let wait = self.retry.unwrap_or(WRITE_INTERVAL);
        self.write = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            let write = this.update(cx, |this, cx| {
                let json = this.due(cx)?;
                Some(this.write(json, cx))
            });
            if let Ok(Some(write)) = write {
                write.await;
            }
            // What changed meanwhile, or failed, is written next.
            this.update(cx, |this, cx| {
                this.write = None;
                this.changed(cx);
            })
            .ok();
        }));
    }

    /// Writes `json` on the background executor. Resolves once it has
    /// landed, or failed.
    fn write(&mut self, json: String, cx: &mut Context<Self>) -> Task<()> {
        self.started += 1;
        let (writer, number) = (self.writer.clone(), self.started);
        let write = cx.background_spawn({
            let json = json.clone();
            async move { writer.write(number, &json) }
        });
        cx.spawn(async move |this, cx| {
            let result = write.await;
            this.update(cx, |this, _| this.landed(number, json, result))
                .ok();
        })
    }

    /// Takes in how the write `number` of `json` went.
    fn landed(&mut self, number: u64, json: String, result: io::Result<()>) {
        match result {
            Ok(()) => {
                if number > self.landed {
                    self.landed = number;
                    self.written = json;
                }
                self.retry = None;
            }
            Err(err) => {
                eprintln!("forska: couldn't write {}: {err}", self.path.display());
                let retry = self.retry.map_or(FIRST_RETRY, |retry| retry * 2);
                self.retry = Some(retry.min(MAX_RETRY));
            }
        }
    }

    /// Writes the layout now, if the file doesn't hold it, as the window
    /// closes or the app quits: whatever the JSON view holds, which goes
    /// then. Resolves once it has landed, or failed.
    pub fn flush(&mut self, cx: &mut Context<Self>) -> Task<()> {
        let Some(json) = self.unwritten(cx) else {
            return Task::ready(());
        };
        self.write = None;
        self.write(json, cx)
    }

    /// [`Self::flush`] at once, on this thread, as the app quits.
    fn write_on_quit(&mut self, cx: &mut Context<Self>) {
        if let Some(json) = self.unwritten(cx) {
            self.started += 1;
            let result = self.writer.write(self.started, &json);
            self.landed(self.started, json, result);
        }
    }
}
