//! An article's page, which its title on the Filter analysis page opens:
//! the web app's article page (`/projects/:id/reviews-llm/:articleId`),
//! cut down. On the left the article: the other records Covidence holds
//! of its study, if any, then its title, its id at its source as a link,
//! its authors, the metadata the model was sent and its abstract. On the
//! right the LLM's assessment: its decision beside the human reviewers',
//! then its answer to each prompt, with why and what it quoted, and under
//! it each human reviewer's answers. The columns stack in a narrow pane.

use gpui_kit::component::Icon;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use ui::{icons, list_page, theme};
use workspace::{Item, Workspace};

use super::details::{
    Agreement, ArticleDetails, HumanAnswer, HumanAssessments, Judgment, RelatedRecord,
    SummaryAgreement, summary_answer_label,
};
use super::{Article, Reviews, Tone, badge};

/// The page's heading, as the web page's.
pub const ARTICLE_PAGE_TITLE: &str = "Article Details";
/// The LLM assessment's heading, and what screen readers call its button.
pub const JUDGMENTS_LABEL: &str = "LLM assessment";
/// The abstract's heading.
pub const SUMMARY_LABEL: &str = "Summary";
/// The metadata's heading.
const METADATA_LABEL: &str = "Article metadata (sent to the model)";

/// The columns together at their widest, centred in wider panes: the web
/// page's.
const PAGE_MAX_WIDTH: Rems = rems(80.);
/// The assessment's column, and the article's narrowest beside it.
const SIDE_WIDTH: Rems = rems(24.);
const MAIN_MIN_WIDTH: Rems = rems(20.);
/// The most of a title the tab shows.
const TAB_TITLE_CHARS: usize = 32;
/// The width of an answer's label, "Answer:" or a reviewer's name.
const ANSWER_LABEL_WIDTH: Rems = rems(4.5);

/// Shows the page of the article `article`, by its index among the
/// sample's, as its title does: the open one, in the active pane first,
/// else a new one after the active pane's active tab.
pub fn open_article_page(
    workspace: &mut Workspace,
    article: usize,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    workspace.show_or_add_item(
        |page: &ArticlePage| page.article == article,
        |window, cx| ArticlePage::new(article, window, cx),
        window,
        cx,
    );
}

/// An article's page (see the module's docs).
pub struct ArticlePage {
    /// The article's index among the sample's.
    article: usize,
    /// Whether the LLM assessment shows, as its chevron toggles it.
    judgments_open: bool,
    focus_handle: FocusHandle,
}

impl ArticlePage {
    pub fn new(article: usize, _: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            article,
            judgments_open: true,
            focus_handle: cx.focus_handle(),
        }
    }

    /// The article's index among the sample's.
    pub fn article(&self) -> usize {
        self.article
    }

    fn listed(&self) -> &'static Article {
        &Reviews::sample().articles[self.article]
    }

    /// What the page shows of the article, if the sample has it.
    pub fn details(&self) -> Option<&'static ArticleDetails> {
        ArticleDetails::sample(&self.listed().id)
    }

    /// Whether the LLM assessment shows.
    pub fn judgments_open(&self) -> bool {
        self.judgments_open
    }

    /// Shows or hides the LLM assessment.
    pub fn toggle_judgments(&mut self, cx: &mut Context<Self>) {
        self.judgments_open = !self.judgments_open;
        cx.notify();
    }
}

impl Focusable for ArticlePage {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Item for ArticlePage {
    /// The title, cut short.
    fn tab_content_text(&self, _: &App) -> SharedString {
        let title = self.listed().title();
        if title.chars().count() <= TAB_TITLE_CHARS {
            return title;
        }
        let short: String = title.chars().take(TAB_TITLE_CHARS - 1).collect();
        format!("{}\u{2026}", short.trim_end()).into()
    }

    fn tab_tooltip_text(&self, _: &App) -> Option<SharedString> {
        Some(self.listed().title())
    }

    fn tab_accessibility_label(&self, _: &App) -> SharedString {
        self.listed().title()
    }

    fn can_split(&self) -> bool {
        true
    }

