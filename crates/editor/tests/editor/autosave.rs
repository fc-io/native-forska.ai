//! Writing the file without being asked: a second after typing stops, and
//! at once on focus loss, a tab switch, closing a tab or the window. There
//! is no Save, no dot for unsaved changes and no prompt; a failed write
//! shows on the tab and is tried again.

use super::*;

#[gpui_kit::test]
fn typing_writes_the_file_a_second_after_it_stops(cx: &mut TestAppContext) {
    let dir = TempDir::new("typing");
    let path = dir.path("notes.md");
    let mut h = Harness::new(cx, &[Doc::File(&path, "# Notes\n")]);
    // A second name for the file as it is now: a write that replaces the
    // file, rather than writing into it, leaves this one as it was.
    let link = dir.path("notes-link.md");
    std::fs::hard_link(&path, &link).unwrap();
    let editor = h.active_editor();

    h.keys("cmd-down");
    h.type_text("More text  ");
    assert_eq!(h.text(&editor), "# Notes\nMore text  ");
    assert!(h.unwritten(&editor));
    assert!(!h.indicator("notes.md"), "no dot for edits not yet written");

    // Typing again before the second is up starts it over.
    h.advance(AUTOSAVE_DELAY / 2);
    h.type_text("!");
    h.advance(AUTOSAVE_DELAY / 2);
    assert_eq!(read(&path), "# Notes\n");
    h.advance(AUTOSAVE_DELAY / 2);

    // Written as it is: no trailing whitespace taken away under the cursor,
    // and no newline added.
    assert_eq!(read(&path), "# Notes\nMore text  !");
    assert!(!h.unwritten(&editor));
    assert_eq!(h.text(&editor), "# Notes\nMore text  !");
    assert_eq!(read(&link), "# Notes\n", "the write replaced the file");
    assert_eq!(
        dir.entries(),
        strings(&["notes-link.md", "notes.md"]),
        "no temporary file is left behind"
    );

    // Undoing is an edit like any other.
    h.keys("cmd-z");
    h.pause();
    assert_eq!(read(&path), h.text(&editor));
}

#[gpui_kit::test]
fn switching_tabs_losing_focus_and_closing_write_at_once(cx: &mut TestAppContext) {
    let dir = TempDir::new("flush");
    let (a, b) = (dir.path("a.txt"), dir.path("b.txt"));
    let mut h = Harness::new(cx, &[Doc::File(&a, "a\n"), Doc::File(&b, "b\n")]);
    let pane = h.active_pane();

    // Switching to another tab writes the one left.
    h.keys("cmd-down");
    h.type_text("b2");
    h.keys("ctrl-1");
    assert_eq!(read(&b), "b\nb2");

    // So does the editor losing focus, to the dock.
    h.keys("cmd-down");
    h.type_text("a2");
    h.cx.update(|window, cx| {
        let dock = h.workspace.read(cx).left_dock().clone();
        dock.update(cx, |dock, cx| dock.set_open(true, window, cx));
        let panel = dock.read(cx).active_panel().unwrap();
        window.focus(&panel.panel_focus_handle(cx), cx);
    });
    h.draw();
    assert_eq!(read(&a), "a\na2");

    // And closing a tab, which never asks.
    h.cx.update(|window, cx| {
        h.workspace
            .update(cx, |workspace, cx| workspace.focus_active_pane(window, cx))
    });
    h.keys("ctrl-2");
    h.keys("cmd-down");
    h.type_text("b3");
    h.keys("cmd-w");
    assert!(!h.cx.has_pending_prompt());
    assert_eq!(h.labels(&pane), strings(&["a.txt"]));
    assert_eq!(read(&b), "b\nb2b3");
}

#[gpui_kit::test]
fn closing_never_asks(cx: &mut TestAppContext) {
    let dir = TempDir::new("close");
    let (a, b, c) = (dir.path("a.txt"), dir.path("b.txt"), dir.path("c.txt"));
    let mut h = Harness::new(
        cx,
        &[
            Doc::Untitled(""),
            Doc::File(&a, "a\n"),
            Doc::File(&b, "b\n"),
            Doc::File(&c, "c\n"),
        ],
    );
    let pane = h.active_pane();
    for tab in ["ctrl-1", "ctrl-2", "ctrl-3", "ctrl-4"] {
        h.keys(tab);
        h.keys("cmd-down");
        h.type_text("x");
    }

    // Close Others, with edits everywhere: no prompt, and each file holds
    // its edits.
    h.keys("alt-cmd-t");
    assert!(!h.cx.has_pending_prompt());
    assert_eq!(h.labels(&pane), strings(&["c.txt"]));
    assert_eq!(read(&a), "a\nx");
    assert_eq!(read(&b), "b\nx");

    // Close All, after an untitled buffer: nothing asks where to save it.
    h.new_file();
    h.type_text("New");
    h.keys("cmd-k w");
    assert!(!h.cx.has_pending_prompt());
    assert!(!h.cx.did_prompt_for_new_path());
    assert!(h.labels(&pane).is_empty());
    assert_eq!(read(&c), "c\nx");
}

