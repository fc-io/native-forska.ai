use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use editor::AUTOSAVE_DELAY;
use gpui_kit::{AppContext as _, Entity, TestAppContext};

use super::{
    Answers, PROMPT_CREATE, PROMPT_EDIT, Prompt, PromptFile, PromptFileGroup, PromptLibrary, SETTLE,
};
use crate::{
    ai_classifiers::Prompts,
    file::{
        ProjectKey, WRITE_INTERVAL,
        convert::{Trash, tests::move_into},
        read_project,
    },
    layout::{Layout, LayoutRow},
    tree::TreeItem,
};

/// The id of the first sample prompt, "Study Design Criteria".
const FIRST: &str = "4530d7df-19f1-42ad-8d60-7d2e6498c29a";
/// The id of a prompt written into a folder by hand.
const ALPHA: &str = "0199f6d2-5d4e-7a3b-9c1d-2e3f4a5b6c7d";

/// The library kept in `dir`, opened as on launch, its first writes done.
/// Its folder watcher's thread may wake the test. JSON files converted go
/// to a `.trash` folder beside `dir`, unless the test set a trash.
fn open(cx: &mut TestAppContext, dir: &Path) -> Entity<PromptLibrary> {
    cx.executor().allow_parking();
    if !cx.update(|cx| cx.has_global::<Trash>()) {
        let trash = dir.with_extension("trash");
        cx.update(|cx| Trash::new(move |path| move_into(&trash, path)).set_global(cx));
    }
    let library = cx.new(|cx| PromptLibrary::open(dir.to_path_buf(), cx));
    cx.run_until_parked();
    library
}

/// Lets the writes due land.
fn land(cx: &mut TestAppContext) {
    cx.executor().advance_clock(WRITE_INTERVAL);
    cx.run_until_parked();
}

/// The names of the files in `dir`, in order.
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

/// A prompt file's text, as one might write it.
fn prompt_text(id: Option<&str>, heading: &str, created: &str, text: &str) -> String {
    PromptFile {
        version: 1,
        id: id.map(Into::into),
        heading: heading.into(),
        group: PromptFileGroup::Prompts,
        created: Some(created.into()),
        answers: Answers::YesNo,
        text: text.into(),
    }
    .to_toml()
}

/// A project's text: a data sources row and an AI Classifier row
/// including `prompts`.
fn project_text(prompts: &[&str]) -> String {
    let prompts: Vec<String> = prompts.iter().map(|id| format!("\"{id}\"")).collect();
    format!(
        r#"[[rows]]
id = 1
name = "Sources"
kind = "data_sources"

[[rows]]
id = 2
name = "Screen"
kind = "ai_classifier"
prompts = [{}]
"#,
        prompts.join(", ")
    )
}

fn headings(library: &Entity<PromptLibrary>, cx: &TestAppContext) -> Vec<String> {
    library.read_with(cx, |library, _| {
        library
            .prompts()
            .iter()
            .map(|prompt| prompt.title().to_string())
            .collect()
    })
}