    fn clone_on_split(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<Entity<Self>> {
        let open = self.judgments_open;
        Some(cx.new(|cx| Self {
            judgments_open: open,
            ..Self::new(self.article, window, cx)
        }))
    }
}

impl Render for ArticlePage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme::colors(cx);
        let listed = self.listed();
        let body = match self.details() {
            Some(details) => div()
                .mx_auto()
                .w_full()
                .max_w(PAGE_MAX_WIDTH)
                .flex()
                .flex_wrap()
                .items_start()
                .gap_6()
                .child(render_article(listed, details, colors))
                .child(self.render_assessment(details, cx))
                .into_any_element(),
            None => div()
                .debug_selector(|| "article-page-missing".into())
                .text_color(colors.text_muted)
                .child("No details of this article are available.")
                .into_any_element(),
        };
        div()
            .id("article-page")
            .track_focus(&self.focus_handle)
            .size_full()
            .child(list_page::render_wide_page(
                "article-page",
                ARTICLE_PAGE_TITLE,
                None,
                vec![body],
                colors,
            ))
    }
}

// MARK: Article

/// The article's column.
fn render_article(
    listed: &Article,
    details: &'static ArticleDetails,
    colors: theme::ThemeColors,
) -> impl IntoElement {
    let related = &details.covidence_related_records;
    let metadata = details
        .article_metadata
        .iter()
        .map(|line| format!("{}: {}", line.label, line.value))
        .collect::<Vec<_>>();
    div()
        .debug_selector(|| "article-page-article".into())
        .flex_1()
        .min_w(MAIN_MIN_WIDTH)
        .flex()
        .flex_col()
        .gap_3()
        .text_color(colors.text)
        .when(related.len() > 1, |column| {
            column.child(render_related(listed, details, colors))
        })
        .child(
            div()
                .id("article-page-title")
                .debug_selector(|| "article-page-title".into())
                .role(Role::Heading)
                .text_size(rems(1.125))
                .font_weight(FontWeight::SEMIBOLD)
                .child(listed.title()),
        )
        .children(details.article_id.clone().map(|id| {
            link(
                "article-page-source".into(),
                id,
                details.url.clone(),
                colors,
            )
        }))
        .when(!details.article_authors.is_empty(), |column| {
            column.child(
                div()
                    .debug_selector(|| "article-page-authors".into())
                    .text_color(colors.text_muted)
                    .child(format!("Authors: {}", details.article_authors.join(", "))),
            )
        })
        .child(
            div()
                .debug_selector(|| "article-page-metadata".into())
                .flex()
                .flex_col()
                .text_size(theme::TEXT_UI_SM_SIZE)
                .text_color(colors.text_muted)
                .child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(colors.text)
                        .child(METADATA_LABEL),
                )
                .map(|block| {
                    if metadata.is_empty() {
                        block.child("none available")
                    } else {
                        block.children(metadata.into_iter().map(|line| div().child(line)))
                    }
                }),
        )
        .children(details.article_summary.clone().map(|summary| {
            div()
                .flex()
                .flex_col()
                .gap_2()
                .pt_2()
                .child(
                    div()
                        .id("article-page-summary-heading")
                        .role(Role::Heading)
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(SUMMARY_LABEL),
                )
                .child(
                    div()
                        .debug_selector(|| "article-page-summary".into())
                        .line_height(relative(1.6))
                        .child(summary),
                )
        }))
}

/// The box of the records Covidence holds of the article's study, its own
/// marked.
fn render_related(
    listed: &Article,
    details: &'static ArticleDetails,
    colors: theme::ThemeColors,
) -> impl IntoElement {
    let records = &details.covidence_related_records;
    let more = if details.covidence_related_records_overflow {
        "+"
    } else {
        ""
    };
    div()
        .debug_selector(|| "article-page-related".into())
        .flex()
        .flex_col()
        .gap_3()
        .p_4()
        .rounded(rems(0.5))
        .border_1()
        .border_color(colors.warning.opacity(0.4))
        .bg(colors.warning_background)
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(colors.warning)
                                .child("Covidence duplicate study group"),
                        )
                        .child(div().text_size(theme::TEXT_UI_SM_SIZE).child(format!(
                            "{}{more} records share the same study identity in this \
                                     import.",
                            records.len()
                        ))),
                )
                .child(
                    div().flex().gap_1p5().children(
                        listed
                            .badges()
                            .into_iter()
                            .map(|(label, tone)| badge(label, tone, colors)),
                    ),
                ),
        )
        .children(
            records
                .iter()
                .enumerate()
                .map(|(ix, record)| render_related_record(ix, record, colors)),
        )
}

