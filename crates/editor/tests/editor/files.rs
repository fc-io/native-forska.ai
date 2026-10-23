//! Opening files, tabs with the same file name, and the Linux and Windows keys.

use super::*;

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
