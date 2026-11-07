//! The snapshots of human classification: the seeded "Human screening" and
//! "Conflict resolutions" projects' 🔬 pages, with their boxes, and each
//! box's settings page and page, in a table and at random.

use project::{
    file::SEEDED_PROJECTS,
    human_classifiers::{HumanView, open_human_page, open_human_settings},
    layout::Layout,
};

use super::*;

/// The seeded projects, by their place in [`SEEDED_PROJECTS`].
const HUMAN_SCREENING: usize = 1;
const CONFLICT_RESOLUTIONS: usize = 2;

impl Shot {
    /// Gives the 🔬 tab the layout of the seeded project `ix`, as opening
    /// its file does.
    fn seeded_project(&mut self, ix: usize) {
        let tree = self.tree();
        let layout = Layout::parse(SEEDED_PROJECTS[ix].1).expect("a seeded project");
        self.cx.update(|cx| {
            let tree_layout = tree.read(cx).layout().clone();
            tree_layout.update(cx, |tree_layout, cx| tree_layout.set_layout(layout, cx));
        });
        self.draw();
    }

    /// Shows the page of the human classification box of the row at `ix`
    /// on the 🔬 tab, as its eye does, or with `settings`, its settings
    /// page, as its cog wheel does.
    fn show_human(&mut self, ix: usize, settings: bool) {
        self.show_human_as(ix, settings, None)
    }

    /// [`Self::show_human`], with the page showing its records as `view`
    /// says.
    fn show_human_as(&mut self, ix: usize, settings: bool, view: Option<HumanView>) {
        let (tree, workspace) = (self.tree(), self._workspace.clone());
        self.cx
            .update_window(self.window, |_, window, cx| {
                let setup = tree.read(cx).setup().clone();
                let id = tree.read(cx).levels(cx)[ix].id;
                workspace.update(cx, |workspace, cx| {
                    if settings {
                        open_human_settings(workspace, setup, id, window, cx)
                    } else {
                        open_human_page(workspace, setup, id, view, window, cx)
                    }
                })
            })
            .unwrap();
        self.draw();
    }
}

pub(super) fn trials() -> Vec<Trial> {
    vec![
        // The seeded "Human screening": its sources, then a human
        // classification row holding a human screening box, with its eye,
        // cog wheel and "…" under its name and how many decisions it holds.
        tree_snapshot("88-human-screening-tree", false, |shot| {
            shot.seeded_project(HUMAN_SCREENING);
            shot.move_to(point(px(1200.), px(780.)), None);
        }),
        // Its settings page: the decisions the sample's, and its reviewer.
        tree_snapshot("89-human-screening-settings", false, |shot| {
            shot.seeded_project(HUMAN_SCREENING);
            shot.show_human(1, true);
            shot.move_to(point(px(1200.), px(780.)), None);
        }),
        // Its page: the articles the row receives, each with the
        // reviewer's decision, which is the screening's, or a dash for
        // those left to screen.
        tree_snapshot("90-human-screening-page", false, |shot| {
            shot.seeded_project(HUMAN_SCREENING);
            shot.show_human(1, false);
            shot.move_to(point(px(1200.), px(780.)), None);
        }),
        // Its page at random: a record left to screen, its title, authors
        // and abstract, with Yes, No, Maybe and Skip, and how many are left
        // in the header.
        tree_snapshot("94-human-screening-at-random", false, |shot| {
            shot.seeded_project(HUMAN_SCREENING);
            shot.show_human_as(1, false, Some(HumanView::AtRandom));
            shot.move_to(point(px(1200.), px(780.)), None);
        }),
        // The seeded "Conflict resolutions": its sources, the AI
        // Classifiers, the human screening and the conflict resolution
        // that settles them, saying how many conflicts it settled.
        tree_snapshot("91-conflict-resolutions-tree", false, |shot| {
            shot.seeded_project(CONFLICT_RESOLUTIONS);
            shot.move_to(point(px(1200.), px(780.)), None);
        }),
        // The conflict resolution's settings page: the sample's
        // resolutions, the two judges it settles and who resolved them.
        tree_snapshot("92-conflict-resolution-settings", false, |shot| {
            shot.seeded_project(CONFLICT_RESOLUTIONS);
            shot.show_human(3, true);
            shot.move_to(point(px(1200.), px(780.)), None);
        }),
        // Its page: each article's judges, whether they conflict, tinted
        // red where they do, and the resolution.
        tree_snapshot("93-conflict-resolutions-page", false, |shot| {
            shot.seeded_project(CONFLICT_RESOLUTIONS);
            shot.show_human(3, false);
            shot.move_to(point(px(1200.), px(780.)), None);
        }),
        // Its page at random: no conflict left to resolve, as the sample's
        // resolutions settle them all, so a notice in place of a card.
        tree_snapshot("95-conflict-resolutions-at-random", false, |shot| {
            shot.seeded_project(CONFLICT_RESOLUTIONS);
            shot.show_human_as(3, false, Some(HumanView::AtRandom));
            shot.move_to(point(px(1200.), px(780.)), None);
        }),
    ]
}
