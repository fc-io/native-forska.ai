//! A deterministic in-process backend with synthetic review data, for running
//! the client without a forska.ai server and for measuring the UI at sizes a
//! local database may not have.

use std::{collections::HashMap, thread, time::Duration};

use serde_json::json;

use crate::{
    client::{ApiError, Backend, Result},
    types::{
        Article, ArticleRow, ArticlesPage, Assessment, CountResponse, CovidenceRecord,
        DetailJudgment, DetailPrompt, DetailResponse, HumanAnswer, HumanAssessmentGroup,
        HumanJudgment, JudgmentPrompt, ListJudgment, ListQuery, LlmStatus, Project, ProjectName,
        ReviewsWarnings,
    },
};

pub const DEMO_PROJECT_ID: &str = "demo-project";

struct DemoPrompt {
    id: &'static str,
    heading: &'static str,
    text: &'static str,
    multi: bool,
}

const PROMPTS: [DemoPrompt; 4] = [
    DemoPrompt {
        id: "prompt-design",
        heading: "Study design",
        text: "Is the study a randomised controlled trial? Answer yes if participants were randomly allocated to the intervention or a comparator.",
        multi: false,
    },
    DemoPrompt {
        id: "prompt-population",
        heading: "Population",
        text: "Does the study population include adults (18 years or older) with a clinical diagnosis of asthma or COPD?",
        multi: false,
    },
    DemoPrompt {
        id: "prompt-outcomes",
        heading: "Outcomes",
        text: "Does the study report a lung function outcome such as FEV1, FVC or peak expiratory flow?",
        multi: false,
    },
    DemoPrompt {
        id: "prompt-comparators",
        heading: "Comparators",
        text: "Which comparator arms does the study report? List every arm that applies.",
        multi: true,
    },
];

const ADJECTIVES: [&str; 8] = [
    "Long-term",
    "Low-dose",
    "Early",
    "Combined",
    "Personalised",
    "Intermittent",
    "Home-based",
    "Digital",
];
const INTERVENTIONS: [&str; 10] = [
    "inhaled corticosteroids",
    "pulmonary rehabilitation",
    "azithromycin",
    "high-flow nasal oxygen",
    "biologic therapy",
    "air purification",
    "breathing exercises",
    "vitamin D supplementation",
    "telemonitoring",
    "<i>Lactobacillus</i> probiotics",
];
const CONDITIONS: [&str; 8] = [
    "severe asthma",
    "COPD exacerbations",
    "bronchiectasis",
    "PM<sub>2.5</sub> exposure",
    "post-viral cough",
    "exercise-induced bronchoconstriction",
    "eosinophilic airway disease",
    "&lt;i&gt;Pseudomonas&lt;/i&gt; colonisation",
];
const POPULATIONS: [&str; 6] = [
    "adults",
    "older adults",
    "children",
    "smokers",
    "urban cohorts",
    "primary care patients",
];
const DESIGNS: [&str; 6] = [
    "randomised controlled trial",
    "cohort study",
    "systematic review",
    "pilot study",
    "cross-sectional analysis",
    "crossover trial",
];
const JOURNALS: [&str; 8] = [
    "European Respiratory Journal",
    "Thorax",
    "The Lancet Respiratory Medicine",
    "Chest",
    "Respiratory Research",
    "BMJ Open Respiratory Research",
    "Allergy",
    "",
];
const FINDINGS: [&str; 8] = [
    "FEV1 improved by 112 mL compared with placebo",
    "the annualised exacerbation rate fell by 31%",
    "peak expiratory flow did not differ between groups",
    "adherence exceeded 85% in both arms",
    "quality of life scores improved at 12 weeks",
    "no serious adverse events were attributed to treatment",
    "hospital admissions were reduced in the intervention arm",
    "symptom scores improved but lung function was unchanged",
];

struct DemoArticle {
    index: usize,
    title: String,
    title_lower: String,
    journal: Option<String>,
    created_at: String,
    updated_at: String,
    pmid: String,
    /// One answer list per prompt; empty when the prompt is unjudged.
    answers: Vec<Vec<String>>,
    duplicate: bool,
    conflict: bool,
    has_pdf: bool,
}

