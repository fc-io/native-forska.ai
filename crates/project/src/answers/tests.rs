use std::collections::HashSet;

use gpui_kit::SharedString;

use super::*;
use crate::analyses::compare::row_answer;
use crate::human_classifiers::{Decided, JudgeRow};
use crate::level::LevelKind;
use crate::reviews::Reviews;

/// The answer filter of the prompt `prompt` headed `heading`, allowing
/// `answer_type`, in a row with `model`.
fn filter(
    prompt: &str,
    heading: Option<&str>,
    answer_type: &str,
    model: Option<&str>,
) -> AnswerFilter {
    AnswerFilter {
        key: format!("2/{prompt}").into(),
        prompt: prompt.to_string().into(),
        label: heading.unwrap_or(prompt).to_string().into(),
        heading: heading.map(|heading| heading.to_string().into()),
        model: model.map(|model| model.to_string().into()),
        allowed: Allowed::of(Some(answer_type)),
    }
}

fn articles() -> &'static [Article] {
    &Reviews::sample().articles
}

/// The sample's answer to its prompt headed `heading`, as the article page
/// shows it.
fn page_answer(article: &Article, heading: &str) -> SharedString {
    let details = ArticleDetails::sample(&article.id).expect("its details");
    let judgment = details
        .judgments
        .iter()
        .find(|judgment| {
            judgment
                .prompt()
                .and_then(|prompt| prompt.prompt_heading.as_deref())
                == Some(heading)
        })
        .expect("its judgment");
    judgment.answered_original.clone().expect("an answer")
}

#[test]
fn every_prompt_answers_every_article_with_an_answer_of_its_type() {
    let list = filter("list", None, "'yes' | 'no' | 'maybe'", None);
    let range = filter("range", None, "2 <= number.integer <= 9", None);
    let open = filter("open", None, "number.integer >= 5", None);
    let text = filter("text", None, "string", None);
    let other = filter("other", None, "string.integer | 'unsure'", None);
    assert_eq!(
        range.allowed,
        Allowed::Range {
            from: Some(2),
            to: Some(9)
        }
    );
    assert_eq!(other.allowed, Allowed::Other);
    let (mut listed, mut numbers, mut texts) = (HashSet::new(), HashSet::new(), HashSet::new());
    for article in articles() {
        // The same each time.
        for filter in [&list, &range, &open, &text, &other] {
            assert_eq!(answer(article, filter), answer(article, filter));
        }
        match answer(article, &list) {
            Some(PromptAnswer::Listed(answer)) => listed.insert(answer),
            answer => panic!("a list's answer, not {answer:?}"),
        };
        match answer(article, &range) {
            Some(PromptAnswer::Number(number)) => {
                assert!((2..=9).contains(&number));
                numbers.insert(number)
            }
            answer => panic!("a number, not {answer:?}"),
        };
        // With one bound, ten from it.
        assert!(matches!(
            answer(article, &open),
            Some(PromptAnswer::Number(5..=15))
        ));
        match answer(article, &text) {
            Some(PromptAnswer::Text(text)) => {
                assert!(MADE_UP_TEXTS.contains(&text.as_ref()));
                texts.insert(text)
            }
            answer => panic!("a text, not {answer:?}"),
        };
        // A type the select doesn't offer has none.
        assert_eq!(answer(article, &other), None);
    }
    // Spread over what each allows.
    assert_eq!(listed.len(), 3);
    assert_eq!(numbers.len(), 8);
    assert!(texts.len() >= 10);
    // A list's answer is the one it always was, and none for an empty list.
    let article = &articles()[0];
    let empty = AnswerFilter {
        allowed: Allowed::List(Vec::new()),
        ..list.clone()
    };
    assert_eq!(answer(article, &empty), None);
    assert_eq!(PromptAnswer::Number(7).label(), "7");
}

