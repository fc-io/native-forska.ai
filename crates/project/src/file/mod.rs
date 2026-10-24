//! Project files: a 🔬 project kept as its layout's TOML, the text the `{}`
//! view shows (see [`crate::layout`]). File > Create New Project… writes a
//! new project's ([`create_project_file`]), the layout a fresh 🔬 tab starts
//! with, and Open Project… reads one ([`read_project_file`]); each opens in
//! a window of its own, whose 🔬 tab is the project built from the file's
//! layout ([`TreeItem::for_project`]): its rows and groups, the data sources
//! on, the prompts included, the analyses run and what the AI filters keep.
//! A file whose text isn't a layout opens nothing, and the reason says why.
//!
//! New projects go in the user folder's `projects/` (see
//! [`crate::user_folder`]), where the save dialog suggests "Untitled
//! Project.toml", or "Untitled Project 2.toml" while that is taken
//! ([`untitled_project_name`]). A project file from before they were TOML,
//! a `.json` one, opens as the `.toml` beside it, converted from it first
//! while there is none ([`project_path`], [`convert`]).
//!
//! There is no Save: each change to the project's layout writes the file
//! again by itself ([`ProjectFile`]), through a [`FileWriter`]: on the
//! background executor, at most once every [`WRITE_INTERVAL`] while changes
//! keep coming, so that typing in the TOML view doesn't write at each
//! keystroke. Nothing is written while the TOML view holds text that doesn't
//! parse, when the layout stays as it was; as the window closes or the app
//! quits, the file gets the layout the rows hold, as that text then goes. A
//! write goes to a temporary file renamed over the project file, as an
//! editor's does, and one that fails is tried again after 1, 2, 4… seconds,
//! up to a minute apart. Data source routes and prompt ids the app doesn't
//! know, such as a prompt whose file is gone or not there yet, stay in the
//! layout, so the file keeps them: the boxes just don't show them.

pub mod convert;
#[cfg(test)]
mod tests;
mod writer;

use std::{
    io,
    path::{Path, PathBuf},
};

use editor::atomic_write;
use gpui_kit::*;

pub use writer::{FileWriter, WRITE_INTERVAL};

use crate::{
    layout::{self, Layout, LayoutRow, TreeLayout},
    level::Levels,
    tree::TreeItem,
};

/// The name the save dialog suggests for a new project file, while no file
/// in its directory has it.
pub const UNTITLED_PROJECT_NAME: &str = "Untitled Project.toml";

/// The name the save dialog suggests for a new project file in `dir`:
/// [`UNTITLED_PROJECT_NAME`], or while a file there has that name,
/// "Untitled Project 2.toml", "Untitled Project 3.toml" and so on.
pub fn untitled_project_name(dir: &Path) -> String {
    let stem = UNTITLED_PROJECT_NAME.trim_end_matches(".toml");
    (1..)
        .map(|n| match n {
            1 => UNTITLED_PROJECT_NAME.to_string(),
            n => format!("{stem} {n}.toml"),
        })
        .find(|name| !dir.join(name).exists())
        .expect("a free name")
}

/// The layout a new project starts with: a fresh 🔬 tab's, its three rows
/// with nothing chosen on them.
pub fn new_project_layout() -> Layout {
    layout::fresh(&Levels::new())
}

/// Writes a new project's layout ([`new_project_layout`]) to `path`,
/// replacing what was there, and returns it.
pub fn create_project_file(path: &Path) -> io::Result<Layout> {
    let layout = new_project_layout();
    atomic_write(path, layout.to_toml().as_bytes())?;
    Ok(layout)
}

/// The layout the project file at `path` holds, or why it holds none: it
/// can't be read, or its text doesn't parse or doesn't fit the schema.
pub fn read_project_file(path: &Path) -> Result<Layout, String> {
    let text = std::fs::read_to_string(path).map_err(|err| err.to_string())?;
    Layout::parse(&text)
}

/// The project file to open for `path`: `path`, or for a JSON project file
/// from before they were TOML, the `.toml` beside it, converted from it
/// first while there is none; the JSON file stays. Fails, saying why, when
/// it can't be converted.
pub fn project_path(path: &Path) -> Result<PathBuf, String> {
    if !convert::is_json(path) {
        return Ok(path.to_path_buf());
    }
    let toml = path.with_extension("toml");
    if toml.exists() {
        return Ok(toml);
    }
    convert::convert_file(path, convert_project)
}

/// A JSON project file's text as TOML, the layout it holds, or why it
/// holds none.
pub fn convert_project(json: &str) -> Result<String, String> {
    Layout::parse_json(json).map(|layout| layout.to_toml())
}

/// Why `text` isn't the TOML it should be: `error`'s message, at the line
/// and column it starts at, counted from 1.
pub fn toml_error(text: &str, error: &toml::de::Error) -> String {
    let message = error.message().trim_end();
    let Some(start) = error.span().map(|span| span.start.min(text.len())) else {
        return message.to_string();
    };
    let before = &text[..text.floor_char_boundary(start)];
    let line = before.matches('\n').count() + 1;
    let column = before
        .rsplit('\n')
        .next()
        .unwrap_or_default()
        .chars()
        .count()
        + 1;
    format!("{message} at line {line} column {column}")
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
    file: Entity<FileWriter>,
    _subscriptions: [Subscription; 2],
}

impl ProjectFile {
    /// Keeps `layout` in the file at `path`, which holds it now.
    pub fn new(path: PathBuf, layout: Entity<TreeLayout>, cx: &mut Context<Self>) -> Self {
        let written = layout.read(cx).layout().to_toml();
        let file = cx.new(|cx| FileWriter::new(path.clone(), Some(written), cx));
        let subscriptions = [
            cx.observe(&layout, |this, _, cx| this.changed(cx)),
            // As the app quits, the file gets the layout the rows hold, as
            // the TOML view's text then goes.
            cx.on_app_quit(|this, cx| {
                this.write_on_quit(cx);
                async {}
            }),
        ];
        Self {
            path,
            layout,
            file,
            _subscriptions: subscriptions,
        }
    }

    /// Where the project is kept.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Whether the file holds the project's layout.
    pub fn is_written(&self, cx: &App) -> bool {
        self.file.read(cx).written() == Some(self.toml(cx).as_str())
    }

    fn toml(&self, cx: &App) -> String {
        self.layout.read(cx).layout().to_toml()
    }

    /// Takes in a change to the layout or the TOML view's text: the layout
    /// is written, unless the TOML view holds text that doesn't parse, when
    /// nothing is.
    fn changed(&mut self, cx: &mut Context<Self>) {
        if self.layout.read(cx).error().is_some() {
            self.file.update(cx, |file, _| file.cancel());
            return;
        }
        let toml = self.toml(cx);
        self.file.update(cx, |file, cx| file.set(toml, cx));
    }

    /// Writes the layout now, if the file doesn't hold it, as the window
    /// closes or the app quits: whatever the TOML view holds, which goes
    /// then. Resolves once it has landed, or failed.
    pub fn flush(&mut self, cx: &mut Context<Self>) -> Task<()> {
        let toml = self.toml(cx);
        self.file.update(cx, |file, cx| {
            file.set(toml, cx);
            file.flush(cx)
        })
    }

    /// [`Self::flush`] at once, on this thread, as the app quits.
    fn write_on_quit(&mut self, cx: &mut Context<Self>) {
        let toml = self.toml(cx);
        self.file.update(cx, |file, cx| {
            file.set(toml, cx);
            file.write_now();
        });
    }
}
