//! The records each row receives and forwards, faked for the prototype.

use crate::level::LevelKind;

/// For the prototype, the records each data source's box sends on, and how
/// many an AI Classifier row takes in for each it passes on.
pub const RECORDS_PER_SOURCE: u64 = 100_000;
pub const CLASSIFIER_RATIO: u64 = 1_000;

/// A count of records with a space between each three digits: "100 000".
pub fn format_count(count: u64) -> String {
    let digits = count.to_string();
    let mut out = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(' ');
        }
        out.push(digit);
    }
    out
}

/// The records a row received from the row above and forwarded to the row
/// under it: the first row receives none, and the last forwards none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RecordCounts {
    pub received: Option<u64>,
    pub forwarded: Option<u64>,
}

/// The records each row receives and forwards, from each row's kind and
/// number of boxes, faked for the prototype: each data source's box sends
/// [`RECORDS_PER_SOURCE`], an AI Classifier row forwards one in each
/// [`CLASSIFIER_RATIO`] it receives, and an AI analysis row all of them. A row
/// takes in what the row above forwards when it has boxes for the arrows to
/// run to; one with none receives and forwards nothing.
pub fn record_counts(rows: &[(Option<LevelKind>, usize)]) -> Vec<RecordCounts> {
    let last = rows.len().saturating_sub(1);
    let mut forwarded = 0;
    rows.iter()
        .enumerate()
        .map(|(ix, &(kind, boxes))| {
            let received = if boxes > 0 { forwarded } else { 0 };
            forwarded = match kind {
                _ if boxes == 0 => 0,
                Some(LevelKind::DataSources) => RECORDS_PER_SOURCE * boxes as u64,
                Some(LevelKind::AiClassifiers) => received / CLASSIFIER_RATIO,
                Some(LevelKind::AiAnalysis) | None => received,
            };
            RecordCounts {
                received: (ix != 0).then_some(received),
                forwarded: (ix != last).then_some(forwarded),
            }
        })
        .collect()
}
