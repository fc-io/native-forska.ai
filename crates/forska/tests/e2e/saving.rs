//! Saving without being asked: the file written once typing stops, and
//! what was typed coming back after the app is killed mid-typing, as at a
//! power cut.

use super::*;

/// Types `text`, a lowercase word, with no modifiers.
fn type_word(text: &str) {
    for ch in text.chars() {
        let code = match ch {
            'h' => input::KEY_H,
            'e' => input::KEY_E,
            'l' => input::KEY_L,
            'o' => input::KEY_O,
            other => panic!("no key code for {other:?}"),
        };
        input::key(code, input::NO_FLAGS);
    }
}

#[test]
#[ignore = "drives the real app: needs Accessibility permission and the keyboard"]
fn the_file_is_written_once_typing_stops() {
    let name = "the_file_is_written_once_typing_stops";
    let data = app::data_dir(name);
    let mut app = App::launch_editors_in(name, &data);
    input::click(app.ui().tab("Welcome.md").frame.center());
    app.wait("the Markdown file", |ui| {
        ui.editors.iter().any(|editor| editor.label == "Welcome.md")
    });
    input::key(input::KEY_DOWN, input::COMMAND);
    type_word("hello");
    app.wait("the typed text", |ui| {
        ui.editors.iter().any(|editor| {
            editor.label == "Welcome.md"
                && editor
                    .value
                    .as_deref()
                    .is_some_and(|text| text.ends_with("hello"))
        })
    });
    // A second after the last key, the file has it, with no Save, and the
    // tab shows nothing unsaved.
    let file = data.join("demo/Welcome.md");
    let deadline = Instant::now() + TIMEOUT;
    while !std::fs::read_to_string(&file).is_ok_and(|text| text.ends_with("hello")) {
        assert!(Instant::now() < deadline, "the file was never written");
        sleep(Duration::from_millis(100));
    }
    assert_eq!(app.ui().titles(), [EDITOR_TABS]);
}

#[test]
#[ignore = "drives the real app: needs Accessibility permission and the keyboard"]
fn what_was_typed_comes_back_after_the_app_is_killed() {
    let name = "what_was_typed_comes_back_after_the_app_is_killed";
    let data = app::data_dir(name);
    let mut app = App::launch_editors_in(name, &data);
    // The Markdown file, typed into: its text is in the journal at once,
    // and written to the file only a second after the last key.
    input::click(app.ui().tab("Welcome.md").frame.center());
    app.wait("the Markdown file", |ui| {
        ui.editors.iter().any(|editor| editor.label == "Welcome.md")
    });
    input::key(input::KEY_DOWN, input::COMMAND);
    type_word("hello");
    let typed = |ui: &Ui| {
        ui.editors.iter().any(|editor| {
            editor.label == "Welcome.md"
                && editor
                    .value
                    .as_deref()
                    .is_some_and(|text| text.ends_with("hello"))
        })
    };
    app.wait("the typed text", typed);
    // Killed a moment later, with no chance to write or flush anything.
    sleep(Duration::from_millis(400));
    drop(app);

    let file = data.join("demo/Welcome.md");
    let written = std::fs::read_to_string(&file).unwrap();
    assert!(!written.ends_with("hello"), "the file was written already");

    let mut app = App::relaunch_in(name, &data, |ui| ui.titles() == [EDITOR_TABS]);
    input::click(app.ui().tab("Welcome.md").frame.center());
    app.wait("the typed text, from the journal", typed);
}