fn render_related_record(
    ix: usize,
    record: &'static RelatedRecord,
    colors: theme::ThemeColors,
) -> impl IntoElement {
    let stages = record.stage_labels();
    let facts = [
        (!record.covidence_ids.is_empty())
            .then(|| format!("Covidence: {}", record.covidence_ids.join(", "))),
        (!record.reference_ids.is_empty())
            .then(|| format!("Ref: {}", record.reference_ids.join(", "))),
        (!stages.is_empty()).then(|| format!("Stages: {}", stages.join(", "))),
    ];
    let answer = if record.has_study_decision_conflict {
        Tone::Error
    } else {
        Tone::Neutral
    };
    div()
        .debug_selector(move || format!("article-page-related-{ix}"))
        .flex()
        .flex_col()
        .gap_2()
        .px_3()
        .py_3()
        .rounded(rems(0.5))
        .border_1()
        .border_color(if record.is_current_record {
            colors.warning
        } else {
            colors.border_variant
        })
        .bg(colors.editor_background)
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_start()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .min_w(rems(12.))
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .child(
                            div()
                                .font_weight(FontWeight::MEDIUM)
                                .child(record.article_title.clone()),
                        )
                        .child(div().text_size(theme::TEXT_UI_SM_SIZE).child(link(
                            format!("article-page-related-{ix}-link"),
                            record.external_id(),
                            record.article_url.clone(),
                            colors,
                        ))),
                )
                .child(
                    div()
                        .flex()
                        .gap_1p5()
                        .when(record.is_current_record, |badges| {
                            badges.child(badge("Current record", Tone::Warning, colors))
                        })
                        .child(badge(record.answer_label(), answer, colors)),
                ),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap_x_3()
                .text_size(theme::TEXT_UI_SM_SIZE)
                .text_color(colors.text_muted)
                .children(facts.into_iter().flatten()),
        )
}

/// `text` as a link to `url`, which opens in the browser, or plain without
/// one. `name` is its id and debug selector.
fn link(
    name: String,
    text: SharedString,
    url: Option<SharedString>,
    colors: theme::ThemeColors,
) -> AnyElement {
    let selector = name.clone();
    let Some(url) = url else {
        return div()
            .debug_selector(move || selector)
            .text_color(colors.text_muted)
            .child(text)
            .into_any_element();
    };
    div()
        .id(SharedString::from(name))
        .debug_selector(move || selector)
        .role(Role::Link)
        .aria_label(text.clone())
        .focusable()
        .text_color(colors.text_accent)
        .cursor_pointer()
        .hover(|style| style.underline())
        .focus_visible(|style| style.underline())
        .child(text)
        .on_click(move |_, _, cx| cx.open_url(&url))
        .into_any_element()
}

// MARK: Assessment

impl ArticlePage {
    /// The assessment's column: the LLM's, then each human reviewer's.
    fn render_assessment(
        &self,
        details: &'static ArticleDetails,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let colors = theme::colors(cx);
        let open = self.judgments_open;
        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .px_4()
            .py_3()
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .gap_2()
                    .child(
                        div()
                            .id("article-page-judgments-heading")
                            .role(Role::Heading)
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(JUDGMENTS_LABEL),
                    )
                    .child(
                        div()
                            .text_size(theme::TEXT_UI_SM_SIZE)
                            .text_color(colors.text_muted)
                            .child(format!("({})", details.judgments.len())),
                    ),
            )
            .child(
                div()
                    .id("article-page-judgments-toggle")
                    .debug_selector(|| "article-page-judgments-toggle".into())
                    .role(Role::Button)
                    .aria_label(JUDGMENTS_LABEL)
                    .aria_expanded(open)
                    .focusable()
                    .p_1()
                    .rounded(rems(0.25))
                    .cursor_pointer()
                    .hover(|style| style.bg(colors.ghost_element_hover))
                    .focus_visible(|style| style.bg(colors.ghost_element_hover))
                    .child(
                        Icon::default()
                            .data(if open {
                                icons::CHEVRON_DOWN
                            } else {
                                icons::CHEVRON_RIGHT
                            })
                            .size_4()
                            .text_color(colors.icon_muted),
                    )
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_judgments(cx))),
            );
        let judgments = details.judgments.iter().enumerate().map(|(ix, judgment)| {
            render_judgment(ix, judgment, details.human_answers(judgment), colors)
        });
        div()
            .w(SIDE_WIDTH)
            .flex_none()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                card(colors)
                    .debug_selector(|| "article-page-judgments".into())
                    .child(header)
                    .when(open, |card| {
                        card.when(details.human_summary_mode(), |card| {
                            card.child(render_decisions(details, colors))
                        })
                        .map(|card| {
                            if details.judgments.is_empty() {
                                card.child(
                                    div()
                                        .p_4()
                                        .text_color(colors.text_muted)
                                        .child("No judgments available"),
                                )
                            } else {
                                card.child(div().pt_2().children(judgments))
                            }
                        })
                    }),
            )
            .children(
                details
                    .human_assessments_by_user
                    .iter()
                    .enumerate()
                    .map(|(ix, group)| render_human_assessments(ix, group, colors)),
            )
    }
}