#[gpui_kit::test]
fn the_first_launch_fills_the_folder_with_the_sample_and_the_outboxs_prompts(
    cx: &mut TestAppContext,
) {
    let dir = tempfile::tempdir().unwrap();
    // What the outbox held from before there were prompt files: a prompt
    // added and an edit to a sample prompt.
    let db = db::Db::open(&dir.path().join("forska.db")).unwrap();
    let added = "0199f6d2-0000-7000-8000-000000000001";
    let created = format!(
        r#"{{"id": "{added}", "originalText": "Is it a trial?", "promptHeading": "Trials",
            "type": "'yes' | 'no'", "createdAt": "2026-10-20T10:00:00+02:00",
            "linkedToCovidenceProject": false}}"#
    );
    db.enqueue_mutation(PROMPT_CREATE, added, created);
    let edit = format!(
        r#"{{"id": "{FIRST}", "prompt_heading": "Design", "type": "'include' | 'exclude'",
            "original_text": "Edited."}}"#
    );
    db.enqueue_mutation(PROMPT_EDIT, FIRST, edit);
    db.flush(Duration::from_secs(5));
    cx.update(|cx| db.clone().set_global(cx));

    let user = dir.path().join("forska.ai");
    let folder = user.join("classification_prompts");
    let library = open(cx, &folder);
    let sample = PromptLibrary::sample().prompts().len();
    let prompts = library.read_with(cx, |library, _| library.prompts().clone());
    assert_eq!(prompts.len(), sample + 1);
    // The prompt added is the newest.
    assert_eq!(prompts[0].id.as_ref(), added);
    assert_eq!(prompts[0].heading.as_deref(), Some("Trials"));
    let first = prompts.iter().find(|prompt| prompt.id == FIRST).unwrap();
    assert_eq!(first.heading.as_deref(), Some("Design"));
    assert_eq!(first.answer_type.as_deref(), Some("'include' | 'exclude'"));
    assert_eq!(first.text.as_ref(), "Edited.");

    // A file each, named by its heading, and nothing else in the user
    // folder: the folder they were written to first was renamed into
    // place.
    let files = names(&folder);
    assert_eq!(files.len(), sample + 1);
    for name in [
        "trials.toml",
        "other-criteria.toml",
        "other-criteria-2.toml",
    ] {
        assert!(files.iter().any(|file| file == name), "{name}");
    }
    assert_eq!(names(&user), ["classification_prompts"]);
    let path = library.read_with(cx, |library, _| library.path(FIRST).unwrap().to_path_buf());
    // Named by the heading it had when its file was made, the outbox's.
    assert_eq!(path, folder.join("design.toml"));
    let file = PromptFile::parse(&read(&path)).unwrap();
    assert_eq!(file.id(), Some(FIRST));
    assert_eq!(
        file.answers,
        Answers::Custom {
            options: vec!["include".into(), "exclude".into()]
        }
    );
    assert_eq!(file.group, PromptFileGroup::SystematicReviews);
    assert_eq!(file.created.as_deref(), Some("2026-10-10T21:13:52.858Z"));

    // Opened again, the files are the prompts, as they were, and the
    // outbox applies no more.
    let later = format!(r#"{{"id": "{FIRST}", "original_text": "Later."}}"#);
    db.enqueue_mutation(PROMPT_EDIT, FIRST, later);
    db.flush(Duration::from_secs(5));
    let again = open(cx, &folder);
    let reopened = again.read_with(cx, |library, _| library.prompts().clone());
    assert_eq!(reopened, prompts);
}

#[gpui_kit::test]
fn the_json_prompts_of_a_folder_are_converted_to_toml_as_it_loads(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("classification_prompts");
    std::fs::create_dir(&folder).unwrap();
    let write = |name: &str, text: &str| std::fs::write(folder.join(name), text).unwrap();
    write(
        "alpha.json",
        &format!(
            r#"{{"version": 1, "id": "{ALPHA}", "heading": "Alpha", "created": "2026-10-01",
                "answers": {{"kind": "yes_no"}}, "text": "A?\r\nReally?"}}"#
        ),
    );
    // A JSON file with a TOML one of its name stays, and the TOML is the
    // prompt.
    write("beta.json", r#"{"text": "Old"}"#);
    write(
        "beta.toml",
        "heading = \"Beta\"\ncreated = \"2026-10-02\"\ntext = \"B?\"\n",
    );

    let library = open(cx, &folder);
    assert_eq!(headings(&library, cx), ["Beta", "Alpha"]);
    let alpha = library.read_with(cx, |library, _| library.prompt(ALPHA).cloned().unwrap());
    assert_eq!(alpha.text.as_ref(), "A?\nReally?");
    assert_eq!(alpha.answer_type.as_deref(), Some("'yes' | 'no'"));
    assert_eq!(names(&folder), ["alpha.toml", "beta.json", "beta.toml"]);
    assert_eq!(names(&folder.with_extension("trash")), ["alpha.json"]);
    let path = library.read_with(cx, |library, _| library.path(ALPHA).unwrap().to_path_buf());
    assert_eq!(path, folder.join("alpha.toml"));
    assert!(read(&path).contains("text = '''\nA?\nReally?'''\n"));
}

