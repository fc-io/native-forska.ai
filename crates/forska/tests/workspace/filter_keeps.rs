//! What the Filter keeps of AI Classifiers whose answers are a range or any
//! text, and of the sample's answers: the records it forwards, the 🔬 page's
//! counts and its analysis page's list agree.

use project::answers::PromptAnswer;
use project::records::{RecordRow, record_counts};
use project::reviews::{ArticleDetails, ReviewsView};
use project::setup::{ProjectSetup, record_rows};

use super::analysis_page::filter_analysis_page;
use super::*;

/// How many records the row `row` forwards, as the 🔬 page counts them.
fn forwarded(h: &mut Harness, row: usize) -> u64 {
    let tree = h.tree();
    h.cx.read(|cx| {
        let tree = tree.read(cx);
        let levels = tree.levels(cx);
        let rows: Vec<RecordRow> = record_rows(levels.iter(), tree.setup(), cx);
        let at = levels.iter().position(|level| level.id == row).unwrap();
        record_counts(&rows)[at].kept
    })
}

/// How many records the list keeps.
fn listed(h: &mut Harness, reviews: &Entity<ReviewsView>) -> u64 {
    h.cx.read(|cx| reviews.read(cx).results().len() as u64)
}

/// What the list says the Filter keeps beside its selects.
fn said(h: &mut Harness, reviews: &Entity<ReviewsView>) -> Vec<String> {
    h.cx.read(|cx| {
        let kept = reviews.read(cx).kept();
        kept.iter().map(|kept| kept.description()).collect()
    })
}

/// The Filter analysis page's row, its setup and the AI Classifier it
/// keeps answers of: the first prompt of the row above it.
fn filter_row(h: &mut Harness, page: &Entity<AnalysisPage>) -> (usize, ProjectSetup, ClassifierId) {
    let tree = h.tree();
    let setup = h.cx.read(|cx| tree.read(cx).setup().clone());
    let row = h.cx.read(|cx| page.read(cx).row());
    let classifiers = h.ai_classifiers();
    let classifier = ClassifierId {
        row: h.classifiers_row(),
        prompt: h.cx.read(|cx| classifiers.read(cx).prompts()[0].id.clone()),
    };
    (row, setup, classifier)
}

/// Makes the answers `classifier`'s prompt allows `answer_type`, as its
/// page's select does.
fn set_answer_type(
    h: &mut Harness,
    setup: &ProjectSetup,
    classifier: &ClassifierId,
    answer_type: &str,
) {
    h.cx.update(|_, cx| {
        setup.ai_classifiers.update(cx, |prompts, cx| {
            let saved = prompts
                .prompt(&classifier.prompt)
                .expect("the prompt")
                .clone();
            let heading = saved.heading.as_deref().unwrap_or_default();
            prompts.edit_prompt(&classifier.prompt, heading, answer_type, &saved.text, cx)
        })
    });
    h.draw();
}