impl DemoArticle {
    fn judged_count(&self) -> usize {
        self.answers
            .iter()
            .filter(|answers| !answers.is_empty())
            .count()
    }

    fn matches(&self, query: &ListQuery) -> bool {
        let judged = self.judged_count();
        let status_ok = match query.llm_status {
            LlmStatus::Complete => judged == PROMPTS.len(),
            LlmStatus::Partial => judged > 0 && judged < PROMPTS.len(),
            LlmStatus::Both => judged > 0,
        };
        let search_ok = query.search.as_deref().is_none_or(|search| {
            search
                .split_whitespace()
                .all(|token| self.title_lower.contains(&token.to_lowercase()))
        });
        let prompts_ok = query.prompts.iter().all(|(prompt_id, values)| {
            values.is_empty()
                || PROMPTS
                    .iter()
                    .position(|prompt| prompt.id == prompt_id)
                    .is_some_and(|ix| self.answers[ix].iter().any(|a| values.contains(a)))
        });
        status_ok
            && search_ok
            && prompts_ok
            && (!query.duplicates_only || self.duplicate)
            && (!query.conflicts_only || self.conflict)
    }
}

pub struct DemoBackend {
    articles: Vec<DemoArticle>,
    by_id: HashMap<String, usize>,
    latency: Duration,
}

impl DemoBackend {
    pub fn new(article_count: usize, latency: Duration) -> Self {
        let mut articles: Vec<DemoArticle> = (0..article_count).map(generate_article).collect();
        // The server orders by article date, newest first.
        articles.sort_by(|a, b| b.created_at.cmp(&a.created_at).then(a.index.cmp(&b.index)));
        let by_id = articles
            .iter()
            .enumerate()
            .map(|(position, article)| (article_id(article.index), position))
            .collect();
        Self {
            articles,
            by_id,
            latency,
        }
    }

    fn wait(&self) {
        if !self.latency.is_zero() {
            thread::sleep(self.latency);
        }
    }

    fn filtered<'a>(&'a self, query: &'a ListQuery) -> impl Iterator<Item = &'a DemoArticle> + 'a {
        self.articles
            .iter()
            .filter(move |article| article.matches(query))
    }
}

impl Backend for DemoBackend {
    fn describe(&self) -> String {
        format!("Demo data ({} articles)", self.articles.len())
    }

    fn projects(&self) -> Result<Vec<Project>> {
        self.wait();
        Ok(vec![Project {
            id: DEMO_PROJECT_ID.into(),
            name: "Demo: inhaled therapies review".into(),
            human_judgment_mode: Some("prompt".into()),
            model_name: Some("demo-model".into()),
            ..Default::default()
        }])
    }

    fn warnings(&self, _project_id: &str) -> Result<ReviewsWarnings> {
        self.wait();
        Ok(serde_json::from_value(json!({
            "indexing": { "status": "ready", "progressState": "completed", "serving": { "readable": true } },
            "enabledPromptCount": PROMPTS.len(),
        }))
        .expect("static warnings parse"))
    }

    fn articles(&self, query: &ListQuery, cursor: Option<&str>) -> Result<ArticlesPage> {
        self.wait();
        let offset = match cursor {
            None => 0,
            Some(cursor) => cursor
                .strip_prefix("demo:")
                .and_then(|offset| offset.parse().ok())
                .ok_or(ApiError::CursorInvalid)?,
        };
        let limit = query.limit.clamp(1, 500) as usize;
        let mut rows: Vec<ArticleRow> = self
            .filtered(query)
            .skip(offset)
            .take(limit + 1)
            .map(article_row)
            .collect();
        let next_cursor = (rows.len() > limit).then(|| format!("demo:{}", offset + limit));
        rows.truncate(limit);
        Ok(ArticlesPage {
            data: rows,
            detail_readiness: Some("ready".into()),
            total_count: None,
            next_cursor,
        })
    }

