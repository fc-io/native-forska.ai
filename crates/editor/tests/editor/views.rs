//! Split views on one buffer, and reopening a closed editor.

use super::*;

#[gpui_kit::test]
fn a_split_shares_the_buffer_and_keeps_each_cursor(cx: &mut TestAppContext) {
    let dir = TempDir::new("split");
    let path = dir.path("shared.md");
    let mut h = Harness::new(cx, &[Doc::File(&path, "line one\nline two\n")]);
    let left = h.active_editor();
    h.select(&left, 5..8);

    // cmd-k right opens a second view of the same buffer, as Zed clones
    // an editor, at the same selection.
    h.keys("cmd-k right");
    let panes = h.panes();
    assert_eq!(panes.len(), 2);
    let right = h.active_editor();
    assert_ne!(left, right);
    let same_buffer =
        h.cx.read(|cx| left.read(cx).buffer() == right.read(cx).buffer());
    assert!(same_buffer, "both views edit one buffer");
    assert_eq!(h.selection(&right), 5..8);

    // Typing before the left view's selection moves it along with its text.
    h.select(&right, 0..0);
    h.type_text("> ");
    assert_eq!(h.text(&right), "> line one\nline two\n");
    assert_eq!(h.text(&left), "> line one\nline two\n");
    assert_eq!(h.selection(&left), 7..10, "still on \"one\"");
    assert_eq!(h.selection(&right), 2..2);
    assert!(h.dot("shared.md"));

    // An edit in the left view shows on the right without moving its
    // cursor.
    h.keys("cmd-k cmd-left");
    h.type_text("1");
    assert_eq!(h.text(&left), "> line 1\nline two\n");
    assert_eq!(h.text(&right), "> line 1\nline two\n");
    assert_eq!(h.selection(&right), 2..2);

    // Undo in the left view undoes its edit in both.
    h.keys("cmd-z");
    assert_eq!(h.text(&right), "> line one\nline two\n");

    // Closing one view of the buffer loses nothing, so it doesn't ask.
    h.keys("cmd-k cmd-right");
    h.keys("cmd-w");
    assert!(!h.cx.has_pending_prompt());
    assert_eq!(h.panes().len(), 1);
    assert!(h.dirty(&left), "the other view keeps the changes");

    // Closing the last one does.
    h.keys("cmd-w");
    assert!(h.cx.has_pending_prompt());
    h.answer("Save");
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "> line one\nline two\n"
    );
}

#[gpui_kit::test]
fn an_edit_in_one_view_keeps_the_others_scroll_position(cx: &mut TestAppContext) {
    let dir = TempDir::new("scroll");
    let path = dir.path("long.txt");
    let text: String = (1..=300).map(|n| format!("line {n}\n")).collect();
    let mut h = Harness::new(cx, &[Doc::File(&path, &text)]);
    let left = h.active_editor();
    h.keys("cmd-k right");
    let right = h.active_editor();

    // Scroll the left view well down, with its cursor there.
    let left_state = h.cx.read(|cx| left.read(cx).state().clone());
    h.select(&left, 2000..2000);
    h.cx.update(|_, cx| {
        left_state.update(cx, |state, cx| {
            state.set_scroll_offset(gpui_kit::point(px(0.), px(-1500.)), cx)
        })
    });
    h.draw();
    let scroll = h.cx.read(|cx| left_state.read(cx).scroll_offset());
    assert!(scroll.y < px(-1000.), "scrolled: {scroll:?}");

    // Typing at the top of the right view leaves the left view where it was.
    h.select(&right, 0..0);
    h.type_text("new first line\n");
    assert!(h.text(&left).starts_with("new first line\nline 1\n"));
    assert_eq!(h.cx.read(|cx| left_state.read(cx).scroll_offset()), scroll);
    assert_eq!(h.selection(&left), 2015..2015);
}

#[gpui_kit::test]
fn cmd_shift_t_reopens_a_closed_editor_with_its_buffer(cx: &mut TestAppContext) {
    let dir = TempDir::new("reopen");
    let (a, b) = (dir.path("a.rs"), dir.path("b.rs"));
    let mut h = Harness::new(
        cx,
        &[Doc::File(&a, "fn a() {}\n"), Doc::File(&b, "fn b() {}\n")],
    );
    let pane = h.active_pane();
    let b_editor = h.active_editor();
    h.select(&b_editor, 3..4);
    h.keys("cmd-w");
    assert_eq!(h.labels(&pane), strings(&["a.rs"]));

    h.keys("cmd-shift-t");
    assert_eq!(h.labels(&pane), strings(&["a.rs", "b.rs"]));
    assert_eq!(h.active_editor(), b_editor, "the same editor comes back");
    assert_eq!(h.text(&b_editor), "fn b() {}\n");
    assert_eq!(h.selection(&b_editor), 3..4, "with its selection");

    // After "Don't Save", it comes back with the saved text.
    h.type_text("x");
    assert_eq!(h.text(&b_editor), "fn x() {}\n");
    h.keys("cmd-w");
    h.answer("Don't Save");
    h.keys("cmd-shift-t");
    assert_eq!(h.active_editor(), b_editor);
    assert_eq!(h.text(&b_editor), "fn b() {}\n");
    assert!(!h.dot("b.rs"));
}
