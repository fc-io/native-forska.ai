//! The snapshot of Deduplicate's settings page.

use project::analyses::open_analysis_settings;

use super::*;

impl Shot {
    /// Shows the settings page of the Deduplicate of the Analysis or
    /// transformation row at `ix` on the 🔬 tab, as its box does.
    fn show_deduplicate_settings(&mut self, ix: usize) {
        let (tree, workspace) = (self.tree(), self._workspace.clone());
        self.cx
            .update_window(self.window, |_, window, cx| {
                let setup = tree.read(cx).setup().clone();
                let id = tree.read(cx).levels(cx)[ix].id;
                workspace.update(cx, |workspace, cx| {
                    open_analysis_settings(workspace, setup, id, Analysis::Deduplicate, window, cx)
                })
            })
            .unwrap();
        self.draw();
    }
}

pub(super) fn trials() -> Vec<Trial> {
    vec![
        // Its settings page with the three sample sources on: how it finds
        // duplicates, by identifiers (picked, the default), by title and
        // abstract, or by an LLM, under a heading with no count, each saying what
        // it does and how many of the 141 records it finds duplicates: 30,
        // 5 and 40, of the 41 there are.
        tree_snapshot("96-deduplicate-settings", false, |shot| {
            shot.sources_on(&[
                "/api/datasources/import/europe-pmc-ppr",
                "/api/datasources/import/pubmed",
                "/api/datasources/import/openalex",
            ]);
            shot.include_prompts(1);
            shot.run_analysis(2, Analysis::Deduplicate);
            shot.show_deduplicate_settings(2);
            shot.move_to(point(px(120.), px(600.)), None);
        }),
    ]
}