    fn count(&self, query: &ListQuery) -> Result<CountResponse> {
        self.wait();
        Ok(CountResponse {
            total_count: Some(self.filtered(query).count() as u64),
            error: None,
        })
    }

    fn detail(&self, _project_id: &str, article_id: &str) -> Result<DetailResponse> {
        self.wait();
        let Some(&position) = self.by_id.get(article_id) else {
            return Ok(DetailResponse {
                status: Some("unavailable".into()),
                reason: Some("article not in project scope".into()),
                ..Default::default()
            });
        };
        Ok(detail_response(&self.articles[position], &self.articles))
    }
}

/// splitmix64: small, fast and deterministic per seed.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03)
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
        items[self.below(items.len())]
    }

    fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }
}

fn article_id(index: usize) -> String {
    format!("demo-article-{index:06}")
}

fn generate_article(index: usize) -> DemoArticle {
    let mut rng = Rng::new(index as u64);
    let title = format!(
        "{} {} for {} in {}: a {}",
        rng.pick(&ADJECTIVES),
        rng.pick(&INTERVENTIONS),
        rng.pick(&CONDITIONS),
        rng.pick(&POPULATIONS),
        rng.pick(&DESIGNS),
    );
    let title_lower = strip_tags(&title).to_lowercase();
    let journal = Some(rng.pick(&JOURNALS).to_string()).filter(|j| !j.is_empty());
    let day = rng.below(365 * 10);
    let created_at = iso_date(2016, day);
    let updated_at = iso_date(2016, day + rng.below(200));
    let judged = match rng.below(100) {
        0..=79 => PROMPTS.len(),
        80..=94 => 1 + rng.below(PROMPTS.len() - 1),
        _ => 0,
    };
    let answers = PROMPTS
        .iter()
        .enumerate()
        .map(|(ix, prompt)| {
            if ix >= judged {
                return Vec::new();
            }
            if prompt.multi {
                let arms = ["placebo", "usual care", "active comparator", "no treatment"];
                let mut chosen: Vec<String> = arms
                    .iter()
                    .filter(|_| rng.chance(40))
                    .map(|arm| arm.to_string())
                    .collect();
                if chosen.is_empty() {
                    chosen.push(arms[rng.below(arms.len())].to_string());
                }
                chosen
            } else {
                let answer = match rng.below(10) {
                    0..=4 => "yes",
                    5..=7 => "no",
                    _ => "unsure",
                };
                vec![answer.to_string()]
            }
        })
        .collect();
    DemoArticle {
        index,
        title,
        title_lower,
        journal,
        created_at,
        updated_at,
        pmid: format!("{}", 30_000_000 + index * 7),
        answers,
        duplicate: rng.chance(3),
        conflict: rng.chance(2),
        has_pdf: rng.chance(60),
    }
}

fn article_row(article: &DemoArticle) -> ArticleRow {
    let judgments = article
        .answers
        .iter()
        .zip(PROMPTS.iter())
        .filter(|(answers, _)| !answers.is_empty())
        .map(|(answers, prompt)| ListJudgment {
            id: format!("{}-{}", article_id(article.index), prompt.id),
            prompt_id: prompt.id.into(),
            answered_original: Some(answers.join(", ")),
            answered_original_as_array: Some(if prompt.multi {
                answers.clone()
            } else {
                vec![]
            }),
        })
        .collect::<Vec<_>>();
    let judged_count = judgments.len();
    ArticleRow {
        id: article_id(article.index),
        article_title: Some(article.title.clone()),
        article_created_at: Some(article.created_at.clone()),
        article_updated_at: Some(article.updated_at.clone()),
        article_id: Some(article.pmid.clone()),
        pubmed_id: Some(article.pmid.clone()),
        detail_readiness: Some("ready".into()),
        full_text_conversion_status: article.has_pdf.then(|| "success".into()),
        full_text_pdf: article
            .has_pdf
            .then(|| format!("pdfs/{}.pdf", article.pmid)),
        journal_title: article.journal.clone(),
        source_metadata: Some(json!({
            "covidence": {
                "hasDuplicateStudyRecords": article.duplicate,
                "hasStudyDecisionConflict": article.conflict,
                "duplicateStudyRecordCount": if article.duplicate { 2 } else { 0 },
            }
        })),
        judged_prompt_ids: judgments.iter().map(|j| j.prompt_id.clone()).collect(),
        judgments,
        is_fully_judged: Some(judged_count == PROMPTS.len()),
        has_llm_judgment: Some(judged_count > 0),
        ..Default::default()
    }
}

