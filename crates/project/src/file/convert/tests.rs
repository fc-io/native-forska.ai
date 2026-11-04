use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use super::{Trash, convert_file, convert_folder, is_json};
use crate::{
    ai_classifiers::prompt_file::{Answers, PromptFile, PromptFileGroup},
    file::{convert_project, project_path, read_project_file},
    layout::Layout,
};

/// Moves the file at `path` into the folder `trash`, made if need be, as a
/// trash would: what the tests set in place of the system's.
pub(crate) fn move_into(trash: &Path, path: &Path) -> Result<(), String> {
    std::fs::create_dir_all(trash).map_err(|err| err.to_string())?;
    let name = path.file_name().ok_or("no file name")?;
    std::fs::rename(path, trash.join(name)).map_err(|err| err.to_string())
}

/// A trash moving files into `dir`, and the files it took, in order.
fn trash_into(dir: PathBuf) -> (Trash, Arc<Mutex<Vec<PathBuf>>>) {
    let taken = Arc::new(Mutex::new(Vec::new()));
    let trash = Trash::new({
        let taken = taken.clone();
        move |path| {
            move_into(&dir, path)?;
            taken.lock().unwrap().push(path.to_path_buf());
            Ok(())
        }
    });
    (trash, taken)
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap()
}

/// A prompt file as the app wrote them before they were TOML.
const STUDY_DESIGN: &str = r#"{
  "version": 1,
  "id": "4530d7df-19f1-42ad-8d60-7d2e6498c29a",
  "heading": "Study Design Criteria",
  "group": "systematic_reviews",
  "created": "2026-10-10T21:13:52.858Z",
  "answers": {
    "kind": "custom",
    "options": [
      "include",
      "exclude"
    ]
  },
  "text": "Is it a trial?\r\n\r\nAnswer \"include\" if it is.\r\nKeep C:\\trials\\ and '''quotes'''."
}
"#;

/// A project file as the app wrote them before they were TOML: a new row
/// with a `null` kind, and an Analysis or transformation row with a `null` analysis.
const PROJECT: &str = r#"{
  "rows": [
    {
      "id": 1,
      "name": "1 Sources",
      "kind": "data_sources",
      "data_sources": [
        "/api/datasources/import/pubmed",
        "imported-file:not-a-source.ris"
      ]
    },
    {
      "id": 2,
      "name": "2 New",
      "kind": null
    },
    {
      "id": 3,
      "name": "3 Analysis",
      "kind": "ai_analysis",
      "analysis": null
    }
  ]
}
"#;

