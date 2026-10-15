//! The article and assessment panels of the review screen.

use std::{ops::Range, sync::Arc, time::Instant};

use forska_api::{DetailJudgment, DetailResponse};
use gpui_kit::component::{
    ActiveTheme as _, Sizable as _, StyledExt as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    scroll::ScrollableElement as _,
    tab::{Tab, TabBar},
    tag::Tag,
    text::{RangeHighlight, RenderedText, TextView, TextViewState},
    v_flex,
};
use gpui_kit::{prelude::FluentBuilder as _, *};

use crate::{
    format::{Agreement, ArticleIds, agreement, article_url, local_date},
    richtext::{find_quote_ranges, html_to_markdown, html_to_plain},
};

pub struct JudgmentView {
    pub heading: Option<SharedString>,
    pub prompt_text: SharedString,
    pub prompt_id_short: SharedString,
    pub model: Option<SharedString>,
    pub settings: Option<SharedString>,
    pub content: Vec<(&'static str, bool)>,
    pub placeholder: bool,
    pub answer: SharedString,
    pub agreement: Agreement,
    pub human_answers: Vec<SharedString>,
    pub explanation: Option<SharedString>,
    pub quotes: Vec<SharedString>,
    pub assessments: Vec<SharedString>,
}

impl JudgmentView {
    fn new(judgment: &DetailJudgment, response: &DetailResponse) -> Self {
        let prompt = judgment.prompt.clone().unwrap_or_default();
        let answers = judgment.answer_values();
        let human: Vec<_> = response
            .human_answers_by_prompt
            .as_ref()
            .and_then(|by_prompt| by_prompt.get(&judgment.prompt_id))
            .cloned()
            .unwrap_or_default();
        let human_values: Vec<String> = human.iter().map(|h| h.answer.clone()).collect();
        let placeholder = judgment.is_placeholder();
        let settings = (!placeholder).then(|| {
            let thinking = judgment.thinking_level();
            let chunking = match &judgment.chunking_strategy {
                Some(strategy) => format!("yes ({strategy})"),
                None => "no".into(),
            };
            SharedString::from(format!("Thinking level: {thinking} · Chunking: {chunking}"))
        });
        Self {
            heading: prompt
                .prompt_heading
                .filter(|h| !h.is_empty())
                .map(Into::into),
            prompt_text: prompt
                .original_text
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .into(),
            prompt_id_short: judgment
                .prompt_id
                .chars()
                .take(8)
                .collect::<String>()
                .into(),
            model: judgment.model_label().map(Into::into),
            settings,
            content: if placeholder {
                Vec::new()
            } else {
                vec![
                    ("Title", judgment.use_title.unwrap_or(false)),
                    ("Abstract", judgment.use_abstract.unwrap_or(false)),
                    ("Full text", judgment.use_fulltext.unwrap_or(false)),
                    (
                        "No images",
                        judgment.use_fulltext_no_images.unwrap_or(false),
                    ),
                    ("Metadata", judgment.use_metadata.unwrap_or(false)),
                ]
            },
            placeholder,
            answer: answers.join(", ").to_uppercase().into(),
            agreement: agreement(&answers, &human_values),
            human_answers: human
                .iter()
                .map(|h| format!("{}: {}", h.user_name, h.answer.to_uppercase()).into())
                .collect(),
            explanation: judgment
                .explanation
                .clone()
                .filter(|e| !e.trim().is_empty())
                .map(Into::into),
            quotes: judgment.quote_texts().into_iter().map(Into::into).collect(),
            assessments: judgment
                .assessments
                .iter()
                .map(|a| {
                    let mark = match a.assessment_is_correct {
                        Some(true) => "✓ Correct",
                        Some(false) => "✗ Incorrect",
                        None => "Assessed",
                    };
                    match a.assessment_comment.as_deref().filter(|c| !c.is_empty()) {
                        Some(comment) => format!("{mark}: {comment}").into(),
                        None => mark.into(),
                    }
                })
                .collect(),
        }
    }
}

pub struct HumanGroupView {
    pub user_name: SharedString,
    pub items: Vec<(SharedString, SharedString, Option<SharedString>)>,
}

pub struct CovidenceView {
    pub title: SharedString,
    pub external_id: SharedString,
    pub current: bool,
    pub answer: SharedString,
    pub conflict: bool,
    pub ids: SharedString,
}

/// A detail response turned into display strings and Markdown, off the UI
/// thread.
pub struct DetailData {
    pub article_id: String,
    pub title_md: String,
    pub summary_md: String,
    pub full_text_md: Option<String>,
    pub authors: Option<SharedString>,
    pub external_id: Option<SharedString>,
    pub published: Option<SharedString>,
    pub url: Option<String>,
    pub pdf_path: Option<String>,
    pub judgments: Vec<JudgmentView>,
    pub cross_project: Vec<(SharedString, Vec<JudgmentView>)>,
    pub human_groups: Vec<HumanGroupView>,
    /// AI and human answers to "Include this study?" in summary mode.
    pub summary_answers: Option<(SharedString, SharedString, Agreement)>,
    pub covidence: Vec<CovidenceView>,
    pub covidence_overflow: bool,
    pub fetch_ms: f64,
    pub prepare_ms: f64,
}

#[derive(Clone)]
pub enum DetailOutcome {
    Ready(Arc<DetailData>),
    Unavailable(String),
    Archived(String),
}

impl DetailOutcome {
    pub fn prepare(response: DetailResponse, fetch_ms: f64) -> Self {
        let started = Instant::now();
        if response.is_archived() {
            return DetailOutcome::Archived(
                response
                    .message
                    .unwrap_or_else(|| "Unarchive this project before reviewing articles.".into()),
            );
        }
        let Some(article) = response.article.clone() else {
            return DetailOutcome::Unavailable(
                response
                    .reason
                    .unwrap_or_else(|| "review details are unavailable".into()),
            );
        };
        let full_text_md = article
            .full_text
            .as_deref()
            .filter(|text| !text.trim().is_empty())
            .map(clean_docling_markdown)
            .or_else(|| {
                article
                    .full_text_html
                    .as_deref()
                    .filter(|html| !html.trim().is_empty())
                    .map(|html| html_to_markdown(html, false))
            });
        let mut cross_project: Vec<(SharedString, Vec<JudgmentView>)> = Vec::new();
        let mut groups: std::collections::BTreeMap<String, Vec<&DetailJudgment>> =
            Default::default();
        for judgment in &response.all_judgments {
            let name = judgment
                .snapshot_project_id
                .as_ref()
                .map(|id| {
                    response
                        .projects_by_id
                        .get(id)
                        .map(|project| project.name.clone())
                        .unwrap_or_else(|| id.clone())
                })
                .unwrap_or_else(|| "Other/Unknown".into());
            groups.entry(name).or_default().push(judgment);
        }
        for (name, mut judgments) in groups {
            judgments.sort_by_key(|j| {
                j.prompt
                    .as_ref()
                    .map(|p| {
                        p.prompt_heading
                            .clone()
                            .unwrap_or_else(|| p.original_text.clone())
                    })
                    .unwrap_or_default()
            });
            cross_project.push((
                name.into(),
                judgments
                    .iter()
                    .map(|j| JudgmentView::new(j, &response))
                    .collect(),
            ));
        }
        let summary_answers =
            (response.human_judgment_mode.as_deref() == Some("summary")).then(|| {
                let ai = response.llm_summary_answer.clone().unwrap_or_default();
                let human = response.human_summary_answer.clone().unwrap_or_default();
                let level = if ai.is_empty() || human.is_empty() {
                    Agreement::NoHumanAnswers
                } else if ai == "maybe" || human == "maybe" {
                    Agreement::Some
                } else if ai == human {
                    Agreement::All
                } else {
                    Agreement::None
                };
                let label = |answer: &str| match answer {
                    "" => "-".to_string(),
                    other => capitalize(other),
                };
                (label(&ai).into(), label(&human).into(), level)
            });
        let data = DetailData {
            article_id: article.id.clone(),
            title_md: html_to_markdown(&article.article_title, true),
            summary_md: article
                .article_summary
                .as_deref()
                .map(|summary| html_to_markdown(summary, true))
                .unwrap_or_default(),
            full_text_md,
            authors: article
                .article_authors
                .as_ref()
                .filter(|authors| !authors.is_empty())
                .map(|authors| authors.join(", ").into()),
            external_id: article
                .article_id
                .clone()
                .filter(|id| !id.trim().is_empty())
                .map(Into::into),
            published: local_date(article.article_created_at.as_deref()).map(Into::into),
            url: article_url(&ArticleIds {
                url: article.url.as_deref(),
                arxiv_id: article.arxiv_id.as_deref(),
                biorxiv_id: article.biorxiv_id.as_deref(),
                medrxiv_id: article.medrxiv_id.as_deref(),
                doi: article.doi.as_deref(),
                pubmed_id: article.pubmed_id.as_deref(),
                source_metadata: article.source_metadata.as_ref(),
            }),
            pdf_path: article
                .full_text_pdf
                .clone()
                .filter(|p| !p.trim().is_empty()),
            judgments: response
                .judgments
                .iter()
                .map(|j| JudgmentView::new(j, &response))
                .collect(),
            cross_project,
            human_groups: response
                .human_assessments_by_user
                .iter()
                .map(|group| HumanGroupView {
                    user_name: group.user_name.clone().into(),
                    items: group
                        .judgments
                        .iter()
                        .map(|j| {
                            (
                                j.prompt
                                    .as_ref()
                                    .map(|p| p.original_text.clone())
                                    .unwrap_or_default()
                                    .into(),
                                j.answer.clone().unwrap_or_else(|| "—".into()).into(),
                                j.comment.clone().filter(|c| !c.is_empty()).map(Into::into),
                            )
                        })
                        .collect(),
                })
                .collect(),
            summary_answers,
            covidence: if response.covidence_related_records.len() > 1 {
                response
                    .covidence_related_records
                    .iter()
                    .map(|record| CovidenceView {
                        title: html_to_plain(&record.article_title).into(),
                        external_id: record
                            .article_external_id
                            .clone()
                            .unwrap_or_else(|| record.id.clone())
                            .into(),
                        current: record.is_current_record,
                        answer: match (
                            record.is_seeded_human_judgment_answered,
                            record.seeded_human_judgment_answer.as_deref(),
                        ) {
                            (true, Some(answer)) => format!("Seeded {answer}").into(),
                            _ => "Unanswered".into(),
                        },
                        conflict: record.has_study_decision_conflict,
                        ids: format!(
                            "Covidence: {} · Ref: {}",
                            record.covidence_ids.join(", "),
                            record.reference_ids.join(", ")
                        )
                        .into(),
                    })
                    .collect()
            } else {
                Vec::new()
            },
            covidence_overflow: response.covidence_related_records_overflow,
            fetch_ms,
            prepare_ms: 0.0,
        };
        let mut data = data;
        data.prepare_ms = started.elapsed().as_secs_f64() * 1000.0;
        DetailOutcome::Ready(Arc::new(data))
    }
}

/// Docling marks figures with `<!-- image -->`; drop them.
fn clean_docling_markdown(markdown: &str) -> String {
    markdown
        .lines()
        .filter(|line| line.trim() != "<!-- image -->")
        .collect::<Vec<_>>()
        .join("\n")
}

fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ArticleTab {
    Summary,
    FullText,
}

/// A rendered Markdown view whose quote highlights follow its parses.
pub struct TextPane {
    pub state: Entity<TextViewState>,
    searched: Option<RenderedText>,
    _observe: Subscription,
}

/// What a quote click asked to scroll to, kept until the text has parsed.
struct PendingReveal {
    quote: String,
    occurrence: usize,
}

/// The article shown in the detail panels.
pub struct ShownArticle {
    pub data: Arc<DetailData>,
    pub title: TextPane,
    pub summary: TextPane,
    pub full_text: Option<TextPane>,
    pub tab: ArticleTab,
    pub selected_judgment: Option<usize>,
    pub show_cross_project: bool,
    pending_reveal: Option<PendingReveal>,
    last_quote: Option<(usize, usize, usize)>,
}

/// Owner of the panels' state; implemented by the review screen.
pub trait DetailHost: Sized + 'static {
    fn shown(&mut self) -> Option<&mut ShownArticle>;
}

