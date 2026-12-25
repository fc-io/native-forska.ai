//! The Filter analysis page: what a row lacks until it is fed, the
//! judged articles and their filters, and a split keeping them.

use project::analyses::{MatchBy, open_analysis_page};
use project::reviews::{AnswerFilter, ListedRecord, Reviews};

use super::analyses::row_name_of;
use super::*;

/// The Europe PMC PubMed Mirror's and OpenAlex's places among the data
/// sources, which send 60 and 75 records of the sample articles, 35 of
/// them copies.
const PUBMED: usize = 1;
const OPENALEX: usize = 2;

/// The Filter analysis page of a row running the Filter, shown from its
/// box's eye button, and the list on it: the 135 records of the Europe PMC
/// PubMed Mirror and OpenAlex, 35 of them copies.
pub(super) fn filter_analysis_page(h: &mut Harness) -> (Entity<AnalysisPage>, Entity<ReviewsView>) {
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    h.switch_on(&[PUBMED, OPENALEX]);
    h.include_prompts(&[0]);
    let tree = h.tree();
    let analyses = h.cx.read(|cx| tree.read(cx).analyses().clone());
    let row = h.cx.read(|cx| tree.read(cx).levels(cx)[2].id);
    h.cx.update(|_, cx| {
        analyses.update(cx, |analyses, cx| {
            analyses.set(row, Some(Analysis::AiFilter), cx)
        })
    });
    h.draw();
    let show = h.bounds("tree-level-2-node-0-show".into()).center();
    h.click(show, MouseButton::Left);
    let pane = h.active_pane();
    let page = h.cx.read(|cx| {
        pane.read(cx)
            .active_item()
            .and_then(|item| item.to_any_view().downcast::<AnalysisPage>().ok())
            .expect("the Filter analysis page")
    });
    let reviews = h.cx.read(|cx| page.read(cx).reviews().clone());
    (page, reviews)
}

#[gpui_kit::test]
fn the_filter_analysis_page_says_what_it_lacks_until_it_is_fed(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let tree = h.tree();
    let analyses = h.cx.read(|cx| tree.read(cx).analyses().clone());
    let (classifier, row) = h.cx.read(|cx| {
        let levels = tree.read(cx).levels(cx);
        (levels[1].id, levels[2].id)
    });
    h.cx.update(|_, cx| {
        analyses.update(cx, |analyses, cx| {
            analyses.set(row, Some(Analysis::AiFilter), cx)
        })
    });
    h.draw();
    let show = h.bounds("tree-level-2-node-0-show".into()).center();
    h.click(show, MouseButton::Left);
    let pane = h.active_pane();
    let page = h.cx.read(|cx| {
        pane.read(cx)
            .active_item()
            .and_then(|item| item.to_any_view().downcast::<AnalysisPage>().ok())
            .expect("the Filter analysis page")
    });
    let missing = |h: &mut Harness| h.cx.read(|cx| page.read(cx).missing(cx));
    let empty = |h: &mut Harness, id: usize, kind: Option<LevelKind>| Missing::Empty {
        name: row_name_of(h, id).into(),
        kind,
    };

    // With no data source on and no prompt in the AI Classifier, the page
    // says so, under the row's name, in place of the articles.
    let no_prompt = empty(&mut h, classifier, Some(LevelKind::AiClassifiers));
    assert_eq!(missing(&mut h), [Missing::DataSource, no_prompt.clone()]);
    assert!(h.drawn("analysis-page-summary".into()));
    assert!(h.drawn("analysis-page-notice".into()));
    assert!(h.drawn("analysis-page-missing-1".into()));
    assert!(!h.drawn("analysis-page-missing-2".into()));
    assert!(!h.drawn("reviews-table".into()));

    // A source on, the prompt is all it lacks; and with it, it lists the
    // articles.
    h.switch_on(&[0]);
    assert_eq!(missing(&mut h), [no_prompt]);
    assert!(h.drawn("analysis-page-missing-0".into()));
    assert!(!h.drawn("analysis-page-missing-1".into()));
    h.include_prompts(&[0]);
    assert_eq!(missing(&mut h), []);
    assert!(!h.drawn("analysis-page-notice".into()));
    assert!(h.drawn("reviews-table".into()));

    // A row inserted between the AI Classifier and the filter passes
    // nothing on until it is an AI Classifier with a prompt.
    h.cx.update(|_, cx| tree.update(cx, |tree, cx| tree.insert_level_below(1, cx)));
    h.draw();
    let inserted = h.cx.read(|cx| tree.read(cx).levels(cx)[2].id);
    assert_eq!(missing(&mut h), [empty(&mut h, inserted, None)]);
    let filter_page = h.tab("Filter analysis").center();
    h.click(filter_page, MouseButton::Left);
    assert!(h.drawn("analysis-page-notice".into()));
    assert!(!h.drawn("reviews-table".into()));
    let (levels, classifiers) = h.cx.read(|cx| {
        let setup = tree.read(cx).setup();
        (setup.levels.clone(), setup.ai_classifiers.clone())
    });
    h.cx.update(|_, cx| {
        levels.update(cx, |levels, cx| {
            levels.set_kind(inserted, LevelKind::AiClassifiers, cx)
        });
        classifiers.update(cx, |classifiers, cx| {
            let id = classifiers.prompts()[1].id.clone();
            classifiers.toggle(inserted, &id, cx);
        });
    });
    h.draw();
    assert_eq!(missing(&mut h), []);
    assert!(h.drawn("reviews-table".into()));
}