#[gpui_kit::test]
fn closing_the_window_writes_out_then_closes(cx: &mut TestAppContext) {
    let dir = TempDir::new("window");
    let (a, b) = (dir.path("a.txt"), dir.path("b.txt"));
    let mut h = Harness::new(cx, &[Doc::File(&a, "a\n"), Doc::File(&b, "b\n")]);
    h.keys("cmd-down");
    h.type_text("x");

    // The window waits for the write, then closes without asking.
    assert!(!h.cx.simulate_close(), "the window closes once written");
    cx.run_until_parked();
    assert!(!cx.has_pending_prompt());
    assert_eq!(read(&b), "b\nx");
    assert_eq!(read(&a), "a\n");
    assert_eq!(cx.update(|cx| cx.windows().len()), 0);

    // cmd-shift-w does the same.
    let mut h = Harness::new(cx, &[Doc::File(&a, "a\n")]);
    h.keys("cmd-down");
    h.type_text("y");
    h.cx.simulate_keystrokes("cmd-shift-w");
    cx.run_until_parked();
    assert_eq!(read(&a), "a\ny");
    assert_eq!(cx.update(|cx| cx.windows().len()), 0);
}

#[gpui_kit::test]
fn cmd_s_and_cmd_shift_s_do_nothing_on_a_file(cx: &mut TestAppContext) {
    let dir = TempDir::new("no-save");
    let path = dir.path("draft.txt");
    let mut h = Harness::new(cx, &[Doc::Untitled(""), Doc::File(&path, "one\n")]);
    h.keys("cmd-down");
    h.type_text("two");
    h.keys("cmd-s");
    h.keys("cmd-shift-s");
    assert!(!h.cx.did_prompt_for_new_path());
    assert_eq!(read(&path), "one\n", "only the pause writes it");
    h.pause();
    assert_eq!(read(&path), "one\ntwo");

    // An untitled buffer has no file to write until Save gives it one
    // (see `restore`): it shows the unsaved dot, and the pause writes
    // nothing.
    h.keys("ctrl-1");
    h.type_text("Hello   world\nsecond line");
    h.pause();
    assert!(!h.cx.did_prompt_for_new_path());
    assert_eq!(h.active_label().as_deref(), Some("Hello world"));
    assert!(h.indicator("Hello world"));
}

#[gpui_kit::test]
fn a_failed_write_shows_on_the_tab_and_is_tried_again(cx: &mut TestAppContext) {
    let dir = TempDir::new("failing");
    std::fs::create_dir_all(dir.path("sub")).unwrap();
    let path = dir.path("sub/notes.md");
    let mut h = Harness::new(cx, &[Doc::File(&path, "notes\n")]);
    let editor = h.active_editor();

    // Its directory goes, so the write can't make its temporary file.
    std::fs::remove_dir_all(dir.path("sub")).unwrap();
    h.keys("cmd-down");
    h.type_text("more");
    h.pause();
    assert!(h.indicator("notes.md"), "the tab shows the failure");
    let tooltip = h.cx.read(|cx| {
        use workspace::Item as _;
        editor.read(cx).tab_indicator(cx)
    });
    let tooltip = tooltip.expect("an indicator");
    assert_eq!(tooltip.severity, workspace::Severity::Error);
    assert!(
        tooltip.tooltip.starts_with("Couldn't write notes.md: "),
        "{}",
        tooltip.tooltip
    );
    assert!(h.unwritten(&editor));

    // It tries again, ever more slowly, and the tab keeps showing it.
    h.advance(Duration::from_secs(1));
    assert!(h.indicator("notes.md"));

    // Once the directory is back, the next try writes the file and the dot
    // goes.
    std::fs::create_dir_all(dir.path("sub")).unwrap();
    h.advance(Duration::from_secs(2));
    assert_eq!(read(&path), "notes\nmore");
    assert!(!h.indicator("notes.md"));
    assert!(!h.unwritten(&editor));

    // A click on the dot tries again at once.
    std::fs::remove_dir_all(dir.path("sub")).unwrap();
    h.type_text("!");
    h.pause();
    assert!(h.indicator("notes.md"));
    std::fs::create_dir_all(dir.path("sub")).unwrap();
    let dot =
        h.cx.debug_bounds(selector("tab-indicator-notes.md".into()))
            .unwrap()
            .center();
    h.cx.simulate_click(dot, gpui_kit::Modifiers::none());
    h.draw();
    assert_eq!(read(&path), "notes\nmore!");
    assert!(!h.indicator("notes.md"));
}

