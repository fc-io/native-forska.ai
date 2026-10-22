//! The editor tab, driven through key events in a headless window and
//! checked against Zed's behaviour: typing, saving, the prompts for unsaved
//! changes, split views on one buffer, reopening and opening files.

use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};

use workspace::{Keymap, Pane, Workspace, placeholder::PlaceholderPanel};

use editor::{Buffer, Editor};
use gpui_kit::{
    AppContext, Bounds, Entity, Point, TestAppContext, VisualTestContext, WindowBounds,
    WindowOptions, px, size,
};

/// A temporary directory, removed when dropped.
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "forska-editor-test-{}-{}-{name}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        // The editor resolves paths; so do the tests, to compare them.
        Self(std::fs::canonicalize(&dir).unwrap())
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    /// The names in the directory, sorted.
    fn entries(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(&self.0)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// What a test opens: a file-backed buffer or an untitled one.
enum Doc<'a> {
    File(&'a Path, &'a str),
    Untitled(&'a str),
}

struct Harness {
    cx: VisualTestContext,
    workspace: Entity<Workspace>,
}

impl Harness {
    /// A window with one pane holding an editor per doc, the last active and
    /// focused. Keys are Zed's macOS ones on every platform.
    fn new(cx: &mut TestAppContext, docs: &[Doc]) -> Self {
        Self::with_keymap(cx, docs, Keymap::MacOs)
    }

    fn with_keymap(cx: &mut TestAppContext, docs: &[Doc], keymap: Keymap) -> Self {
        cx.update(|cx| {
            gpui_kit::init(cx);
            ui::init(cx);
            workspace::init_with_keymap(cx, keymap);
            editor::init(cx);
        });
        let docs: Vec<(Option<PathBuf>, String)> = docs
            .iter()
            .map(|doc| match doc {
                Doc::File(path, text) => {
                    std::fs::write(path, text).unwrap();
                    (Some(path.to_path_buf()), text.to_string())
                }
                Doc::Untitled(text) => (None, text.to_string()),
            })
            .collect();
        let (window, workspace) = cx.update(|cx| {
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(Bounds {
                        origin: Point::default(),
                        size: size(px(1200.), px(800.)),
                    })),
                    ..Default::default()
                },
                cx,
                |window, cx| {
                    cx.new(|cx| {
                        let mut workspace = Workspace::new(window, cx);
                        workspace.set_new_item(|window, cx| {
                            Box::new(cx.new(|cx| Editor::untitled(window, cx)))
                        });
                        for (path, text) in docs {
                            let buffer = cx.new(|cx| Buffer::new(&text, path, cx));
                            let editor = cx.new(|cx| Editor::new(buffer, window, cx));
                            workspace.add_item_to_active_pane(Box::new(editor), false, window, cx);
                        }
                        workspace.add_panel(cx.new(PlaceholderPanel::new), window, cx);
                        workspace.focus_active_pane(window, cx);
                        workspace
                    })
                },
            )
            .expect("open the workspace window")
        });
        cx.update_window(window, |_, window, _| window.activate_window())
            .unwrap();
        let mut harness = Self {
            cx: VisualTestContext::from_window(window, cx),
            workspace,
        };
        harness.draw();
        harness
    }

    fn draw(&mut self) {
        self.cx.run_until_parked();
        self.cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });
        self.cx.run_until_parked();
    }

    fn keys(&mut self, keystrokes: &str) {
        self.cx.simulate_keystrokes(keystrokes);
        self.draw();
    }

    fn type_text(&mut self, text: &str) {
        self.cx.simulate_input(text);
        self.draw();
    }

    fn answer(&mut self, button: &str) {
        self.cx.simulate_prompt_answer(button);
        self.draw();
    }

    /// The open prompt's message and detail.
    fn prompt(&mut self) -> Option<(String, String)> {
        self.cx.pending_prompt()
    }

    fn panes(&mut self) -> Vec<Entity<Pane>> {
        self.workspace
            .read_with(&self.cx, |workspace, _| workspace.panes().to_vec())
    }

    fn active_pane(&mut self) -> Entity<Pane> {
        self.workspace
            .read_with(&self.cx, |workspace, _| workspace.active_pane().clone())
    }

    fn labels(&mut self, pane: &Entity<Pane>) -> Vec<String> {
        self.cx.read(|cx| {
            pane.read(cx)
                .items()
                .map(|item| item.tab_content_text(cx).to_string())
                .collect()
        })
    }

    fn active_label(&mut self) -> Option<String> {
        let pane = self.active_pane();
        self.cx.read(|cx| {
            pane.read(cx)
                .active_item()
                .map(|item| item.tab_content_text(cx).to_string())
        })
    }

    /// The editors in `pane`, in tab order.
    fn editors(&mut self, pane: &Entity<Pane>) -> Vec<Entity<Editor>> {
        self.cx.read(|cx| {
            pane.read(cx)
                .items()
                .map(|item| {
                    item.to_any_view()
                        .downcast::<Editor>()
                        .expect("an editor tab")
                })
                .collect()
        })
    }

    fn active_editor(&mut self) -> Entity<Editor> {
        let pane = self.active_pane();
        self.cx.read(|cx| {
            pane.read(cx)
                .active_item()
                .expect("an active tab")
                .to_any_view()
                .downcast::<Editor>()
                .expect("an editor tab")
        })
    }

    fn text(&mut self, editor: &Entity<Editor>) -> String {
        self.cx.read(|cx| editor.read(cx).text(cx))
    }

    fn dirty(&mut self, editor: &Entity<Editor>) -> bool {
        self.cx
            .read(|cx| editor.read(cx).buffer().read(cx).is_dirty())
    }

    /// Whether the tab labelled `label` shows the dirty dot.
    fn dot(&mut self, label: &str) -> bool {
        let selector: &'static str = Box::leak(format!("tab-dirty-{label}").into_boxed_str());
        self.cx.debug_bounds(selector).is_some()
    }

    fn select(&mut self, editor: &Entity<Editor>, range: std::ops::Range<usize>) {
        let state = self.cx.read(|cx| editor.read(cx).state().clone());
        self.cx
            .update(|_, cx| state.update(cx, |state, cx| state.set_selected_range(range, cx)));
        self.draw();
    }

    fn selection(&mut self, editor: &Entity<Editor>) -> std::ops::Range<usize> {
        self.cx.read(|cx| editor.read(cx).selected_range(cx))
    }
}

