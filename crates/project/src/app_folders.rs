//! The app folders: the files the app keeps its state in, for agents to
//! read and write and for debugging to reproduce, rather than documents the
//! user manages. They are beside the database, in the app data directory
//! ([`db::data_dir`]: `~/Library/Application Support/forska.ai` on macOS,
//! `~/.local/share/forska.ai` on Linux, `%LOCALAPPDATA%\forska.ai` on
//! Windows), or in the directory `FORSKA_DATA_DIR` names, as tests and the
//! end-to-end tests' app do. A folder for each kind of file, both made at
//! launch, and again as they are needed if they went meanwhile:
//!
//! - `projects/`: the project files ([`crate::file`]), each named for its
//!   project, which Create New Project… adds to, Open Project… lists and
//!   the app menu's Open Settings Folder opens in the file manager
//!   ([`open_settings_folder`]).
//! - `classification_prompts/`: the AI Classifier prompts, a TOML file each
//!   ([`crate::ai_classifiers::library`]).
//!
//! Beside them, `seeded_projects.toml` records the projects the app seeded
//! `projects/` with, once each (see [`crate::file::seed`]).
//!
//! Builds before kept both in `~/Documents/forska.ai`: at launch, before
//! anything loads from them, their files move here, once
//! ([`adopt_documents_folder`]).
//!
//! The files in both were JSON before they were TOML: at launch, each JSON
//! file without a `.toml` of its name is converted to one, and goes to the
//! Trash (see [`crate::file::convert`]).
//!
//! The app resolves them once, at launch ([`AppFolders::open_global`]), and
//! keeps them as a GPUI Global. Without them, as in tests that set none,
//! new projects go in Documents and the prompts are the sample's, in
//! memory.

use std::{
    ffi::OsString,
    fs, io,
    path::{Path, PathBuf},
    sync::Arc,
};

use gpui_kit::{App, Global};
use workspace::normalize_path;

use crate::file::convert::{self, Trash};

/// The folder of the project files.
pub const PROJECTS_DIR: &str = "projects";
/// The folder of the AI Classifier prompts.
pub const CLASSIFICATION_PROMPTS_DIR: &str = "classification_prompts";
/// The folder in Documents that builds before kept the app folders in.
pub const DOCUMENTS_FOLDER_NAME: &str = "forska.ai";
/// What Finder keeps of how a folder looks, in it: a folder that holds
/// nothing else is empty.
const FINDER_FILE: &str = ".DS_Store";

/// The app folders, in the app data directory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppFolders {
    root: PathBuf,
}

impl Global for AppFolders {}

impl AppFolders {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// The app folders in the app data directory ([`db::data_dir`]), if
    /// there is one.
    pub fn resolve() -> Option<Self> {
        db::data_dir().map(Self::new)
    }

    /// Makes the app folders ([`Self::resolve`]) the app's, with their
    /// `projects/`, its JSON project files converted and the projects
    /// seeded that weren't before ([`crate::file::seed_projects`]), and the prompt
    /// library the one in them, as the app launches. Without an app data
    /// directory the prompts are the sample's, in memory.
    pub fn open_global(cx: &mut App) {
        let Some(folders) = Self::resolve() else {
            eprintln!("forska: no app data directory, so no project or prompt files");
            return;
        };
        match folders.ensure_projects() {
            Ok(projects) => {
                let trash = Trash::global(cx);
                convert::convert_folder(&projects, crate::file::convert_project, &trash);
                if let Err(err) = crate::file::seed_projects(folders.root(), &projects) {
                    eprintln!("forska: couldn't seed {}: {err}", projects.display());
                }
            }
            Err(err) => eprintln!(
                "forska: couldn't make {}: {err}",
                folders.projects().display()
            ),
        }
        folders.clone().set_global(cx);
        crate::ai_classifiers::PromptLibrary::open_global(folders.classification_prompts(), cx);
    }

