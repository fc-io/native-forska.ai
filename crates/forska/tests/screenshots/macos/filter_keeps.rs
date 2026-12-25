//! The snapshots of what the Filter keeps of AI Classifiers whose answers
//! are a range or any text: its analysis page and the 🔬 page's counts.

use super::*;

impl Shot {
    /// The Europe PMC PubMed Mirror and OpenAlex on, the first prompt's
    /// answers whole numbers from 1 to 10 and the second's any text, both
    /// included, and the Filter run, keeping the numbers 4 to 8 of the
    /// first and of the second the answers that include "Adults".
    fn filter_keeping_a_range_and_text(&mut self) {
        self.sources_on(&[
            "/api/datasources/import/pubmed",
            "/api/datasources/import/openalex",
        ]);
        self.set_answer_type(0, "1 <= number.integer <= 10");
        self.set_answer_type(1, "");
        self.include_prompts(2);
        self.run_ai_filter(2);
        self.keep_range(2, 0, (4, 8));
        self.keep_text(2, 1, TextKeep::Includes, "Adults");
    }
}

pub(super) fn trials() -> Vec<Trial> {
    vec![
        // Its eye clicked: the Filter analysis page, where the selects
        // would be, says what it keeps of each, "Keep answers from 4 to 8"
        // and "Includes “Adults”", under their headings, and lists the
        // records whose articles give both.
        tree_snapshot("102-filter-analysis-kept", false, |shot| {
            shot.filter_keeping_a_range_and_text();
            shot.click(point(px(685.), px(552.)));
            shot.move_to(point(px(120.), px(400.)), None);
        }),
        // Count records under it: its box counts the records the Filter
        // forwards, those of the 135 it keeps.
        tree_snapshot("103-tree-filter-kept-counts", false, |shot| {
            shot.filter_keeping_a_range_and_text();
            shot.insert_row_below(2);
            shot.make_analysis(3);
            shot.run_analysis(3, Analysis::CountRecords);
            shot.move_to(point(px(640.), px(30.)), None);
        }),
    ]
}
