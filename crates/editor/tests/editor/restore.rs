//! The journal: edits reach the database while typing goes on, and a
//! launch after a crash or a power cut brings back the tabs, untitled
//! buffers and edits the files didn't get, keeping both versions where a
//! file changed underneath. Move To… gives a buffer a file.

use std::time::Instant;

use super::*;

/// The edits another connection sees committed for the document `id`.
fn committed_text(db: &Path, id: &str) -> Option<String> {
    let reader = Db::open(db).unwrap();
    reader.document(id).map(|document| document.replay().0)
}

fn document_id(h: &mut Harness, editor: &Entity<Editor>) -> String {
    h.cx.read(|cx| editor.read(cx).buffer().read(cx).id().to_string())
}

#[gpui_kit::test]
fn edits_reach_the_journal_while_typing_goes_on(cx: &mut TestAppContext) {
    let dir = TempDir::new("journal");
    let db = dir.path("forska.db");
    let mut h = Harness::with_db(cx, &[Doc::Untitled("")], &db);
    let editor = h.active_editor();

    // A key every 30 ms for most of a second, never pausing, and never
    // moving the fake clock, so no write waits for a pause: the journal
    // stays within a commit interval, give or take a commit, of the typing.
    let start = Instant::now();
    let mut typed = String::new();
    let mut caught_up = 0;
    while start.elapsed() < Duration::from_millis(900) {
        h.type_text("a");
        typed.push('a');
        std::thread::sleep(Duration::from_millis(30));
        let id = document_id(&mut h, &editor);
        let committed = committed_text(&db, &id).unwrap_or_default();
        let behind = typed.len().saturating_sub(committed.len()) as u32;
        assert!(
            behind * Duration::from_millis(30) <= db::COMMIT_INTERVAL + Duration::from_millis(300),
            "the journal fell {behind} keys behind"
        );
        if committed.len() + 1 >= typed.len() {
            caught_up += 1;
        }
    }
    assert!(caught_up > 0, "the journal never caught up while typing");
    std::thread::sleep(db::COMMIT_INTERVAL * 2);
    let id = document_id(&mut h, &editor);
    assert_eq!(committed_text(&db, &id).as_deref(), Some(typed.as_str()));
}

#[gpui_kit::test]
fn untitled_buffers_come_back_after_a_relaunch(cx: &mut TestAppContext) {
    let dir = TempDir::new("untitled");
    let db = dir.path("forska.db");
    let mut h = Harness::with_db(cx, &[Doc::Untitled("")], &db);
    h.type_text("Draft\nsecond line");
    h.keys("cmd-n");
    h.type_text("Another");
    h.keys("cmd-k right");
    assert_eq!(h.panes().len(), 2);

    // A power cut: no write, no flush. The next launch has both, in their
    // panes, the split's two editors on one buffer again.
    let mut h = h.relaunch(cx);
    let panes = h.panes();
    assert_eq!(panes.len(), 2);
    assert_eq!(h.labels(&panes[0]), strings(&["Draft", "Another"]));
    assert_eq!(h.labels(&panes[1]), strings(&["Another"]));
    let left = h.editors(&panes[0]);
    let right = h.editors(&panes[1]);
    assert_eq!(h.text(&left[0]), "Draft\nsecond line");
    let shared =
        h.cx.read(|cx| left[1].read(cx).buffer() == right[0].read(cx).buffer());
    assert!(shared, "the split shares its buffer again");

    // Typing in one after the relaunch goes on from there.
    h.keys("cmd-k cmd-left");
    h.keys("ctrl-1");
    h.keys("cmd-down");
    h.type_text("!");
    let mut h = h.relaunch(cx);
    let panes = h.panes();
    let left = h.editors(&panes[0]);
    assert_eq!(h.text(&left[0]), "Draft\nsecond line!");
}

#[gpui_kit::test]
fn a_closed_untitled_tab_reopens_even_after_a_relaunch(cx: &mut TestAppContext) {
    let dir = TempDir::new("reopen");
    let db = dir.path("forska.db");
    let a = dir.path("a.txt");
    let mut h = Harness::with_db(cx, &[Doc::File(&a, "a\n"), Doc::Untitled("")], &db);
    h.type_text("Keep me");
    // Closing it asks nothing, and loses nothing.
    h.keys("cmd-w");
    assert!(!h.cx.has_pending_prompt());
    let pane = h.active_pane();
    assert_eq!(h.labels(&pane), strings(&["a.txt"]));

    let mut h = h.relaunch(cx);
    let pane = h.active_pane();
    assert_eq!(h.labels(&pane), strings(&["a.txt"]));
    h.keys("cmd-shift-t");
    assert_eq!(h.labels(&pane), strings(&["a.txt", "Keep me"]));
    let editor = h.active_editor();
    assert_eq!(h.text(&editor), "Keep me");
}