#[gpui_kit::test]
fn count_records_wants_no_ai_classifier_above_it(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    h.switch_on(&[0]);
    let tree = h.tree();
    let (levels, analyses) = h.cx.read(|cx| {
        let setup = tree.read(cx).setup();
        (setup.levels.clone(), setup.analyses.clone())
    });
    let (above, row) = h.cx.read(|cx| {
        let levels = tree.read(cx).levels(cx);
        (levels[1].id, levels[2].id)
    });
    h.cx.update(|_, cx| {
        analyses.update(cx, |analyses, cx| {
            analyses.set(row, Some(Analysis::CountRecords), cx)
        })
    });
    // Its box has no eye: the page opens as an eye would open it.
    let (workspace, setup) = (
        h.workspace.clone(),
        h.cx.read(|cx| tree.read(cx).setup().clone()),
    );
    h.cx.update(|window, cx| {
        workspace.update(cx, |workspace, cx| {
            open_analysis_page(workspace, setup, row, Analysis::CountRecords, window, cx)
        })
    });
    h.draw();
    let pane = h.active_pane();
    let page = h.cx.read(|cx| {
        pane.read(cx)
            .active_item()
            .and_then(|item| item.to_any_view().downcast::<AnalysisPage>().ok())
            .expect("the Count records analysis page")
    });
    let missing = |h: &mut Harness| h.cx.read(|cx| page.read(cx).missing(cx));

    // The AI Classifier above it with no prompt passes nothing on, and
    // that is all it lacks.
    assert_eq!(
        missing(&mut h),
        [Missing::Empty {
            name: row_name_of(&mut h, above).into(),
            kind: Some(LevelKind::AiClassifiers)
        }]
    );
    assert!(h.drawn("analysis-page-notice".into()));

    // Made an Analysis or transformation row running Deduplicate, the row above passes on
    // the data sources' records, and it counts them, with no AI Classifier
    // above it.
    h.cx.update(|_, cx| {
        levels.update(cx, |levels, cx| {
            levels.set_kind(above, LevelKind::AiAnalysis, cx)
        });
        analyses.update(cx, |analyses, cx| {
            analyses.set(above, Some(Analysis::Deduplicate), cx)
        });
    });
    h.draw();
    assert_eq!(missing(&mut h), []);
    assert!(!h.drawn("analysis-page-notice".into()));
    assert!(h.drawn("reviews-table".into()));
}

