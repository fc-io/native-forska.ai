//! The projects a Compare row can compare with: the user's, the files in
//! the app folders' `projects/` but the open one's, each as its rows make
//! it ([`compare_project`]), or without app folders, as in tests, the
//! seeded projects ([`crate::file::seed`]); and "Import Project…", which
//! writes a file picked into `projects/` as a project ([`import_project`]).

use std::{
    collections::HashMap,
    io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::SystemTime,
};

use editor::atomic_write;
use gpui_kit::App;

use super::{Answers, CompareProject, ProjectKind};
use crate::{
    app_folders::AppFolders,
    branches::Tree,
    data_sources::SAMPLE_IMPORT_ROUTES,
    file::{file_stem, new_project_path, read_project_file, seeded_layouts},
    human_classifiers::{HumanBox, HumanKind, JudgeRow, Judging, Resolver},
    layout::{Layout, LayoutRow},
    level::LevelKind,
    setup::ProjectSetup,
};

/// The stems of the seeded projects' files, which Compare knows them by.
pub const OPUS_PROJECT: &str = "cov-8-opus-5-5-load-test-26-10-23";
pub const HUMAN_SCREENING: &str = "human-screening";
pub const CONFLICT_RESOLUTIONS: &str = "conflict-resolutions";

/// The ids of the catalogue builds before compared with, each with the
/// stem of the file its project is now seeded in.
pub const LEGACY_IDS: [(&str, &str); 3] = [
    ("cov8-opus", OPUS_PROJECT),
    ("human-screening", HUMAN_SCREENING),
    ("conflict-resolutions", CONFLICT_RESOLUTIONS),
];

/// The id a `compare_with` id stands for: an id of the catalogue of builds
/// before as the stem of the file its project is seeded in, and any other
/// as it is.
pub fn current_id(id: &str) -> &str {
    LEGACY_IDS
        .iter()
        .find(|(legacy, _)| *legacy == id)
        .map_or(id, |(_, stem)| stem)
}

/// The project `layout`, kept in the file whose stem is `id`, as Compare
/// shows and compares it: of the kind its rows make it, a conflict
/// resolution if it has a conflict resolution box, a human screening if it
/// has a human screening box, and otherwise an AI project, answering as
/// that last box, or AI Classifier row, does (see [`JudgeRow::verdict`]).
/// Its rows are those of each set's first tab.
pub fn compare_project(id: &str, layout: &Layout) -> CompareProject {
    let first_tabs = layout.first_tabs();
    let judges: Vec<JudgeRow> = first_tabs.iter().filter_map(JudgeRow::of_layout).collect();
    // Its rows, as its card's notes say them.
    let rows = format!(
        "Rows: {}",
        first_tabs
            .iter()
            .map(|row| match row.name.trim() {
                "" => row.kind.map_or("New row", LevelKind::label),
                name => name,
            })
            .collect::<Vec<_>>()
            .join(" \u{2192} ")
    );
    let last_human = |kind: HumanKind| {
        judges.iter().rposition(
            |judge| matches!(&judge.judging, Judging::Human(human, _) if human.kind == kind),
        )
    };
    let (kind, at) = match (
        last_human(HumanKind::ConflictResolution),
        last_human(HumanKind::Screening),
    ) {
        (Some(at), _) => (ProjectKind::ConflictResolution, Some(at)),
        (None, Some(at)) => (ProjectKind::Human, Some(at)),
        (None, None) => (
            ProjectKind::Ai,
            judges
                .iter()
                .rposition(|judge| matches!(judge.judging, Judging::Ai { .. })),
        ),
    };
    let (model, judged_by) = match at.map(|at| &judges[at].judging) {
        Some(Judging::Ai { model, prompts }) => {
            let plural = if *prompts == 1 { "" } else { "s" };
            (model.clone(), format!("{prompts} prompt{plural}"))
        }
        Some(Judging::Human(human, _)) if human.kind == HumanKind::Screening => {
            let reviewers = human.reviewer_names().len();
            let plural = if reviewers == 1 { "" } else { "s" };
            (None, format!("{reviewers} reviewer{plural}"))
        }
        Some(Judging::Human(human, _)) => {
            let by = human.resolved_by.unwrap_or_default().label();
            (None, format!("Resolved by {}", by.to_lowercase()))
        }
        None => (None, "No judges yet".to_string()),
    };
    CompareProject {
        id: id.to_string().into(),
        name: layout.name.clone().unwrap_or_else(|| id.to_string()).into(),
        kind,
        model,
        content: "Title + abstract".into(),
        judged_by: judged_by.into(),
        notes: Some(rows.into()),
        file: None,
        answers: Answers::Judges {
            judges: Arc::new(judges),
            at,
        },
    }
}

/// The projects of the files read before, by path, with when they changed,
/// so that a page drawn again reads only those that changed.
static READ: Mutex<Option<ReadProjects>> = Mutex::new(None);

/// Each project file read, by path: when it changed, and its project, if
/// it is one.
type ReadProjects = HashMap<PathBuf, (Option<SystemTime>, Option<CompareProject>)>;