fn text_pane<T: DetailHost>(markdown: &str, cx: &mut Context<T>) -> TextPane {
    let state = cx.new(|cx| TextViewState::markdown(markdown, cx));
    let observe = cx.observe(&state, |host: &mut T, state, cx| {
        on_text_view_changed(host, state.entity_id(), cx);
    });
    TextPane {
        state,
        searched: None,
        _observe: observe,
    }
}

impl ShownArticle {
    pub fn new<T: DetailHost>(data: Arc<DetailData>, tab: ArticleTab, cx: &mut Context<T>) -> Self {
        let full_text = data.full_text_md.as_deref().map(|text| text_pane(text, cx));
        Self {
            title: text_pane(&data.title_md, cx),
            summary: text_pane(&data.summary_md, cx),
            tab: if full_text.is_some() {
                tab
            } else {
                ArticleTab::Summary
            },
            full_text,
            data,
            selected_judgment: None,
            show_cross_project: false,
            pending_reveal: None,
            last_quote: None,
        }
    }

    fn panes_mut(&mut self) -> impl Iterator<Item = (ArticleTab, &mut TextPane)> {
        [
            (ArticleTab::Summary, Some(&mut self.title)),
            (ArticleTab::Summary, Some(&mut self.summary)),
            (ArticleTab::FullText, self.full_text.as_mut()),
        ]
        .into_iter()
        .filter_map(|(tab, pane)| pane.map(|pane| (tab, pane)))
    }

