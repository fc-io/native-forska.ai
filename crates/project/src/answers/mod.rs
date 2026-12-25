//! What each sample article answers the AI Classifiers: the one source that
//! the Filter (the records it forwards, so the 🔬 page's counts, and its
//! analysis page), Compare's row and human classification read, so that
//! every page agrees on an article's answer.
//!
//! An AI Classifier row answers with its model, as its TOML's `model` names
//! it: the sample's answers where the sample has them, else made up, the same
//! each time (FNV-1a, which unlike std's hasher never changes between
//! builds). The sample holds what the project "cov 8 | ai revision 26-10-21"
//! made of each article with GPT-6-Astra, its answers to its six prompts,
//! which the article page shows (see [`ArticleDetails::judgments`]), and its
//! decision, and the decision of "cov 8 | opus 5.5 load test 26-10-23" with
//! Claude Opus 5.5 (see [`ArticleDetails::compared`]).
//!
//! - A prompt's answer ([`answer`]), which the Filter keeps or not, is the
//!   sample's to its prompt of the same id or heading, such as "Population
//!   Criteria", for a row with GPT-6-Astra or no model, where the prompt's
//!   list allows the same decision ("maybe" for "unsure" too). Otherwise it
//!   is made up from the article and the prompt, of the prompt's type (see
//!   [`Allowed`]): one of a list, a whole number from a range's From to its
//!   To, or a short text for any text. An answer type the select doesn't
//!   offer has no answer.
//! - A row's decision ([`decision`]), which Compare's row and human
//!   classification read, is the sample's for GPT-6-Astra or no model,
//!   Claude Opus 5.5's for it, and for another model, made up to agree with
//!   the sample's at [`MODEL_AGREEMENT`].
//! - What an LLM as a judge makes of an answer that is any text, which a
//!   Filter can keep by ([`judged`]), is made up per article, prompt and
//!   criteria.

#[cfg(test)]
mod tests;

use gpui_kit::SharedString;

use crate::ai_classifiers::Classifications;
use crate::analyses::compare::{Answer, draw, made_up_answer};
use crate::human_classifiers::{SAMPLE_MODEL, SAMPLE_OPUS, SAMPLE_OPUS_MODEL};
use crate::reviews::{AnswerFilter, Article, ArticleDetails};

/// How often an AI Classifier with a model the sample doesn't have decides
/// as the sample's model did, in thousandths.
pub const MODEL_AGREEMENT: u32 = 850;
/// How often an LLM as a judge finds an answer meets the criteria, in
/// thousandths.
const JUDGE_KEEPS: u32 = 600;
/// How far from its one bound a range with no other makes its numbers up.
const OPEN_RANGE: i64 = 10;

/// The answers made up for a prompt whose answers are any text: short,
/// as screening a study's population and setting goes.
pub const MADE_UP_TEXTS: [&str; 12] = [
    "Adults with acute respiratory infections in primary care",
    "Children under five seen in outpatient clinics",
    "General practitioners in rural health centres",
    "Hospital doctors prescribing for adult inpatients",
    "Community pharmacists and drug sellers",
    "Nurses who prescribe in district hospitals",
    "Older adults in long-term care facilities",
    "Not reported in the abstract",
    "Adults with suspected urinary tract infection",
    "Junior doctors and medical students",
    "Parents of children with upper respiratory infections",
    "Prescribers in low- and middle-income countries",
];

/// What answers a prompt allows, by its answer type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Allowed {
    /// One of a list, its select's options, in its order (see
    /// [`Classifications::answers`]).
    List(Vec<SharedString>),
    /// A whole number, within either bound there is.
    Range { from: Option<i64>, to: Option<i64> },
    /// Any text.
    AnyText,
    /// An arktype type the select doesn't offer, such as
    /// `string.integer | 'unsure'`: no answer.
    Other,
}

impl Allowed {
    /// What a prompt whose answers are `answer_type` allows.
    pub fn of(answer_type: Option<&str>) -> Self {
        let Some(classifications) = Classifications::parse(answer_type) else {
            return Self::Other;
        };
        if let Some(answers) = classifications.answers() {
            return Self::List(answers);
        }
        match classifications {
            Classifications::AnyText => Self::AnyText,
            Classifications::Range { from, to } => Self::Range { from, to },
            _ => Self::Other,
        }
    }

    /// The answers of its list, in their order; none if it is no list.
    pub fn answers(&self) -> &[SharedString] {
        match self {
            Self::List(answers) => answers,
            _ => &[],
        }
    }

    /// The numbers a range's answers are made up from, lowest and highest:
    /// from its From to its To, or with one bound, [`OPEN_RANGE`] from it.
    fn numbers(from: Option<i64>, to: Option<i64>) -> (i64, i64) {
        match (from, to) {
            (Some(from), Some(to)) => (from.min(to), from.max(to)),
            (Some(from), None) => (from, from.saturating_add(OPEN_RANGE)),
            (None, Some(to)) => (to.saturating_sub(OPEN_RANGE), to),
            (None, None) => (0, OPEN_RANGE),
        }
    }
}

/// An article's answer to an AI Classifier's prompt, of the prompt's type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PromptAnswer {
    /// One of the answers its list allows.
    Listed(SharedString),
    /// A whole number in its range.
    Number(i64),
    /// Any text.
    Text(SharedString),
}

impl PromptAnswer {
    /// The answer of a list it is, if it is one.
    pub fn listed(&self) -> Option<&SharedString> {
        match self {
            Self::Listed(answer) => Some(answer),
            _ => None,
        }
    }