#[gpui_kit::test]
fn the_filter_analysis_page_lists_the_judged_articles(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let (_, reviews) = filter_analysis_page(&mut h);
    let read = |h: &mut Harness| {
        h.cx.read(|cx| {
            let view = reviews.read(cx);
            (view.results().len(), view.shown(), view.selected().len())
        })
    };

    // The 135 records, 50 of them shown, the filters over them.
    assert_eq!(read(&mut h), (135, 50, 0));
    for selector in [
        "reviews-filters",
        "reviews-dates",
        "reviews-heading",
        "reviews-count",
        "reviews-top-toolbar",
        "reviews-table",
        "reviews-header",
        "reviews-row-0",
        "reviews-row-0-title",
        "reviews-row-49",
        "reviews-bottom-toolbar",
    ] {
        assert!(h.drawn(selector.into()), "{selector} is drawn");
    }
    assert!(!h.drawn("reviews-row-50".into()));
    // An article sent twice shows twice, one under the other, each copy
    // marked a duplicate: the second article's, OpenAlex's work of it and
    // of its conference abstract, are the second and third rows, and the
    // fifth's, PubMed Mirror's and OpenAlex's, the sixth and seventh.
    assert!(!h.drawn("reviews-row-0-duplicate".into()));
    assert!(h.drawn("reviews-row-1-duplicate".into()));
    assert!(h.drawn("reviews-row-2-duplicate".into()));
    assert!(!h.drawn("reviews-row-4-duplicate".into()));
    assert!(h.drawn("reviews-row-5-duplicate".into()));
    assert!(h.drawn("reviews-row-6-duplicate".into()));
    assert!(!h.drawn("reviews-calendar".into()));
    assert!(!h.drawn("reviews-selection".into()));
    assert!(!h.drawn("reviews-empty".into()));
    // The title column takes what room the others leave.
    let table = h.bounds("reviews-table".into());
    let row = h.bounds("reviews-row-0".into());
    assert_eq!(row.size.width, table.size.width - px(2.));
    // With the dock dragged wide, the pane is narrower than the columns,
    // and the table scrolls sideways.
    h.keys("cmd-b");
    let handle = h.bounds("dock-resize-handle".into()).center();
    h.drag(handle, point(px(760.), handle.y));
    let table = h.bounds("reviews-table".into());
    let row = h.bounds("reviews-row-0".into());
    assert!(row.size.width > table.size.width);
    assert_eq!(row.left(), table.left() + px(1.));
    // A sideways scroll over it scrolls it alone, and an upright one the
    // page alone.
    let header = h.bounds("reviews-header".into());
    let over = header.origin + point(px(100.), px(4.));
    h.scroll(over, point(px(-100.), px(0.)));
    let scrolled = h.bounds("reviews-row-0".into());
    assert_eq!(scrolled.left(), row.left() - px(100.));
    assert_eq!(scrolled.top(), row.top());
    h.scroll(over, point(px(0.), px(-100.)));
    let scrolled = h.bounds("reviews-row-0".into());
    assert_eq!(scrolled.left(), row.left() - px(100.));
    assert_eq!(scrolled.top(), row.top() - px(100.));
    h.scroll(over, point(px(100.), px(0.)));
    h.scroll(over, point(px(0.), px(100.)));
    assert_eq!(h.bounds("reviews-row-0".into()).origin, row.origin);
    h.keys("cmd-b");

    // The header's checkbox, in the checkboxes' column, checks the shown
    // rows; then a note says so and offers every article the filters keep.
    // A row's checkbox unchecks it.
    let select_all = h.bounds("reviews-select-all".into());
    let check = h.bounds("reviews-row-0-check".into());
    assert_eq!(select_all.center().x, check.center().x);
    h.click(select_all.center(), MouseButton::Left);
    assert_eq!(read(&mut h), (135, 50, 50));
    assert!(h.drawn("reviews-selection".into()));
    let matching = h.bounds("reviews-select-matching".into()).center();
    h.click(matching, MouseButton::Left);
    assert!(h.cx.read(|cx| reviews.read(cx).all_matching()));
    let check = h.bounds("reviews-row-0-check".into()).center();
    h.click(check, MouseButton::Left);
    assert_eq!(read(&mut h), (135, 50, 49));
    assert!(!h.cx.read(|cx| reviews.read(cx).all_matching()));
    assert!(!h.drawn("reviews-selection".into()));
    // The note gone, the table moved up.
    let check = h.bounds("reviews-row-0-check".into()).center();
    h.click(check, MouseButton::Left);
    assert_eq!(read(&mut h), (135, 50, 50));
    // The note back, the table moved down again.
    let select_all = h.bounds("reviews-select-all".into()).center();
    h.click(select_all, MouseButton::Left);
    assert_eq!(read(&mut h), (135, 50, 0));

    // "Load More" shows another 50, then the rest, and then reads "All
    // Loaded".
    let more = h.bounds("reviews-top-load-more".into()).center();
    h.click(more, MouseButton::Left);
    assert_eq!(read(&mut h), (135, 100, 0));
    assert!(h.drawn("reviews-row-99".into()));
    h.click(more, MouseButton::Left);
    assert_eq!(read(&mut h), (135, 135, 0));
    assert!(h.drawn("reviews-row-134".into()));
    h.click(more, MouseButton::Left);
    assert_eq!(read(&mut h), (135, 135, 0));

    // The calendar button opens a calendar; a day picked starts the range
    // of upload days and the next ends it, which applies it and closes the
    // calendar. "Clear Dates" forgets them.
    let dates = h.bounds("reviews-dates".into()).center();
    h.click(dates, MouseButton::Left);
    assert!(h.cx.read(|cx| reviews.read(cx).calendar_open()));
    assert!(h.drawn("reviews-calendar".into()));
    assert!(!h.drawn("reviews-clear-dates".into()));
    let calendar = h.cx.read(|cx| reviews.read(cx).calendar().clone());
    let day = |text: &str| chrono::NaiveDate::parse_from_str(text, "%Y-%m-%d").unwrap();
    h.cx.update(|_, cx| {
        calendar.update(cx, |calendar, cx| {
            calendar.activate_date(day("2026-10-01"), cx)
        })
    });
    h.draw();
    assert!(h.cx.read(|cx| reviews.read(cx).calendar_open()));
    assert_eq!(read(&mut h).0, 135);
    h.cx.update(|_, cx| {
        calendar.update(cx, |calendar, cx| {
            calendar.activate_date(day("2026-10-31"), cx)
        })
    });
    h.draw();
    assert!(!h.cx.read(|cx| reviews.read(cx).calendar_open()));
    assert!(!h.drawn("reviews-calendar".into()));
    h.cx.read(|cx| {
        let view = reviews.read(cx);
        assert_eq!(
            (view.query().from, view.query().to),
            (Some(day("2026-10-01")), Some(day("2026-10-31")))
        );
        assert!(view.results().all(|article| {
            article.uploaded().is_some_and(|uploaded| {
                day("2026-10-01") <= uploaded && uploaded <= day("2026-10-31")
            })
        }));
    });
    // All but the record of the article with no upload day.
    let between = read(&mut h).0;
    assert!(0 < between && between < 135);
    let dates = h.bounds("reviews-dates".into()).center();
    h.click(dates, MouseButton::Left);
    let clear = h.bounds("reviews-clear-dates".into()).center();
    h.click(clear, MouseButton::Left);
    assert_eq!(read(&mut h).0, 135);
    assert!(!h.cx.read(|cx| reviews.read(cx).calendar_open()));
    assert_eq!(h.cx.read(|cx| reviews.read(cx).query().from), None);

    // The title search applies on enter, or the Search button.
    let search = h.cx.read(|cx| reviews.read(cx).search().clone());
    h.cx.update(|window, cx| window.focus(&search.read(cx).focus_handle(cx), cx));
    h.draw();
    h.cx.simulate_input("antimicrobial");
    assert_eq!(h.cx.read(|cx| search.read(cx).value()), "antimicrobial");
    assert_eq!(read(&mut h).0, 135);
    h.keys("enter");
    assert_eq!(
        h.cx.read(|cx| reviews.read(cx).query().search.clone()),
        "antimicrobial"
    );
    let found = read(&mut h).0;
    assert!(0 < found && found < 135);
    h.cx.read(|cx| {
        assert!(
            reviews
                .read(cx)
                .results()
                .all(|article| { article.title().to_lowercase().contains("antimicrobial") })
        );
    });
    h.cx.simulate_input(" zebra");
    let button = h.bounds("reviews-search-button".into()).center();
    h.click(button, MouseButton::Left);
    assert_eq!(read(&mut h).0, 0);
    assert!(h.drawn("reviews-empty".into()));
    assert!(!h.drawn("reviews-table".into()));
}