    fn selected_quotes(&self) -> Vec<String> {
        self.selected_judgment
            .and_then(|ix| self.data.judgments.get(ix))
            .map(|j| j.quotes.iter().map(|q| q.to_string()).collect())
            .unwrap_or_default()
    }

    /// Highlights the selected judgment's quotes in one pane.
    fn highlight_pane(pane: &mut TextPane, quotes: &[String], color: Hsla, cx: &mut App) {
        let rendered = pane.state.read(cx).rendered_text();
        let ranges: Vec<Range<usize>> = quotes
            .iter()
            .flat_map(|quote| find_quote_ranges(rendered.as_str(), quote))
            .collect();
        pane.state.update(cx, |state, cx| {
            if ranges.is_empty() {
                state.clear_range_highlights(cx);
            } else {
                let highlights = ranges
                    .into_iter()
                    .map(|range| RangeHighlight::new(range, color));
                state.set_range_highlights(highlights, cx).ok();
            }
        });
        pane.searched = Some(rendered);
    }

    pub fn select_judgment(&mut self, ix: Option<usize>, cx: &mut App) {
        self.selected_judgment = ix;
        let quotes = self.selected_quotes();
        let color = highlight_color(cx);
        for (_, pane) in self.panes_mut() {
            Self::highlight_pane(pane, &quotes, color, cx);
        }
    }

