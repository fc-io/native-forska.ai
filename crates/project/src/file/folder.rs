//! The projects in the app folders' `projects/`, each in a file named for
//! it: what Open Project… lists ([`list_projects`]), the name a new one is
//! offered ([`untitled_project_name`]), the file a name is kept in
//! ([`project_slug`], [`new_project_path`]), and the files a launch names
//! and renames ([`harmonize_projects`]).

use std::{
    collections::HashSet,
    io,
    path::{Path, PathBuf},
    time::SystemTime,
};

use db::Db;
use editor::atomic_write;

use super::{ProjectKey, new_project_layout};
use crate::{
    layout::Layout,
    slug::{free_path, is_named_for, slug},
};

/// The name a new project is offered, while no project has it.
pub const UNTITLED_PROJECT_NAME: &str = "Untitled Project";
/// The slug of a name nothing is left of.
const FALLBACK: &str = "project";
/// A project file's extension.
const EXTENSION: &str = "toml";

/// A project file in `projects/`, as Open Project… lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectEntry {
    pub path: PathBuf,
    /// The project's name, or the file's stem while it has none.
    pub name: String,
    /// When the file last changed.
    pub modified: Option<SystemTime>,
    /// Why the file isn't a project, if it isn't.
    pub error: Option<String>,
}

/// The stem of the file at `path`, its name without the extension.
pub fn file_stem(path: &Path) -> String {
    path.file_stem()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

/// What a project named `name` is called on the file system: its slug
/// ([`crate::slug`]), or "project" when nothing is left of it.
pub fn project_slug(name: &str) -> String {
    slug(name, FALLBACK)
}

/// Whether the file at `path` is named for the project name `name`: its
/// slug, or its slug numbered on.
pub fn is_named(path: &Path, name: &str) -> bool {
    is_named_for(&file_stem(path), &project_slug(name))
}

/// The file a project named `name` goes in, in `dir`: `<slug>.toml`, or
/// while another file has that name in any case, `<slug>-2.toml` and so
/// on. `own` is the project's file, if it has one, which doesn't count.
pub fn new_project_path(dir: &Path, name: &str, own: Option<&Path>) -> PathBuf {
    free_path(dir, &project_slug(name), EXTENSION, own, |_| false)
}

/// The project files in `dir`, most recently changed first, each by its
/// name, or its stem while it has none, or with why it isn't a project.
pub fn list_projects(dir: &Path) -> Vec<ProjectEntry> {
    let mut entries: Vec<ProjectEntry> = project_files(dir)
        .into_iter()
        .map(|path| {
            let modified = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
            let (name, error) = match super::read_project_file(&path) {
                Ok(layout) => (layout.name, None),
                Err(err) => (None, Some(err)),
            };
            ProjectEntry {
                name: name.unwrap_or_else(|| file_stem(&path)),
                path,
                modified,
                error,
            }
        })
        .collect();
    entries.sort_by(|a, b| {
        b.modified
            .cmp(&a.modified)
            .then_with(|| a.name.cmp(&b.name))
    });
    entries
}

/// The name a new project in `dir` is offered: "Untitled Project", or while
/// a project there is called that, in any case, "Untitled Project 2" and
/// so on.
pub fn untitled_project_name(dir: &Path) -> String {
    let taken: HashSet<String> = list_projects(dir)
        .into_iter()
        .map(|entry| entry.name.to_lowercase())
        .collect();
    (1..)
        .map(|n| match n {
            1 => UNTITLED_PROJECT_NAME.to_string(),
            n => format!("{UNTITLED_PROJECT_NAME} {n}"),
        })
        .find(|name| !taken.contains(&name.to_lowercase()))
        .expect("a free name")
}

/// Makes a new project named `name` in `dir`, in the file named for it
/// ([`new_project_path`]), with the layout a fresh 🔬 tab starts with, and
/// returns its path. Forgets what the journal `db` kept of a project in
/// that file before.
pub fn create_project(dir: &Path, name: &str, db: Option<&Db>) -> io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let path = new_project_path(dir, name, None);
    let layout = Layout {
        name: Some(name.to_string()),
        ..new_project_layout()
    };
    atomic_write(&path, layout.to_toml().as_bytes())?;
    if let Some(db) = db {
        super::forget_project(&ProjectKey::file(&path), db);
    }
    Ok(path)
}

/// Names and renames the project files in `dir`, as the app launches: a
/// file without a `name` is given its stem, written back, and a file not
/// named for its name ([`is_named`]) is renamed to its slug, if no other
/// file has that, in any case. A file the journal `db` holds edits for
/// that it doesn't is left alone, as is one that isn't a project. Returns
/// the files renamed, from and to, for what the journal keeps of them to
/// move with them ([`super::move_project`]).
pub fn harmonize_projects(dir: &Path, db: Option<&Db>) -> Vec<(PathBuf, PathBuf)> {
    let unwritten: HashSet<PathBuf> = db
        .map(|db| db.unwritten_documents())
        .unwrap_or_default()
        .into_iter()
        .filter_map(|document| document.path)
        .collect();
    let mut renamed = Vec::new();
    for path in project_files(dir) {
        if unwritten.contains(&path) {
            continue;
        }
        match harmonize(&path) {
            Ok(Some(to)) => renamed.push((path, to)),
            Ok(None) => {}
            Err(err) => eprintln!("forska: couldn't name {}: {err}", path.display()),
        }
    }
    renamed
}