/// The answers picked in the answer filter `key`, which its select shows.
fn picked(h: &mut Harness, reviews: &Entity<ReviewsView>, key: &str) -> Vec<String> {
    h.cx.read(|cx| {
        let view = reviews.read(cx);
        let query = view.query().answers.get(key).cloned().unwrap_or_default();
        let select = view.answer_select(key).expect("the select");
        let mut shown = select.read(cx).selected_values();
        shown.sort_by_key(|answer| query.iter().position(|picked| picked == answer));
        assert_eq!(shown, query, "the select shows the answers picked");
        query.iter().map(|answer| answer.to_string()).collect()
    })
}

/// How many of the records `reviews` lists are of articles that answer
/// `filter`'s prompt with one of `answers`.
fn given(
    h: &mut Harness,
    reviews: &Entity<ReviewsView>,
    filter: &AnswerFilter,
    answers: &[&str],
) -> usize {
    h.cx.read(|cx| {
        reviews
            .read(cx)
            .records()
            .iter()
            .filter(|record| {
                Reviews::sample().articles[record.article]
                    .answer(filter)
                    .and_then(|answer| answer.listed().cloned())
                    .is_some_and(|answer| answers.contains(&answer.as_ref()))
            })
            .count()
    })
}

#[gpui_kit::test]
fn the_filter_analysis_page_filters_by_the_ai_classifiers_answers(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let (_, reviews) = filter_analysis_page(&mut h);
    let classifiers = h.ai_classifiers();
    let row = h.classifiers_row();
    let (first, second) = h.cx.read(|cx| {
        let prompts = classifiers.read(cx).prompts();
        (prompts[0].clone(), prompts[1].clone())
    });
    let key = format!("{row}/{}", first.id);
    let filters = h.cx.read(|cx| reviews.read(cx).answer_filters().to_vec());
    let count = |h: &mut Harness| h.cx.read(|cx| reviews.read(cx).results().len());
    let option =
        |h: &mut Harness, ix: usize| h.bounds(format!("reviews-answers-0-option-{ix}")).center();

    // The AI Classifier's prompt allows yes, no or maybe: a select at the
    // top, under the prompt's heading, offers them, none picked.
    assert_eq!(filters.len(), 1);
    assert_eq!(filters[0].key.as_ref(), key);
    assert_eq!(filters[0].label, first.title());
    assert_eq!(filters[0].answers(), ["yes", "no", "maybe"]);
    assert!(h.drawn("reviews-answers".into()));
    assert!(!h.drawn("reviews-answers-1".into()));
    assert!(!h.drawn("reviews-answers-0-option-0".into()));
    assert!(!h.drawn("reviews-answers-0-clear".into()));
    let select = h.bounds("reviews-answers-0".into());
    // The selects are at the top, a line under them over the search, the
    // count and the table.
    let answers = h.bounds("reviews-answers".into());
    assert_eq!(answers.top(), h.bounds("reviews".into()).top());
    assert!(select.bottom() < answers.bottom());
    assert!(answers.bottom() < h.bounds("reviews-filters".into()).top());
    let yes = given(&mut h, &reviews, &filters[0], &["yes"]);
    let maybe = given(&mut h, &reviews, &filters[0], &["maybe"]);
    assert!(0 < yes && yes < 135 && 0 < maybe && maybe < 135);
    assert_eq!(count(&mut h), 135);

    // A click opens its list, where each answer clicked toggles, the list
    // staying open, and the articles narrow to those that gave one picked,
    // each a chip in the select.
    h.click(select.center(), MouseButton::Left);
    assert!(h.drawn("reviews-answers-0-option-2".into()));
    let center = option(&mut h, 0);
    h.click(center, MouseButton::Left);
    assert_eq!(picked(&mut h, &reviews, &key), ["yes"]);
    assert_eq!(count(&mut h), yes);
    assert!(h.drawn("reviews-answers-0-chip-0".into()));
    let center = option(&mut h, 2);
    h.click(center, MouseButton::Left);
    assert_eq!(picked(&mut h, &reviews, &key), ["yes", "maybe"]);
    assert_eq!(count(&mut h), yes + maybe);
    assert!(h.drawn("reviews-answers-0-chip-2".into()));
    let center = option(&mut h, 0);
    h.click(center, MouseButton::Left);
    assert_eq!(picked(&mut h, &reviews, &key), ["maybe"]);
    assert_eq!(count(&mut h), maybe);
    assert!(!h.drawn("reviews-answers-0-chip-0".into()));
    // Escape closes it.
    h.keys("escape");
    assert!(!h.drawn("reviews-answers-0-option-0".into()));
    assert_eq!(picked(&mut h, &reviews, &key), ["maybe"]);

    // A chip's cross unpicks its answer, and the list stays closed.
    let remove = h.bounds("reviews-answers-0-chip-2-remove".into()).center();
    h.click(remove, MouseButton::Left);
    assert_eq!(picked(&mut h, &reviews, &key), Vec::<String>::new());
    assert_eq!(count(&mut h), 135);
    assert!(!h.drawn("reviews-answers-0-option-0".into()));
    assert!(!h.drawn("reviews-answers-0-chip-2".into()));
    // The cross at its end unpicks them all.
    h.click(select.center(), MouseButton::Left);
    for ix in [1, 2] {
        let center = option(&mut h, ix);
        h.click(center, MouseButton::Left);
    }
    h.keys("escape");
    assert_eq!(picked(&mut h, &reviews, &key), ["no", "maybe"]);
    let clear = h.bounds("reviews-answers-0-clear".into()).center();
    h.click(clear, MouseButton::Left);
    assert_eq!(picked(&mut h, &reviews, &key), Vec::<String>::new());
    assert!(!h.drawn("reviews-answers-0-option-0".into()));
    assert!(!h.drawn("reviews-answers-0-clear".into()));

    // Another prompt included adds its select. One whose answers become any
    // text has none, and what was picked in it goes.
    h.click(select.center(), MouseButton::Left);
    let center = option(&mut h, 1);
    h.click(center, MouseButton::Left);
    h.keys("escape");
    h.include_prompts(&[1]);
    let second_key = format!("{row}/{}", second.id);
    let keys = |h: &mut Harness| {
        h.cx.read(|cx| {
            let view = reviews.read(cx);
            let filters = view.answer_filters().iter();
            filters
                .map(|filter| filter.key.to_string())
                .collect::<Vec<_>>()
        })
    };
    assert_eq!(keys(&mut h), [key.clone(), second_key.clone()]);
    assert!(h.drawn("reviews-answers-1".into()));
    assert_eq!(picked(&mut h, &reviews, &key), ["no"]);
    h.cx.update(|_, cx| {
        classifiers.update(cx, |prompts, cx| {
            let heading = first.heading.as_deref().unwrap_or_default();
            prompts.edit_prompt(&first.id, heading, "string", &first.text, cx)
        })
    });
    h.draw();
    assert_eq!(keys(&mut h), [second_key]);
    h.cx.read(|cx| {
        let view = reviews.read(cx);
        assert!(view.query().answers.is_empty());
        assert!(view.answer_select(&key).is_none());
    });
    assert_eq!(count(&mut h), 135);
    assert!(h.drawn("reviews-answers-0".into()));
    assert!(!h.drawn("reviews-answers-1".into()));
    // With no prompt that allows a list of answers, there are no selects.
    h.include_prompts(&[1]);
    assert!(!h.drawn("reviews-answers".into()));
}

