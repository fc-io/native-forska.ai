//! The forska.ai app: the init of each of its crates, in order, and the
//! menu bar. `main.rs` opens the window.
//!
//! The crates depend one way: `db`, `ui` ← `workspace` ← `editor` and
//! `settings` ← `project` ← `agent` ← `forska`, as `docs/development.md`
//! ("Architecture") draws them. This crate may depend on all of them.

mod menus;

pub use menus::{APP_NAME, app_menus};

/// Loads the fonts and theme, binds this platform's keys, and plugs the
/// editor and the settings pages into the workspace. Call after
/// `gpui_kit::init`.
pub fn init(cx: &mut gpui_kit::App) {
    init_with_keymap(cx, workspace::Keymap::current());
}

/// [`init`] with a given keymap, so tests see the same keys on every
/// platform.
pub fn init_with_keymap(cx: &mut gpui_kit::App, keymap: workspace::Keymap) {
    ui::init(cx);
    workspace::init_with_keymap(cx, keymap);
    editor::init(cx);
    settings::init(cx);
}

#[cfg(test)]
mod tests {
    use project::layout::Layout;

    #[test]
    fn the_welcome_example_is_a_layout_of_the_projects_boxes_that_runs() {
        let welcome = include_str!("../assets/demo/Welcome.md");
        let start = welcome.find("```json\n").expect("an example") + "```json\n".len();
        let example = &welcome[start..start + welcome[start..].find("```\n").expect("its end")];
        let layout = Layout::parse(example).expect("a layout");
        assert_eq!(layout.to_json(), example);
        assert!(layout.can_run());
        // Its boxes are the sample project's, which the rows keep.
        for row in layout.rows() {
            for route in row.data_sources.iter().flatten() {
                let sources = project::data_sources::SAMPLE_IMPORT_ROUTES;
                assert!(sources.iter().any(|(_, sample)| sample == route), "{route}");
            }
            for id in row.prompts.iter().flatten() {
                let prompts = project::ai_classifiers::SAMPLE_PROMPTS;
                assert!(prompts.contains(&format!(r#""id": "{id}""#)), "{id}");
            }
        }
    }
}
