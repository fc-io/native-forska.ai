//! A human classification box's page at random, as the web app's human
//! assessment page (`/projects/:id/humanAssessment`) has it: one record at
//! a time, drawn at random from those left among the records the row
//! receives ([`Left`]), for you to decide. In a human screening those left
//! are the records you haven't screened, and the card shows the article's
//! title, authors and abstract, as its page does, and nothing of the
//! reviewers' decisions, as screening is blind; in a conflict resolution
//! they are the records the judges it settles disagree on that you haven't
//! resolved, and the card shows each judge's verdict too. Over the card,
//! Yes, No and Maybe, or Yes and No for a resolution, decide it, and Skip
//! draws another; Y, N, M and S do the same while the page has the focus.
//! Once none is left it says you're all caught up.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use ui::theme;

use super::{
    Decided, HumanBox, HumanKind, JudgeRow, Verdict, decisions_page::HumanPage, in_conflict,
    settings_page::judge_detail,
};
use crate::{
    analyses::compare::Answer,
    reviews::{ArticleDetails, Reviews, SUMMARY_LABEL, Tone, badge},
};

/// The card's widest, centred in wider panes.
const CARD_MAX_WIDTH: Rems = rems(45.);

/// The records left to decide at random, and how many there were to.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Left {
    /// The sample articles left, by their index among the sample's, in the
    /// order the row receives them.
    pub articles: Vec<usize>,
    /// How many there were to decide: the records the row receives, in a
    /// screening, or those of them in conflict, in a conflict resolution.
    pub total: usize,
    /// Your decisions on those there were to decide, in their order.
    pub yours: Vec<Answer>,
}

impl Left {
    /// Of the sample `articles` the row of `human` receives, by their index
    /// among the sample's, once each, those left to decide, with your
    /// decisions `decided` and the judges `above` the row: in a screening
    /// those you haven't screened, and in a conflict resolution those the
    /// judges it settles disagree on that you haven't resolved.
    pub fn of(human: &HumanBox, decided: &Decided, above: &[JudgeRow], articles: &[usize]) -> Self {
        let sample = &Reviews::sample().articles;
        let to_decide: Vec<usize> = match human.kind {
            HumanKind::Screening => articles.to_vec(),
            HumanKind::ConflictResolution => {
                let settled = human.settled(above);
                articles
                    .iter()
                    .copied()
                    .filter(|&ix| {
                        let verdicts: Vec<Option<Verdict>> = settled
                            .iter()
                            .map(|judge| judge.verdict(&[], &sample[ix]))
                            .collect();
                        in_conflict(&verdicts)
                    })
                    .collect()
            }
        };
        let yours = to_decide
            .iter()
            .filter_map(|&ix| decided.get(&sample[ix].id).copied())
            .collect();
        Self {
            total: to_decide.len(),
            articles: to_decide
                .into_iter()
                .filter(|&ix| !decided.contains_key(&sample[ix].id))
                .collect(),
            yours,
        }
    }

    /// What the header says: "N left of M".
    pub fn summary(&self) -> String {
        format!("{} left of {}", self.articles.len(), self.total)
    }
}

/// One of the articles `left` drawn at random, other than `skipped` while
/// another is left; none once none is.
pub fn draw_from(left: &[usize], skipped: Option<usize>) -> Option<usize> {
    let others: Vec<usize> = left
        .iter()
        .copied()
        .filter(|&ix| Some(ix) != skipped)
        .collect();
    let pool = if others.is_empty() { left } else { &others };
    (!pool.is_empty()).then(|| pool[fastrand::usize(..pool.len())])
}

/// An answer as its button says it.
fn button_label(answer: Answer) -> &'static str {
    match answer {
        Answer::Yes => "Yes",
        Answer::No => "No",
        Answer::Maybe => "Maybe",
    }
}

/// The key that gives `answer`, as its button shows it.
fn key_label(answer: Answer) -> &'static str {
    match answer {
        Answer::Yes => "Y",
        Answer::No => "N",
        Answer::Maybe => "M",
    }
}