#[gpui_kit::test]
fn save_configuration_makes_the_answers_picked_those_the_ai_filter_keeps(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let (page, reviews) = filter_analysis_page(&mut h);
    let tree = h.tree();
    let analyses = h.cx.read(|cx| tree.read(cx).analyses().clone());
    let classifiers = h.ai_classifiers();
    let classifier = ClassifierId {
        row: h.classifiers_row(),
        prompt: h.cx.read(|cx| classifiers.read(cx).prompts()[0].id.clone()),
    };
    let row = h.cx.read(|cx| page.read(cx).row());
    let key =
        h.cx.read(|cx| reviews.read(cx).answer_filters()[0].key.to_string());
    let kept = |h: &mut Harness| -> Vec<&str> {
        h.cx.read(|cx| {
            let analyses = analyses.read(cx);
            ["yes", "no", "maybe"]
                .into_iter()
                .filter(|answer| analyses.is_kept(row, &classifier, answer))
                .collect()
        })
    };
    let toml_kept = |h: &mut Harness| -> Vec<String> {
        let keep = h.layout().rows()[2].keep.clone().unwrap_or_default();
        keep.into_iter().flat_map(|kept| kept.answers).collect()
    };
    let saved = |h: &mut Harness| h.cx.read(|cx| reviews.read(cx).answers_saved());
    let option =
        |h: &mut Harness, ix: usize| h.bounds(format!("reviews-answers-0-option-{ix}")).center();
    let save = |h: &mut Harness| {
        let button = h.bounds("reviews-save-answers".into()).center();
        h.click(button, MouseButton::Left);
    };

    // Beside the selects, it reads that the answers picked, none, are
    // those the Filter keeps: every one.
    let select = h.bounds("reviews-answers-0".into());
    let button = h.bounds("reviews-save-answers".into());
    assert!(button.left() > select.right());
    assert_eq!(button.bottom(), select.bottom());
    assert!(saved(&mut h));
    assert!(kept(&mut h).is_empty());

    // Answers picked are not kept until it is clicked; then the Filter
    // keeps them, as its settings page and the TOML show.
    h.click(select.center(), MouseButton::Left);
    for ix in [2, 0] {
        let center = option(&mut h, ix);
        h.click(center, MouseButton::Left);
    }
    h.keys("escape");
    assert!(!saved(&mut h));
    assert!(kept(&mut h).is_empty());
    save(&mut h);
    assert_eq!(kept(&mut h), ["yes", "maybe"]);
    assert_eq!(toml_kept(&mut h), ["yes", "maybe"]);
    assert!(saved(&mut h));
    // Clicking it again changes nothing.
    save(&mut h);
    assert_eq!(kept(&mut h), ["yes", "maybe"]);
    // An answer unpicked and saved is no longer kept, and with none picked,
    // every one is.
    let remove = h.bounds("reviews-answers-0-chip-2-remove".into()).center();
    h.click(remove, MouseButton::Left);
    assert!(!saved(&mut h));
    save(&mut h);
    assert_eq!(kept(&mut h), ["yes"]);
    let clear = h.bounds("reviews-answers-0-clear".into()).center();
    h.click(clear, MouseButton::Left);
    save(&mut h);
    assert!(kept(&mut h).is_empty());
    assert!(toml_kept(&mut h).is_empty());
    assert!(saved(&mut h));

    // Answers picked on the settings page make the page's differ, and a
    // page opened anew starts on them.
    h.cx.update(|_, cx| {
        analyses.update(cx, |analyses, cx| {
            analyses.toggle_kept(row, &classifier, &"no".into(), cx)
        })
    });
    h.draw();
    assert!(!saved(&mut h));
    assert_eq!(picked(&mut h, &reviews, &key), Vec::<String>::new());
    h.keys("cmd-w");
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    let show = h.bounds("tree-level-2-node-0-show".into()).center();
    h.click(show, MouseButton::Left);
    let pane = h.active_pane();
    let reopened = h.cx.read(|cx| {
        pane.read(cx)
            .active_item()
            .and_then(|item| item.to_any_view().downcast::<AnalysisPage>().ok())
            .expect("the Filter analysis page")
    });
    assert_ne!(reopened, page);
    let reviews = h.cx.read(|cx| reopened.read(cx).reviews().clone());
    assert_eq!(picked(&mut h, &reviews, &key), ["no"]);
    assert!(h.cx.read(|cx| reviews.read(cx).answers_saved()));
    assert!(h.drawn("reviews-answers-0-chip-1".into()));
}

