//! Typing, saving and the prompts for unsaved changes.

use super::*;

#[gpui_kit::test]
fn typing_marks_the_buffer_dirty_and_shows_the_dot(cx: &mut TestAppContext) {
    let dir = TempDir::new("typing");
    let path = dir.path("notes.md");
    let mut h = Harness::new(cx, &[Doc::File(&path, "# Notes\n")]);
    let editor = h.active_editor();
    assert!(!h.dirty(&editor));
    assert!(!h.dot("notes.md"), "a clean tab has no dot");

    h.keys("cmd-down");
    h.type_text("More text");
    assert_eq!(h.text(&editor), "# Notes\nMore text");
    assert!(h.dirty(&editor));
    assert!(h.dot("notes.md"), "a dirty tab shows the dot");

    // Undoing back to the saved text clears it, as Zed compares the text.
    h.keys("cmd-z");
    assert_eq!(h.text(&editor), "# Notes\n");
    assert!(!h.dirty(&editor));
    assert!(!h.dot("notes.md"));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "# Notes\n");
}

#[gpui_kit::test]
fn cmd_s_saves_atomically_and_clears_the_dot(cx: &mut TestAppContext) {
    let dir = TempDir::new("save");
    let path = dir.path("draft.txt");
    let mut h = Harness::new(cx, &[Doc::File(&path, "one\n")]);
    // A second name for the file as it is now: a save that replaces the
    // file, rather than writing into it, leaves this one as it was.
    let link = dir.path("draft-link.txt");
    std::fs::hard_link(&path, &link).unwrap();
    let editor = h.active_editor();

    h.keys("cmd-down");
    h.type_text("two  ");
    assert!(h.dot("draft.txt"));
    h.keys("cmd-s");
    // Zed's defaults on save: no trailing whitespace, one final newline.
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "one\ntwo\n");
    assert_eq!(
        h.text(&editor),
        "one\ntwo\n",
        "the editor shows what was saved"
    );
    assert!(!h.dirty(&editor));
    assert!(!h.dot("draft.txt"));
    assert_eq!(
        std::fs::read_to_string(&link).unwrap(),
        "one\n",
        "the save replaced the file instead of writing into it"
    );
    assert_eq!(
        dir.entries(),
        strings(&["draft-link.txt", "draft.txt"]),
        "no temporary file is left behind"
    );

    // Saving a clean buffer saves again, as in Zed.
    std::fs::write(&path, "changed on disk\n").unwrap();
    h.keys("cmd-s");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "one\ntwo\n");
}

#[gpui_kit::test]
fn saving_an_untitled_buffer_asks_for_a_path(cx: &mut TestAppContext) {
    let dir = TempDir::new("untitled");
    let mut h = Harness::new(cx, &[Doc::Untitled("")]);
    assert_eq!(h.active_label().as_deref(), Some("untitled"));
    assert!(!h.dot("untitled"), "an empty untitled buffer is clean");

    h.type_text("Hello   world\nsecond line");
    assert_eq!(
        h.active_label().as_deref(),
        Some("Hello world"),
        "Zed titles an untitled buffer by its first line"
    );
    assert!(h.dot("Hello world"));

    h.keys("cmd-s");
    assert!(h.cx.did_prompt_for_new_path(), "Save asks where to save");
    let target = dir.path("hello.md");
    h.cx.simulate_new_path_selection(|_| Some(target.clone()));
    h.draw();
    assert_eq!(
        std::fs::read_to_string(&target).unwrap(),
        "Hello   world\nsecond line\n"
    );
    assert_eq!(h.active_label().as_deref(), Some("hello.md"));
    assert!(!h.dot("hello.md"));
    let tooltip = h.cx.read(|cx| {
        h.workspace
            .read(cx)
            .active_pane()
            .read(cx)
            .active_item()
            .unwrap()
            .tab_tooltip_text(cx)
    });
    // The full path, with the home directory as `~` as in Zed.
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let expected = match home
        .as_ref()
        .and_then(|home| target.strip_prefix(home).ok())
    {
        Some(rest) if cfg!(not(windows)) => Path::new("~").join(rest),
        _ => target.clone(),
    };
    assert_eq!(tooltip.as_deref(), Some(expected.to_str().unwrap()));

    // Cancelling the dialog saves nothing.
    h.type_text("!");
    h.keys("cmd-shift-s");
    h.cx.simulate_new_path_selection(|_| None);
    h.draw();
    assert!(h.dot("hello.md"));

    // Save As writes a copy under the new name, which the tab takes.
    h.keys("cmd-shift-s");
    let copy = dir.path("copy.md");
    h.cx.simulate_new_path_selection(|_| Some(copy.clone()));
    h.draw();
    assert_eq!(h.active_label().as_deref(), Some("copy.md"));
    assert!(!h.dot("copy.md"));
    assert!(std::fs::read_to_string(&copy).unwrap().ends_with("line!\n"));
    assert_eq!(
        std::fs::read_to_string(&target).unwrap(),
        "Hello   world\nsecond line\n",
        "the old file stays as it was"
    );
}