#[gpui_kit::test]
fn a_file_the_journal_is_ahead_of_is_brought_back_and_written(cx: &mut TestAppContext) {
    let dir = TempDir::new("ahead");
    let db = dir.path("forska.db");
    let path = dir.path("notes.md");
    let mut h = Harness::with_db(cx, &[Doc::File(&path, "notes\n")], &db);
    h.keys("cmd-down");
    h.type_text("typed just before the power cut");
    let db = h.stop(cx);
    assert_eq!(
        read(&path),
        "notes\n",
        "the power cut came before the write"
    );

    // The next launch shows the journal's text and writes it.
    let mut h = Harness::launch(cx, &db);
    let editor = h.active_editor();
    assert_eq!(h.text(&editor), "notes\ntyped just before the power cut");
    assert_eq!(read(&path), "notes\ntyped just before the power cut");
    assert!(!h.indicator("notes.md"));
}

#[gpui_kit::test]
fn a_file_changed_before_the_relaunch_keeps_both_versions(cx: &mut TestAppContext) {
    let dir = TempDir::new("changed");
    let db = dir.path("forska.db");
    let path = dir.path("notes.md");
    let mut h = Harness::with_db(cx, &[Doc::File(&path, "notes\n")], &db);
    h.keys("cmd-down");
    h.type_text("mine");
    let db = h.stop(cx);
    // Another app changes the file while this one is down.
    std::fs::write(&path, "theirs\n").unwrap();
    let mut h = Harness::launch(cx, &db);
    let editor = h.active_editor();
    // Neither is lost: the editor has the journal's text, the file its own,
    // and the tab the conflict dot until one is picked.
    assert_eq!(h.text(&editor), "notes\nmine");
    assert_eq!(read(&path), "theirs\n");
    assert!(h.indicator("notes.md"));
    h.pause();
    assert_eq!(read(&path), "theirs\n");

    let dot =
        h.cx.debug_bounds(selector("tab-indicator-notes.md".into()))
            .unwrap()
            .center();
    h.cx.simulate_click(dot, gpui_kit::Modifiers::none());
    h.draw();
    h.answer("Overwrite");
    assert_eq!(read(&path), "notes\nmine");
    assert!(!h.indicator("notes.md"));
}

#[gpui_kit::test]
fn move_to_gives_an_untitled_buffer_a_file_and_moves_a_file(cx: &mut TestAppContext) {
    let dir = TempDir::new("move");
    let db = dir.path("forska.db");
    let mut h = Harness::with_db(cx, &[Doc::Untitled("")], &db);
    h.type_text("Hello\nworld");

    // Move To… asks where, in the save dialog, and writes the file there.
    h.cx.dispatch_action(workspace::workspace_actions::MoveTo);
    assert!(h.cx.did_prompt_for_new_path());
    let target = dir.path("hello.md");
    h.cx.simulate_new_path_selection(|_| Some(target.clone()));
    h.draw();
    assert_eq!(read(&target), "Hello\nworld");
    assert_eq!(h.active_label().as_deref(), Some("hello.md"));

    // From then on the file is written as it is typed.
    h.keys("cmd-down");
    h.type_text("!");
    h.pause();
    assert_eq!(read(&target), "Hello\nworld!");

    // Cancelling moves nothing; moving a file moves it, edits and all.
    h.cx.dispatch_action(workspace::workspace_actions::MoveTo);
    h.cx.simulate_new_path_selection(|_| None);
    h.draw();
    assert_eq!(h.active_label().as_deref(), Some("hello.md"));
    h.type_text("?");
    h.cx.dispatch_action(workspace::workspace_actions::MoveTo);
    let moved = dir.path("moved.md");
    h.cx.simulate_new_path_selection(|_| Some(moved.clone()));
    h.draw();
    assert_eq!(read(&moved), "Hello\nworld!?");
    assert!(!target.exists(), "the file moved");
    assert_eq!(h.active_label().as_deref(), Some("moved.md"));

    // The next launch finds it at its new place.
    let mut h = h.relaunch(cx);
    assert_eq!(h.active_label().as_deref(), Some("moved.md"));
    let editor = h.active_editor();
    assert_eq!(h.text(&editor), "Hello\nworld!?");
}
