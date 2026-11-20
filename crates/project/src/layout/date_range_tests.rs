//! The data sources row's `date_ranges`, the project's only date range.

use chrono::NaiveDate;

use super::{Layout, SourceDates};
use crate::data_sources::DateRange;

const PUBMED: &str = "/api/datasources/import/pubmed";

/// A layout whose data sources row has `fields` after its `data_sources`,
/// which has PubMed on.
fn layout(fields: &str) -> String {
    format!(
        "[[rows]]\nid = 1\nname = \"Sources\"\nkind = \"data_sources\"\n\
         data_sources = [\"{PUBMED}\"]\n{fields}\n[[rows]]\nid = 2\nname = \"Next\"\n"
    )
}

fn date(text: &str) -> NaiveDate {
    NaiveDate::parse_from_str(text, "%Y-%m-%d").unwrap()
}

#[test]
fn a_source_on_keeps_its_date_range_in_the_toml() {
    let text = layout(&format!(
        "\n[[rows.date_ranges]]\nroute = \"{PUBMED}\"\nfrom = \"2020-01-01\"\nto = \"2024-12-31\"\n"
    ));
    let parsed = Layout::parse(&text).unwrap();
    let dates = parsed.rows()[0].date_ranges.clone().unwrap();
    assert_eq!(
        dates[0].range(),
        Ok(DateRange {
            from: date("2020-01-01"),
            to: Some(date("2024-12-31")),
        })
    );
    // It reads back as it was written.
    assert_eq!(Layout::parse(&parsed.to_toml()).unwrap(), parsed);
    assert!(parsed.to_toml().contains("[[rows.date_ranges]]"));

    // Without `to`, it runs up to today, as the page says.
    let open = SourceDates::of(
        PUBMED,
        DateRange {
            from: date("2020-01-01"),
            to: None,
        },
    );
    assert_eq!(open.to, None);
    assert_eq!(open.range().unwrap().label(), "2020-01-01 to today");
    // A box shows it in its width.
    assert_eq!(
        open.range().unwrap().compact_label(),
        "2020-01-01\u{2013}today"
    );
}

#[test]
fn date_ranges_that_are_not_ranges_of_sources_on_are_refused() {
    let dates = |route: &str, from: &str, to: &str| {
        format!("\n[[rows.date_ranges]]\nroute = \"{route}\"\nfrom = \"{from}\"\nto = \"{to}\"\n")
    };
    let refused = [
        (dates(PUBMED, "2024-01-01", "2020-01-01"), "after `to`"),
        (dates(PUBMED, "2024-1-1", "2025-01-01"), "YYYY-MM-DD"),
        (dates(PUBMED, "2024-02-30", "2025-01-01"), "YYYY-MM-DD"),
        (
            dates(
                "/api/datasources/import/openalex",
                "2020-01-01",
                "2021-01-01",
            ),
            "`data_sources` once",
        ),
        (
            format!(
                "{}{}",
                dates(PUBMED, "2020-01-01", "2021-01-01"),
                dates(PUBMED, "2020-01-01", "2021-01-01")
            ),
            "`data_sources` once",
        ),
    ];
    for (fields, why) in refused {
        let error = Layout::parse(&layout(&fields)).unwrap_err();
        assert!(error.contains(why), "{fields}: {error}");
    }
    // Only the data sources row has them.
    let text = format!(
        "[[rows]]\nid = 1\nname = \"Sources\"\nkind = \"data_sources\"\n\n[[rows]]\nid = 2\n\
         name = \"Next\"\n\n[[rows.date_ranges]]\nroute = \"{PUBMED}\"\nfrom = \"2020-01-01\"\n"
    );
    let error = Layout::parse(&text).unwrap_err();
    assert!(error.contains("only the data sources' row"), "{error}");
}