#[gpui_kit::test]
fn a_folder_that_is_there_is_never_filled_again(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let library = open(cx, dir.path());
    land(cx);
    assert!(library.read_with(cx, |library, _| library.prompts().is_empty()));
    assert!(names(dir.path()).is_empty());
}

#[gpui_kit::test]
fn a_folder_loads_its_prompts_skips_what_isnt_one_and_gives_ids_to_files_without(
    cx: &mut TestAppContext,
) {
    let dir = tempfile::tempdir().unwrap();
    let path = |name: &str| dir.path().join(name);
    let write = |name: &str, text: &str| std::fs::write(path(name), text).unwrap();
    write(
        "alpha.toml",
        &prompt_text(Some(ALPHA), "Alpha", "2026-10-01", "A?"),
    );
    write("broken.toml", "heading = ");
    write(
        "gamma.toml",
        "heading = \"Gamma\"\ncreated = \"2026-10-03\"\ntext = \"C?\"\n",
    );
    // A copy of alpha.toml, as the Finder makes one: its id is alpha's.
    write(
        "delta.toml",
        &prompt_text(Some(ALPHA), "Delta", "2026-10-02", "D?"),
    );
    write("later.toml", "version = 2\ntext = \"E?\"\n");
    write("notes.txt", "not a prompt");
    write(
        ".hidden.toml",
        &prompt_text(None, "Hidden", "2026-10-04", "H?"),
    );
    let broken = read(&path("broken.toml"));
    let later = read(&path("later.toml"));

    // Newest first; the files that aren't prompts skipped.
    let library = open(cx, dir.path());
    assert_eq!(headings(&library, cx), ["Gamma", "Delta", "Alpha"]);
    let ids = library.read_with(cx, |library, _| {
        library
            .prompts()
            .iter()
            .map(|prompt| prompt.id.to_string())
            .collect::<Vec<_>>()
    });
    // alpha.toml keeps its id, the first file by name to have it; the
    // others get new ones, written back.
    assert_eq!(ids[2], ALPHA);
    assert!(ids[0] != ALPHA && ids[1] != ALPHA && ids[0] != ids[1]);
    land(cx);
    for (name, id) in [("gamma.toml", &ids[0]), ("delta.toml", &ids[1])] {
        let file = PromptFile::parse(&read(&path(name))).unwrap();
        assert_eq!(file.id(), Some(id.as_str()), "{name}");
    }
    assert_eq!(
        PromptFile::parse(&read(&path("gamma.toml")))
            .unwrap()
            .heading,
        "Gamma"
    );
    // What isn't a prompt is never written to.
    assert_eq!(read(&path("broken.toml")), broken);
    assert_eq!(read(&path("later.toml")), later);
    assert!(library.read_with(cx, |library, cx| library.is_written(cx)));

    // A file whose id is taken out keeps the one it had.
    write(
        "gamma.toml",
        "heading = \"Gamma\"\ncreated = \"2026-10-03\"\ntext = \"C!\"\n",
    );
    library
        .update(cx, |library, cx| library.reread(cx))
        .detach();
    land(cx);
    let file = PromptFile::parse(&read(&path("gamma.toml"))).unwrap();
    assert_eq!(
        (file.id(), file.text.as_str()),
        (Some(ids[0].as_str()), "C!")
    );
    assert_eq!(headings(&library, cx), ["Gamma", "Delta", "Alpha"]);
}

