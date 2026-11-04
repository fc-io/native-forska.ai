//! Project files, and where projects are kept: a 🔬 project kept as its
//! layout's TOML, the text the `{}` view shows (see [`crate::layout`]),
//! which starts with the project's name. File > Create New Project… asks
//! for a name ([`open_name_dialog`]) and writes a new project's
//! ([`create_project`]), the layout a fresh 🔬 tab starts with, and Open
//! Project… lists them all ([`ProjectPicker`]) and reads the one picked
//! ([`read_project`]); each opens in a window of its own, whose 🔬 tab is
//! the project built from its layout ([`TreeItem::for_project`]): its rows
//! and branches, the data sources on, the prompts included, the analyses run
//! and what the Filters keep. A file whose text isn't a layout, of a
//! project the journal holds nothing of, opens nothing, and the reason
//! says why.
//!
//! Projects are kept in the app folders' `projects/`, in the app data
//! directory (see [`crate::app_folders`]), each in a file named for it,
//! `<slug>.toml`,
//! numbered on while another file has the name in any case ([`folder`],
//! [`crate::slug`]); no dialog asks where. A new project is offered
//! "Untitled Project", or "Untitled Project 2" while a project has that
//! name ([`untitled_project_name`]). The file follows the name: renamed, or
//! given another `name` in the TOML, the project moves to the file named
//! for the new name at its next write, written there first and then gone
//! from the old one, and what the journal keeps of it moves too. At launch,
//! a file without a name is given its stem, and one not named for its name
//! is renamed to it while that is free ([`harmonize_projects`]). A project
//! file from before they were TOML, a `.json` one, opens as the `.toml`
//! beside it, converted from it first while there is none
//! ([`project_path`], [`convert`]).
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
//! last layout. Beside the text, the journal keeps the layout the rows hold,
//! the project's revision and whether it is playing: a project that was
//! playing plays again as it opens, while Settings' "Continue playing on
//! open" is on, unless its layout changed meanwhile. Each
//! project is kept under its file's path, and the launch window's, which
//! has no file, as the untitled project ([`ProjectKey`]).
//!
//! A project opens on its latest state: the journal's where it holds
//! changes the file doesn't, written to the file once it is a layout, and
//! else the file's. If the file changed on disk under changes not yet
//! written to it, the file is left alone and the tab shows the editor's
//! conflict dot until a click on it settles which to keep. The untitled
//! project's tab shows Zed's unsaved dot, and File > Save and Save As on it
//! ask for its name and give it its first file, named for it
//! ([`TreeItem::save_project`]), once its text is a layout; a project with
//! a file has nothing to save, and they don't apply. Data source routes and prompt ids
//! the app doesn't know, such as a prompt whose file is gone or not there
//! yet, stay in the layout, so the file keeps them: the boxes just don't
//! show them.

pub mod convert;
pub mod folder;
mod name_dialog;
mod picker;
pub mod seed;
mod state;
#[cfg(test)]
mod tests;
mod writer;

use std::{
    io,
    path::{Path, PathBuf},
};

use editor::atomic_write;

pub use folder::{
    ProjectEntry, UNTITLED_PROJECT_NAME, create_project, file_stem, harmonize_projects,
    list_projects, new_project_path, project_slug, untitled_project_name,
};
pub use name_dialog::{NAME_FIELD_LABEL, open_name_dialog};
pub use picker::{PICKER_SEARCH_LABEL, ProjectPicker, open_project_picker};
pub use seed::{SEEDED_PROJECTS, SEEDED_RECORD, seed_projects, seeded_layouts};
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

/// The layout a new project starts with: a fresh 🔬 tab's, its three rows
/// with nothing chosen on them.
pub fn new_project_layout() -> Layout {
    layout::fresh(&Levels::new())
}

/// Writes a new project's layout ([`new_project_layout`]), without a
/// name, to `path`, replacing what was there, and returns it.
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