    /// The app's folders, if it has them.
    pub fn global(cx: &App) -> Option<&Self> {
        cx.try_global::<Self>()
    }

    /// Makes them the app's.
    pub fn set_global(self, cx: &mut App) {
        cx.set_global(self);
    }

    /// The directory they are in.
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
        fs::create_dir_all(&dir)?;
        Ok(dir)
    }
}

/// Where Create New Project… and Save on the untitled project put a new
/// project's file and what Open Project… lists: the app folders'
/// `projects/`, made if need be, or without app folders, Documents.
pub fn projects_directory(cx: &App) -> PathBuf {
    if let Some(folders) = AppFolders::global(cx) {
        match folders.ensure_projects() {
            Ok(dir) => return dir,
            Err(err) => eprintln!(
                "forska: couldn't make {}: {err}",
                folders.projects().display()
            ),
        }
    }
    dirs::document_dir()
        .or_else(dirs::home_dir)
        .unwrap_or_else(|| PathBuf::from("."))
}

/// What opens a folder: the system's file manager, Finder, File Explorer
/// or the Linux desktop's (GPUI's `open_with_system`), or in tests, which
/// open none, what they set as the app's.
#[derive(Clone)]
pub struct FileManager(Arc<dyn Fn(&Path) + Send + Sync>);

impl Global for FileManager {}

impl FileManager {
    pub fn new(open: impl Fn(&Path) + Send + Sync + 'static) -> Self {
        Self(Arc::new(open))
    }

    pub fn set_global(self, cx: &mut App) {
        cx.set_global(self);
    }
}

/// The app menu's Open Settings Folder: opens the folder of the project
/// files, made if need be ([`projects_directory`]), in the file manager.
pub fn open_settings_folder(cx: &mut App) {
    let dir = projects_directory(cx);
    match cx.try_global::<FileManager>() {
        Some(FileManager(open)) => open(&dir),
        None => cx.open_with_system(&dir),
    }
}

/// Where builds before kept the app folders, from the value of
/// `FORSKA_DATA_DIR`, the Documents directory and the home directory:
/// `forska.ai` in Documents, or in the home directory where there is none.
/// None while `FORSKA_DATA_DIR` is set, as in tests, which kept no files
/// in Documents.
pub fn documents_folder(
    data_dir_env: Option<OsString>,
    documents: Option<PathBuf>,
    home: Option<PathBuf>,
) -> Option<PathBuf> {
    if data_dir_env.is_some_and(|dir| !dir.is_empty()) {
        return None;
    }
    documents
        .or(home)
        .map(|dir| dir.join(DOCUMENTS_FOLDER_NAME))
}

/// Moves the app folders' files from `~/Documents/forska.ai`
/// ([`documents_folder`]), where builds before kept them, into those in
/// `root`, as the app launches, before anything loads from them (see
/// [`move_folders`]). Returns the project files moved, each from and to.
pub fn adopt_documents_folder(root: &Path) -> Vec<(PathBuf, PathBuf)> {
    let old = documents_folder(
        std::env::var_os(db::DATA_DIR_ENV),
        dirs::document_dir(),
        dirs::home_dir(),
    );
    match old {
        Some(old) => move_folders(&old, root),
        None => Vec::new(),
    }
}

/// Moves the files in `from`'s `projects/` and `classification_prompts/`
/// into the folder of the same name in `to`, made if need be: renamed, or
/// across volumes copied and removed. None goes over a file there already:
/// it stays where it is, the reason logged. Then it removes the folders
/// left empty, and `from` if it is. Returns the project files moved, each
/// from and to, as the app resolves paths, so what the database keeps of
/// them can follow.
pub fn move_folders(from: &Path, to: &Path) -> Vec<(PathBuf, PathBuf)> {
    if !from.is_dir() || normalize_path(from) == normalize_path(to) {
        return Vec::new();
    }
    let mut projects = Vec::new();
    for name in [PROJECTS_DIR, CLASSIFICATION_PROMPTS_DIR] {
        let (old, new) = (from.join(name), to.join(name));
        if !old.is_dir() {
            continue;
        }
        let moved = move_folder(&old, &new);
        eprintln!(
            "forska: moved {} files from {} to {}",
            moved.len(),
            old.display(),
            new.display()
        );
        remove_if_empty(&old);
        if name == PROJECTS_DIR {
            projects = moved;
        }
    }
    remove_if_empty(from);
    projects
}

