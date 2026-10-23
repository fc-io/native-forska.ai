//! The editor tab, driven through key events in a headless window and
//! checked against Zed's behaviour: typing, saving, the prompts for unsaved
//! changes, split views on one buffer, reopening and opening files.

use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};

mod files;
mod saving;
mod views;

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
