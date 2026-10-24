//! The move from JSON files to TOML ones, once: the project and prompt
//! files made before they were TOML. A JSON file is converted to the
//! `.toml` of its name beside it, which is never written over, holding all
//! the JSON did; a file that isn't a project or a prompt isn't converted,
//! and stays.
//!
//! At launch, the user folder's `projects/` ([`crate::user_folder`]) and
//! the prompt library's `classification_prompts/`
//! ([`crate::ai_classifiers::library`]) are converted ([`convert_folder`]):
//! each `.json` file without a `.toml` of its name, after which the JSON
//! file goes to the system's Trash ([`Trash`]), or if it can't, stays where
//! it is, the reason logged. Open Project… converts a `.json` project file
//! it is given to the `.toml` beside it and opens that, leaving the JSON
//! file where it is (see [`super::project_path`]).

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use editor::atomic_write;
use gpui_kit::{App, Global};

/// What a JSON file's text is as TOML, or why it has none.
pub type Convert = fn(&str) -> Result<String, String>;

/// Moves a file to a trash, or says why it couldn't.
type Put = dyn Fn(&Path) -> Result<(), String> + Send + Sync;

/// Where a converted JSON file goes: the system's Trash, or in tests, what
/// they set as the app's.
#[derive(Clone)]
pub struct Trash(Arc<Put>);

impl Global for Trash {}

impl Trash {
    pub fn new(put: impl Fn(&Path) -> Result<(), String> + Send + Sync + 'static) -> Self {
        Self(Arc::new(put))
    }

    /// The system's Trash. On macOS, through the file manager rather than
    /// the Finder, which would ask for the permission to script it.
    pub fn system() -> Self {
        Self::new(|path| {
            #[allow(unused_mut)]
            let mut trash = trash::TrashContext::default();
            #[cfg(target_os = "macos")]
            {
                use trash::macos::{DeleteMethod, TrashContextExtMacos as _};
                trash.set_delete_method(DeleteMethod::NsFileManager);
            }
            trash.delete(path).map_err(|err| err.to_string())
        })
    }

    /// The app's: the system's, unless one is set.
    pub fn global(cx: &App) -> Self {
        cx.try_global::<Self>()
            .cloned()
            .unwrap_or_else(Self::system)
    }

    pub fn set_global(self, cx: &mut App) {
        cx.set_global(self);
    }

    /// Moves the file at `path` there.
    pub fn put(&self, path: &Path) -> Result<(), String> {
        (self.0)(path)
    }
}

/// Whether `path` is a JSON file's that isn't hidden, as the temporary
/// files writes go through are.
pub fn is_json(path: &Path) -> bool {
    let name = path.file_name().and_then(|name| name.to_str());
    name.is_some_and(|name| !name.starts_with('.') && name.ends_with(".json"))
}

/// Converts the JSON file at `path` with `convert`, into the `.toml` of its
/// name beside it, and returns that, or says why it couldn't: it can't be
/// read, `convert` refuses its text, a `.toml` is already there, or it
/// can't be written.
pub fn convert_file(path: &Path, convert: Convert) -> Result<PathBuf, String> {
    let toml = path.with_extension("toml");
    if toml.exists() {
        return Err(format!("{} is there already", toml.display()));
    }
    let json = std::fs::read_to_string(path).map_err(|err| err.to_string())?;
    let text = convert(&json)?;
    atomic_write(&toml, text.as_bytes()).map_err(|err| err.to_string())?;
    Ok(toml)
}

/// Converts each JSON file in `dir` that has no `.toml` of its name beside
/// it ([`convert_file`]), then moves it to `trash`. A file that can't be
/// converted, or moved, stays, the reason logged. Returns the `.toml` files
/// written, by name.
pub fn convert_folder(dir: &Path, convert: Convert, trash: &Trash) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut json: Vec<PathBuf> = entries
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| is_json(path) && path.is_file())
        .filter(|path| !path.with_extension("toml").exists())
        .collect();
    json.sort();
    let mut written = Vec::new();
    for path in json {
        match convert_file(&path, convert) {
            Ok(toml) => {
                written.push(toml);
                if let Err(err) = trash.put(&path) {
                    eprintln!(
                        "forska: converted {} to TOML, but couldn't move it to the Trash, so it stays: {err}",
                        path.display()
                    );
                }
            }
            Err(err) => eprintln!(
                "forska: couldn't convert {} to TOML, so it stays: {err}",
                path.display()
            ),
        }
    }
    written
}

#[cfg(test)]
pub(crate) mod tests;