/// Moves what `from` holds into `to`, a folder's files into the folder of
/// its name there, and returns the files moved.
fn move_folder(from: &Path, to: &Path) -> Vec<(PathBuf, PathBuf)> {
    let mut moved = Vec::new();
    if let Err(err) = fs::create_dir_all(to) {
        eprintln!("forska: couldn't make {}: {err}", to.display());
        return moved;
    }
    let entries = match fs::read_dir(from) {
        Ok(entries) => entries,
        Err(err) => {
            eprintln!("forska: couldn't read {}: {err}", from.display());
            return moved;
        }
    };
    for entry in entries.flatten() {
        let (source, target) = (entry.path(), to.join(entry.file_name()));
        if entry.file_name() == FINDER_FILE {
            continue;
        }
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            moved.extend(move_folder(&source, &target));
            remove_if_empty(&source);
            continue;
        }
        if target.symlink_metadata().is_ok() {
            eprintln!(
                "forska: left {} where it is: {} is there already",
                source.display(),
                target.display()
            );
            continue;
        }
        let key = normalize_path(&source);
        match move_file(&source, &target) {
            Ok(()) => moved.push((key, normalize_path(&target))),
            Err(err) => eprintln!(
                "forska: couldn't move {} to {}: {err}",
                source.display(),
                target.display()
            ),
        }
    }
    moved
}

/// Renames the file `from` to `to`, or where that fails, as across
/// volumes, copies it and removes `from`.
fn move_file(from: &Path, to: &Path) -> io::Result<()> {
    let Err(renaming) = fs::rename(from, to) else {
        return Ok(());
    };
    copy_file(from, to).map_err(|_| renaming)?;
    if let Err(err) = fs::remove_file(from) {
        // Kept where it was, not in both places.
        let _ = fs::remove_file(to);
        return Err(err);
    }
    Ok(())
}

/// Copies the file `from` to `to`, with its modification time, which the
/// journal tells a file's changes by, unless `to` is there.
fn copy_file(from: &Path, to: &Path) -> io::Result<()> {
    let mut source = fs::File::open(from)?;
    let modified = source.metadata()?.modified()?;
    let mut target = fs::File::create_new(to)?;
    let copied = io::copy(&mut source, &mut target)
        .and_then(|_| target.set_modified(modified))
        .and_then(|()| target.sync_all());
    if copied.is_err() {
        let _ = fs::remove_file(to);
    }
    copied
}