fn strings(labels: &[&str]) -> Vec<String> {
    labels.iter().map(|label| label.to_string()).collect()
}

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

#[gpui_kit::test]
fn opening_an_open_file_activates_its_tab(cx: &mut TestAppContext) {
    let dir = TempDir::new("open");
    let (a, b, c) = (dir.path("a.json"), dir.path("b.yaml"), dir.path("c.toml"));
    std::fs::write(&c, "[package]\r\nname = \"c\"\r\n").unwrap();
    let mut h = Harness::new(cx, &[Doc::File(&a, "{}\n"), Doc::File(&b, "b: 1\n")]);
    let pane = h.active_pane();

    h.keys("cmd-o");
    h.cx.simulate_path_prompt_response(|options| {
        assert!(options.files && !options.directories && options.multiple);
        Some(vec![a.clone()])
    });
    h.draw();
    assert_eq!(h.labels(&pane), strings(&["a.json", "b.yaml"]));
    assert_eq!(h.active_label().as_deref(), Some("a.json"));

    // A file that isn't open opens in a new tab after the active one, with
    // CRLF line endings shown as LF and written back as CRLF.
    h.keys("cmd-o");
    h.cx.simulate_path_prompt_response(|_| Some(vec![c.clone()]));
    h.draw();
    assert_eq!(h.labels(&pane), strings(&["a.json", "c.toml", "b.yaml"]));
    let c_editor = h.active_editor();
    assert_eq!(h.text(&c_editor), "[package]\nname = \"c\"\n");
    assert!(!h.dot("c.toml"));
    h.keys("cmd-down");
    h.type_text("version = \"1\"");
    h.keys("cmd-s");
    assert_eq!(
        std::fs::read_to_string(&c).unwrap(),
        "[package]\r\nname = \"c\"\r\nversion = \"1\"\r\n"
    );

    // In another pane, the same file opens a second editor on its buffer.
    h.keys("cmd-k right");
    let right = h.active_pane();
    h.keys("cmd-o");
    h.cx.simulate_path_prompt_response(|_| Some(vec![a.clone()]));
    h.draw();
    assert_eq!(h.labels(&right), strings(&["c.toml", "a.json"]));
    let editors = h.editors(&pane);
    let right_a = h.active_editor();
    let shared =
        h.cx.read(|cx| editors[0].read(cx).buffer() == right_a.read(cx).buffer());
    assert!(shared, "one buffer per file");

    // A file that can't be read says so.
    h.keys("cmd-o");
    h.cx.simulate_path_prompt_response(|_| Some(vec![dir.path("missing.txt")]));
    h.draw();
    assert!(
        h.prompt()
            .is_some_and(|(message, _)| message.starts_with("Could not open")),
        "{:?}",
        h.prompt()
    );
    h.answer("OK");
}