/// The answer the key `key` gives in a box of `kind`, if it gives one.
pub(super) fn answer_for_key(kind: HumanKind, key: &str) -> Option<Answer> {
    kind.answers()
        .iter()
        .copied()
        .find(|answer| key_label(*answer).eq_ignore_ascii_case(key))
}

/// A button at random: `label`, then the key that does the same, muted.
fn card_button(
    name: &'static str,
    label: &'static str,
    key: &'static str,
    colors: theme::ThemeColors,
) -> Stateful<Div> {
    div()
        .id(name)
        .debug_selector(move || name.into())
        .role(Role::Button)
        .aria_label(label)
        .focusable()
        .flex()
        .flex_none()
        .items_center()
        .gap_2()
        .h(rems(1.75))
        .px_3()
        .rounded(rems(0.375))
        .border_1()
        .border_color(colors.border)
        .bg(colors.element_background)
        .text_color(colors.text)
        .cursor_pointer()
        .hover(|style| style.bg(colors.element_hover))
        .active(|style| style.bg(colors.element_active))
        .focus_visible(|style| style.border_color(colors.border_focused))
        .child(label)
        .child(
            div()
                .text_size(theme::TEXT_UI_XS_SIZE)
                .text_color(colors.text_muted)
                .child(key),
        )
}