/// Removes the folder `dir` if it holds nothing, or only Finder's file,
/// else logs that it stays.
fn remove_if_empty(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    if entries
        .flatten()
        .any(|entry| entry.file_name() != FINDER_FILE)
    {
        eprintln!("forska: left {}: it isn't empty", dir.display());
        return;
    }
    let _ = fs::remove_file(dir.join(FINDER_FILE));
    if let Err(err) = fs::remove_dir(dir) {
        eprintln!("forska: couldn't remove {}: {err}", dir.display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_app_folders_are_in_the_data_directory() {
        let folders = AppFolders::new("/tmp/forska-data");
        assert_eq!(folders.projects(), Path::new("/tmp/forska-data/projects"));
        assert_eq!(
            folders.classification_prompts(),
            Path::new("/tmp/forska-data/classification_prompts")
        );

        // They were in Documents, or the home directory, unless
        // FORSKA_DATA_DIR is set.
        let documents = Some(PathBuf::from("/Users/a/Documents"));
        let home = Some(PathBuf::from("/Users/a"));
        assert_eq!(
            documents_folder(None, documents.clone(), home.clone()),
            Some(PathBuf::from("/Users/a/Documents/forska.ai"))
        );
        assert_eq!(
            documents_folder(Some(OsString::new()), None, home.clone()),
            Some(PathBuf::from("/Users/a/forska.ai"))
        );
        assert_eq!(
            documents_folder(Some("/tmp/forska-data".into()), documents, home),
            None
        );
        assert_eq!(documents_folder(None, None, None), None);
    }

    #[test]
    fn the_projects_folder_is_made_as_it_is_needed() {
        let dir = tempfile::tempdir().unwrap();
        let folders = AppFolders::new(dir.path().join("forska.ai"));
        assert!(!folders.projects().exists());
        assert_eq!(folders.ensure_projects().unwrap(), folders.projects());
        assert!(folders.projects().is_dir());
    }

    #[test]
    fn the_documents_folder_moves_into_the_app_folders_file_by_file() {
        let dir = tempfile::tempdir().unwrap();
        let (old, new) = (
            dir.path().join("Documents/forska.ai"),
            dir.path().join("data"),
        );
        let write = |path: PathBuf, text: &str| {
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        };
        let read = |path: PathBuf| fs::read_to_string(path).ok();
        write(old.join("projects/Moved.toml"), "moved");
        write(old.join("projects/Kept.toml"), "old");
        write(new.join("projects/Kept.toml"), "new");
        write(old.join("classification_prompts/screen.toml"), "prompt");
        write(old.join("classification_prompts/.DS_Store"), "");
        let old_projects = normalize_path(&old.join("projects"));

        // Each file moves, but none over one there: that one stays, and so
        // does the folder it is in.
        let moved = move_folders(&old, &new);
        assert_eq!(
            moved,
            [(
                old_projects.join("Moved.toml"),
                normalize_path(&new.join("projects/Moved.toml"))
            )]
        );
        assert_eq!(
            read(new.join("projects/Moved.toml")).as_deref(),
            Some("moved")
        );
        assert_eq!(read(old.join("projects/Moved.toml")), None);
        assert_eq!(read(new.join("projects/Kept.toml")).as_deref(), Some("new"));
        assert_eq!(read(old.join("projects/Kept.toml")).as_deref(), Some("old"));
        assert_eq!(
            read(new.join("classification_prompts/screen.toml")).as_deref(),
            Some("prompt")
        );
        // A folder left with only Finder's file in it is empty.
        assert!(!old.join("classification_prompts").exists());
        assert!(!new.join("classification_prompts/.DS_Store").exists());
        assert!(old.join("projects").is_dir());

        // Once the file is gone, the folders go, but not Documents.
        fs::remove_file(old.join("projects/Kept.toml")).unwrap();
        assert_eq!(move_folders(&old, &new), []);
        assert!(!old.exists());
        assert!(dir.path().join("Documents").is_dir());
        assert_eq!(move_folders(&old, &new), []);
    }

    #[test]
    fn a_copy_keeps_the_modification_time_and_writes_over_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let (from, to) = (dir.path().join("a.toml"), dir.path().join("b.toml"));
        fs::write(&from, "text").unwrap();
        let modified = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1 << 30);
        fs::File::options()
            .write(true)
            .open(&from)
            .unwrap()
            .set_modified(modified)
            .unwrap();
        copy_file(&from, &to).unwrap();
        assert_eq!(fs::read_to_string(&to).unwrap(), "text");
        assert_eq!(fs::metadata(&to).unwrap().modified().unwrap(), modified);

        fs::write(&to, "other").unwrap();
        assert!(copy_file(&from, &to).is_err());
        assert_eq!(fs::read_to_string(&to).unwrap(), "other");
    }
}
