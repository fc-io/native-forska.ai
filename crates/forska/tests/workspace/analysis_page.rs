//! The AI filter analysis page: what a row lacks until it is fed, the
//! judged articles and their filters, and a split keeping them.

use super::analyses::row_name_of;
use super::*;

/// The AI filter analysis page of a row running the AI filter, shown from its
/// box's eye button, and the list on it.
fn filter_analysis_page(h: &mut Harness) -> (Entity<AnalysisPage>, Entity<ReviewsView>) {
    let tab = h.tab(TREE_TITLE).center();
    h.click(tab, MouseButton::Left);
    h.switch_on(&[0]);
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
            .expect("the AI filter analysis page")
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
            .expect("the AI filter analysis page")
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
    let filter_page = h.tab("AI filter analysis").center();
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
fn the_filter_analysis_page_lists_the_judged_articles(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let (_, reviews) = filter_analysis_page(&mut h);
    let read = |h: &mut Harness| {
        h.cx.read(|cx| {
            let view = reviews.read(cx);
            (view.results().len(), view.shown(), view.selected().len())
        })
    };

    // The 100 articles, 50 of them shown, the filters over them.
    assert_eq!(read(&mut h), (100, 50, 0));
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
    assert_eq!(read(&mut h), (100, 50, 50));
    assert!(h.drawn("reviews-selection".into()));
    let matching = h.bounds("reviews-select-matching".into()).center();
    h.click(matching, MouseButton::Left);
    assert!(h.cx.read(|cx| reviews.read(cx).all_matching()));
    let check = h.bounds("reviews-row-0-check".into()).center();
    h.click(check, MouseButton::Left);
    assert_eq!(read(&mut h), (100, 50, 49));
    assert!(!h.cx.read(|cx| reviews.read(cx).all_matching()));
    assert!(!h.drawn("reviews-selection".into()));
    // The note gone, the table moved up.
    let check = h.bounds("reviews-row-0-check".into()).center();
    h.click(check, MouseButton::Left);
    assert_eq!(read(&mut h), (100, 50, 50));
    // The note back, the table moved down again.
    let select_all = h.bounds("reviews-select-all".into()).center();
    h.click(select_all, MouseButton::Left);
    assert_eq!(read(&mut h), (100, 50, 0));

    // "Load More" shows the rest, and then reads "All Loaded".
    let more = h.bounds("reviews-top-load-more".into()).center();
    h.click(more, MouseButton::Left);
    assert_eq!(read(&mut h), (100, 100, 0));
    assert!(h.drawn("reviews-row-99".into()));
    h.click(more, MouseButton::Left);
    assert_eq!(read(&mut h), (100, 100, 0));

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
            calendar.activate_date(day("2026-09-01"), cx)
        })
    });
    h.draw();
    assert!(h.cx.read(|cx| reviews.read(cx).calendar_open()));
    assert_eq!(read(&mut h).0, 100);
    h.cx.update(|_, cx| {
        calendar.update(cx, |calendar, cx| {
            calendar.activate_date(day("2026-09-30"), cx)
        })
    });
    h.draw();
    assert!(!h.cx.read(|cx| reviews.read(cx).calendar_open()));
    assert!(!h.drawn("reviews-calendar".into()));
    h.cx.read(|cx| {
        let view = reviews.read(cx);
        assert_eq!(
            (view.query().from, view.query().to),
            (Some(day("2026-09-01")), Some(day("2026-09-30")))
        );
        assert!(view.results().all(|article| {
            article.uploaded().is_some_and(|uploaded| {
                day("2026-09-01") <= uploaded && uploaded <= day("2026-09-30")
            })
        }));
    });
    let between = read(&mut h).0;
    assert!(0 < between && between < 100);
    let dates = h.bounds("reviews-dates".into()).center();
    h.click(dates, MouseButton::Left);
    let clear = h.bounds("reviews-clear-dates".into()).center();
    h.click(clear, MouseButton::Left);
    assert_eq!(read(&mut h).0, 100);
    assert!(!h.cx.read(|cx| reviews.read(cx).calendar_open()));
    assert_eq!(h.cx.read(|cx| reviews.read(cx).query().from), None);

    // The title search applies on enter, or the Search button.
    let search = h.cx.read(|cx| reviews.read(cx).search().clone());
    h.cx.update(|window, cx| window.focus(&search.read(cx).focus_handle(cx), cx));
    h.draw();
    h.cx.simulate_input("procalcitonin");
    assert_eq!(h.cx.read(|cx| search.read(cx).value()), "procalcitonin");
    assert_eq!(read(&mut h).0, 100);
    h.keys("enter");
    assert_eq!(
        h.cx.read(|cx| reviews.read(cx).query().search.clone()),
        "procalcitonin"
    );
    let found = read(&mut h).0;
    assert!(0 < found && found < 100);
    h.cx.read(|cx| {
        assert!(
            reviews
                .read(cx)
                .results()
                .all(|article| { article.title().to_lowercase().contains("procalcitonin") })
        );
    });
    h.cx.simulate_input(" zebra");
    let button = h.bounds("reviews-search-button".into()).center();
    h.click(button, MouseButton::Left);
    assert_eq!(read(&mut h).0, 0);
    assert!(h.drawn("reviews-empty".into()));
    assert!(!h.drawn("reviews-table".into()));
}

#[gpui_kit::test]
fn a_filter_analysis_pages_split_keeps_its_filters(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let (page, reviews) = filter_analysis_page(&mut h);
    let calendar = h.cx.read(|cx| reviews.read(cx).calendar().clone());
    let day = |text: &str| chrono::NaiveDate::parse_from_str(text, "%Y-%m-%d").unwrap();
    h.cx.update(|_, cx| {
        calendar.update(cx, |calendar, cx| {
            calendar.activate_date(day("2026-09-01"), cx);
            calendar.activate_date(day("2026-09-30"), cx);
        })
    });
    h.draw();
    let found = h.cx.read(|cx| reviews.read(cx).results().len());
    assert!(0 < found && found < 100);
    h.keys("cmd-k right");
    let panes = h.panes();
    assert_eq!(panes.len(), 2);
    let clone = h.cx.read(|cx| {
        panes[1]
            .read(cx)
            .active_item()
            .and_then(|item| item.to_any_view().downcast::<AnalysisPage>().ok())
            .expect("the clone of the AI filter analysis page")
    });
    assert_ne!(clone, page);
    let copy = h.cx.read(|cx| clone.read(cx).reviews().clone());
    assert_ne!(copy, reviews);
    h.cx.read(|cx| {
        assert_eq!(copy.read(cx).query(), reviews.read(cx).query());
        assert_eq!(copy.read(cx).results().len(), found);
    });
}