    /// Selects the next (or previous) answered judgment, wrapping around.
    pub fn step_judgment(&mut self, delta: isize, cx: &mut App) {
        let answered: Vec<usize> = (0..self.data.judgments.len())
            .filter(|&ix| !self.data.judgments[ix].placeholder)
            .collect();
        if answered.is_empty() {
            return;
        }
        let position = self
            .selected_judgment
            .and_then(|selected| answered.iter().position(|&ix| ix == selected));
        let next = match position {
            None if delta < 0 => answered.len() - 1,
            None => 0,
            Some(position) => {
                (position as isize + delta).rem_euclid(answered.len() as isize) as usize
            }
        };
        self.last_quote = None;
        self.select_judgment(Some(answered[next]), cx);
    }

    /// Scrolls to the next quote, going through every quote of every
    /// judgment in order and wrapping around. Starts at the selected
    /// judgment when no quote was revealed yet.
    pub fn reveal_next_quote(&mut self, cx: &mut App) {
        let quotes: Vec<(usize, usize)> = self
            .data
            .judgments
            .iter()
            .enumerate()
            .filter(|(_, judgment)| !judgment.placeholder)
            .flat_map(|(j, judgment)| (0..judgment.quotes.len()).map(move |q| (j, q)))
            .collect();
        if quotes.is_empty() {
            return;
        }
        let next = match self.last_quote {
            Some((j, q, _)) => quotes
                .iter()
                .position(|&entry| entry == (j, q))
                .map_or(0, |ix| (ix + 1) % quotes.len()),
            None => {
                let selected = self.selected_judgment.unwrap_or(0);
                quotes.iter().position(|&(j, _)| j >= selected).unwrap_or(0)
            }
        };
        let (judgment_ix, quote_ix) = quotes[next];
        self.reveal_quote(judgment_ix, quote_ix, cx);
    }