#[gpui_kit::test]
fn a_filter_analysis_pages_split_keeps_its_filters(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let (page, reviews) = filter_analysis_page(&mut h);
    let select = h.bounds("reviews-answers-0".into()).center();
    h.click(select, MouseButton::Left);
    let maybe = h.bounds("reviews-answers-0-option-2".into()).center();
    h.click(maybe, MouseButton::Left);
    h.keys("escape");
    let key =
        h.cx.read(|cx| reviews.read(cx).answer_filters()[0].key.to_string());
    assert_eq!(picked(&mut h, &reviews, &key), ["maybe"]);
    let calendar = h.cx.read(|cx| reviews.read(cx).calendar().clone());
    let day = |text: &str| chrono::NaiveDate::parse_from_str(text, "%Y-%m-%d").unwrap();
    h.cx.update(|_, cx| {
        calendar.update(cx, |calendar, cx| {
            calendar.activate_date(day("2026-10-01"), cx);
            calendar.activate_date(day("2026-10-31"), cx);
        })
    });
    h.draw();
    let found = h.cx.read(|cx| reviews.read(cx).results().len());
    assert!(0 < found && found < 135);
    h.keys("cmd-k right");
    let panes = h.panes();
    assert_eq!(panes.len(), 2);
    let clone = h.cx.read(|cx| {
        panes[1]
            .read(cx)
            .active_item()
            .and_then(|item| item.to_any_view().downcast::<AnalysisPage>().ok())
            .expect("the clone of the Filter analysis page")
    });
    assert_ne!(clone, page);
    let copy = h.cx.read(|cx| clone.read(cx).reviews().clone());
    assert_ne!(copy, reviews);
    h.cx.read(|cx| {
        assert_eq!(copy.read(cx).query(), reviews.read(cx).query());
        assert_eq!(copy.read(cx).results().len(), found);
    });
    assert_eq!(picked(&mut h, &copy, &key), ["maybe"]);
}

