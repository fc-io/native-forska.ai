//! The snapshots of Compare: its box, its page and its settings page.

use std::path::PathBuf;

use project::analyses::{
    compare::{CONFLICT_RESOLUTIONS, HUMAN_SCREENING, OPUS_PROJECT},
    open_analysis_page, open_analysis_settings,
};

use super::*;

impl Shot {
    /// Makes the Compare of the Analysis or transformation row at `ix` on
    /// the 🔬 tab compare with the projects `ids`, as its
    /// settings page's cards do, and with the projects in the files
    /// `imported`, as "Import Project…" does.
    fn compare_with(&mut self, ix: usize, ids: &[&'static str], imported: &[&'static str]) {
        let tree = self.tree();
        self.cx.update(|cx| {
            let row = tree.read(cx).levels(cx)[ix].id;
            let analyses = tree.read(cx).analyses().clone();
            analyses.update(cx, |analyses, cx| {
                for id in ids {
                    analyses.toggle_compared(row, &(*id).into(), cx);
                }
                let paths: Vec<PathBuf> = imported.iter().map(PathBuf::from).collect();
                analyses.import_projects(row, &paths, cx);
            });
        });
        self.draw();
    }

    /// Gives the app folders in a new temporary directory, `projects/`
    /// seeded, as the app's at launch.
    fn app_folders(&mut self) {
        let root = tempfile::tempdir().expect("a temporary directory").keep();
        let projects = root.join("projects");
        project::file::seed_projects(&root, &projects).expect("the projects seeded");
        self.cx
            .update(|cx| project::app_folders::AppFolders::new(root).set_global(cx));
    }

    /// Imports the file `path` as Compare's settings page's "Import
    /// Project…" does, for the Compare of the row at `ix`: into the app
    /// folders' `projects/`, picked.
    fn import_into_projects(&mut self, ix: usize, path: &'static str) {
        let tree = self.tree();
        self.cx.update(|cx| {
            let row = tree.read(cx).levels(cx)[ix].id;
            let analyses = tree.read(cx).analyses().clone();
            let dir = project::app_folders::AppFolders::global(cx)
                .expect("app folders")
                .projects();
            let file = project::analyses::compare::import_project(&dir, &PathBuf::from(path))
                .expect("the project imported");
            let id = project::file::file_stem(&file).into();
            analyses.update(cx, |analyses, cx| analyses.pick_compared(row, id, cx));
        });
        self.draw();
    }

    /// Shows the Compare analysis page of the Analysis or transformation
    /// row at `ix` on the 🔬 tab, as its box's eye does, or with
    /// `settings`, its settings page, as the cog wheel does.
    fn show_compare(&mut self, ix: usize, settings: bool) {
        let (tree, workspace) = (self.tree(), self._workspace.clone());
        self.cx
            .update_window(self.window, |_, window, cx| {
                let setup = tree.read(cx).setup().clone();
                let id = tree.read(cx).levels(cx)[ix].id;
                workspace.update(cx, |workspace, cx| {
                    let open = if settings {
                        open_analysis_settings
                    } else {
                        open_analysis_page
                    };
                    open(workspace, setup, id, Analysis::Compare, window, cx)
                })
            })
            .unwrap();
        self.draw();
    }
}

/// The Europe PMC PubMed Mirror and OpenAlex on, a prompt included and
/// Compare run on the Analysis or transformation row.
fn compare_running(shot: &mut Shot) {
    shot.sources_on(&[
        "/api/datasources/import/pubmed",
        "/api/datasources/import/openalex",
    ]);
    shot.include_prompts(1);
    shot.run_analysis(2, Analysis::Compare);
}

pub(super) fn trials() -> Vec<Trial> {
    vec![
        // Compare's box: the Filter's eye, cog wheel and "…" under its
        // name. The pointer is over the box, which shows its remove
        // button.
        tree_snapshot("85-tree-compare", false, |shot| {
            compare_running(shot);
            shot.move_to(point(px(721.), px(508.)), None);
        }),
        // Its page, comparing with the Opus project, the human screening
        // and the conflict resolutions: the statistics of each pair, then
        // the articles the row receives, each judge's answer in a column,
        // those in conflict tinted red and those all agree on green.
        tree_snapshot("86-compare-page", false, |shot| {
            compare_running(shot);
            shot.compare_with(
                2,
                &[OPUS_PROJECT, HUMAN_SCREENING, CONFLICT_RESOLUTIONS],
                &[],
            );
            shot.show_compare(2, false);
            shot.move_to(point(px(120.), px(400.)), None);
        }),
        // Its settings page, on app folders whose projects/ was seeded:
        // the project files there as cards, by name, each of the kind its
        // rows make it, with its rows, two of them picked, and a table of
        // decisions imported, a project file now too, picked.
        tree_snapshot("87-compare-settings", false, |shot| {
            compare_running(shot);
            shot.app_folders();
            shot.compare_with(2, &[OPUS_PROJECT, HUMAN_SCREENING], &[]);
            shot.import_into_projects(2, "/tmp/exports/review_412_decisions.csv");
            shot.show_compare(2, true);
            shot.move_to(point(px(120.), px(400.)), None);
        }),
    ]
}
