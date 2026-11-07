//! The database: commits while writes keep coming, survives the process
//! being killed, and keeps the journal, the session, the outbox and the
//! human decisions.

use std::{
    collections::HashSet,
    io::{BufRead as _, BufReader},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    thread::sleep,
    time::{Duration, Instant},
};

use db::{COMMIT_INTERVAL, Db, FileRecord, FileStamp, NewDocument, Operation};

/// The rows another connection sees: what has committed, not what is
/// queued.
fn committed_operations(path: &Path, id: &str) -> usize {
    let connection = rusqlite::Connection::open(path).unwrap();
    connection
        .query_row(
            "SELECT COUNT(*) FROM operations WHERE document_id = ?1",
            [id],
            |row| row.get::<_, i64>(0),
        )
        .unwrap_or(0) as usize
}

fn document(id: &str, text: &str) -> NewDocument {
    NewDocument {
        id: id.into(),
        path: None,
        text: text.into(),
        version: 0,
        file: None,
        crlf: false,
    }
}

fn insert(version: u64, at: usize, text: &str) -> Operation {
    Operation {
        version,
        base_version: version - 1,
        range: at..at,
        text: text.into(),
    }
}

#[test]
fn writes_commit_while_they_keep_coming() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("forska.db");
    let db = Db::open(&path).unwrap();
    db.put_document(document("doc", ""));

    // A keystroke every 20 ms for a second, never pausing: each is on disk
    // within the commit interval, give or take a commit's own time.
    let slack = Duration::from_millis(250);
    let start = Instant::now();
    let mut typed = 0;
    let mut worst = Duration::ZERO;
    while start.elapsed() < Duration::from_secs(1) {
        typed += 1;
        db.record_operation("doc", insert(typed, typed as usize - 1, "a"));
        sleep(Duration::from_millis(20));
        // How far behind the disk is: the oldest keystroke not yet there.
        let committed = committed_operations(&path, "doc");
        if committed < typed as usize {
            let behind = (typed as usize - committed) as u32 * Duration::from_millis(20);
            worst = worst.max(behind);
        }
    }
    assert!(
        worst <= COMMIT_INTERVAL + slack,
        "the disk fell {worst:?} behind the typing"
    );
    assert!(committed_operations(&path, "doc") > 0);

    // A write after a quiet spell commits at once.
    sleep(COMMIT_INTERVAL * 2);
    let before = committed_operations(&path, "doc");
    db.record_operation("doc", insert(typed + 1, typed as usize, "b"));
    sleep(Duration::from_millis(60));
    assert_eq!(committed_operations(&path, "doc"), before + 1);
}

#[test]
fn reads_see_every_write_queued_before_them() {
    let dir = tempfile::tempdir().unwrap();
    let db =
        Db::open_with_interval(&dir.path().join("forska.db"), Duration::from_secs(60)).unwrap();
    db.put_document(document("doc", "hello"));
    db.record_operation("doc", insert(1, 5, " world"));
    db.record_operation("doc", insert(2, 0, "> "));
    let stored = db.document("doc").expect("the document");
    assert_eq!(stored.replay(), ("> hello world".to_string(), 2));
    assert!(
        stored.has_unwritten_edits(),
        "an untitled document with text"
    );
}

#[test]
fn compaction_keeps_the_text_and_drops_the_edits_the_file_holds() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("forska.db");
    let db = Db::open(&path).unwrap();
    let stamp = FileStamp {
        modified_ns: 1,
        len: 2,
    };
    db.put_document(NewDocument {
        path: Some(dir.path().join("a.md")),
        file: Some(FileRecord {
            version: 0,
            stamp: Some(stamp),
        }),
        ..document("doc", "ab")
    });
    db.record_operation("doc", insert(1, 2, "c"));
    db.record_operation("doc", insert(2, 3, "d"));
    assert!(db.document("doc").unwrap().has_unwritten_edits());

    // The file now holds version 1; version 2 stays an edit.
    let written = FileStamp {
        modified_ns: 5,
        len: 3,
    };
    db.compact_document(
        "doc",
        1,
        "abc".into(),
        Some(FileRecord {
            version: 1,
            stamp: Some(written),
        }),
    );
    let stored = db.document("doc").unwrap();
    assert_eq!(stored.snapshot, "abc");
    assert_eq!(stored.operations.len(), 1);
    assert_eq!(stored.replay(), ("abcd".to_string(), 2));
    assert_eq!(stored.file.unwrap().stamp, Some(written));
    assert!(stored.has_unwritten_edits());
    assert_eq!(
        db.document_for_path(&dir.path().join("a.md"))
            .map(|stored| stored.id),
        Some("doc".to_string())
    );

    // A gap in the edits stops the replay there.
    db.record_operation("doc", insert(4, 0, "x"));
    assert_eq!(db.document("doc").unwrap().replay().1, 2);

    // Documents whose files hold everything go unless kept; the others stay.
    db.compact_document(
        "doc",
        4,
        "abcd".into(),
        Some(FileRecord {
            version: 4,
            stamp: None,
        }),
    );
    db.put_document(document("untitled", "draft"));
    db.put_document(document("empty", ""));
    db.retain_documents(HashSet::new(), 30 * 24 * 60 * 60 * 1000);
    assert!(db.document("doc").is_none());
    assert!(db.document("empty").is_none());
    assert!(db.document("untitled").is_some());

    // Renamed, a document keeps its edits under its new id, in place of
    // the one that had it.
    db.record_operation("untitled", insert(1, 5, "s"));
    db.put_document(document("named", "old"));
    db.rename_document("untitled", "named");
    assert!(db.document("untitled").is_none());
    assert_eq!(db.document("named").unwrap().replay(), ("drafts".into(), 1));
}