#[gpui_kit::test]
fn the_analysis_page_lists_the_records_its_row_receives(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let (_, reviews) = filter_analysis_page(&mut h);
    let records = |h: &mut Harness| h.cx.read(|cx| reviews.read(cx).records().to_vec());
    let from = |records: &[ListedRecord], name: &str| {
        records
            .iter()
            .filter(|record| record.source.as_deref() == Some(name))
            .count()
    };
    let (pubmed, openalex) = ("Europe PMC PubMed Mirror", "OpenAlex");

    // The PubMed Mirror's 60 records and OpenAlex's 75, newest first, an
    // article's copies together, in the sources' order, each with its
    // source in a column of its own.
    let listed = records(&mut h);
    assert_eq!(listed.len(), 135);
    assert_eq!((from(&listed, pubmed), from(&listed, openalex)), (60, 75));
    assert!(
        listed
            .windows(2)
            .all(|pair| pair[0].article <= pair[1].article)
    );
    let copies: Vec<_> = listed
        .iter()
        .filter(|record| record.article == 4)
        .map(|record| record.source.clone())
        .collect();
    assert_eq!(copies, [Some(pubmed.into()), Some(openalex.into())]);
    assert!(h.drawn("reviews-row-0-source".into()));

    // A source switched off takes its records along.
    h.switch_on(&[OPENALEX]);
    let listed = records(&mut h);
    assert_eq!((listed.len(), from(&listed, openalex)), (60, 0));
    assert_eq!(h.cx.read(|cx| reviews.read(cx).results().len()), 60);
    h.switch_on(&[OPENALEX]);

    // A row running Deduplicate inserted above, the page lists one record
    // of each study it finds, the first source's. By identifiers, the
    // default, it finds 27 of the 35 duplicates: not the copies of the
    // three Chinese articles with no DOI, nor the other works OpenAlex has
    // of five, each with a DOI of its own: 108.
    let tree = h.tree();
    let (levels, analyses) = h.cx.read(|cx| {
        let setup = tree.read(cx).setup();
        (setup.levels.clone(), setup.analyses.clone())
    });
    h.cx.update(|_, cx| tree.update(cx, |tree, cx| tree.insert_level_below(0, cx)));
    h.draw();
    let inserted = h.cx.read(|cx| tree.read(cx).levels(cx)[1].id);
    h.cx.update(|_, cx| {
        levels.update(cx, |levels, cx| {
            levels.set_kind(inserted, LevelKind::AiAnalysis, cx)
        });
        analyses.update(cx, |analyses, cx| {
            analyses.set(inserted, Some(Analysis::Deduplicate), cx)
        });
    });
    h.draw();
    let listed = records(&mut h);
    assert_eq!(listed.len(), 108);
    assert_eq!((from(&listed, pubmed), from(&listed, openalex)), (60, 48));
    // By the LLM, all but a conference abstract of the sixty-sixth's study,
    // which it judged a report of its own: 101.
    h.cx.update(|_, cx| {
        analyses.update(cx, |analyses, cx| {
            analyses.set_match_by(inserted, MatchBy::Llm, cx)
        })
    });
    h.draw();
    let listed = records(&mut h);
    assert_eq!(listed.len(), 101);
    assert_eq!((from(&listed, pubmed), from(&listed, openalex)), (60, 41));
    let twice: Vec<usize> = listed
        .windows(2)
        .filter(|pair| pair[0].article == pair[1].article)
        .map(|pair| pair[0].article)
        .collect();
    assert_eq!(twice, [65]);
    assert!(h.drawn("reviews-table".into()));
}