#[gpui_kit::test]
fn edits_and_new_prompts_write_their_files(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let alpha = dir.path().join("alpha.toml");
    std::fs::write(
        &alpha,
        prompt_text(Some(ALPHA), "Alpha", "2026-10-01", "A?"),
    )
    .unwrap();
    let library = open(cx, dir.path());
    let before = read(&alpha);

    // An edit is written once the interval has passed, however many come
    // meanwhile, to the file it was in, whatever the heading.
    let edit = |text: &str, cx: &mut TestAppContext| {
        library.update(cx, |library, cx| {
            library.edit(ALPHA, "Renamed", "'yes' | 'no' | 'unsure'", text, cx)
        });
        cx.run_until_parked();
    };
    edit("Newer?", cx);
    cx.executor().advance_clock(WRITE_INTERVAL / 2);
    edit("Newest?", cx);
    assert_eq!(read(&alpha), before);
    cx.executor().advance_clock(WRITE_INTERVAL / 2);
    cx.run_until_parked();
    let file = PromptFile::parse(&read(&alpha)).unwrap();
    assert_eq!(
        (file.heading.as_str(), &file.answers, file.text.as_str()),
        ("Renamed", &Answers::YesNoUnsure, "Newest?")
    );
    assert_eq!(file.created.as_deref(), Some("2026-10-01"));
    assert_eq!(names(dir.path()), ["alpha.toml"]);

    // New prompts come first, each in a file named by its heading.
    let add = |id: &str, cx: &mut TestAppContext| {
        let prompt = Prompt {
            id: id.to_string().into(),
            heading: Some("Comparator Criteria".into()),
            answer_type: Some("1 <= number.integer <= 5".into()),
            text: "How comparable are the groups?".into(),
            created: None,
            covidence: false,
        };
        let created = "2026-10-23T10:00:00+02:00".to_string();
        library.update(cx, |library, cx| library.add(prompt, created, cx));
    };
    add("new-1", cx);
    add("new-2", cx);
    let first = library.read_with(cx, |library, _| library.prompts()[0].clone());
    assert_eq!(first.id.as_ref(), "new-2");
    assert_eq!(first.created.as_deref(), Some("2026-10-23"));
    land(cx);
    assert_eq!(
        names(dir.path()),
        [
            "alpha.toml",
            "comparator-criteria-2.toml",
            "comparator-criteria.toml"
        ]
    );
    let file = PromptFile::parse(&read(&dir.path().join("comparator-criteria.toml"))).unwrap();
    assert_eq!(file.id(), Some("new-1"));
    assert_eq!(
        file.answers,
        Answers::Range {
            from: Some(1),
            to: Some(5)
        }
    );
    assert!(library.read_with(cx, |library, cx| library.is_written(cx)));
}

