//! The user folder: what the user makes, kept as files to see, back up and
//! share, unlike the app data directory (`db::data_dir`), which holds the
//! database. It is `forska.ai` in the platform's Documents directory
//! (`~/Documents/forska.ai`; the home directory where there is none), or
//! the directory `FORSKA_USER_DIR` names, as tests and the end-to-end
//! tests' app do. It holds a folder for each kind of file, both made at
//! launch, and again as they are needed if they went meanwhile:
//!
//! - `projects/`: the project files ([`crate::file`]), where File > Create
//!   New Project… suggests a new one and Open Project… starts.
//! - `classification_prompts/`: the AI Classifier prompts, a TOML file each
//!   ([`crate::ai_classifiers::library`]).
//!
//! The files in both were JSON before they were TOML: at launch, each JSON
//! file without a `.toml` of its name is converted to one, and goes to the
//! Trash (see [`crate::file::convert`]).
//!
//! The app resolves it once, at launch ([`UserFolder::open_global`]), and
//! keeps it as a GPUI Global. Without one, as in tests that set none, Create
//! New Project… starts in Documents and the prompts are the sample's, in
//! memory.

use std::{
    ffi::OsString,
    io,
    path::{Path, PathBuf},
};

use gpui_kit::{App, Global};

use crate::file::convert::{self, Trash};

/// The environment variable that names the user folder in place of
/// `~/Documents/forska.ai`.
pub const USER_DIR_ENV: &str = "FORSKA_USER_DIR";
/// The user folder's name in the Documents directory: the app's.
pub const USER_DIR_NAME: &str = "forska.ai";
/// The folder of the project files.
pub const PROJECTS_DIR: &str = "projects";
/// The folder of the AI Classifier prompts.
pub const CLASSIFICATION_PROMPTS_DIR: &str = "classification_prompts";

/// Where the user folder is: `FORSKA_USER_DIR`, or `forska.ai` in the
/// platform's Documents directory, or in the home directory where there is
/// none.
pub fn user_dir() -> Option<PathBuf> {
    resolve_user_dir(
        std::env::var_os(USER_DIR_ENV),
        dirs::document_dir(),
        dirs::home_dir(),
    )
}

/// [`user_dir`] from the value of `FORSKA_USER_DIR`, the Documents
/// directory and the home directory: an empty value counts as none.
pub fn resolve_user_dir(
    env: Option<OsString>,
    documents: Option<PathBuf>,
    home: Option<PathBuf>,
) -> Option<PathBuf> {
    if let Some(dir) = env.filter(|dir| !dir.is_empty()) {
        return Some(PathBuf::from(dir));
    }
    documents.or(home).map(|dir| dir.join(USER_DIR_NAME))
}

/// The user folder the app keeps its files in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UserFolder {
    root: PathBuf,
}

impl Global for UserFolder {}

impl UserFolder {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// Resolves the user folder ([`user_dir`]) and makes it the app's, with
    /// its `projects/`, its JSON project files converted, and the prompt
    /// library the one in it, as the app launches. Without a folder the
    /// prompts are the sample's, in memory.
    pub fn open_global(cx: &mut App) {
        let Some(root) = user_dir() else {
            eprintln!("forska: no Documents or home directory, so no user folder");
            return;
        };
        let folder = Self::new(root);
        match folder.ensure_projects() {
            Ok(projects) => {
                let trash = Trash::global(cx);
                convert::convert_folder(&projects, crate::file::convert_project, &trash);
            }
            Err(err) => eprintln!(
                "forska: couldn't make {}: {err}",
                folder.projects().display()
            ),
        }
        folder.clone().set_global(cx);
        crate::ai_classifiers::PromptLibrary::open_global(folder.classification_prompts(), cx);
    }

    /// The app's user folder, if it has one.
    pub fn global(cx: &App) -> Option<&Self> {
        cx.try_global::<Self>()
    }

    /// Makes it the app's, and where Save starts for an untitled editor.
    pub fn set_global(self, cx: &mut App) {
        editor::set_save_directory(self.root.clone(), cx);
        cx.set_global(self);
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The folder of the project files.
    pub fn projects(&self) -> PathBuf {
        self.root.join(PROJECTS_DIR)
    }

    /// The folder of the AI Classifier prompts.
    pub fn classification_prompts(&self) -> PathBuf {
        self.root.join(CLASSIFICATION_PROMPTS_DIR)
    }

    /// The folder of the project files, created if it isn't there.
    pub fn ensure_projects(&self) -> io::Result<PathBuf> {
        let dir = self.projects();
        std::fs::create_dir_all(&dir)?;
        Ok(dir)
    }
}

/// Where Create New Project… and Save on the untitled project suggest a
/// file and Open Project… starts: the user folder's `projects/`, made if
/// need be, or without a user folder, Documents.
pub fn projects_directory(cx: &App) -> PathBuf {
    if let Some(folder) = UserFolder::global(cx) {
        match folder.ensure_projects() {
            Ok(dir) => return dir,
            Err(err) => eprintln!(
                "forska: couldn't make {}: {err}",
                folder.projects().display()
            ),
        }
    }
    dirs::document_dir()
        .or_else(dirs::home_dir)
        .unwrap_or_else(|| PathBuf::from("."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_user_folder_is_forska_user_dir_or_forska_ai_in_documents() {
        let documents = Some(PathBuf::from("/Users/a/Documents"));
        let home = Some(PathBuf::from("/Users/a"));
        let user_dir = Some(OsString::from("/tmp/forska-user"));
        assert_eq!(
            resolve_user_dir(user_dir, documents.clone(), home.clone()),
            Some(PathBuf::from("/tmp/forska-user"))
        );
        // Empty, it counts as unset.
        assert_eq!(
            resolve_user_dir(Some(OsString::new()), documents.clone(), home.clone()),
            Some(PathBuf::from("/Users/a/Documents/forska.ai"))
        );
        assert_eq!(
            resolve_user_dir(None, None, home),
            Some(PathBuf::from("/Users/a/forska.ai"))
        );
        assert_eq!(resolve_user_dir(None, None, None), None);

        let folder = UserFolder::new("/tmp/forska-user");
        assert_eq!(folder.projects(), Path::new("/tmp/forska-user/projects"));
        assert_eq!(
            folder.classification_prompts(),
            Path::new("/tmp/forska-user/classification_prompts")
        );
    }

    #[test]
    fn the_projects_folder_is_made_as_it_is_needed() {
        let dir = tempfile::tempdir().unwrap();
        let folder = UserFolder::new(dir.path().join("forska.ai"));
        assert!(!folder.projects().exists());
        assert_eq!(folder.ensure_projects().unwrap(), folder.projects());
        assert!(folder.projects().is_dir());
    }
}