    /// Selects the judgment and scrolls to the next occurrence of its quote,
    /// switching tabs when the quote is only in the full text.
    pub fn reveal_quote(&mut self, judgment_ix: usize, quote_ix: usize, cx: &mut App) {
        if self.selected_judgment != Some(judgment_ix) {
            self.select_judgment(Some(judgment_ix), cx);
        }
        let Some(quote) = self
            .data
            .judgments
            .get(judgment_ix)
            .and_then(|j| j.quotes.get(quote_ix))
            .map(|q| q.to_string())
        else {
            return;
        };
        let occurrence = match self.last_quote {
            Some((j, q, n)) if j == judgment_ix && q == quote_ix => n + 1,
            _ => 0,
        };
        self.last_quote = Some((judgment_ix, quote_ix, occurrence));
        self.pending_reveal = Some(PendingReveal { quote, occurrence });
        self.try_reveal(cx);
    }

    fn try_reveal(&mut self, cx: &mut App) {
        let Some(pending) = self.pending_reveal.as_ref() else {
            return;
        };
        let mut matches: Vec<(ArticleTab, Entity<TextViewState>, Range<usize>)> = Vec::new();
        let mut waiting = false;
        for (tab, pane) in [
            (ArticleTab::Summary, Some(&self.summary)),
            (ArticleTab::FullText, self.full_text.as_ref()),
        ] {
            let Some(pane) = pane else { continue };
            let rendered = pane.state.read(cx).rendered_text();
            if rendered.is_empty() {
                waiting = true;
            }
            for range in find_quote_ranges(rendered.as_str(), &pending.quote) {
                matches.push((tab, pane.state.clone(), range));
            }
        }
        if matches.is_empty() {
            if !waiting {
                self.pending_reveal = None;
            }
            return;
        }
        let (tab, state, range) = matches[pending.occurrence % matches.len()].clone();
        self.pending_reveal = None;
        self.tab = tab;
        state.update(cx, |state, cx| state.reveal_range(range, cx).ok());
    }
}

fn on_text_view_changed<T: DetailHost>(host: &mut T, entity_id: EntityId, cx: &mut Context<T>) {
    let color = highlight_color(cx);
    let Some(shown) = host.shown() else { return };
    let quotes = shown.selected_quotes();
    let mut parsed = false;
    for (_, pane) in shown.panes_mut() {
        if pane.state.entity_id() != entity_id {
            continue;
        }
        let rendered = pane.state.read(cx).rendered_text();
        if pane.searched.as_ref() == Some(&rendered) {
            return;
        }
        parsed = true;
        if quotes.is_empty() {
            pane.searched = Some(rendered);
        } else {
            ShownArticle::highlight_pane(pane, &quotes, color, cx);
        }
    }
    if parsed {
        shown.try_reveal(cx);
        cx.notify();
    }
}

