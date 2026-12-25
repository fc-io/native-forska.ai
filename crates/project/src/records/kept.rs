//! What a Filter row keeps of an AI Classifier's answers, as the records it
//! forwards and its analysis page's list are narrowed by it.

use gpui_kit::SharedString;

use super::*;
use crate::analyses::{Keep, KeepOptions, TextKeep, TextKept};
use crate::answers::{PromptAnswer, judged};

/// The most of an LLM judge's criteria [`KeptAnswers::description`] says.
const CRITERIA_CHARS: usize = 40;

/// What a Filter row keeps of an AI Classifier's answers: the answer filter
/// of its prompt, which gives each article's answer (see
/// [`Article::answer`]), and which of them it keeps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptAnswers {
    pub filter: AnswerFilter,
    pub keeps: Keeps,
}

/// Which answers a Filter keeps of an AI Classifier, while not every one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Keeps {
    /// Of a list, those picked, one at least, in the order the prompt
    /// allows them.
    Answers(Vec<SharedString>),
    /// Of whole numbers in a range, those from `from` to `to`, fewer than
    /// all.
    Range { from: i64, to: i64 },
    /// Of any text, those that include a text, that a regex matches or that
    /// an LLM judges to meet criteria.
    Text(TextKept),
}

impl KeptAnswers {
    /// What a Filter that keeps `keep` of the answers of `filter`'s prompt
    /// keeps, by what its prompt allows (see [`KeepOptions::allowing`]):
    /// none while that is every answer, with none picked of a list, a
    /// range's every number, any text by every way, by a text or criteria
    /// that is empty, or by a regex that isn't one, as TOML that doesn't
    /// parse changes nothing.
    pub fn of(filter: AnswerFilter, keep: &Keep) -> Option<Self> {
        let keeps = match KeepOptions::allowing(&filter.allowed) {
            KeepOptions::Answers(answers) => {
                let picked: Vec<SharedString> = answers
                    .into_iter()
                    .filter(|answer| keep.answers.contains(answer))
                    .collect();
                (!picked.is_empty()).then_some(Keeps::Answers(picked))?
            }
            KeepOptions::Range { low, high } => {
                let (from, to) = KeepOptions::kept_range(low, high, keep.range);
                ((from, to) != (low, high)).then_some(Keeps::Range { from, to })?
            }
            KeepOptions::AnyText => {
                let kept = keep.text_kept()?;
                (!kept.keeps_all()).then_some(Keeps::Text(kept))?
            }
            KeepOptions::Every => return None,
        };
        Some(Self { filter, keeps })
    }

    /// Whether `article` gives one of the answers it keeps, as the Filter
    /// analysis page's list keeps it: a listed answer picked, a number in
    /// the range, or a text that includes the text, that the regex matches
    /// or, made up, that the LLM judges to meet the criteria (see
    /// [`judged`]). One with no answer isn't kept.
    pub fn keeps(&self, article: &Article) -> bool {
        let Some(answer) = article.answer(&self.filter) else {
            return false;
        };
        match (&self.keeps, answer) {
            (Keeps::Answers(picked), PromptAnswer::Listed(answer)) => picked.contains(&answer),
            (&Keeps::Range { from, to }, PromptAnswer::Number(number)) => {
                (from..=to).contains(&number)
            }
            (Keeps::Text(kept), PromptAnswer::Text(text)) => {
                kept.keeps(&text).unwrap_or_else(|| match kept {
                    TextKept::Judge(criteria) => judged(article, &self.filter, criteria),
                    _ => true,
                })
            }
            _ => false,
        }
    }