#[gpui_kit::test]
fn tabs_with_the_same_file_name_show_their_directory(cx: &mut TestAppContext) {
    let dir = TempDir::new("disambiguate");
    for sub in ["src", "docs", "other"] {
        std::fs::create_dir_all(dir.path(sub)).unwrap();
    }
    let (src, docs, other) = (
        dir.path("src/notes.md"),
        dir.path("docs/notes.md"),
        dir.path("other/readme.md"),
    );
    let mut h = Harness::new(
        cx,
        &[
            Doc::File(&src, ""),
            Doc::File(&docs, ""),
            Doc::File(&other, ""),
        ],
    );
    let pane = h.active_pane();
    let (details, descriptions) = h.cx.read(|cx| {
        let items: Vec<_> = pane.read(cx).items().cloned().collect();
        let details = workspace::tab_details(&items, cx);
        let editors: Vec<Entity<Editor>> = items
            .iter()
            .map(|item| item.to_any_view().downcast::<Editor>().unwrap())
            .collect();
        let descriptions: Vec<Option<String>> = editors
            .iter()
            .zip(&details)
            .map(|(editor, detail)| {
                use workspace::Item as _;
                (*detail > 0)
                    .then(|| editor.read(cx).tab_description(*detail, cx))
                    .flatten()
                    .map(|text| text.to_string())
            })
            .collect();
        (details, descriptions)
    });
    assert_eq!(details, vec![1, 1, 0]);
    assert_eq!(
        descriptions,
        vec![Some("src".to_string()), Some("docs".to_string()), None]
    );
    assert_eq!(
        h.labels(&pane),
        strings(&["notes.md", "notes.md", "readme.md"])
    );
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

#[gpui_kit::test]
fn linux_editing_keys(cx: &mut TestAppContext) {
    ctrl_keys_edit_and_save(cx, Keymap::Linux);
}

#[gpui_kit::test]
fn windows_editing_keys(cx: &mut TestAppContext) {
    ctrl_keys_edit_and_save(cx, Keymap::Windows);
}

/// Zed's Linux and Windows keymaps use ctrl where macOS uses cmd.
fn ctrl_keys_edit_and_save(cx: &mut TestAppContext, keymap: Keymap) {
    let dir = TempDir::new("ctrl");
    let path = dir.path("keys.txt");
    let mut h = Harness::with_keymap(cx, &[Doc::File(&path, "alpha beta\n")], keymap);
    let editor = h.active_editor();

    h.keys("ctrl-end");
    assert_eq!(h.selection(&editor), 11..11);
    h.keys("ctrl-home ctrl-right");
    assert_eq!(h.selection(&editor), 5..5, "ctrl-right moves by word");
    h.type_text("!");
    assert_eq!(h.text(&editor), "alpha! beta\n");
    h.keys("ctrl-z");
    assert_eq!(h.text(&editor), "alpha beta\n");
    h.keys("ctrl-y");
    assert_eq!(h.text(&editor), "alpha! beta\n");
    h.keys("ctrl-z ctrl-shift-z");
    assert_eq!(h.text(&editor), "alpha! beta\n");
    h.keys("ctrl-a");
    assert_eq!(h.selection(&editor), 0..12, "ctrl-a selects all");
    h.type_text("gamma");
    assert_eq!(h.text(&editor), "gamma");

    h.keys("ctrl-s");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "gamma\n");
    assert!(!h.dot("keys.txt"));

    h.keys("ctrl-shift-s");
    let copy = dir.path("copy.txt");
    h.cx.simulate_new_path_selection(|_| Some(copy.clone()));
    h.draw();
    assert_eq!(h.active_label().as_deref(), Some("copy.txt"));

    h.keys("ctrl-n");
    assert_eq!(h.active_label().as_deref(), Some("untitled"));
    h.type_text("draft");
    h.keys("ctrl-w");
    assert!(h.cx.has_pending_prompt());
    h.answer("Don't Save");
    assert_eq!(h.active_label().as_deref(), Some("copy.txt"));

    h.keys("ctrl-o");
    assert!(h.cx.did_prompt_for_paths());
    h.cx.simulate_path_prompt_response(|_| None);
    h.draw();
}