#[test]
fn a_folders_json_files_become_toml_once_and_go_to_the_trash() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("classification_prompts");
    std::fs::create_dir(&folder).unwrap();
    let write = |name: &str, text: &str| std::fs::write(folder.join(name), text).unwrap();
    write("study-design-criteria.json", STUDY_DESIGN);
    write(
        "no-id.json",
        r#"{"heading": "No id", "text": "One line", "note": "dropped"}"#,
    );
    // Already converted: the TOML is never written over, and the JSON
    // stays.
    write("kept.json", r#"{"text": "Old"}"#);
    write("kept.toml", "text = \"Mine\"\n");
    // Not a prompt, or a later version: it stays as it is.
    write("broken.json", "{ \"text\": ");
    write("later.json", r#"{"version": 2, "text": "Later"}"#);
    write(".hidden.json", r#"{"text": "Hidden"}"#);
    write("notes.txt", "{}");

    let (trash, taken) = trash_into(dir.path().join("Trash"));
    let written = convert_folder(&folder, PromptFile::convert_json, &trash);
    assert_eq!(
        written,
        [
            folder.join("no-id.toml"),
            folder.join("study-design-criteria.toml")
        ]
    );
    assert_eq!(
        *taken.lock().unwrap(),
        [
            folder.join("no-id.json"),
            folder.join("study-design-criteria.json")
        ]
    );
    assert_eq!(
        names(&dir.path().join("Trash")),
        ["no-id.json", "study-design-criteria.json"]
    );
    assert_eq!(
        names(&folder),
        [
            ".hidden.json",
            "broken.json",
            "kept.json",
            "kept.toml",
            "later.json",
            "no-id.toml",
            "notes.txt",
            "study-design-criteria.toml",
        ]
    );
    assert_eq!(read(&folder.join("kept.toml")), "text = \"Mine\"\n");

    // Every field as it was, the text's line breaks `\n`, on lines of its
    // own, as a basic string since it has `'''` in it.
    let toml = read(&folder.join("study-design-criteria.toml"));
    let file = PromptFile::parse(&toml).unwrap();
    let json = PromptFile::parse_json(STUDY_DESIGN).unwrap();
    assert_eq!(file, json);
    assert_eq!(file.id(), Some("4530d7df-19f1-42ad-8d60-7d2e6498c29a"));
    assert_eq!(file.heading, "Study Design Criteria");
    assert_eq!(file.group, PromptFileGroup::SystematicReviews);
    assert_eq!(file.created.as_deref(), Some("2026-10-10T21:13:52.858Z"));
    assert_eq!(
        file.answers,
        Answers::Custom {
            options: vec!["include".into(), "exclude".into()]
        }
    );
    assert_eq!(
        file.text,
        "Is it a trial?\n\nAnswer \"include\" if it is.\nKeep C:\\trials\\ and '''quotes'''."
    );
    assert!(
        toml.contains("text = \"\"\"\nIs it a trial?\n\nAnswer \"include\" if it is.\n"),
        "{toml}"
    );
    let file = PromptFile::parse(&read(&folder.join("no-id.toml"))).unwrap();
    assert_eq!((file.id(), file.text.as_str()), (None, "One line"));

    // Again, there is nothing left to convert.
    assert!(convert_folder(&folder, PromptFile::convert_json, &trash).is_empty());
    assert_eq!(taken.lock().unwrap().len(), 2);
}

#[test]
fn a_json_project_becomes_the_same_layout_in_toml() {
    let dir = tempfile::tempdir().unwrap();
    let projects = dir.path().join("projects");
    std::fs::create_dir(&projects).unwrap();
    let json = projects.join("Review.json");
    std::fs::write(&json, PROJECT).unwrap();
    // A trash that fails leaves the JSON file where it is.
    let trash = Trash::new(|_| Err("no trash here".into()));
    let written = convert_folder(&projects, convert_project, &trash);
    let toml = projects.join("Review.toml");
    assert_eq!(written, std::slice::from_ref(&toml));
    assert!(json.exists());

    let layout = read_project_file(&toml).unwrap();
    assert_eq!(Layout::parse_json(PROJECT), Ok(layout.clone()));
    let rows = layout.rows();
    assert_eq!(rows[1].kind, None);
    assert_eq!(rows[2].analysis, None);
    assert_eq!(
        rows[0].data_sources.as_deref(),
        Some(
            [
                "/api/datasources/import/pubmed".to_string(),
                "imported-file:not-a-source.ris".to_string()
            ]
            .as_slice()
        )
    );
    // Nothing is none in TOML: a field that is none is left out.
    let text = read(&toml);
    assert!(
        !text.contains("null") && !text.contains("analysis ="),
        "{text}"
    );
    assert_eq!(text, layout.to_toml());
}

#[test]
fn a_json_project_opens_as_the_toml_beside_it() {
    let dir = tempfile::tempdir().unwrap();
    let json = dir.path().join("Review.json");
    std::fs::write(&json, PROJECT).unwrap();
    let toml = dir.path().join("Review.toml");

    // Converted the first time, the JSON file left as it was; the TOML
    // after that, never written over.
    assert_eq!(project_path(&json), Ok(toml.clone()));
    assert_eq!(read(&json), PROJECT);
    std::fs::write(&toml, read(&toml).replace("1 Sources", "Mine")).unwrap();
    assert_eq!(project_path(&json), Ok(toml.clone()));
    assert!(read(&toml).contains("Mine"));
    assert_eq!(project_path(&toml), Ok(toml.clone()));

    // A JSON file that isn't a project says why, and nothing is written.
    let broken = dir.path().join("Broken.json");
    std::fs::write(&broken, r#"{"rows": [{"id": 1, "kind": "ai_classifier"}]}"#).unwrap();
    assert!(
        project_path(&broken).is_err_and(|err| err.contains("the first row is the data sources'"))
    );
    assert!(!dir.path().join("Broken.toml").exists());
    assert!(convert_file(&json, convert_project).is_err_and(|err| err.contains("there already")));
}

#[test]
fn only_visible_json_files_are_converted() {
    assert!(is_json(Path::new("/p/Review.json")));
    assert!(!is_json(Path::new("/p/.Review.json.tmp")));
    assert!(!is_json(Path::new("/p/.hidden.json")));
    assert!(!is_json(Path::new("/p/Review.toml")));
}