#[gpui_kit::test]
fn a_range_or_text_the_filter_keeps_narrows_its_page_as_what_it_forwards(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let (page, reviews) = filter_analysis_page(&mut h);
    let (row, setup, classifier) = filter_row(&mut h, &page);
    let analyses = setup.analyses.clone();
    let both = |h: &mut Harness| (listed(h, &reviews), forwarded(h, row));

    // Whole numbers from 0 to 10: no select, and keeping every number, the
    // page says nothing of them and lists all 135 records.
    set_answer_type(&mut h, &setup, &classifier, "0 <= number.integer <= 10");
    assert!(h.cx.read(|cx| reviews.read(cx).answer_filters().is_empty()));
    assert!(!h.drawn("reviews-answers".into()));
    assert_eq!(both(&mut h), (135, 135));

    // Keeping 4 to 8, as the settings page's slider does, the list narrows
    // to the records whose articles answer 4 to 8, as many as the Filter
    // forwards, and says so where the selects are, over the search.
    h.cx.update(|_, cx| {
        analyses.update(cx, |analyses, cx| {
            analyses.set_range(row, &classifier, (4, 8), cx)
        })
    });
    h.draw();
    assert_eq!(said(&mut h, &reviews), ["Keep answers from 4 to 8"]);
    assert!(h.drawn("reviews-kept-0".into()));
    assert!(!h.drawn("reviews-save-answers".into()));
    let kept = h.bounds("reviews-kept-0".into());
    assert!(kept.bottom() < h.bounds("reviews-filters".into()).top());
    let (within, sent) = both(&mut h);
    assert!(0 < within && within < 135, "{within} of 135");
    assert_eq!(within, sent);
    h.cx.read(|cx| {
        let reviews = reviews.read(cx);
        let filter = &reviews.kept()[0].filter;
        assert!(
            reviews
                .results()
                .all(|article| matches!(article.answer(filter), Some(PromptAnswer::Number(4..=8))))
        );
    });

    // Any text, kept by what it includes, case and all.
    set_answer_type(&mut h, &setup, &classifier, "string");
    let text = |h: &mut Harness, way: TextKeep, text: &str| {
        h.cx.update(|_, cx| {
            analyses.update(cx, |analyses, cx| {
                analyses.set_text_keep(row, &classifier, way, cx);
                analyses.set_text(row, &classifier, way, text.to_string().into(), cx);
            })
        });
        h.draw();
    };
    assert_eq!(both(&mut h), (135, 135));
    text(&mut h, TextKeep::Includes, "Adults");
    assert_eq!(said(&mut h, &reviews), ["Includes \u{201c}Adults\u{201d}"]);
    let (includes, sent) = both(&mut h);
    assert!(0 < includes && includes < 135, "{includes} of 135");
    assert_eq!(includes, sent);

    // A regex that isn't one applies nothing; one that is narrows.
    text(&mut h, TextKeep::Regex, "(aged");
    assert!(said(&mut h, &reviews).is_empty());
    assert!(!h.drawn("reviews-answers".into()));
    assert_eq!(both(&mut h), (135, 135));
    text(&mut h, TextKeep::Regex, "(?i)adults");
    assert_eq!(
        said(&mut h, &reviews),
        ["Matches regex \u{201c}(?i)adults\u{201d}"]
    );
    let (matched, sent) = both(&mut h);
    assert!(includes < matched && matched < 135, "{matched} of 135");
    assert_eq!(matched, sent);

    // An LLM as a judge, its verdicts made up: none with no criteria.
    text(&mut h, TextKeep::Judge, "");
    assert_eq!(both(&mut h), (135, 135));
    text(&mut h, TextKeep::Judge, "Adults only");
    assert_eq!(
        said(&mut h, &reviews),
        ["LLM as a judge: \u{201c}Adults only\u{201d}"]
    );
    let (judged, sent) = both(&mut h);
    assert!(0 < judged && judged < 135, "{judged} of 135");
    assert_eq!(judged, sent);

    // Back to every answer, the list has all 135 again.
    text(&mut h, TextKeep::Every, "");
    assert_eq!(both(&mut h), (135, 135));
    assert!(!h.drawn("reviews-answers".into()));
}

#[gpui_kit::test]
fn the_filter_keeps_the_samples_answers_as_the_article_page_shows_them(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let (page, reviews) = filter_analysis_page(&mut h);
    let (row, setup, classifier) = filter_row(&mut h, &page);
    let heading = h.cx.read(|cx| {
        let prompts = setup.ai_classifiers.read(cx);
        let prompt = prompts.prompt(&classifier.prompt).expect("the prompt");
        prompt.heading.clone().expect("a heading")
    });
    assert_eq!(heading, "Study Design Criteria");
    // What the article page says the sample's model answered the prompt.
    let page_says = |article: &project::reviews::Article| {
        let details = ArticleDetails::sample(&article.id).expect("its details");
        let judgment = details
            .judgments
            .iter()
            .find(|judgment| {
                judgment
                    .prompt()
                    .and_then(|prompt| prompt.prompt_heading.as_deref())
                    == Some(heading.as_ref())
            })
            .expect("its judgment");
        judgment.answer_label()
    };

    // With "no" picked in its select and saved, the Filter forwards, and
    // its page lists, the records of the articles whose pages say no.
    h.cx.update(|_, cx| {
        reviews.update(cx, |reviews, cx| {
            let filter = reviews.answer_filters()[0].clone();
            reviews.update_query(|query| query.pick_answers(&filter, &["no".into()]), cx);
            reviews.save_answers(cx);
        })
    });
    h.draw();
    let kept =
        h.cx.read(|cx| setup.analyses.read(cx).is_kept(row, &classifier, "no"));
    assert!(kept);
    let says_no = h.cx.read(|cx| {
        let reviews = reviews.read(cx);
        let articles = &project::reviews::Reviews::sample().articles;
        let records = reviews.records();
        let no = records
            .iter()
            .filter(|record| page_says(&articles[record.article]) == "NO")
            .count();
        assert!(reviews.results().all(|article| page_says(article) == "NO"));
        no as u64
    });
    assert!(0 < says_no && says_no < 20, "{says_no} say no");
    assert_eq!(listed(&mut h, &reviews), says_no);
    assert_eq!(forwarded(&mut h, row), says_no);

    // With another model, whose answers the sample doesn't have, they are
    // made up, and some of those kept say yes.
    let classifiers_row = classifier.row;
    h.cx.update(|_, cx| {
        setup.ai_classifiers.update(cx, |prompts, cx| {
            prompts.set_model(classifiers_row, Some("GPT 5.5".into()), cx)
        })
    });
    h.draw();
    let made_up = listed(&mut h, &reviews);
    assert_eq!(forwarded(&mut h, row), made_up);
    assert!(made_up > says_no, "{made_up} made up");
    let yes = h.cx.read(|cx| {
        let reviews = reviews.read(cx);
        reviews
            .results()
            .filter(|article| page_says(article) == "YES")
            .count()
    });
    assert!(yes > 0);
}