/// The projects a Compare row can compare with: those in the app folders'
/// `projects/` but the file `own`, by name; a file that isn't a project
/// left out. Without app folders, the seeded projects.
pub fn listed_projects(cx: &App, own: Option<&Path>) -> Vec<CompareProject> {
    let Some(folders) = AppFolders::global(cx) else {
        return seeded_projects();
    };
    let dir = folders.projects();
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut read = READ.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let read = read.get_or_insert_with(HashMap::new);
    let mut projects: Vec<CompareProject> = entries
        .flatten()
        .map(|entry| workspace::normalize_path(&entry.path()))
        .filter(|path| {
            path.extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("toml"))
                && own.is_none_or(|own| workspace::normalize_path(own) != *path)
        })
        .filter_map(|path| {
            let modified = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
            if let Some((when, project)) = read.get(&path)
                && *when == modified
            {
                return project.clone();
            }
            let project = read_project_file(&path)
                .ok()
                .map(|layout| compare_project(&file_stem(&path), &layout));
            read.insert(path, (modified, project.clone()));
            project
        })
        .collect();
    projects.sort_by_key(|project| project.name.to_lowercase());
    projects
}

/// The projects a Compare row of `setup` can compare with (see
/// [`listed_projects`]): all but its own project's.
pub fn listed_for(setup: &ProjectSetup, cx: &App) -> Vec<CompareProject> {
    let own = setup
        .layout
        .read(cx)
        .text()
        .read(cx)
        .path()
        .map(Path::to_path_buf);
    listed_projects(cx, own.as_deref())
}

/// The seeded projects (see [`crate::file::seed`]), by name.
pub fn seeded_projects() -> Vec<CompareProject> {
    let mut projects: Vec<CompareProject> = seeded_layouts()
        .iter()
        .map(|(stem, layout)| compare_project(stem, layout))
        .collect();
    projects.sort_by_key(|project| project.name.to_lowercase());
    projects
}

/// Writes the file at `path` into `dir` as a project, as "Import Project…"
/// does, and returns the project file: a forska.ai project, as it is, or
/// another file as a project of the kind its name says (see
/// [`ProjectKind::of_file`]), named for the file: the sample's data
/// sources, then a human screening or a conflict resolution whose
/// decisions come from the file, or an AI Classifier row whose model is
/// the file's, which the sample has no answers of.
pub fn import_project(dir: &Path, path: &Path) -> io::Result<PathBuf> {
    let stem = file_stem(path);
    let read = read_project_file(path).or_else(|_| {
        let text = std::fs::read_to_string(path).map_err(|err| err.to_string())?;
        Layout::parse_json(&text)
    });
    let file = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned());
    let layout = match read {
        Ok(layout) => layout,
        Err(_) => imported_layout(&stem, ProjectKind::of_file(path), file),
    };
    let name = layout.name.clone().unwrap_or_else(|| stem.clone());
    let layout = Layout {
        name: Some(name.clone()),
        ..layout
    };
    std::fs::create_dir_all(dir)?;
    let to = new_project_path(dir, &name, None);
    atomic_write(&to, layout.to_toml().as_bytes())?;
    Ok(to)
}

/// The layout of a project of `kind` imported from `file`, named `name`.
fn imported_layout(name: &str, kind: ProjectKind, file: Option<String>) -> Layout {
    let row = |id: usize, name: &str, kind: LevelKind| LayoutRow {
        id,
        name: name.into(),
        kind: Some(kind),
        data_sources: None,
        date_ranges: None,
        prompts: None,
        model: None,
        analysis: None,
        match_by: None,
        compare_with: None,
        keep: None,
        imported_projects: None,
        human: None,
    };
    let sources = LayoutRow {
        data_sources: Some(
            SAMPLE_IMPORT_ROUTES
                .iter()
                .map(|(_, route)| route.to_string())
                .collect(),
        ),
        ..row(1, "Sample sources", LevelKind::DataSources)
    };
    let human = |kind| HumanBox {
        file: file.clone(),
        resolved_by: (kind == HumanKind::ConflictResolution).then_some(Resolver::default()),
        ..HumanBox::new(kind)
    };
    let (row_kind, row_name, model, human) = match kind {
        ProjectKind::Ai => (
            LevelKind::AiClassifiers,
            "Imported judgments",
            file.as_ref().map(|file| format!("Imported from {file}")),
            None,
        ),
        ProjectKind::Human => (
            LevelKind::HumanClassifiers,
            "Imported decisions",
            None,
            Some(human(HumanKind::Screening)),
        ),
        ProjectKind::ConflictResolution => (
            LevelKind::HumanClassifiers,
            "Imported resolutions",
            None,
            Some(human(HumanKind::ConflictResolution)),
        ),
    };
    let judges = LayoutRow {
        date_ranges: None,
        prompts: (row_kind == LevelKind::AiClassifiers).then(Vec::new),
        model,
        human,
        ..row(2, row_name, row_kind)
    };
    Layout {
        name: Some(name.to_string()),
        tree: Tree::new(vec![sources, judges]),
    }
}