#[gpui_kit::test]
fn every_project_shows_the_one_library_and_includes_its_own_prompts(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("classification_prompts");
    std::fs::create_dir(&folder).unwrap();
    let alpha = folder.join("alpha.toml");
    std::fs::write(
        &alpha,
        prompt_text(Some(ALPHA), "Alpha", "2026-10-01", "A?"),
    )
    .unwrap();
    let library = open(cx, &folder);
    cx.update(|cx| PromptLibrary::set_global(library.clone(), cx));

    // Two projects, the first including the prompt.
    let project = |name: &str, prompts: &[&str], cx: &mut TestAppContext| {
        let layout = Layout::parse(&project_text(prompts)).unwrap();
        let path = dir.path().join(name);
        std::fs::write(&path, layout.to_toml()).unwrap();
        let item = cx.new(|cx| {
            TreeItem::for_project(read_project(ProjectKey::file(&path), None).unwrap(), cx)
        });
        cx.run_until_parked();
        item.read_with(cx, |item, _| item.ai_classifiers().clone())
    };
    let (a, b): (Entity<Prompts>, Entity<Prompts>) =
        (project("a.toml", &[ALPHA], cx), project("b.toml", &[], cx));
    assert!(a.read_with(cx, |a, _| a.is_included(2, ALPHA)));
    assert!(!b.read_with(cx, |b, _| b.is_included(2, ALPHA)));

    // An edit in one shows in the other, and in its file.
    a.update(cx, |a, cx| {
        a.edit_prompt(ALPHA, "Shared", "'yes' | 'no'", "A?", cx)
    });
    cx.run_until_parked();
    let heading = b.read_with(cx, |b, _| b.prompt(ALPHA).unwrap().heading.clone());
    assert_eq!(heading.as_deref(), Some("Shared"));
    land(cx);
    assert_eq!(PromptFile::parse(&read(&alpha)).unwrap().heading, "Shared");

    // So does a prompt added in the other, included only there.
    let prompt = Prompt {
        id: "added".into(),
        heading: Some("Beta".into()),
        answer_type: None,
        text: "B?".into(),
        created: None,
        covidence: false,
    };
    library.update(cx, |library, cx| {
        library.add(prompt, "2026-10-23".into(), cx)
    });
    b.update(cx, |b, cx| b.include(2, &"added".into(), cx));
    cx.run_until_parked();
    let shown = |prompts: &Entity<Prompts>, cx: &mut TestAppContext| {
        prompts.read_with(cx, |prompts, _| {
            let all = prompts
                .prompts()
                .iter()
                .map(|prompt| prompt.title().to_string());
            let included = prompts
                .included_prompts(2)
                .map(|prompt| prompt.title().to_string());
            (all.collect::<Vec<_>>(), included.collect::<Vec<_>>())
        })
    };
    assert_eq!(
        shown(&a, cx),
        (vec!["Beta".into(), "Shared".into()], vec!["Shared".into()])
    );
    assert_eq!(
        shown(&b, cx),
        (vec!["Beta".into(), "Shared".into()], vec!["Beta".into()])
    );
}

#[gpui_kit::test]
fn a_project_keeps_the_prompts_and_sources_it_doesnt_know(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("classification_prompts");
    std::fs::create_dir(&folder).unwrap();
    let alpha = folder.join("alpha.toml");
    let alpha_text = prompt_text(Some(ALPHA), "Alpha", "2026-10-01", "A?");
    std::fs::write(&alpha, &alpha_text).unwrap();
    let library = open(cx, &folder);
    cx.update(|cx| PromptLibrary::set_global(library.clone(), cx));

    // A project including alpha and a prompt whose file isn't there, with
    // a Filter keeping its "yes" answers, and a source the app
    // doesn't have.
    let route = crate::data_sources::SAMPLE_IMPORT_ROUTES[0].1;
    let text = format!(
        r#"[[rows]]
id = 1
name = "Sources"
kind = "data_sources"
data_sources = ["{route}", "imported-file:not-a-source.ris"]

[[rows]]
id = 2
name = "Screen"
kind = "ai_classifier"
prompts = ["{ALPHA}", "gone"]

[[rows]]
id = 3
name = "Filter"
kind = "ai_analysis"
analysis = "ai_filter"

[[rows.keep]]
row = 2
prompt = "gone"
answers = ["yes"]
"#
    );
    let layout = Layout::parse(&text).unwrap();
    let path: PathBuf = dir.path().join("project.toml");
    std::fs::write(&path, layout.to_toml()).unwrap();
    let source = read_project(ProjectKey::file(&path), None).unwrap();
    let item = cx.new(|cx| TreeItem::for_project(source, cx));
    cx.run_until_parked();

    // The boxes show what the app has; the layout, and so the file, keeps
    // the rest.
    let (prompts, sources, tree_layout) = item.read_with(cx, |item, _| {
        let setup = item.setup();
        (
            setup.ai_classifiers.clone(),
            setup.data_sources.clone(),
            item.layout().clone(),
        )
    });
    let boxes = |cx: &mut TestAppContext| {
        let prompts = prompts.read_with(cx, |p, _| p.included_prompts(2).count());
        (prompts, sources.read_with(cx, |s, _| s.enabled_count(1)))
    };
    let rows = |cx: &mut TestAppContext| -> Vec<LayoutRow> {
        tree_layout.read_with(cx, |l, _| l.layout().rows().into_iter().cloned().collect())
    };
    assert_eq!(boxes(cx), (1, 1));
    assert_eq!(
        rows(cx),
        layout.rows().into_iter().cloned().collect::<Vec<_>>()
    );
    assert!(item.read_with(cx, |item, cx| {
        item.project_state().unwrap().read(cx).is_written(cx)
    }));

    // A change writes the file again, keeping them.
    let levels = item.read_with(cx, |item, _| item.setup().levels.clone());
    levels.update(cx, |levels, cx| levels.rename(2, "Screening".into(), cx));
    cx.executor().advance_clock(AUTOSAVE_DELAY);
    cx.run_until_parked();
    let written = Layout::parse(&read(&path)).unwrap();
    assert_eq!(
        written.rows()[0].data_sources,
        layout.rows()[0].data_sources
    );
    assert_eq!(written.rows()[1].prompts, layout.rows()[1].prompts);
    assert_eq!(written.rows()[2].keep, layout.rows()[2].keep);

    // Alpha's file gone, its box goes, and the project keeps its id; back,
    // its box is back.
    std::fs::remove_file(&alpha).unwrap();
    library
        .update(cx, |library, cx| library.reread(cx))
        .detach();
    cx.run_until_parked();
    assert_eq!(boxes(cx), (0, 1));
    assert_eq!(
        rows(cx)[1].prompts,
        Some(vec![ALPHA.to_string(), "gone".to_string()])
    );
    std::fs::write(&alpha, &alpha_text).unwrap();
    library
        .update(cx, |library, cx| library.reread(cx))
        .detach();
    cx.run_until_parked();
    assert_eq!(boxes(cx), (1, 1));
    land(cx);
    assert_eq!(
        Layout::parse(&read(&path)).unwrap().rows()[1].prompts,
        layout.rows()[1].prompts
    );
}