fn highlight_color(cx: &App) -> Hsla {
    cx.theme()
        .yellow
        .opacity(if cx.theme().is_dark() { 0.35 } else { 0.45 })
}

pub fn agreement_color(agreement: Agreement, cx: &App) -> Hsla {
    match agreement {
        Agreement::NoHumanAnswers => cx.theme().foreground,
        Agreement::All => cx.theme().green,
        Agreement::Some => cx.theme().warning,
        Agreement::None => cx.theme().red,
    }
}

fn section_title(label: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .text_xs()
        .font_semibold()
        .text_color(cx.theme().muted_foreground)
        .child(label.into().to_uppercase())
}

pub fn render_message(message: impl Into<SharedString>, cx: &App) -> AnyElement {
    v_flex()
        .size_full()
        .items_center()
        .justify_center()
        .p_6()
        .text_color(cx.theme().muted_foreground)
        .child(message.into())
        .into_any_element()
}

pub fn render_article_panel<T: DetailHost>(
    shown: &ShownArticle,
    base_url: Option<&str>,
    cx: &mut Context<T>,
) -> AnyElement {
    let data = &shown.data;
    let active = match (shown.tab, &shown.full_text) {
        (ArticleTab::FullText, Some(full_text)) => &full_text.state,
        _ => &shown.summary.state,
    };
    let has_full_text = shown.full_text.is_some();
    let muted = cx.theme().muted_foreground;
    let meta: Vec<SharedString> = [data.external_id.clone(), data.published.clone()]
        .into_iter()
        .flatten()
        .collect();
    let url = data.url.clone();
    let pdf_url = base_url
        .zip(data.pdf_path.as_deref())
        .map(|(base, path)| format!("{base}/api/runtime-asset?path={}", percent_encode(path)));

    v_flex()
        .size_full()
        .min_w_0()
        .child(
            v_flex()
                .flex_shrink_0()
                .gap_2()
                .px_5()
                .pt_4()
                .pb_2()
                .border_b_1()
                .border_color(cx.theme().border)
                .child(
                    div()
                        .text_lg()
                        .font_semibold()
                        .child(TextView::new(&shown.title.state).selectable(true)),
                )
                .when(!meta.is_empty(), |this| {
                    this.child(div().text_sm().text_color(muted).child(meta.join(" · ")))
                })
                .when_some(data.authors.clone(), |this, authors| {
                    this.child(
                        div()
                            .text_sm()
                            .text_color(muted)
                            .line_clamp(2)
                            .child(format!("Authors: {authors}")),
                    )
                })
                .child(
                    h_flex()
                        .gap_2()
                        .child(
                            TabBar::new("article-tabs")
                                .underline()
                                .small()
                                .selected_index(match shown.tab {
                                    ArticleTab::Summary => 0,
                                    ArticleTab::FullText => 1,
                                })
                                .child(Tab::new().label("Title & Summary"))
                                .when(has_full_text, |this| {
                                    this.child(Tab::new().label("Full Text"))
                                })
                                .on_click(cx.listener(|host: &mut T, ix: &usize, _, cx| {
                                    if let Some(shown) = host.shown() {
                                        shown.tab = if *ix == 1 {
                                            ArticleTab::FullText
                                        } else {
                                            ArticleTab::Summary
                                        };
                                        cx.notify();
                                    }
                                })),
                        )
                        .child(div().flex_1())
                        .when_some(url, |this, url| {
                            this.child(
                                Button::new("open-source")
                                    .ghost()
                                    .small()
                                    .label("Open source")
                                    .on_click(move |_, _, cx| cx.open_url(&url)),
                            )
                        })
                        .when_some(pdf_url, |this, pdf_url| {
                            this.child(
                                Button::new("open-pdf")
                                    .ghost()
                                    .small()
                                    .label("Open PDF")
                                    .on_click(move |_, _, cx| cx.open_url(&pdf_url)),
                            )
                        }),
                ),
        )
        .child(
            div().flex_1().min_h_0().child(
                TextView::new(active)
                    .scrollable(true)
                    .selectable(true)
                    .size_full()
                    .px_5()
                    .py_3(),
            ),
        )
        .into_any_element()
}