/// A bordered box of the assessment's column.
fn card(colors: theme::ThemeColors) -> Div {
    div()
        .flex()
        .flex_col()
        .rounded(rems(0.5))
        .border_1()
        .border_color(colors.border_variant)
        .text_color(colors.text)
}

/// The LLM's decision on the whole article beside the human reviewers',
/// tinted by how they stand.
fn render_decisions(details: &ArticleDetails, colors: theme::ThemeColors) -> impl IntoElement {
    let (llm, human) = (
        details.llm_summary_answer.as_deref(),
        details.human_summary_answer.as_deref(),
    );
    let tone = match SummaryAgreement::of(llm, human) {
        SummaryAgreement::Unknown => Tone::Neutral,
        SummaryAgreement::Agree => Tone::Success,
        SummaryAgreement::Maybe => Tone::Warning,
        SummaryAgreement::Disagree => Tone::Error,
    };
    let decision = |who: &'static str, answer: Option<&str>| {
        div()
            .debug_selector(move || format!("article-page-decision-{}", who.to_lowercase()))
            .flex_1()
            .flex()
            .flex_col()
            .gap_1()
            .px_3()
            .py_2()
            .rounded(rems(0.375))
            .bg(colors.editor_background)
            .child(
                div()
                    .text_size(theme::TEXT_UI_XS_SIZE)
                    .text_color(colors.text_muted)
                    .child(who),
            )
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(summary_answer_label(answer)),
            )
    };
    div()
        .debug_selector(|| "article-page-decisions".into())
        .mx_4()
        .flex()
        .flex_col()
        .gap_3()
        .p_3()
        .rounded(rems(0.5))
        .border_1()
        .border_color(tone.foreground(colors).opacity(0.4))
        .bg(tone.background(colors))
        .child(
            div()
                .text_size(theme::TEXT_UI_XS_SIZE)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(colors.text_muted)
                .child("INCLUDE THIS STUDY?"),
        )
        .child(
            div()
                .flex()
                .gap_3()
                .child(decision("AI", llm))
                .child(decision("HUMAN", human)),
        )
}