fn detail_response(article: &DemoArticle, all: &[DemoArticle]) -> DetailResponse {
    let mut rng = Rng::new(article.index as u64 ^ 0xA5A5);
    let findings: Vec<&str> = (0..3).map(|_| rng.pick(&FINDINGS)).collect();
    let participants = 40 + rng.below(900);
    let summary = format!(
        "<h4>Background</h4><p>Respiratory disease remains a leading cause of morbidity. \
         We evaluated {intervention} in {population}.</p>\
         <h4>Methods</h4><p>We enrolled {participants} participants and followed them for 52 weeks. \
         Spirometry was performed at baseline, 12 and 52 weeks.</p>\
         <h4>Results</h4><p>Compared with usual care, {f0}. In secondary analyses {f1}; \
         furthermore, {f2}. Exposure to PM<sub>2.5</sub> above 25 µg/m<sup>3</sup> modified the effect.</p>\
         <h4>Conclusions</h4><p>{intervention_cap} may benefit {population}, \
         although larger trials are needed.</p>",
        intervention = strip_tags(INTERVENTIONS[article.index % INTERVENTIONS.len()]),
        intervention_cap = capitalize(&strip_tags(
            INTERVENTIONS[article.index % INTERVENTIONS.len()]
        )),
        population = POPULATIONS[article.index % POPULATIONS.len()],
        participants = participants,
        f0 = findings[0],
        f1 = findings[1],
        f2 = findings[2],
    );
    let full_text = full_text_markdown(&mut rng, participants, &findings);

    let mut judgments: Vec<DetailJudgment> = PROMPTS
        .iter()
        .zip(article.answers.iter())
        .map(|(prompt, answers)| {
            let judgment_prompt = Some(JudgmentPrompt {
                original_text: prompt.text.into(),
                prompt_heading: Some(prompt.heading.into()),
            });
            if answers.is_empty() {
                return DetailJudgment {
                    id: format!("placeholder:{}", prompt.id),
                    prompt_id: prompt.id.into(),
                    answered_original: Some("not answered".into()),
                    prompt: judgment_prompt,
                    ..Default::default()
                };
            }
            DetailJudgment {
                id: format!("{}-{}", article_id(article.index), prompt.id),
                prompt_id: prompt.id.into(),
                model_id: Some("demo-model".into()),
                answered_original: Some(answers.join(", ")),
                answered_original_as_array: prompt.multi.then(|| answers.clone()),
                confidence_original: Some(50.0 + rng.below(50) as f64),
                explanation: Some(format!(
                    "The abstract states that participants were followed for 52 weeks and that {}. \
                     This supports the answer \"{}\" for {}.",
                    findings[0],
                    answers.join(", "),
                    prompt.heading.to_lowercase()
                )),
                quotes: Some(vec![
                    json!(format!("Compared with usual care, {}", findings[0])),
                    json!("Spirometry was performed at baseline, 12 and 52 weeks"),
                    json!("Randomisation used a computer-generated sequence"),
                ]),
                prompt: judgment_prompt,
                assessments: if rng.chance(10) {
                    vec![Assessment {
                        id: "assessment-1".into(),
                        assessment_is_correct: Some(rng.chance(70)),
                        assessment_comment: Some("Checked against the methods section.".into()),
                    }]
                } else {
                    vec![]
                },
                model_name: Some("demo-model".into()),
                model_provider: Some("anthropic".into()),
                model_version: Some("high".into()),
                chunking_strategy: rng.chance(30).then(|| "article_heading_greedy".into()),
                use_title: Some(true),
                use_abstract: Some(true),
                use_fulltext: Some(rng.chance(50)),
                use_fulltext_no_images: Some(false),
                use_metadata: Some(true),
                ..Default::default()
            }
        })
        .collect();
    judgments.sort_by_key(|judgment| judgment.is_placeholder());

    let human = rng.chance(25);
    let human_answers_by_prompt = human.then(|| {
        PROMPTS
            .iter()
            .zip(article.answers.iter())
            .map(|(prompt, answers)| {
                let answer = if rng.chance(80) {
                    answers.first().cloned().unwrap_or_else(|| "no".into())
                } else {
                    "no".into()
                };
                (
                    prompt.id.to_string(),
                    vec![HumanAnswer {
                        user_name: "Local reviewer".into(),
                        answer,
                    }],
                )
            })
            .collect::<HashMap<_, _>>()
    });
    let human_assessments_by_user = human_answers_by_prompt
        .as_ref()
        .map(|answers| {
            vec![HumanAssessmentGroup {
                user_id: "local-demo".into(),
                user_name: "Local reviewer".into(),
                judgments: PROMPTS
                    .iter()
                    .map(|prompt| HumanJudgment {
                        id: format!("human-{}-{}", article.index, prompt.id),
                        prompt: Some(JudgmentPrompt {
                            original_text: prompt.text.into(),
                            prompt_heading: None,
                        }),
                        answer: answers[prompt.id].first().map(|a| a.answer.clone()),
                        comment: None,
                    })
                    .collect(),
            }]
        })
        .unwrap_or_default();

    let covidence_related_records = if article.duplicate {
        let sibling = &all[(article.index * 31 + 7) % all.len()];
        [article, sibling]
            .iter()
            .enumerate()
            .map(|(ix, record)| CovidenceRecord {
                id: article_id(record.index),
                article_external_id: Some(record.pmid.clone()),
                article_title: strip_tags(&record.title),
                article_url: Some(format!("https://pubmed.ncbi.nlm.nih.gov/{}/", record.pmid)),
                covidence_ids: vec![format!("#{}", 1000 + record.index)],
                reference_ids: vec![format!("ref-{}", record.index)],
                has_study_decision_conflict: article.conflict,
                is_current_record: ix == 0,
                is_seeded_human_judgment_answered: ix == 1,
                seeded_human_judgment_answer: (ix == 1).then(|| "yes".into()),
            })
            .collect()
    } else {
        Vec::new()
    };

    DetailResponse {
        article: Some(Article {
            id: article_id(article.index),
            article_title: article.title.clone(),
            article_authors: Some(vec![
                "Andersson A".into(),
                "Berg K".into(),
                "Carlsson F".into(),
                "Dahl M".into(),
            ]),
            article_summary: Some(summary),
            article_id: Some(article.pmid.clone()),
            article_created_at: Some(article.created_at.clone()),
            pubmed_id: Some(article.pmid.clone()),
            full_text: article.has_pdf.then_some(full_text),
            full_text_pdf: article
                .has_pdf
                .then(|| format!("pdfs/{}.pdf", article.pmid)),
            full_text_conversion_status: article.has_pdf.then(|| "success".into()),
            ..Default::default()
        }),
        covidence_related_records,
        human_judgment_mode: Some("prompt".into()),
        prompts: PROMPTS
            .iter()
            .enumerate()
            .map(|(ix, prompt)| DetailPrompt {
                id: prompt.id.into(),
                original_text: prompt.text.into(),
                prompt_heading: Some(prompt.heading.into()),
                order: Some(ix as f64),
                criteria_disposition: Some("include".into()),
            })
            .collect(),
        judgments,
        projects_by_id: HashMap::from([(
            DEMO_PROJECT_ID.to_string(),
            ProjectName {
                name: "Demo: inhaled therapies review".into(),
            },
        )]),
        human_assessments_by_user,
        human_answers_by_prompt,
        ..Default::default()
    }
}