pub fn render_assessment_panel<T: DetailHost>(
    shown: &ShownArticle,
    cx: &mut Context<T>,
) -> AnyElement {
    let data = shown.data.clone();
    let mut panel = v_flex()
        .id(SharedString::from(format!(
            "assessment-{}",
            data.article_id
        )))
        .size_full()
        .overflow_y_scrollbar()
        .gap_3()
        .p_3()
        .child(section_title(
            format!("LLM assessment ({})", data.judgments.len()),
            cx,
        ));

    if let Some((ai, human, level)) = &data.summary_answers {
        panel = panel.child(
            v_flex()
                .gap_1()
                .p_3()
                .rounded(cx.theme().radius)
                .border_1()
                .border_color(agreement_color(*level, cx).opacity(0.6))
                .child(div().text_sm().font_semibold().child("Include this study?"))
                .child(div().text_sm().child(format!("AI: {ai} · Human: {human}"))),
        );
    }

    for (ix, judgment) in data.judgments.iter().enumerate() {
        let selected = shown.selected_judgment == Some(ix);
        panel = panel.child(render_judgment_card(judgment, ix, selected, true, cx));
    }

    if !data.human_groups.is_empty() {
        panel = panel.child(section_title("Human assessments", cx));
        for group in &data.human_groups {
            let mut card = v_flex()
                .gap_2()
                .p_3()
                .rounded(cx.theme().radius)
                .border_1()
                .border_color(cx.theme().border)
                .child(
                    div()
                        .text_sm()
                        .font_semibold()
                        .child(group.user_name.clone()),
                );
            for (prompt, answer, comment) in &group.items {
                card = card.child(
                    v_flex()
                        .gap_0p5()
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .line_clamp(2)
                                .child(prompt.clone()),
                        )
                        .child(div().text_sm().child(format!("Answer: {answer}")))
                        .when_some(comment.clone(), |this, comment| {
                            this.child(div().text_sm().italic().child(comment))
                        }),
                );
            }
            panel = panel.child(card);
        }
    }

    if !data.cross_project.is_empty() {
        let count: usize = data.cross_project.iter().map(|(_, j)| j.len()).sum();
        let open = shown.show_cross_project;
        panel = panel.child(
            Button::new("toggle-cross-project")
                .ghost()
                .small()
                .label(format!(
                    "{} LLM assessment (cross-project) ({count})",
                    if open { "▾" } else { "▸" }
                ))
                .on_click(cx.listener(|host: &mut T, _, _, cx| {
                    if let Some(shown) = host.shown() {
                        shown.show_cross_project = !shown.show_cross_project;
                        cx.notify();
                    }
                })),
        );
        if open {
            for (group_ix, (name, judgments)) in data.cross_project.iter().enumerate() {
                panel = panel.child(section_title(name.clone(), cx));
                for (ix, judgment) in judgments.iter().enumerate() {
                    panel = panel.child(render_judgment_card(
                        judgment,
                        1_000 * (group_ix + 1) + ix,
                        false,
                        false,
                        cx,
                    ));
                }
            }
        }
    }

    if !data.covidence.is_empty() {
        panel = panel
            .child(section_title("Covidence duplicate study group", cx))
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(format!(
                        "{}{} records share the same study identity in this import.",
                        data.covidence.len(),
                        if data.covidence_overflow { "+" } else { "" }
                    )),
            );
        for record in &data.covidence {
            panel = panel.child(
                v_flex()
                    .gap_1()
                    .p_2()
                    .rounded(cx.theme().radius)
                    .border_1()
                    .border_color(if record.conflict {
                        cx.theme().red.opacity(0.5)
                    } else {
                        cx.theme().border
                    })
                    .child(div().text_sm().line_clamp(2).child(record.title.clone()))
                    .child(
                        h_flex()
                            .gap_1()
                            .child(div().text_xs().child(record.external_id.clone()))
                            .when(record.current, |this| {
                                this.child(Tag::info().small().child("Current record"))
                            })
                            .child(Tag::secondary().small().child(record.answer.clone())),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(record.ids.clone()),
                    ),
            );
        }
    }

    panel.into_any_element()
}

