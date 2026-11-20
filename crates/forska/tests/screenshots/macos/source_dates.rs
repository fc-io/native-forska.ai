//! The snapshots of a data source's date range: its form, and the range
//! on the Data Source page and the 🔬 tab.

use chrono::NaiveDate;

use super::*;

const PREPRINTS: &str = "/api/datasources/import/europe-pmc-ppr";

fn date(text: &str) -> NaiveDate {
    NaiveDate::parse_from_str(text, "%Y-%m-%d").expect("a date")
}

impl Shot {
    /// Opens the date range form of Europe PMC preprints on the first row,
    /// as its entry in the "Add Data Source" menu or a click on its row
    /// does, with the range it has.
    fn open_preprints_form(&mut self) {
        let tree = self.tree();
        self.cx
            .update_window(self.window, |_, window, cx| {
                let sources = tree.read(cx).data_sources().clone();
                let row = tree.read(cx).levels(cx)[0].id;
                sources.update(cx, |sources, cx| {
                    sources.open_form(row, &PREPRINTS.into(), window, cx)
                });
            })
            .unwrap();
        self.draw();
    }

    /// Opens the date range form of Europe PMC preprints on the first row,
    /// as its entry in the "Add Data Source" menu does, with 2020-01-01 to
    /// 2024-12-31 picked.
    fn fill_preprints_form(&mut self) {
        let tree = self.tree();
        self.cx
            .update_window(self.window, |_, window, cx| {
                let sources = tree.read(cx).data_sources().clone();
                let row = tree.read(cx).levels(cx)[0].id;
                sources.update(cx, |sources, cx| {
                    sources.open_form(row, &PREPRINTS.into(), window, cx);
                    sources.set_ongoing(false, cx);
                });
                let form = sources.read(cx).form().expect("the form");
                let (from, to) = (form.from.clone(), form.to.clone());
                for (picker, day) in [(from, "2020-01-01"), (to, "2024-12-31")] {
                    picker.update(cx, |picker, cx| picker.set_date(date(day), window, cx));
                }
            })
            .unwrap();
        self.draw();
    }

    /// Confirms the open date range form, as its button does.
    fn confirm_form(&mut self) {
        let tree = self.tree();
        self.cx.update(|cx| {
            let sources = tree.read(cx).data_sources().clone();
            sources.update(cx, |sources, cx| sources.confirm_form(cx));
        });
        self.draw();
    }
}

pub(super) fn trials() -> Vec<Trial> {
    vec![
        // Europe PMC preprints picked from the "Add Data Source" menu: its
        // form above the list, "Add records from Europe PMC preprints",
        // "Date From" at 2026-01-01, "Date To" disabled under "Keep adding
        // new records", checked, with its line under it, and "Cancel" and
        // "Add Data Source" bottom right. Nothing is added yet, and the
        // empty line steps aside for the form.
        tree_snapshot("97-data-source-form", false, |shot| {
            shot.click(point(px(623.), px(169.)));
            shot.open_preprints_form();
            shot.move_to(point(px(640.), px(700.)), None);
        }),
        // Added: the form gone, the source listed alone with its range
        // under its name, its remove × hidden until the row is hovered.
        tree_snapshot("98-data-source-range", false, |shot| {
            shot.click(point(px(623.), px(169.)));
            shot.fill_preprints_form();
            shot.confirm_form();
            shot.move_to(point(px(640.), px(700.)), None);
        }),
        // Back on the 🔬 tab: the source's box shows its range under its
        // name.
        tree_snapshot("99-tree-data-source-range", false, |shot| {
            shot.click(point(px(623.), px(169.)));
            shot.fill_preprints_form();
            shot.confirm_form();
            shot.key("cmd-w");
            shot.move_to(point(px(640.), px(700.)), None);
        }),
        // A click on its row: the form again, "Records from Europe PMC
        // preprints", 2020-01-01 to 2024-12-31 picked, "Keep adding new
        // records" unchecked, and "Cancel" and "Save".
        tree_snapshot("100-data-source-edit-form", false, |shot| {
            shot.click(point(px(623.), px(169.)));
            shot.fill_preprints_form();
            shot.confirm_form();
            shot.open_preprints_form();
            shot.move_to(point(px(640.), px(700.)), None);
        }),
        // Two sources added, the first's × hovered: the row highlighted
        // and its round remove × shown at its right, as on a 🔬 box.
        tree_snapshot("101-data-source-remove-hover", false, |shot| {
            shot.click(point(px(623.), px(169.)));
            shot.preprints_and_openalex_on();
            shot.move_to(point(px(1081.), px(181.)), None);
        }),
    ]
}
