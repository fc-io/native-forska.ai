//! A data source's date range, the project's only one: the form a Europe
//! PMC source's entry in the "Add Data Source" menu opens, its row's click,
//! and the range on the page, the 🔬 tab and in the TOML.

use chrono::NaiveDate;
use project::{
    data_sources::{
        DateRange, END_BEFORE_START_ERROR, NO_END_ERROR, ONGOING_DESCRIPTION, ONGOING_LABEL,
    },
    layout::SourceDates,
};

use super::*;

const PREPRINTS: &str = "/api/datasources/import/europe-pmc-ppr";

fn date(text: &str) -> NaiveDate {
    NaiveDate::parse_from_str(text, "%Y-%m-%d").unwrap()
}

impl Harness {
    /// Opens the Data Source page of the first row, from its add box, or
    /// once it has boxes, its plus button.
    fn open_data_source_page(&mut self) {
        let tab = self.tab(TREE_TITLE).center();
        self.click(tab, MouseButton::Left);
        let add = match self.drawn("tree-level-0-add".into()) {
            true => "tree-level-0-add",
            false => "tree-level-0-add-button",
        };
        let add = self.bounds(add.into()).center();
        self.click(add, MouseButton::Left);
    }

    /// Picks the "Add Data Source" menu's entry `ix`, from its hover.
    fn pick_add_entry(&mut self, ix: usize) {
        let button = self.bounds("add-data-source-button".into()).center();
        self.move_to(button, None);
        let entry = self.bounds(format!("add-data-source-menu-{ix}")).center();
        self.click(entry, MouseButton::Left);
    }

    /// Picks `from` and `to` in the open date range form.
    fn pick_dates(&mut self, from: Option<&str>, to: Option<&str>) {
        let sources = self.data_sources();
        self.cx.update(|window, cx| {
            let form = sources.read(cx).form().expect("the form");
            let (from_picker, to_picker) = (form.from.clone(), form.to.clone());
            for (picker, day) in [(from_picker, from), (to_picker, to)] {
                picker.update(cx, |picker, cx| {
                    let day = gpui_kit::component::calendar::Date::Single(day.map(date));
                    picker.set_date(day, window, cx)
                });
            }
        });
        self.draw();
    }

    fn form_open(&mut self) -> bool {
        let sources = self.data_sources();
        self.cx.read(|cx| sources.read(cx).form().is_some())
    }

    fn preprints_range(&mut self) -> Option<DateRange> {
        let (sources, row) = (self.data_sources(), self.sources_row());
        self.cx
            .read(|cx| sources.read(cx).date_range(row, PREPRINTS))
    }

    fn sources_dates(&mut self) -> Option<Vec<SourceDates>> {
        self.layout().rows()[0].date_ranges.clone()
    }
}