/// Gives the project file at `path` its stem for a name, if it has none,
/// and renames it to its name's slug, if it isn't named for it and that is
/// free. Returns where it went, if it moved.
fn harmonize(path: &Path) -> io::Result<Option<PathBuf>> {
    let Ok(mut layout) = super::read_project_file(path) else {
        return Ok(None);
    };
    let stem = file_stem(path);
    if layout.name.is_none() {
        layout.name = Some(stem.clone());
        atomic_write(path, layout.to_toml().as_bytes())?;
    }
    let slug = project_slug(layout.name.as_deref().unwrap_or_default());
    // Numbered on is named for it; another case isn't.
    if stem == slug || (is_named_for(&stem, &slug) && stem == stem.to_lowercase()) {
        return Ok(None);
    }
    let dir = path.parent().unwrap_or(Path::new("."));
    let to = new_project_path(dir, &slug, Some(path));
    if file_stem(&to) != slug {
        return Ok(None);
    }
    std::fs::rename(path, &to)?;
    Ok(Some(to))
}

/// The `.toml` files in `dir`.
fn project_files(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && path
                    .extension()
                    .is_some_and(|extension| extension.eq_ignore_ascii_case(EXTENSION))
        })
        .map(|path| workspace::normalize_path(&path))
        .collect();
    files.sort();
    files
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn named(name: Option<&str>) -> String {
        Layout {
            name: name.map(String::from),
            ..new_project_layout()
        }
        .to_toml()
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn a_new_project_goes_in_the_file_named_for_it() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path().join("projects");
        let path = create_project(&dir, "Åsa's Ögon-studie", None).unwrap();
        assert_eq!(path, dir.join("asas-ogon-studie.toml"));
        let layout = super::super::read_project_file(&path).unwrap();
        assert_eq!(layout.name.as_deref(), Some("Åsa's Ögon-studie"));
        // A fresh 🔬 tab's rows, their names picked at random.
        let kinds =
            |layout: &Layout| -> Vec<_> { layout.rows().iter().map(|row| row.kind).collect() };
        assert_eq!(kinds(&layout), kinds(&new_project_layout()));
        assert!(
            std::fs::read_to_string(&path)
                .unwrap()
                .starts_with("name = ")
        );

        // Another of a name with the same slug, in any case, is numbered on.
        let second = create_project(&dir, "ASAS ogon studie", None).unwrap();
        assert_eq!(second, dir.join("asas-ogon-studie-2.toml"));
        // A name that is a device's on Windows isn't a file's.
        let device = create_project(&dir, "Aux", None).unwrap();
        assert_eq!(device, dir.join("aux-project.toml"));
    }

    #[test]
    fn a_new_project_is_offered_a_name_no_project_has() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        assert_eq!(untitled_project_name(dir), "Untitled Project");
        create_project(dir, "untitled project", None).unwrap();
        assert_eq!(untitled_project_name(dir), "Untitled Project 2");
        // A file without a name goes by its stem.
        std::fs::write(dir.join("Untitled Project 2.toml"), named(None)).unwrap();
        assert_eq!(untitled_project_name(dir), "Untitled Project 3");
    }

    #[test]
    fn open_project_lists_the_projects_by_name_newest_first() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        let old = dir.join("old.toml");
        std::fs::write(&old, named(Some("The Old One"))).unwrap();
        std::thread::sleep(Duration::from_millis(20));
        std::fs::write(dir.join("Stem Only.toml"), named(None)).unwrap();
        std::thread::sleep(Duration::from_millis(20));
        std::fs::write(dir.join("broken.toml"), "rows = [").unwrap();
        std::fs::write(dir.join("notes.md"), "not a project").unwrap();

        let entries = list_projects(dir);
        let listed: Vec<_> = entries
            .iter()
            .map(|entry| (entry.name.as_str(), entry.error.is_some()))
            .collect();
        assert_eq!(
            listed,
            [
                ("broken", true),
                ("Stem Only", false),
                ("The Old One", false)
            ]
        );
        assert_eq!(entries[2].path, old);
        assert!(entries[0].error.as_ref().unwrap().contains("line 1"));
    }

    #[test]
    fn a_launch_names_the_files_without_a_name_and_renames_the_rest() {
        let dir = tempfile::tempdir().unwrap();
        let dir = std::fs::canonicalize(dir.path()).unwrap();
        // From before projects had names.
        std::fs::write(dir.join("Untitled Project.toml"), named(None)).unwrap();
        // Named, but not for its name.
        std::fs::write(dir.join("trial.toml"), named(Some("Vitamin Trial"))).unwrap();
        // Named for it, numbered on.
        std::fs::write(dir.join("kept-2.toml"), named(Some("Kept"))).unwrap();
        // Its slug taken by another file.
        std::fs::write(dir.join("other.toml"), named(Some("Taken"))).unwrap();
        std::fs::write(dir.join("taken.toml"), named(Some("Taken"))).unwrap();
        // Not a project.
        std::fs::write(dir.join("Broken.toml"), "rows = [").unwrap();

        let renamed = harmonize_projects(&dir, None);
        assert_eq!(
            renamed,
            [
                (
                    dir.join("Untitled Project.toml"),
                    dir.join("untitled-project.toml")
                ),
                (dir.join("trial.toml"), dir.join("vitamin-trial.toml")),
            ]
        );
        assert_eq!(
            names(&dir),
            [
                "Broken.toml",
                "kept-2.toml",
                "other.toml",
                "taken.toml",
                "untitled-project.toml",
                "vitamin-trial.toml",
            ]
        );
        // The name is the file's stem, written back.
        let layout = super::super::read_project_file(&dir.join("untitled-project.toml")).unwrap();
        assert_eq!(layout.name.as_deref(), Some("Untitled Project"));
        assert_eq!(
            std::fs::read_to_string(dir.join("Broken.toml")).unwrap(),
            "rows = ["
        );
        // A second launch has nothing to do.
        assert!(harmonize_projects(&dir, None).is_empty());
    }
}