/// The LLM's answer to a prompt: the prompt, how the model was run, its
/// answer beside the human reviewers', coloured by how they stand, then
/// why and what it quoted.
fn render_judgment(
    ix: usize,
    judgment: &'static Judgment,
    humans: &'static [HumanAnswer],
    colors: theme::ThemeColors,
) -> impl IntoElement {
    let prompt = judgment.prompt();
    let answer_color = match judgment.agreement(humans) {
        Agreement::NoHumans => colors.text,
        Agreement::All => colors.success,
        Agreement::Some => colors.warning,
        Agreement::None => colors.error,
    };
    let answer_row = move |label: SharedString, answer: String| {
        div()
            .flex()
            .items_start()
            .gap_2()
            .text_size(theme::TEXT_UI_SM_SIZE)
            .child(
                div()
                    .flex_none()
                    .w(ANSWER_LABEL_WIDTH)
                    .text_right()
                    .font_weight(FontWeight::MEDIUM)
                    .child(label),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(answer_color)
                    .child(answer),
            )
    };
    let prompt_id: String = judgment.prompt_id.chars().take(8).collect();
    let facts = [
        Some(format!("Prompt ID: {prompt_id}")),
        judgment
            .model_label()
            .map(|model| format!("Model: {model}")),
        Some(format!("Thinking level: {}", judgment.thinking_level())),
        Some(format!("Chunking: {}", judgment.chunking())),
    ];
    div()
        .debug_selector(move || format!("article-page-judgment-{ix}"))
        .flex()
        .flex_col()
        .gap_2()
        .px_4()
        .py_3()
        .border_t_1()
        .border_color(colors.border_variant)
        .children(
            prompt
                .and_then(|prompt| prompt.prompt_heading.clone())
                .map(|heading| div().flex().child(badge(heading, Tone::Neutral, colors))),
        )
        .children(prompt.map(|prompt| {
            div()
                .text_size(theme::TEXT_UI_SM_SIZE)
                .font_weight(FontWeight::MEDIUM)
                .line_clamp(2)
                .text_ellipsis()
                .child(prompt.original_text.clone())
        }))
        .child(
            div()
                .flex()
                .flex_col()
                .text_size(theme::TEXT_UI_XS_SIZE)
                .text_color(colors.text_muted)
                .children(facts.into_iter().flatten().map(|fact| div().child(fact)))
                .children(judgment.content().map(|content| {
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_1()
                        .pt_0p5()
                        .child("Content:")
                        .children(content.into_iter().map(|(label, sent)| {
                            let tone = if sent { Tone::Success } else { Tone::Neutral };
                            badge(label, tone, colors).text_size(theme::TEXT_UI_XS_SIZE)
                        }))
                })),
        )
        .child(div().border_t_1().border_color(colors.border_variant))
        .child(
            div()
                .debug_selector(move || format!("article-page-judgment-{ix}-answer"))
                .flex()
                .flex_col()
                .gap_0p5()
                .child(answer_row("Answer:".into(), judgment.answer_label()))
                .children(humans.iter().map(|human| {
                    answer_row(
                        format!("{}:", human.user_name).into(),
                        human.answer.to_uppercase(),
                    )
                })),
        )
        .children(judgment.explanation.clone().map(|explanation| {
            div()
                .text_size(theme::TEXT_UI_SM_SIZE)
                .text_color(colors.text_muted)
                .child(explanation)
        }))
        .when(!judgment.quotes.is_empty(), |item| {
            item.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .text_size(theme::TEXT_UI_SM_SIZE)
                    .text_color(colors.text_muted)
                    .italic()
                    .children(
                        judgment
                            .quotes
                            .iter()
                            .map(|quote| div().child(format!("\u{201c}{quote}\u{201d}"))),
                    ),
            )
        })
}

/// A human reviewer's card: their answers, each to its prompt.
fn render_human_assessments(
    ix: usize,
    group: &'static HumanAssessments,
    colors: theme::ThemeColors,
) -> impl IntoElement {
    card(colors)
        .debug_selector(move || format!("article-page-human-{ix}"))
        .child(
            div()
                .id(ElementId::NamedInteger(
                    "article-page-human-name".into(),
                    ix as u64,
                ))
                .px_4()
                .py_3()
                .role(Role::Heading)
                .font_weight(FontWeight::SEMIBOLD)
                .child(group.user_name.clone()),
        )
        .children(group.judgments.iter().map(|judgment| {
            let id: String = {
                let chars: Vec<char> = judgment.id.chars().collect();
                chars[chars.len().saturating_sub(8)..].iter().collect()
            };
            div()
                .flex()
                .flex_col()
                .gap_1()
                .px_4()
                .py_3()
                .border_t_1()
                .border_color(colors.border_variant)
                .text_size(theme::TEXT_UI_SM_SIZE)
                .child(
                    div()
                        .flex()
                        .items_start()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .font_weight(FontWeight::MEDIUM)
                                .line_clamp(2)
                                .text_ellipsis()
                                .child(judgment.prompt.original_text.clone()),
                        )
                        .child(
                            div()
                                .flex_none()
                                .font_family(theme::BUFFER_FONT_FAMILY)
                                .text_size(theme::TEXT_UI_XS_SIZE)
                                .text_color(colors.text_muted)
                                .child(format!("#{id}")),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(div().font_weight(FontWeight::MEDIUM).child("Answer:"))
                        .child(judgment.answer.clone().unwrap_or_else(|| "\u{2014}".into())),
                )
                .children(
                    judgment
                        .comment
                        .clone()
                        .map(|comment| div().text_color(colors.text_muted).child(comment)),
                )
        }))
}