fn full_text_markdown(rng: &mut Rng, participants: usize, findings: &[&str]) -> String {
    let mut text = String::from("## Introduction\n\n");
    for section in ["Introduction", "Methods", "Results", "Discussion"] {
        if section != "Introduction" {
            text.push_str(&format!("## {section}\n\n"));
        }
        for paragraph in 0..(6 + rng.below(6)) {
            let mut sentences = Vec::new();
            for _ in 0..(4 + rng.below(4)) {
                sentences.push(format!(
                    "In the {} subgroup, {}.",
                    rng.pick(&POPULATIONS),
                    rng.pick(&FINDINGS)
                ));
            }
            if section == "Methods" && paragraph == 0 {
                sentences.push(format!(
                    "Randomisation used a computer-generated sequence with {participants} participants allocated 1:1."
                ));
            }
            text.push_str(&sentences.join(" "));
            text.push_str("\n\n");
        }
        if section == "Results" {
            text.push_str("| Outcome | Intervention | Control |\n|---|---|---|\n");
            for finding in findings {
                text.push_str(&format!(
                    "| {} | {:.1} | {:.1} |\n",
                    capitalize(finding.split_whitespace().next().unwrap_or("Outcome")),
                    rng.below(1000) as f64 / 10.0,
                    rng.below(1000) as f64 / 10.0
                ));
            }
            text.push('\n');
        }
    }
    text
}