    /// As a page shows it.
    pub fn label(&self) -> SharedString {
        match self {
            Self::Listed(answer) | Self::Text(answer) => answer.clone(),
            Self::Number(number) => number.to_string().into(),
        }
    }
}

/// `article`'s answer to `filter`'s prompt, asked by its AI Classifier row
/// with its model: the sample's where it has one (see [`sample_answer`]),
/// else made up, of the prompt's type; none for a type the select doesn't
/// offer, or an empty list.
pub fn answer(article: &Article, filter: &AnswerFilter) -> Option<PromptAnswer> {
    sample_answer(article, filter).or_else(|| made_up(article, filter))
}

/// Whether `model`, an AI Classifier row's, is the one the sample's
/// project judged with: GPT-6-Astra, or none, which stands for it.
pub fn is_sample_model(model: Option<&str>) -> bool {
    matches!(model, None | Some(SAMPLE_MODEL))
}

/// The sample's answer to `filter`'s prompt, as the article page shows it:
/// for a row with the sample's model (see [`is_sample_model`]), its answer
/// to the sample's prompt of the same id or heading, whatever the case, as
/// the answer of the prompt's list that is the same decision, such as
/// "unsure" for "maybe"; none where the prompt's list has no such answer,
/// or its answers are no list.
pub fn sample_answer(article: &Article, filter: &AnswerFilter) -> Option<PromptAnswer> {
    if !is_sample_model(filter.model.as_deref()) {
        return None;
    }
    let same_heading = |heading: Option<&SharedString>| {
        let (Some(heading), Some(asked)) = (heading, filter.heading.as_ref()) else {
            return false;
        };
        heading.trim().eq_ignore_ascii_case(asked.trim())
    };
    let judgment = ArticleDetails::sample(&article.id)?
        .judgments
        .iter()
        .find(|judgment| {
            judgment.prompt_id == filter.prompt
                || same_heading(judgment.prompt().and_then(|p| p.prompt_heading.as_ref()))
        })?;
    let given = judgment.answered_original.as_deref()?.trim();
    let decision = Answer::of(given);
    filter
        .allowed
        .answers()
        .iter()
        .find(|answer| {
            answer.trim().eq_ignore_ascii_case(given)
                || decision.is_some_and(|decision| Answer::of(answer) == Some(decision))
        })
        .cloned()
        .map(PromptAnswer::Listed)
}

/// `article`'s answer to `filter`'s prompt made up, the same each time: one
/// of a list, a whole number in a range, or one of [`MADE_UP_TEXTS`].
fn made_up(article: &Article, filter: &AnswerFilter) -> Option<PromptAnswer> {
    let hash = |salt: &[u8]| {
        fnv(&[
            article.id.as_bytes(),
            &[0xff],
            filter.prompt.as_bytes(),
            salt,
        ])
    };
    match &filter.allowed {
        Allowed::List(answers) => {
            let len = answers.len() as u64;
            (len > 0).then(|| PromptAnswer::Listed(answers[(hash(b"") % len) as usize].clone()))
        }
        &Allowed::Range { from, to } => {
            let (low, high) = Allowed::numbers(from, to);
            let span = (i128::from(high) - i128::from(low) + 1) as u128;
            let offset = (u128::from(hash(b"\xfenumber")) % span) as i128;
            Some(PromptAnswer::Number((i128::from(low) + offset) as i64))
        }
        Allowed::AnyText => {
            let ix = hash(b"\xfetext") % MADE_UP_TEXTS.len() as u64;
            Some(PromptAnswer::Text(MADE_UP_TEXTS[ix as usize].into()))
        }
        Allowed::Other => None,
    }
}

/// Whether an LLM as a judge finds `article`'s answer to `filter`'s prompt
/// meets `criteria`: made up per article, prompt and criteria, the same
/// each time, yes for [`JUDGE_KEEPS`] in a thousand; with no criteria,
/// yes.
pub fn judged(article: &Article, filter: &AnswerFilter, criteria: &str) -> bool {
    let criteria = criteria.trim();
    if criteria.is_empty() {
        return true;
    }
    let salt = format!("judge\u{fe}{criteria}");
    draw(article, &filter.prompt, &salt) < JUDGE_KEEPS
}

/// The decision an AI Classifier row with `model` makes on `article`: the
/// sample's for GPT-6-Astra or no model (see [`is_sample_model`]), Claude
/// Opus 5.5's for it, both none where the sample has none, and for another
/// model, made up, the same each time, agreeing with the sample's at
/// [`MODEL_AGREEMENT`], or where the sample has none with one made up for
/// the article, and otherwise yes for a no and no for a yes or maybe.
pub fn decision(article: &Article, model: Option<&str>) -> Option<Answer> {
    let details = ArticleDetails::sample(&article.id);
    let sample = || Answer::of(details?.llm_summary_answer.as_deref()?);
    match model {
        None | Some(SAMPLE_MODEL) => sample(),
        Some(SAMPLE_OPUS_MODEL) => Answer::of(details?.compared.get(SAMPLE_OPUS)?),
        Some(other) => {
            let reference = sample().unwrap_or_else(|| made_up_answer(article));
            let agrees = draw(article, other, "agrees") < MODEL_AGREEMENT;
            Some(match (agrees, reference.includes()) {
                (true, _) => reference,
                (false, true) => Answer::No,
                (false, false) => Answer::Yes,
            })
        }
    }
}

/// FNV-1a of `parts`, one after the other.
pub(crate) fn fnv(parts: &[&[u8]]) -> u64 {
    parts
        .iter()
        .flat_map(|part| part.iter())
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, &byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        })
}
