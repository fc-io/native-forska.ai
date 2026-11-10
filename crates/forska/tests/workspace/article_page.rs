//! An article's page, which its title on the Filter analysis page opens,
//! or shows where it is open.

use gpui_kit::SharedString;
use project::records::article_sources;
use project::reviews::{ArticleDetails, ArticlePage, Reviews, open_article_page};

use super::analysis_page::filter_analysis_page;
use super::*;

/// The article page the active pane shows, if it shows one.
fn active_article_page(h: &mut Harness) -> Option<Entity<ArticlePage>> {
    let pane = h.active_pane();
    h.cx.read(|cx| {
        pane.read(cx)
            .active_item()
            .and_then(|item| item.to_any_view().downcast::<ArticlePage>().ok())
    })
}

/// The id of the article of the `ix`th row the Filter analysis page shows.
fn shown_article(h: &mut Harness, reviews: &Entity<ReviewsView>, ix: usize) -> SharedString {
    h.cx.read(|cx| {
        reviews
            .read(cx)
            .results()
            .nth(ix)
            .expect("a shown row")
            .id
            .clone()
    })
}

/// The id of the article `page` shows.
fn article_id(h: &mut Harness, page: &Entity<ArticlePage>) -> SharedString {
    h.cx.read(|cx| {
        let article = page.read(cx).article();
        Reviews::sample().articles[article].id.clone()
    })
}

#[gpui_kit::test]
fn a_title_opens_its_articles_page_or_shows_it_where_it_is_open(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let (page, reviews) = filter_analysis_page(&mut h);
    let pane = h.active_pane();
    let analysis = h
        .active_label(&pane)
        .expect("the Filter analysis page's tab");
    let tabs = h.labels(&pane).len();

    // The first row's title opens its article's page in a tab after the
    // Filter analysis page's, with the article's title, cut short.
    let first = shown_article(&mut h, &reviews, 0);
    let title = h.bounds("reviews-row-0-title".into()).center();
    h.click(title, MouseButton::Left);
    let article = active_article_page(&mut h).expect("the article's page");
    assert_eq!(article_id(&mut h, &article), first);
    let labels = h.labels(&pane);
    assert_eq!(labels.len(), tabs + 1);
    let at = labels.iter().position(|label| *label == analysis).unwrap();
    let label = labels[at + 1].clone();
    assert_eq!(h.active_label(&pane), Some(label.clone()));
    let details = ArticleDetails::sample(&first).expect("its details");
    let full = details.article_title.clone().unwrap().to_string();
    assert!(label.chars().count() <= 32);
    assert!(full.starts_with(label.trim_end_matches('\u{2026}')));

    // It shows the article: its title, authors, metadata and abstract, and
    // the LLM's six judgments, which its chevron hides and shows again.
    for selector in [
        "article-page-header",
        "article-page-title",
        "article-page-source",
        "article-page-authors",
        "article-page-metadata",
        "article-page-summary",
        "article-page-judgments",
        "article-page-judgment-0",
        "article-page-judgment-5",
    ] {
        assert!(h.drawn(selector.into()), "{selector} is drawn");
    }
    assert_eq!(details.judgments.len(), 6);
    let toggle = h.bounds("article-page-judgments-toggle".into()).center();
    h.click(toggle, MouseButton::Left);
    assert!(!h.cx.read(|cx| article.read(cx).judgments_open()));
    assert!(!h.drawn("article-page-judgment-0".into()));
    h.click(toggle, MouseButton::Left);
    assert!(h.drawn("article-page-judgment-0".into()));

    // Clicked again from the Filter analysis page, the title shows the open
    // page instead of opening another.
    let tab = h.tab(&analysis).center();
    h.click(tab, MouseButton::Left);
    assert!(active_article_page(&mut h).is_none());
    assert!(h.cx.read(|cx| page.read(cx).reviews() == &reviews));
    let title = h.bounds("reviews-row-0-title".into()).center();
    h.click(title, MouseButton::Left);
    assert_eq!(active_article_page(&mut h), Some(article.clone()));
    assert_eq!(h.labels(&pane).len(), tabs + 1);

    // Another row's title opens its own article's page.
    let tab = h.tab(&analysis).center();
    h.click(tab, MouseButton::Left);
    let second = shown_article(&mut h, &reviews, 1);
    assert_ne!(second, first);
    let title = h.bounds("reviews-row-1-title".into()).center();
    h.click(title, MouseButton::Left);
    let other = active_article_page(&mut h).expect("the other article's page");
    assert_ne!(other, article);
    assert_eq!(article_id(&mut h, &other), second);
    assert_eq!(h.labels(&pane).len(), tabs + 2);
}

#[gpui_kit::test]
fn an_articles_page_shows_the_human_decision_and_the_sources_that_hold_it(cx: &mut TestAppContext) {
    let mut h = Harness::with_tree(cx, &["A"]);
    let articles = &Reviews::sample().articles;
    let open = |h: &mut Harness, ix: usize| {
        let workspace = h.workspace.clone();
        h.cx.update(|window, cx| {
            workspace.update(cx, |workspace, cx| {
                open_article_page(workspace, ix, window, cx)
            })
        });
        h.draw();
    };

    // Every article was decided on by the human reviewers: the LLM's
    // decision beside theirs, and their card. One that a single source
    // holds has no duplicates.
    for article in articles {
        let details = ArticleDetails::sample(&article.id).unwrap();
        assert!(details.human_summary_answer.is_some(), "{}", article.id);
    }
    assert_eq!(article_sources(9), ["Europe PMC PubMed Mirror"]);
    open(&mut h, 9);
    assert!(h.drawn("article-page-decisions".into()));
    assert!(h.drawn("article-page-decision-ai".into()));
    assert!(h.drawn("article-page-decision-human".into()));
    assert!(h.drawn("article-page-human-0".into()));
    assert!(!h.drawn("article-page-duplicates".into()));

    // One that all three sources hold: their records are named, one each.
    assert_eq!(article_sources(14).len(), 3);
    open(&mut h, 14);
    assert!(h.drawn("article-page-duplicates".into()));
    assert!(h.drawn("article-page-duplicate-2".into()));
    assert!(!h.drawn("article-page-duplicate-3".into()));
    // One posted twice as a preprint, which OpenAlex has three works of:
    // five records from two sources.
    assert_eq!(article_sources(50).len(), 2);
    open(&mut h, 50);
    assert!(h.drawn("article-page-duplicate-4".into()));
    assert!(!h.drawn("article-page-duplicate-5".into()));
}