#[gpui_kit::test]
fn count_records_under_the_filter_counts_the_records_it_keeps(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let (page, reviews) = filter_analysis_page(&mut h);
    let tree = h.tree();
    let setup = h.cx.read(|cx| tree.read(cx).setup().clone());
    let filter_row = h.cx.read(|cx| page.read(cx).row());
    let classifiers = h.ai_classifiers();
    let classifier = ClassifierId {
        row: h.classifiers_row(),
        prompt: h.cx.read(|cx| classifiers.read(cx).prompts()[0].id.clone()),
    };
    let filter = h.cx.read(|cx| reviews.read(cx).answer_filters()[0].clone());

    // A Count records row under the Filter, its page open.
    h.cx.update(|_, cx| tree.update(cx, |tree, cx| tree.insert_level_below(2, cx)));
    h.draw();
    let counter = h.cx.read(|cx| tree.read(cx).levels(cx)[3].id);
    h.cx.update(|_, cx| {
        setup.levels.update(cx, |levels, cx| {
            levels.set_kind(counter, LevelKind::AiAnalysis, cx)
        });
        setup.analyses.update(cx, |analyses, cx| {
            analyses.set(counter, Some(Analysis::CountRecords), cx)
        });
    });
    h.draw();
    let workspace = h.workspace.clone();
    let opened = setup.clone();
    h.cx.update(|window, cx| {
        workspace.update(cx, |workspace, cx| {
            open_analysis_page(
                workspace,
                opened,
                counter,
                Analysis::CountRecords,
                window,
                cx,
            )
        })
    });
    h.draw();
    let pane = h.active_pane();
    let count_page = h.cx.read(|cx| {
        pane.read(cx)
            .active_item()
            .and_then(|item| item.to_any_view().downcast::<AnalysisPage>().ok())
            .expect("the Count records analysis page")
    });
    let counted = |h: &mut Harness| {
        h.cx.read(|cx| count_page.read(cx).received_records(cx).len())
    };

    // Keeping every answer, the Filter passes on all 135 records.
    assert_eq!(counted(&mut h), 135);

    // Keeping "yes", it passes on the records whose articles answer yes,
    // as its page lists them with "yes" picked; with "maybe" too, those
    // as well.
    let keep = |h: &mut Harness, answer: &str| {
        h.cx.update(|_, cx| {
            setup.analyses.update(cx, |analyses, cx| {
                analyses.toggle_kept(filter_row, &classifier, &answer.into(), cx)
            })
        });
        h.draw();
    };
    keep(&mut h, "yes");
    let yes = given(&mut h, &reviews, &filter, &["yes"]);
    assert!(0 < yes && yes < 135);
    assert_eq!(counted(&mut h), yes);
    keep(&mut h, "maybe");
    assert_eq!(
        counted(&mut h),
        given(&mut h, &reviews, &filter, &["yes", "maybe"])
    );
}