fn iso_date(start_year: i32, day_offset: usize) -> String {
    let mut year = start_year;
    let mut day = day_offset;
    loop {
        let len = if is_leap(year) { 366 } else { 365 };
        if day < len {
            break;
        }
        day -= len;
        year += 1;
    }
    let months = [
        31,
        if is_leap(year) { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    let mut month = 0;
    while day >= months[month] {
        day -= months[month];
        month += 1;
    }
    format!("{year:04}-{:02}-{:02}T09:30:00.000Z", month + 1, day + 1)
}

fn is_leap(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn strip_tags(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_tag = false;
    for ch in text.replace("&lt;", "<").replace("&gt;", ">").chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out
}

fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_through_all_matching_rows() {
        let backend = DemoBackend::new(1_000, Duration::ZERO);
        let mut query = ListQuery::new(DEMO_PROJECT_ID);
        query.llm_status = LlmStatus::Both;
        query.limit = 300;
        let total = backend.count(&query).unwrap().total_count.unwrap() as usize;
        let mut seen = 0;
        let mut cursor = None;
        loop {
            let page = backend.articles(&query, cursor.as_deref()).unwrap();
            seen += page.data.len();
            match page.next_cursor {
                Some(next) => cursor = Some(next),
                None => break,
            }
        }
        assert_eq!(seen, total);
        assert!(
            total > 900,
            "about 95% of articles have a judgment, got {total}"
        );
    }

    #[test]
    fn rows_are_newest_first() {
        let backend = DemoBackend::new(500, Duration::ZERO);
        let page = backend
            .articles(&ListQuery::new(DEMO_PROJECT_ID), None)
            .unwrap();
        let dates: Vec<_> = page
            .data
            .iter()
            .map(|r| r.article_created_at.clone())
            .collect();
        let mut sorted = dates.clone();
        sorted.sort_by(|a, b| b.cmp(a));
        assert_eq!(dates, sorted);
    }

    #[test]
    fn detail_quotes_appear_in_the_summary() {
        let backend = DemoBackend::new(50, Duration::ZERO);
        let page = backend
            .articles(&ListQuery::new(DEMO_PROJECT_ID), None)
            .unwrap();
        let detail = backend.detail(DEMO_PROJECT_ID, &page.data[0].id).unwrap();
        let summary = detail.article.unwrap().article_summary.unwrap();
        let judgment = detail
            .judgments
            .iter()
            .find(|j| !j.is_placeholder())
            .unwrap();
        assert!(summary.contains(&judgment.quote_texts()[1]));
    }

    #[test]
    fn iso_dates_roll_over_years() {
        assert_eq!(iso_date(2016, 0), "2016-01-01T09:30:00.000Z");
        assert_eq!(iso_date(2016, 366), "2017-01-01T09:30:00.000Z");
        assert_eq!(iso_date(2017, 58), "2017-02-28T09:30:00.000Z");
    }
}
