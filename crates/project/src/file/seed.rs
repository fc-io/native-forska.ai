//! The projects the app seeds the app folders' `projects/` with: those a
//! Compare row compared with in builds before, from a catalogue in the
//! code, as project files of their own, each answering the sample
//! articles as it did on the local server ([`SEEDED_PROJECTS`]): "cov 8 |
//! opus 5.5 load test 26-10-23", whose AI Classifiers judged with Claude
//! Opus 5.5, "Human screening", the reviewers' decisions, and "Conflict
//! resolutions", which settled where the AI and the human screening
//! disagreed.
//!
//! Each is written once, as the app launches, into a `projects/` that is
//! new or already there, unless a file there has its name, and recorded in
//! `seeded_projects.toml` beside the folder, so a project the user deletes
//! doesn't come back ([`seed_projects`]).

use std::{
    io,
    path::{Path, PathBuf},
};

use editor::atomic_write;
use serde::{Deserialize, Serialize};

use crate::layout::Layout;

/// The record of the projects seeded, in the app folders.
pub const SEEDED_RECORD: &str = "seeded_projects.toml";

/// The projects seeded, each by the stem of its file and its TOML.
pub const SEEDED_PROJECTS: [(&str, &str); 3] = [
    (
        "cov-8-opus-5-5-load-test-26-10-23",
        include_str!("seed/cov-8-opus-5-5-load-test-26-10-23.toml"),
    ),
    ("human-screening", include_str!("seed/human-screening.toml")),
    (
        "conflict-resolutions",
        include_str!("seed/conflict-resolutions.toml"),
    ),
];

/// What `seeded_projects.toml` holds: the stems of the projects seeded.
#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Record {
    #[serde(default)]
    projects: Vec<String>,
}

/// The seeded projects' layouts, each with the stem of its file.
pub fn seeded_layouts() -> Vec<(&'static str, Layout)> {
    SEEDED_PROJECTS
        .iter()
        .map(|(stem, text)| (*stem, Layout::parse(text).expect("a seeded project parses")))
        .collect()
}

/// Writes each seeded project not yet recorded in `root`'s
/// `seeded_projects.toml` into `projects`, unless a file there has its
/// name, and records it. Returns the files written.
pub fn seed_projects(root: &Path, projects: &Path) -> io::Result<Vec<PathBuf>> {
    let record_path = root.join(SEEDED_RECORD);
    let mut record: Record = match std::fs::read_to_string(&record_path) {
        Ok(text) => toml::from_str(&text).map_err(io::Error::other)?,
        Err(err) if err.kind() == io::ErrorKind::NotFound => Record::default(),
        Err(err) => return Err(err),
    };
    let mut written = Vec::new();
    for (stem, text) in SEEDED_PROJECTS {
        if record.projects.iter().any(|seeded| seeded == stem) {
            continue;
        }
        let path = projects.join(format!("{stem}.toml"));
        if !path.exists() {
            std::fs::create_dir_all(projects)?;
            atomic_write(&path, text.as_bytes())?;
            written.push(path);
        }
        record.projects.push(stem.to_string());
    }
    if !written.is_empty() || !record_path.exists() {
        let text = toml::to_string_pretty(&record).map_err(io::Error::other)?;
        atomic_write(&record_path, text.as_bytes())?;
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_seeded_projects_are_layouts_written_as_the_app_writes_them() {
        for (stem, text) in SEEDED_PROJECTS {
            let layout = Layout::parse(text).unwrap();
            assert_eq!(layout.to_toml(), text, "{stem}");
            let name = layout.name.as_deref().unwrap();
            assert_eq!(crate::file::project_slug(name), stem);
        }
    }

    #[test]
    fn projects_are_seeded_once_and_a_deleted_one_stays_deleted() {
        let root = tempfile::tempdir().unwrap();
        let projects = root.path().join("projects");
        std::fs::create_dir_all(&projects).unwrap();
        // A file of a seeded project's name is left alone.
        std::fs::write(projects.join("human-screening.toml"), "mine").unwrap();
        let written = seed_projects(root.path(), &projects).unwrap();
        assert_eq!(written.len(), 2);
        let read = |stem: &str| std::fs::read_to_string(projects.join(format!("{stem}.toml")));
        assert_eq!(read("human-screening").unwrap(), "mine");
        assert_eq!(read("conflict-resolutions").unwrap(), SEEDED_PROJECTS[2].1);
        std::fs::remove_file(projects.join("conflict-resolutions.toml")).unwrap();
        std::fs::remove_file(projects.join("human-screening.toml")).unwrap();
        assert!(seed_projects(root.path(), &projects).unwrap().is_empty());
        assert!(read("conflict-resolutions").is_err());
        assert!(read("human-screening").is_err());
        let record = std::fs::read_to_string(root.path().join(SEEDED_RECORD)).unwrap();
        assert!(
            record.contains("cov-8-opus-5-5-load-test-26-10-23"),
            "{record}"
        );
    }
}