fn render_judgment_card<T: DetailHost>(
    judgment: &JudgmentView,
    ix: usize,
    selected: bool,
    interactive: bool,
    cx: &mut Context<T>,
) -> impl IntoElement {
    let muted = cx.theme().muted_foreground;
    let answer_color = agreement_color(judgment.agreement, cx);
    v_flex()
        .id(("judgment", ix))
        .gap_1p5()
        .p_3()
        .rounded(cx.theme().radius)
        .border_1()
        .border_color(if selected {
            cx.theme().primary
        } else {
            cx.theme().border
        })
        .when(selected, |this| this.bg(cx.theme().primary.opacity(0.06)))
        .when(judgment.placeholder, |this| this.opacity(0.7))
        .when(interactive && !judgment.placeholder, |this| {
            this.cursor_pointer()
                .on_click(cx.listener(move |host: &mut T, _, _, cx| {
                    if let Some(shown) = host.shown() {
                        let next = (shown.selected_judgment != Some(ix)).then_some(ix);
                        shown.select_judgment(next, cx);
                        cx.notify();
                    }
                }))
        })
        .child(
            h_flex()
                .gap_2()
                .when_some(judgment.heading.clone(), |this, heading| {
                    this.child(Tag::primary().small().child(heading))
                })
                .child(
                    div()
                        .text_xs()
                        .text_color(muted)
                        .child(format!("Prompt {}", judgment.prompt_id_short)),
                ),
        )
        .child(
            div()
                .text_sm()
                .text_color(muted)
                .line_clamp(2)
                .child(judgment.prompt_text.clone()),
        )
        .child(
            div()
                .text_sm()
                .font_semibold()
                .text_color(answer_color)
                .child(format!("Answer: {}", judgment.answer)),
        )
        .children(
            judgment
                .human_answers
                .iter()
                .map(|answer| div().text_xs().child(answer.clone())),
        )
        .when_some(judgment.explanation.clone(), |this, explanation| {
            this.child(div().text_sm().text_color(muted).child(explanation))
        })
        .children(judgment.quotes.iter().enumerate().map(|(quote_ix, quote)| {
            div()
                .id(("quote", ix * 100 + quote_ix))
                .text_sm()
                .italic()
                .px_2()
                .py_1()
                .rounded_sm()
                .bg(cx.theme().muted)
                .when(interactive, |this| {
                    this.cursor_pointer()
                        .hover(|style| style.bg(cx.theme().yellow.opacity(0.25)))
                        .on_click(cx.listener(move |host: &mut T, _, _, cx| {
                            cx.stop_propagation();
                            if let Some(shown) = host.shown() {
                                shown.reveal_quote(ix, quote_ix, cx);
                                cx.notify();
                            }
                        }))
                })
                .child(format!("“{quote}”"))
        }))
        .children(
            judgment
                .assessments
                .iter()
                .map(|assessment| div().text_xs().child(assessment.clone())),
        )
        .when_some(judgment.model.clone(), |this, model| {
            this.child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child(format!("Model: {model}")),
            )
        })
        .when_some(judgment.settings.clone(), |this, settings| {
            this.child(div().text_xs().text_color(muted).child(settings))
        })
        .when(!judgment.content.is_empty(), |this| {
            this.child(
                h_flex()
                    .gap_1()
                    .flex_wrap()
                    .children(judgment.content.iter().map(|(label, used)| {
                        if *used {
                            Tag::success().small().child(*label)
                        } else {
                            Tag::secondary().small().outline().child(*label)
                        }
                    })),
            )
        })
}

fn percent_encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~' | b'/') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}