#[gpui_kit::test]
fn a_europe_pmc_source_is_added_with_the_date_range_its_form_sets(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let pane = h.active_pane();
    h.open_data_source_page();
    let sources = h.data_sources();

    // Its entry opens the form above the list, titled for the source,
    // the source still off, the menu closed. As it opens, the range is
    // the source's own, up to today, the checkbox saying so.
    h.pick_add_entry(1);
    assert!(h.drawn("data-source-form".into()));
    assert!(h.drawn("data-source-form-ongoing-description".into()));
    let title = h.cx.read(|cx| {
        let sources = sources.read(cx);
        sources.form_title(sources.form().unwrap())
    });
    assert_eq!(title, "Add records from Europe PMC preprints");
    assert!(!h.drawn("add-data-source-menu".into()));
    assert!(h.sources_on().is_empty());
    // Nothing is listed yet, and the empty line steps aside for the form.
    assert!(!h.drawn("data-source-0".into()));
    assert!(!h.drawn("data-sources-empty".into()));
    let (ongoing, editing) = h.cx.read(|cx| {
        let form = sources.read(cx).form().unwrap();
        (form.ongoing, form.editing)
    });
    assert!(ongoing && !editing);
    assert_eq!(ONGOING_LABEL, "Keep adding new records");
    assert_eq!(
        ONGOING_DESCRIPTION,
        "Forska checks this source regularly and adds new records as they're published, \
         with no end date."
    );

    // "Cancel" leaves everything as it was.
    h.click_selector("data-source-form-cancel");
    assert!(!h.drawn("data-source-form".into()));
    assert!(h.sources_on().is_empty());
    assert!(h.drawn("data-sources-empty".into()));

    // Unchecked "Keep adding new records", "Date To" is asked for, and a range that
    // ends before it starts is refused, as the web app refuses it.
    h.pick_add_entry(1);
    h.click_selector("data-source-form-ongoing");
    h.click_selector("data-source-form-confirm");
    assert!(h.drawn("data-source-form-error".into()));
    assert_eq!(
        h.cx.read(|cx| sources.read(cx).form().unwrap().error),
        Some(NO_END_ERROR)
    );
    h.pick_dates(Some("2025-03-01"), Some("2025-01-01"));
    h.click_selector("data-source-form-confirm");
    assert_eq!(
        h.cx.read(|cx| sources.read(cx).form().unwrap().error),
        Some(END_BEFORE_START_ERROR)
    );
    assert!(h.sources_on().is_empty());

    // "Add Data Source" adds it with the range: it appears in the list,
    // which shows the range under its name, and the TOML holds it.
    h.pick_dates(Some("2020-01-01"), Some("2024-12-31"));
    h.click_selector("data-source-form-confirm");
    assert!(!h.form_open());
    assert_eq!(h.sources_on(), ["Europe PMC preprints"]);
    assert!(h.drawn("data-source-0".into()));
    assert!(!h.drawn("data-source-1".into()));
    assert!(!h.drawn("data-sources-empty".into()));
    let range = DateRange {
        from: date("2020-01-01"),
        to: Some(date("2024-12-31")),
    };
    assert_eq!(h.preprints_range(), Some(range));
    let row = h.sources_row();
    let subtitle = h.cx.read(|cx| {
        let sources = sources.read(cx);
        sources.subtitle(row, &sources.sources()[0])
    });
    assert_eq!(
        subtitle,
        Some(Subtitle::DateRange("2020-01-01 to 2024-12-31".into()))
    );
    assert_eq!(
        h.sources_dates(),
        Some(vec![SourceDates::of(PREPRINTS, range)])
    );

    // A click on its row opens its form to save its range, keeping it
    // added.
    h.click_selector("data-source-0");
    assert!(h.form_open());
    assert_eq!(h.sources_on(), ["Europe PMC preprints"]);
    let (ongoing, editing) = h.cx.read(|cx| {
        let form = sources.read(cx).form().unwrap();
        (form.ongoing, form.editing)
    });
    assert!(!ongoing && editing);
    let title = h.cx.read(|cx| {
        let sources = sources.read(cx);
        sources.form_title(sources.form().unwrap())
    });
    assert_eq!(title, "Records from Europe PMC preprints");
    h.click_selector("data-source-form-ongoing");
    h.click_selector("data-source-form-confirm");
    let open = DateRange {
        from: date("2020-01-01"),
        to: None,
    };
    assert_eq!(h.preprints_range(), Some(open));
    assert_eq!(open.label(), "2020-01-01 to today");

    // Its box on the 🔬 tab shows the range under its name.
    h.keys("cmd-w");
    h.draw();
    assert_eq!(h.active_label(&pane).as_deref(), Some(TREE_TITLE));
    assert!(h.drawn("tree-level-0-node-0".into()));
    assert!(h.drawn("tree-level-0-node-0-line".into()));

    // Its entry, checked now it is added, opens its form to edit its dates
    // rather than adding it again.
    h.open_data_source_page();
    h.pick_add_entry(1);
    let editing = h.cx.read(|cx| sources.read(cx).form().unwrap().editing);
    assert!(editing);
    assert_eq!(h.sources_on(), ["Europe PMC preprints"]);
    h.click_selector("data-source-form-cancel");

    // Removed, it leaves the list and the TOML's ranges, but keeps its own
    // for when it is added again, as its form then opens with it.
    h.click_selector("data-source-0-remove");
    assert!(h.sources_on().is_empty());
    assert!(!h.drawn("data-source-0".into()));
    assert!(h.drawn("data-sources-empty".into()));
    assert_eq!(h.sources_dates(), None);
    h.pick_add_entry(1);
    h.click_selector("data-source-form-confirm");
    assert_eq!(h.preprints_range(), Some(open));
    assert_eq!(
        h.sources_dates(),
        Some(vec![SourceDates::of(PREPRINTS, open)])
    );
}

#[gpui_kit::test]
fn openalex_is_added_from_the_menu_beside_the_europe_pmc_sources(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    h.open_data_source_page();
    let sources = h.data_sources();

    // Its entry follows the Europe PMC sources' and opens the same form.
    h.pick_add_entry(3);
    let title = h.cx.read(|cx| {
        let sources = sources.read(cx);
        sources.form_title(sources.form().unwrap())
    });
    assert_eq!(title, "Add records from OpenAlex");
    h.click_selector("data-source-form-confirm");
    assert_eq!(h.sources_on(), ["OpenAlex"]);
    assert!(h.drawn("data-source-2".into()));

    // A second source added joins it under the one group heading, in the
    // list's order.
    h.pick_add_entry(2);
    h.click_selector("data-source-form-confirm");
    assert_eq!(h.sources_on(), ["Europe PMC PubMed Mirror", "OpenAlex"]);
    assert!(h.bounds("data-source-1".into()).bottom() <= h.bounds("data-source-2".into()).top());

    // Removing a source while its form is open closes the form, which
    // would add it back.
    h.click_selector("data-source-2");
    assert!(h.form_open());
    h.click_selector("data-source-2-remove");
    assert!(!h.form_open());
    assert_eq!(h.sources_on(), ["Europe PMC PubMed Mirror"]);

    // Its ×, over the row, removes it without the row's click opening its
    // form.
    h.click_selector("data-source-1-remove");
    assert!(!h.form_open());
    assert!(h.sources_on().is_empty());
}

#[gpui_kit::test]
fn date_ranges_typed_in_the_toml_apply(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    h.switch_on(&[0]);
    h.toml_beside_tree();
    let mut layout = h.layout();
    let range = DateRange {
        from: date("2019-06-01"),
        to: Some(date("2021-06-30")),
    };
    edit_rows(&mut layout, |rows| {
        rows[0].date_ranges = Some(vec![SourceDates::of(PREPRINTS, range)])
    });
    h.replace_toml(&layout.to_toml());
    assert_eq!(h.preprints_range(), Some(range));

    // Left out again, the source covers its own range.
    edit_rows(&mut layout, |rows| rows[0].date_ranges = None);
    h.replace_toml(&layout.to_toml());
    assert_eq!(h.preprints_range(), Some(DateRange::databases()));
}
