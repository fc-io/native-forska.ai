//! Project files, and where projects are kept: a 🔬 project kept as its
//! layout's TOML, the text the `{}` view shows (see [`crate::layout`]).
//! File > Create New Project… writes a new project's
//! ([`create_project_file`]), the layout a fresh 🔬 tab starts with, and
//! Open Project… reads one ([`read_project`]); each opens in a window of its
//! own, whose 🔬 tab is the project built from its layout
//! ([`TreeItem::for_project`]): its rows and groups, the data sources on,
//! the prompts included, the analyses run and what the AI filters keep. A
//! file whose text isn't a layout, of a project the journal holds nothing
//! of, opens nothing, and the reason says why.
//!
//! New projects go in the app folders' `projects/`, in the app data
//! directory (see [`crate::app_folders`]), where the save dialog suggests "Untitled
//! Project.toml", or "Untitled Project 2.toml" while that is taken
//! ([`untitled_project_name`]). A project file from before they were TOML,
//! a `.json` one, opens as the `.toml` beside it, converted from it first
//! while there is none ([`project_path`], [`convert`]).
//!
//! A project with a file saves itself. Its text is an editor buffer on it
//! ([`ProjectState`]), so it is kept as an editor's text is: each change,
//! to the layout, on the 🔬 page, a level's or a row's page, or to the text
//! as typed in the TOML view, goes to the journal in `db` as it is made, and
//! the file is written a moment after changes stop
//! ([`editor::AUTOSAVE_DELAY`]), as the window goes to the back or closes,
//! and as the app quits: to a temporary file renamed over it, and a write
//! that fails is tried again after 1, 2, 4… seconds, up to a minute apart.
//! Only a text that is a layout goes to the file: while the TOML view holds
//! text that doesn't parse, the journal keeps it as typed and the file the
//! last layout. Beside the text, the journal keeps the layout the rows hold
//! and the project's revision; the run isn't kept, and starts paused. Each
//! project is kept under its file's path, and the launch window's, which
//! has no file, as the untitled project ([`ProjectKey`]).
//!
//! A project opens on its latest state: the journal's where it holds
//! changes the file doesn't, written to the file once it is a layout, and
//! else the file's. If the file changed on disk under changes not yet
//! written to it, the file is left alone and the tab shows the editor's
//! conflict dot until a click on it settles which to keep. The untitled
//! project's tab shows Zed's unsaved dot, and File > Save and Save As on it
//! give it its first file ([`TreeItem::save_project`]), once its text is a
//! layout; a project with a file has nothing to save, and they don't
//! apply. Data source routes and prompt ids
//! the app doesn't know, such as a prompt whose file is gone or not there
//! yet, stay in the layout, so the file keeps them: the boxes just don't
//! show them.

pub mod convert;
mod state;
#[cfg(test)]
mod tests;
mod writer;

use std::{
    io,
    path::{Path, PathBuf},
};

use editor::atomic_write;

pub use state::{
    ProjectKey, ProjectSource, ProjectState, ProjectStateEvent, UNPARSED_MESSAGE, UNSAVED_LABEL,
    forget_project, is_project_document, move_project, read_project,
};
pub use writer::{FileWriter, WRITE_INTERVAL};

#[cfg(doc)]
use crate::tree::TreeItem;
use crate::{
    layout::{self, Layout},
    level::Levels,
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

/// `path`, with `.toml` added unless it ends in it, as a project file's
/// name does.
pub fn with_toml_extension(path: PathBuf) -> PathBuf {
    let is_toml = path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("toml"));
    if is_toml {
        return path;
    }
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".toml");
    path.with_file_name(name)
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