#[gpui_kit::test]
fn files_changed_outside_the_app_show_up(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let alpha = dir.path().join("alpha.toml");
    std::fs::write(
        &alpha,
        prompt_text(Some(ALPHA), "Alpha", "2026-10-01", "A?"),
    )
    .unwrap();
    let library = open(cx, dir.path());
    let prompts = cx.new(|cx| Prompts::new(library.clone(), cx));
    // Waits for the watcher to report a change, and the library to read
    // the folder again.
    let wait_for = |cx: &mut TestAppContext, done: &dyn Fn(&Prompts) -> bool| {
        for _ in 0..200 {
            cx.executor().advance_clock(SETTLE);
            cx.run_until_parked();
            if prompts.read_with(cx, |prompts, _| done(prompts)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        panic!("the change didn't show up");
    };

    // Changed by another program, it shows in the project's prompts.
    std::fs::write(
        &alpha,
        prompt_text(Some(ALPHA), "Alpha", "2026-10-01", "Changed?"),
    )
    .unwrap();
    wait_for(cx, &|prompts| {
        prompts
            .prompt(ALPHA)
            .is_some_and(|prompt| prompt.text == "Changed?")
    });

    // A file added shows up, and gets an id.
    let beta = dir.path().join("beta.toml");
    std::fs::write(
        &beta,
        "heading = \"Beta\"\ncreated = \"2026-10-02\"\ntext = \"B?\"\n",
    )
    .unwrap();
    wait_for(cx, &|prompts| prompts.prompts().len() == 2);
    land(cx);
    assert!(PromptFile::parse(&read(&beta)).unwrap().id().is_some());

    // One that stops being a prompt goes, and stays as it is.
    std::fs::write(&alpha, "{ broken").unwrap();
    wait_for(cx, &|prompts| prompts.prompt(ALPHA).is_none());
    land(cx);
    assert_eq!(read(&alpha), "{ broken");

    // A file removed goes.
    std::fs::remove_file(&beta).unwrap();
    wait_for(cx, &|prompts| prompts.prompts().is_empty());
}