#[test]
fn the_outbox_keeps_one_pending_change_per_thing() {
    let dir = tempfile::tempdir().unwrap();
    let db = Db::open(&dir.path().join("forska.db")).unwrap();
    db.enqueue_mutation("prompt.edit", "p1", r#"{"text":"a"}"#.into());
    db.enqueue_mutation("prompt.edit", "p2", r#"{"text":"b"}"#.into());
    db.enqueue_mutation("prompt.edit", "p1", r#"{"text":"ab"}"#.into());
    let pending = db.pending_mutations("prompt.edit");
    let pending: Vec<_> = pending
        .iter()
        .map(|mutation| (mutation.key.as_str(), mutation.payload.as_str()))
        .collect();
    assert_eq!(
        pending,
        [("p1", r#"{"text":"ab"}"#), ("p2", r#"{"text":"b"}"#)]
    );
    assert!(db.pending_mutations("other").is_empty());

    db.put_session("workspace", "{}".into());
    assert_eq!(db.session("workspace").as_deref(), Some("{}"));
    assert_eq!(db.session("missing"), None);

    // Each window's session is kept under a key of its own beside it.
    db.put_session("workspace:project:/a.json", "[1]".into());
    db.put_session("projects", "[]".into());
    let kept = db.sessions_with_prefix("workspace");
    let kept: Vec<_> = kept.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    assert_eq!(
        kept,
        [("workspace", "{}"), ("workspace:project:/a.json", "[1]")]
    );
    assert!(db.sessions_with_prefix("missing").is_empty());
    db.delete_session("projects");
    assert_eq!(db.session("projects"), None);
}

#[test]
fn human_decisions_are_kept_by_project_row_and_article_and_move_with_the_project() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("forska.db");
    let db = Db::open(&path).unwrap();
    let kept = |db: &Db, project: &str| -> Vec<(usize, String, String)> {
        db.human_decisions(project)
            .into_iter()
            .map(|decision| (decision.row, decision.article, decision.answer))
            .collect()
    };
    let decision =
        |row: usize, article: &str, answer: &str| (row, article.to_string(), answer.to_string());
    db.put_human_decision("project:a", 2, "art-2", "yes");
    db.put_human_decision("project:a", 2, "art-1", "maybe");
    db.put_human_decision("project:a", 4, "art-1", "no");
    db.put_human_decision("project:b", 2, "art-1", "no");
    // A decision again on the same record replaces the one before.
    db.put_human_decision("project:a", 2, "art-1", "no");
    assert_eq!(
        kept(&db, "project:a"),
        [
            decision(2, "art-1", "no"),
            decision(2, "art-2", "yes"),
            decision(4, "art-1", "no"),
        ]
    );
    assert!(db.human_decisions("project:a")[0].decided_at > 0);

    // A project's decisions move with it, in place of those its new file
    // had.
    db.move_human_decisions("project:a", "project:b");
    assert!(kept(&db, "project:a").is_empty());
    assert_eq!(kept(&db, "project:b").len(), 3);
    db.move_human_decisions("project:b", "project:b");
    assert_eq!(kept(&db, "project:b").len(), 3);

    // A row's decisions go with its box, and a project's with it.
    db.forget_human_decisions("project:b", Some(2));
    assert_eq!(kept(&db, "project:b"), [decision(4, "art-1", "no")]);
    db.put_human_decision("project:c", 1, "art-1", "yes");
    db.forget_human_decisions("project:b", None);
    assert!(kept(&db, "project:b").is_empty());

    // They are on disk once the database opens again.
    drop(db);
    let db = Db::open(&path).unwrap();
    assert_eq!(kept(&db, "project:c"), [decision(1, "art-1", "yes")]);
}

/// The child process's side of [`killing_the_process_loses_at_most_the_last_commit_interval`]:
/// types into the journal until it is killed, printing each keystroke
/// once it has queued it.
#[test]
#[ignore = "run by killing_the_process_loses_at_most_the_last_commit_interval"]
fn child_types_until_killed() {
    let Some(path) = std::env::var_os("FORSKA_DB_CHILD") else {
        return;
    };
    let db = Db::open(&PathBuf::from(path)).unwrap();
    db.put_document(document("doc", ""));
    let mut version = 0;
    loop {
        version += 1;
        db.record_operation("doc", insert(version, version as usize - 1, "a"));
        println!("typed {version}");
        sleep(Duration::from_millis(10));
    }
}

#[test]
fn killing_the_process_loses_at_most_the_last_commit_interval() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("forska.db");
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "child_types_until_killed",
            "--ignored",
            "--nocapture",
        ])
        .env("FORSKA_DB_CHILD", &path)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let stdout = child.stdout.take().unwrap();
    let typed = Arc::new(AtomicU64::new(0));
    let reader = std::thread::spawn({
        let typed = typed.clone();
        move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if let Some(version) = line.strip_prefix("typed ") {
                    typed.store(version.parse().unwrap(), Ordering::SeqCst);
                }
            }
        }
    });
    // Typing for a while, then gone mid-keystroke, as in a power cut or a
    // crash: no flush, no shutdown.
    sleep(Duration::from_millis(1500));
    let typed_before_kill = typed.load(Ordering::SeqCst);
    child.kill().unwrap();
    child.wait().unwrap();
    reader.join().unwrap();
    assert!(
        typed_before_kill > 20,
        "the child typed {typed_before_kill}"
    );

    let db = Db::open(&path).unwrap();
    let stored = db.document("doc").expect("the document survived");
    let (text, version) = stored.replay();
    assert_eq!(text.len() as u64, version);
    // A keystroke about every 10 ms: what is on disk runs to within a commit
    // interval, and a commit's own time, of the last one typed.
    let allowed = (COMMIT_INTERVAL + Duration::from_millis(250)).as_millis() as u64 / 10;
    assert!(
        version + allowed >= typed_before_kill,
        "typed {typed_before_kill}, but only {version} survived"
    );
}