impl HumanPage {
    /// The page's body at random: the record drawn, with the buttons that
    /// decide it or skip it, or once none is left, a message saying so.
    pub(super) fn render_at_random(
        &self,
        human: &HumanBox,
        above: &[JudgeRow],
        left: &Left,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = theme::colors(cx);
        let column = div()
            .mx_auto()
            .w_full()
            .max_w(CARD_MAX_WIDTH)
            .flex()
            .flex_col()
            .gap_4();
        let Some(drawn) = self.drawn.filter(|ix| left.articles.contains(ix)) else {
            return column
                .child(render_caught_up(human.kind, left, colors))
                .into_any_element();
        };
        let article = &Reviews::sample().articles[drawn];
        let details = ArticleDetails::sample(&article.id);
        let judges = match human.kind {
            HumanKind::Screening => Vec::new(),
            HumanKind::ConflictResolution => human
                .settled(above)
                .into_iter()
                .map(|judge| (judge.clone(), judge.verdict(&[], article)))
                .collect(),
        };
        let card = div()
            .id("human-at-random-card")
            .debug_selector(|| "human-at-random-card".into())
            .role(Role::Article)
            .aria_label(article.title())
            .flex()
            .flex_col()
            .gap_3()
            .p_5()
            .rounded(rems(0.5))
            .border_1()
            .border_color(colors.border_variant)
            .text_color(colors.text)
            .child(
                div()
                    .id("human-at-random-title")
                    .debug_selector(|| "human-at-random-title".into())
                    .role(Role::Heading)
                    .text_size(rems(1.125))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(article.title()),
            )
            .children(
                details
                    .filter(|details| !details.article_authors.is_empty())
                    .map(|details| {
                        div()
                            .debug_selector(|| "human-at-random-authors".into())
                            .text_color(colors.text_muted)
                            .child(format!("Authors: {}", details.article_authors.join(", ")))
                    }),
            )
            .when(!judges.is_empty(), |card| {
                card.child(render_judges(judges, colors))
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .pt_2()
                    .child(
                        div()
                            .id("human-at-random-summary-heading")
                            .role(Role::Heading)
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(SUMMARY_LABEL),
                    )
                    .child(
                        div()
                            .debug_selector(|| "human-at-random-summary".into())
                            .line_height(relative(1.6))
                            .map(|summary| {
                                match details.and_then(|details| details.article_summary.clone()) {
                                    Some(text) => summary.child(text),
                                    None => {
                                        summary.text_color(colors.text_muted).child("No abstract.")
                                    }
                                }
                            }),
                    ),
            );
        let answers = human.kind.answers().iter().map(|&answer| {
            let name = match answer {
                Answer::Yes => "human-at-random-yes",
                Answer::No => "human-at-random-no",
                Answer::Maybe => "human-at-random-maybe",
            };
            card_button(name, button_label(answer), key_label(answer), colors).on_click(
                cx.listener(move |this, _: &ClickEvent, window, cx| {
                    window.focus(&this.focus_handle, cx);
                    this.decide(answer, cx)
                }),
            )
        });
        let skip = card_button("human-at-random-skip", "Skip", "S", colors).on_click(cx.listener(
            |this, _: &ClickEvent, window, cx| {
                window.focus(&this.focus_handle, cx);
                this.skip(cx)
            },
        ));
        // The buttons over the card, where a long abstract doesn't move
        // them.
        column
            .child(
                div()
                    .debug_selector(|| "human-at-random-buttons".into())
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(div().flex().items_center().gap_2().children(answers))
                    .child(skip),
            )
            .child(card)
            .into_any_element()
    }
}

/// What the page says once no record is left: that you're all caught up,
/// and how you decided those there were.
fn render_caught_up(kind: HumanKind, left: &Left, colors: theme::ThemeColors) -> impl IntoElement {
    let count = |answer: Answer| left.yours.iter().filter(|a| **a == answer).count();
    let text = match (kind, left.total) {
        (HumanKind::Screening, 0) => "No records reach this row to screen.".to_string(),
        (HumanKind::ConflictResolution, 0) => {
            "The judges it settles agree on every record this row receives.".to_string()
        }
        (HumanKind::Screening, total) => format!(
            "You've screened all {total} records this row receives: {} yes, {} no, {} maybe.",
            count(Answer::Yes),
            count(Answer::No),
            count(Answer::Maybe)
        ),
        (HumanKind::ConflictResolution, total) => {
            let plural = if total == 1 { "" } else { "s" };
            format!(
                "You've resolved all {total} conflict{plural} among the records this row \
                     receives: {} yes, {} no.",
                count(Answer::Yes),
                count(Answer::No)
            )
        }
    };
    div()
        .debug_selector(|| "human-at-random-done".into())
        .flex()
        .flex_col()
        .items_center()
        .gap_2()
        .px_6()
        .py_8()
        .rounded(rems(0.5))
        .border_1()
        .border_color(colors.success.opacity(0.4))
        .bg(colors.success_background)
        .child(
            div()
                .text_size(rems(1.125))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(colors.success)
                .child("All caught up"),
        )
        .child(
            div()
                .text_size(theme::TEXT_UI_SM_SIZE)
                .text_color(colors.text)
                .child(text),
        )
}

/// A conflict resolution's judges on the record drawn: each judge's name,
/// what it is, and its verdict.
fn render_judges(judges: Vec<(JudgeRow, Option<Verdict>)>, colors: theme::ThemeColors) -> Div {
    div()
        .debug_selector(|| "human-at-random-judges".into())
        .flex()
        .flex_col()
        .rounded(rems(0.375))
        .border_1()
        .border_color(colors.border_variant)
        .children(
            judges
                .into_iter()
                .enumerate()
                .map(|(ix, (judge, verdict))| {
                    let (label, tone) = match verdict {
                        Some(Verdict::Decided(answer)) if answer.includes() => {
                            (answer.label(), Tone::Success)
                        }
                        Some(Verdict::Decided(answer)) => (answer.label(), Tone::Error),
                        Some(Verdict::Split) => ("split", Tone::Warning),
                        None => ("no decision", Tone::Neutral),
                    };
                    div()
                        .debug_selector(move || format!("human-at-random-judge-{ix}"))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .px_3()
                        .py_2()
                        .when(ix > 0, |row| {
                            row.border_t_1().border_color(colors.border_variant)
                        })
                        .child(
                            div()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .child(div().truncate().child(judge.name.clone()))
                                .child(
                                    div()
                                        .text_size(theme::TEXT_UI_SM_SIZE)
                                        .text_color(colors.text_muted)
                                        .truncate()
                                        .child(judge_detail(&judge)),
                                ),
                        )
                        .child(badge(label, tone, colors))
                }),
        )
}