    /// What it keeps, as the Filter analysis page says beside the answer
    /// filters: "Keep answers from 4 to 8", "Includes “adults”", "Matches
    /// regex “^adults”", "LLM as a judge: “Adults only”", or of a list, the
    /// answers, "Keep yes, maybe".
    pub fn description(&self) -> String {
        let quoted = |text: &str| format!("\u{201c}{text}\u{201d}");
        match &self.keeps {
            Keeps::Answers(answers) => format!("Keep {}", answers.join(", ")),
            Keeps::Range { from, to } => format!("Keep answers from {from} to {to}"),
            Keeps::Text(TextKept::Every) => TextKeep::Every.label().to_string(),
            Keeps::Text(TextKept::Includes(text)) => {
                format!("{} {}", TextKeep::Includes.label(), quoted(text))
            }
            Keeps::Text(TextKept::Regex(regex)) => {
                format!("{} {}", TextKeep::Regex.label(), quoted(regex.as_str()))
            }
            Keeps::Text(TextKept::Judge(criteria)) => {
                let criteria = criteria.split_whitespace().collect::<Vec<_>>().join(" ");
                let mut short: String = criteria.chars().take(CRITERIA_CHARS).collect();
                if short.len() < criteria.len() {
                    short.push('\u{2026}');
                }
                format!("{}: {}", TextKeep::Judge.label(), quoted(&short))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::answers::Allowed;

    /// The answer filter of the prompt `prompt`, allowing `answer_type`.
    fn filter(prompt: &str, answer_type: &str) -> AnswerFilter {
        AnswerFilter {
            key: format!("2/{prompt}").into(),
            prompt: prompt.to_string().into(),
            label: prompt.to_string().into(),
            heading: None,
            model: None,
            allowed: Allowed::of(Some(answer_type)),
        }
    }

    /// Keeping answers that are any text `way`, by `text`.
    fn text_keep(way: TextKeep, text: &str) -> Keep {
        Keep {
            text: way,
            texts: HashMap::from([(way, text.to_string().into())]),
            ..Keep::default()
        }
    }

    /// The records a Filter keeping `kept`, under PubMed Mirror's and
    /// OpenAlex's 135 records and an AI Classifier, forwards to Count
    /// records under it.
    fn forwarded(kept: Option<KeptAnswers>) -> Vec<Record> {
        let row = |kind, analysis| RecordRow {
            kind: Some(kind),
            boxes: 1,
            analysis,
            ..RecordRow::default()
        };
        let sources = RecordRow {
            kind: Some(LevelKind::DataSources),
            boxes: 2,
            sources: vec![EUROPE_PMC_PUBMED_ROUTE.into(), OPENALEX_ROUTE.into()],
            ..RecordRow::default()
        };
        let flow = record_flow(&[
            sources,
            row(LevelKind::AiClassifiers, None),
            RecordRow {
                kept: kept.into_iter().collect(),
                ..row(LevelKind::AiAnalysis, Some(Analysis::AiFilter))
            },
            row(LevelKind::AiAnalysis, Some(Analysis::CountRecords)),
        ]);
        assert_eq!(flow[2].received.len(), 135);
        flow[3].received.clone()
    }

    /// Of the 135 records, those whose articles' answers to `filter` pass
    /// `test`.
    fn giving(filter: &AnswerFilter, test: impl Fn(&Article, PromptAnswer) -> bool) -> usize {
        let articles = &Reviews::sample().articles;
        forwarded(None)
            .iter()
            .filter(|record| {
                let article = &articles[record.article];
                article
                    .answer(filter)
                    .is_some_and(|answer| test(article, answer))
            })
            .count()
    }

    #[test]
    fn a_range_keeps_the_numbers_in_its_kept_range() {
        let range = filter("range", "0 <= number.integer <= 10");
        let keep = |range: (i64, i64)| Keep {
            range: Some(range),
            ..Keep::default()
        };
        let kept = KeptAnswers::of(range.clone(), &keep((4, 8))).expect("a range kept");
        assert_eq!(kept.keeps, Keeps::Range { from: 4, to: 8 });
        assert_eq!(kept.description(), "Keep answers from 4 to 8");
        let within = giving(&range, |_, answer| {
            matches!(answer, PromptAnswer::Number(4..=8))
        });
        assert!(20 < within && within < 115, "{within} of 135");
        let records = forwarded(Some(kept.clone()));
        assert_eq!(records.len(), within);
        let articles = &Reviews::sample().articles;
        assert!(
            records
                .iter()
                .all(|record| kept.keeps(&articles[record.article]))
        );
        // Out of bounds, the bounds; the whole range, or none set, keeps
        // every answer.
        let clamped = KeptAnswers::of(range.clone(), &keep((-5, 3))).unwrap();
        assert_eq!(clamped.keeps, Keeps::Range { from: 0, to: 3 });
        assert_eq!(KeptAnswers::of(range.clone(), &keep((0, 10))), None);
        assert_eq!(KeptAnswers::of(range, &Keep::default()), None);
        assert_eq!(forwarded(None).len(), 135);
    }

    #[test]
    fn any_text_is_kept_by_what_it_includes_or_a_regex_matches() {
        let text = filter("text", "string");
        // Includes, case and all, as `keeps_text` says.
        let includes = text_keep(TextKeep::Includes, "Adults");
        let kept = KeptAnswers::of(text.clone(), &includes).expect("a text kept");
        assert_eq!(kept.description(), "Includes \u{201c}Adults\u{201d}");
        let count = forwarded(Some(kept)).len();
        let expected = giving(&text, |_, answer| {
            includes.keeps_text(&answer.label()) == Some(true)
        });
        assert_eq!(count, expected);
        assert!(0 < count && count < 135, "{count} of 135");
        // A regex, anywhere in the answer.
        let regex = text_keep(TextKeep::Regex, "(?i)adults|children");
        let kept = KeptAnswers::of(text.clone(), &regex).expect("a regex kept");
        assert_eq!(
            kept.description(),
            "Matches regex \u{201c}(?i)adults|children\u{201d}"
        );
        let matched = forwarded(Some(kept)).len();
        assert!(matched > count && matched < 135, "{matched} of 135");
        assert_eq!(
            matched,
            giving(&text, |_, answer| regex.keeps_text(&answer.label())
                == Some(true))
        );
        // A regex that isn't one applies nothing, nor does every answer or
        // an empty text.
        let invalid = text_keep(TextKeep::Regex, "(aged");
        assert_eq!(invalid.keeps_text("aged"), None);
        assert_eq!(KeptAnswers::of(text.clone(), &invalid), None);
        assert_eq!(KeptAnswers::of(text.clone(), &Keep::default()), None);
        let empty = text_keep(TextKeep::Includes, "");
        assert_eq!(KeptAnswers::of(text.clone(), &empty), None);
        // A list's answers picked don't keep text.
        let picked = Keep {
            answers: ["yes".into()].into(),
            ..Keep::default()
        };
        assert_eq!(KeptAnswers::of(text, &picked), None);
    }

    #[test]
    fn an_llm_as_a_judge_keeps_what_it_judges_to_meet_the_criteria() {
        let text = filter("text", "string");
        let judge = text_keep(TextKeep::Judge, "Adults only");
        let kept = KeptAnswers::of(text.clone(), &judge).expect("criteria kept");
        assert_eq!(
            kept.description(),
            "LLM as a judge: \u{201c}Adults only\u{201d}"
        );
        let count = forwarded(Some(kept.clone())).len();
        let expected = giving(&text, |article, _| judged(article, &text, "Adults only"));
        assert_eq!(count, expected);
        assert!(30 < count && count < 120, "{count} of 135");
        // The same each time; other criteria judge anew.
        assert_eq!(forwarded(Some(kept)).len(), count);
        let children = text_keep(TextKeep::Judge, "Children only");
        let other = forwarded(KeptAnswers::of(text.clone(), &children));
        assert_ne!(other, forwarded(KeptAnswers::of(text.clone(), &judge)));
        // Empty criteria keep everything.
        let empty = text_keep(TextKeep::Judge, "  ");
        assert_eq!(KeptAnswers::of(text.clone(), &empty), None);
        // Long criteria are cut short.
        let long = text_keep(TextKeep::Judge, &"Adults aged 18 to 65 ".repeat(4));
        let description = KeptAnswers::of(text, &long).unwrap().description();
        assert!(description.ends_with("\u{2026}\u{201d}"), "{description}");
    }

    #[test]
    fn a_list_keeps_the_answers_picked_in_its_order() {
        let list = filter("list", "'yes' | 'no' | 'maybe'");
        let keep = Keep {
            answers: ["maybe".into(), "yes".into(), "nope".into()].into(),
            ..Keep::default()
        };
        let kept = KeptAnswers::of(list.clone(), &keep).unwrap();
        assert_eq!(
            kept.keeps,
            Keeps::Answers(vec!["yes".into(), "maybe".into()])
        );
        assert_eq!(kept.description(), "Keep yes, maybe");
        assert_eq!(KeptAnswers::of(list, &Keep::default()), None);
        // A type the select doesn't offer keeps every answer.
        let other = filter("other", "string.integer | 'unsure'");
        assert_eq!(KeptAnswers::of(other, &keep), None);
    }
}