#[gpui_kit::test]
fn a_file_changed_underneath_edits_not_yet_written_keeps_both(cx: &mut TestAppContext) {
    let dir = TempDir::new("conflict");
    let path = dir.path("notes.md");
    let mut h = Harness::new(cx, &[Doc::File(&path, "notes\n")]);
    let editor = h.active_editor();

    // Something else writes the file while an edit waits to be written.
    h.keys("cmd-down");
    h.type_text("mine");
    std::fs::write(&path, "theirs\n").unwrap();
    h.pause();
    // The write leaves the file alone, the editor keeps its text, and the
    // tab shows Zed's conflict dot.
    assert_eq!(read(&path), "theirs\n");
    assert_eq!(h.text(&editor), "notes\nmine");
    assert!(h.indicator("notes.md"));
    let severity = h.cx.read(|cx| {
        use workspace::Item as _;
        editor.read(cx).tab_indicator(cx).map(|it| it.severity)
    });
    assert_eq!(severity, Some(workspace::Severity::Warning));
    // More typing goes to the editor, still not to the file.
    h.type_text("!");
    h.pause();
    assert_eq!(read(&path), "theirs\n");

    // A click on the dot asks Zed's question. Cancel leaves both.
    let dot =
        h.cx.debug_bounds(selector("tab-indicator-notes.md".into()))
            .unwrap()
            .center();
    h.cx.simulate_click(dot, gpui_kit::Modifiers::none());
    h.draw();
    assert_eq!(
        h.prompt().map(|(message, _)| message).as_deref(),
        Some(editor::CONFLICT_MESSAGE)
    );
    h.answer("Cancel");
    assert!(h.indicator("notes.md"));

    // Discard takes the file's text; undo brings the editor's back.
    h.cx.simulate_click(dot, gpui_kit::Modifiers::none());
    h.draw();
    h.answer("Discard");
    assert_eq!(h.text(&editor), "theirs\n");
    assert!(!h.indicator("notes.md"));
    h.keys("cmd-z");
    assert_eq!(h.text(&editor), "notes\nmine!");
    h.keys("cmd-shift-z");
    assert_eq!(h.text(&editor), "theirs\n");
    h.pause();

    // A clean buffer takes a change on disk as it is, when the window comes
    // back to the front, as Zed reloads one.
    std::fs::write(&path, "theirs again\n").unwrap();
    h.cx.deactivate_window();
    h.cx.update(|window, _| window.activate_window());
    h.draw();
    assert_eq!(h.text(&editor), "theirs again\n");

    // Overwrite keeps the editor's text and writes it.
    h.type_text("> ");
    std::fs::write(&path, "theirs a third time\n").unwrap();
    h.pause();
    assert!(h.indicator("notes.md"));
    h.cx.simulate_click(dot, gpui_kit::Modifiers::none());
    h.draw();
    h.answer("Overwrite");
    assert_eq!(read(&path), h.text(&editor));
    assert!(read(&path).contains("> "));
    assert!(!h.indicator("notes.md"));
}

#[gpui_kit::test]
fn a_file_moved_while_a_write_is_under_way_is_written_where_it_went(cx: &mut TestAppContext) {
    let dir = TempDir::new("moved");
    let (path, moved) = (dir.path("old.md"), dir.path("new.md"));
    let mut h = Harness::new(cx, &[Doc::File(&path, "# Old\n")]);
    let editor = h.active_editor();
    h.keys("cmd-down");
    h.type_text("More");

    // Save As moves the file before the write under way lands, as a
    // project's file moves when it follows its name: the write to the old
    // file says nothing of the new one, which is written too.
    let buffer = h.cx.read(|cx| editor.read(cx).buffer().clone());
    h.cx.update(|_, cx| {
        buffer.update(cx, |buffer, cx| {
            buffer.write_now(cx);
            buffer.save_as(moved.clone(), cx).detach();
        })
    });
    h.draw();
    assert_eq!(read(&moved), "# Old\nMore");
    assert!(!h.unwritten(&editor));
}