#[test]
fn the_samples_answers_win_over_made_up_ones() {
    let usual = "'yes' | 'no' | 'maybe'";
    // A prompt of the project's, by the heading of one of the sample's.
    let population = filter("mine", Some("Population Criteria"), usual, None);
    let made_up = filter("mine", None, usual, None);
    let mut differ = 0;
    for article in articles() {
        let page = page_answer(article, "Population Criteria");
        assert_eq!(
            answer(article, &population),
            Some(PromptAnswer::Listed(page.clone()))
        );
        differ += usize::from(answer(article, &made_up) != Some(PromptAnswer::Listed(page)));
    }
    assert!(differ > 30, "only {differ} differ");
    // Whatever the case, and for the sample's model by name too.
    let article = &articles()[1];
    let sample = Some(PromptAnswer::Listed(page_answer(article, "Other Criteria")));
    for model in [None, Some(SAMPLE_MODEL)] {
        let other = filter("mine", Some("other criteria "), usual, model);
        assert_eq!(answer(article, &other), sample);
    }
    // By the sample prompt's id.
    let id = "91d22010-df2c-4574-a401-d99c7fb5ec14";
    assert_eq!(answer(article, &filter(id, None, usual, None)), sample);
    // A maybe is the list's unsure.
    let unsure = filter(
        "mine",
        Some("Other Criteria"),
        "'yes' | 'no' | 'unsure'",
        None,
    );
    let maybe = articles()
        .iter()
        .find(|article| page_answer(article, "Other Criteria") == "maybe")
        .expect("a maybe");
    assert_eq!(
        answer(maybe, &unsure),
        Some(PromptAnswer::Listed("unsure".into()))
    );
    // Another model's answers are made up, as are those of a list without
    // the sample's answer, and of a range or any text.
    let opus = filter(
        "mine",
        Some("Population Criteria"),
        usual,
        Some(SAMPLE_OPUS_MODEL),
    );
    let made_up_answers = |filter: &AnswerFilter| {
        articles()
            .iter()
            .map(|article| answer(article, filter))
            .collect::<Vec<_>>()
    };
    assert_eq!(made_up_answers(&opus), made_up_answers(&made_up));
    let custom = filter(
        "mine",
        Some("Population Criteria"),
        "'adults' | 'children'",
        None,
    );
    assert_eq!(sample_answer(article, &custom), None);
    let text = filter("mine", Some("Population Criteria"), "string", None);
    assert!(matches!(
        answer(article, &text),
        Some(PromptAnswer::Text(_))
    ));
}

#[test]
fn compare_human_classification_and_the_filter_agree() {
    let usual = "'yes' | 'no' | 'maybe'";
    for model in [
        None,
        Some(SAMPLE_MODEL),
        Some(SAMPLE_OPUS_MODEL),
        Some("GPT 5.5"),
    ] {
        let filters = [filter(
            "design",
            Some("Study Design Criteria"),
            usual,
            model,
        )];
        let judge = JudgeRow::of(
            2,
            "AI".into(),
            Some(LevelKind::AiClassifiers),
            model.map(Into::into),
            1,
            None,
            Decided::default(),
        )
        .expect("a judge");
        for article in articles() {
            let decided = decision(article, model);
            // Compare's row and an AI Classifier row as human
            // classification judges it decide alike.
            assert_eq!(row_answer(article, &filters), decided);
            assert_eq!(
                judge.verdict(&[], article).and_then(|v| v.answer()),
                decided
            );
            // The sample's model decides as the article page says.
            if is_sample_model(model) {
                let details = ArticleDetails::sample(&article.id).expect("its details");
                let page = details.llm_summary_answer.as_deref().and_then(Answer::of);
                assert_eq!(decided, page);
                // And answers each prompt as the article page does.
                let answer = answer(article, &filters[0]).and_then(|a| a.listed().cloned());
                assert_eq!(answer, Some(page_answer(article, "Study Design Criteria")));
            }
        }
    }
    // Claude Opus 5.5 decides as the sample's comparison with it says, and
    // another model mostly as the sample's model did.
    let opus = |article: &Article| decision(article, Some(SAMPLE_OPUS_MODEL));
    let article = &articles()[0];
    let compared = &ArticleDetails::sample(&article.id).unwrap().compared;
    assert_eq!(opus(article), Answer::of(&compared[SAMPLE_OPUS]));
    let agree = articles()
        .iter()
        .filter(|article| decision(article, Some("GPT 5.5")) == decision(article, None))
        .count();
    assert!((75..95).contains(&agree), "{agree} agree");
}

#[test]
fn an_llm_as_a_judge_keeps_some_answers_by_its_criteria() {
    let text = filter("text", None, "string", None);
    let kept = |criteria: &str| {
        articles()
            .iter()
            .filter(|article| judged(article, &text, criteria))
            .count()
    };
    let adults = kept("Adults only");
    assert!((40..80).contains(&adults), "{adults} kept");
    assert_eq!(kept("Adults only"), adults);
    // Criteria of their own judge anew; none keep every answer.
    let judged_alike = articles()
        .iter()
        .filter(|article| {
            judged(article, &text, "Adults only") == judged(article, &text, "Children only")
        })
        .count();
    assert!(judged_alike < 90);
    assert_eq!(kept(" "), 100);
}