#[gpui_kit::test]
fn closing_a_dirty_tab_asks_to_save_it(cx: &mut TestAppContext) {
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

    // Cancel keeps the tab and its changes.
    h.keys("cmd-down");
    h.type_text("edited");
    h.keys("cmd-w");
    assert_eq!(
        h.prompt(),
        Some((
            "c.txt contains unsaved edits. Do you want to save it?".into(),
            String::new()
        ))
    );
    h.answer("Cancel");
    assert_eq!(
        h.labels(&pane),
        strings(&["untitled", "a.txt", "b.txt", "c.txt"])
    );
    assert!(h.dot("c.txt"));

    // Don't Save closes it and leaves the file as it was.
    h.keys("cmd-w");
    h.answer("Don't Save");
    assert_eq!(h.labels(&pane), strings(&["untitled", "a.txt", "b.txt"]));
    assert_eq!(std::fs::read_to_string(&c).unwrap(), "c\n");
    assert!(!h.cx.has_pending_prompt());

    // Save writes the file, then closes the tab.
    h.keys("ctrl-2");
    assert_eq!(h.active_label().as_deref(), Some("a.txt"));
    h.keys("cmd-down");
    h.type_text("saved");
    h.keys("cmd-w");
    h.answer("Save");
    assert_eq!(std::fs::read_to_string(&a).unwrap(), "a\nsaved\n");
    assert_eq!(h.labels(&pane), strings(&["untitled", "b.txt"]));

    // An untitled buffer asks with Zed's words for it, and Save asks for a
    // path. The close button goes through the same prompt.
    h.keys("ctrl-1");
    h.type_text("Draft");
    h.keys("cmd-w");
    assert_eq!(
        h.prompt().map(|(message, _)| message).as_deref(),
        Some("This buffer contains unsaved edits. Do you want to save it?")
    );
    h.answer("Save");
    let draft = dir.path("draft.txt");
    h.cx.simulate_new_path_selection(|_| Some(draft.clone()));
    h.draw();
    assert_eq!(std::fs::read_to_string(&draft).unwrap(), "Draft\n");
    assert_eq!(h.labels(&pane), strings(&["b.txt"]));

    // A clean tab closes without a prompt.
    h.keys("cmd-w");
    assert!(!h.cx.has_pending_prompt());
    assert!(h.labels(&pane).is_empty());
}

#[gpui_kit::test]
fn close_others_and_close_all_ask_once_for_several_files(cx: &mut TestAppContext) {
    let dir = TempDir::new("close-all");
    let (a, b, c, d) = (
        dir.path("a.txt"),
        dir.path("b.txt"),
        dir.path("c.txt"),
        dir.path("d.txt"),
    );
    let mut h = Harness::new(
        cx,
        &[
            Doc::File(&a, "a\n"),
            Doc::File(&b, "b\n"),
            Doc::File(&c, "c\n"),
            Doc::File(&d, "d\n"),
        ],
    );
    let pane = h.active_pane();
    for tab in ["ctrl-1", "ctrl-2"] {
        h.keys(tab);
        h.keys("cmd-down");
        h.type_text("x");
    }
    h.keys("ctrl-4");

    // Close Others with two dirty tabs: one prompt naming both files.
    h.keys("alt-cmd-t");
    assert_eq!(
        h.prompt(),
        Some((
            "Do you want to save changes to the following files?".into(),
            "a.txt\nb.txt".into()
        ))
    );
    h.answer("Cancel");
    assert_eq!(
        h.labels(&pane),
        strings(&["a.txt", "b.txt", "c.txt", "d.txt"])
    );

    h.keys("alt-cmd-t");
    h.answer("Discard all");
    assert_eq!(h.labels(&pane), strings(&["d.txt"]));
    assert_eq!(std::fs::read_to_string(&a).unwrap(), "a\n");
    assert_eq!(std::fs::read_to_string(&b).unwrap(), "b\n");

    // Close All: Save all saves each, then closes everything.
    h.keys("cmd-down");
    h.type_text("y");
    h.keys("cmd-n");
    h.type_text("New");
    h.keys("cmd-k w");
    assert_eq!(
        h.prompt().map(|(_, detail)| detail).as_deref(),
        Some("d.txt\nuntitled")
    );
    h.answer("Save all");
    let new = dir.path("new.txt");
    h.cx.simulate_new_path_selection(|_| Some(new.clone()));
    h.draw();
    assert_eq!(std::fs::read_to_string(&d).unwrap(), "d\ny\n");
    assert_eq!(std::fs::read_to_string(&new).unwrap(), "New\n");
    assert!(h.labels(&pane).is_empty());
}

#[gpui_kit::test]
fn closing_the_window_asks_about_unsaved_changes(cx: &mut TestAppContext) {
    let dir = TempDir::new("window");
    let (a, b) = (dir.path("a.txt"), dir.path("b.txt"));
    let mut h = Harness::new(cx, &[Doc::File(&a, "a\n"), Doc::File(&b, "b\n")]);
    for tab in ["ctrl-1", "ctrl-2"] {
        h.keys(tab);
        h.keys("cmd-down");
        h.type_text("x");
    }

    assert!(!h.cx.simulate_close(), "the window waits for an answer");
    h.draw();
    assert_eq!(
        h.prompt(),
        Some((
            "Do you want to save all changes in the following files?".into(),
            "a.txt\nb.txt".into()
        ))
    );
    h.answer("Cancel");
    assert_eq!(cx.update(|cx| cx.windows().len()), 1);

    // cmd-shift-w asks the same. Saving closes the window, so there is
    // nothing left to draw.
    h.keys("cmd-shift-w");
    h.cx.simulate_prompt_answer("Save all");
    h.cx.run_until_parked();
    assert_eq!(std::fs::read_to_string(&a).unwrap(), "a\nx\n");
    assert_eq!(std::fs::read_to_string(&b).unwrap(), "b\nx\n");
    assert_eq!(cx.update(|cx| cx.windows().len()), 0);
}