#[test]
fn the_data_directory_is_forska_data_dir_or_forska_ai_in_the_local_app_data() {
    let local = Some(PathBuf::from("/Users/a/Library/Application Support"));
    assert_eq!(
        db::resolve_data_dir(Some("/tmp/forska-data".into()), local.clone()),
        Some(PathBuf::from("/tmp/forska-data"))
    );
    // Empty, it counts as unset.
    assert_eq!(
        db::resolve_data_dir(Some("".into()), local.clone()),
        Some(PathBuf::from(
            "/Users/a/Library/Application Support/forska.ai"
        ))
    );
    assert_eq!(
        db::resolve_data_dir(None, local),
        Some(PathBuf::from(
            "/Users/a/Library/Application Support/forska.ai"
        ))
    );
    assert_eq!(db::resolve_data_dir(None, None), None);
}

#[test]
fn moves_a_database_with_its_wal_unless_one_is_there() {
    let root = tempfile::tempdir().unwrap();
    let (from, to) = (root.path().join("roaming"), root.path().join("local"));
    std::fs::create_dir_all(&from).unwrap();
    let path = from.join(db::FILE_NAME);
    let db = Db::open(&path).unwrap();
    db.put_session("workspace", "kept".into());
    db.flush(Duration::from_secs(5));
    drop(db);
    std::fs::write(from.join(format!("{}-wal", db::FILE_NAME)), b"").unwrap();

    assert!(db::move_database(&from, &to).unwrap());
    assert!(!path.exists());
    assert!(to.join(format!("{}-wal", db::FILE_NAME)).exists());
    let moved = Db::open(&to.join(db::FILE_NAME)).unwrap();
    assert_eq!(moved.session("workspace").as_deref(), Some("kept"));

    // Not again, nor over a database that is there, nor from nothing.
    assert!(!db::move_database(&from, &to).unwrap());
    std::fs::create_dir_all(&from).unwrap();
    std::fs::write(from.join(db::FILE_NAME), b"other").unwrap();
    assert!(!db::move_database(&from, &to).unwrap());
    assert!(from.join(db::FILE_NAME).exists());
}
