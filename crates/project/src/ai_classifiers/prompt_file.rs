//! The file an AI Classifier prompt is kept in, one per prompt in the user
//! folder's `classification_prompts/` (see [`super::library`]). It is TOML,
//! the text last but for the answers, on lines of its own, as typed:
//!
//! ```toml
//! version = 1
//! id = "4530d7df-19f1-42ad-8d60-7d2e6498c29a"
//! heading = "Study Design Criteria"
//! group = "systematic_reviews"
//! created = "2026-10-10T21:13:52.858Z"
//! text = '''
//! Is the study a randomised controlled trial?
//!
//! Answer yes if…'''
//!
//! [answers]
//! kind = "yes_no_maybe"
//! ```
//!
//! - `version`: the format's, 1. A file of a later version is skipped and
//!   never written to; one without is taken as 1.
//! - `id`: the prompt's identity, which projects list the prompts they
//!   include by, a UUID for the prompts the app makes. A file without one,
//!   or with one another file has, gets a new one, written back. The file's
//!   name is a slug of the heading the prompt had when it was made
//!   (`study-design-criteria.toml`, `study-design-criteria-2.toml`), and
//!   stays when the heading changes.
//! - `heading`: what the boxes and lists call the prompt; empty or missing
//!   for none, when they show the text's first line.
//! - `group`: the group the AI Classifier page lists it in, `"prompts"`
//!   ("Prompts", when missing) or `"systematic_reviews"` ("Prompts for
//!   Systematic reviews", those of Covidence projects).
//! - `created`: when it was made, a day (`"2026-10-17"`) or a moment in RFC
//!   3339 (`"2026-10-17T09:30:00+02:00"`); the lists are newest first, and
//!   show the day.
//! - `text`: the prompt. With more than one line, it is a multi-line
//!   string, which starts on the line after its opening quotes: a literal
//!   one, `'''`, whose text is as it reads, or for a text that has `'''`
//!   or control characters in it, a basic one, `"""`, with those escaped.
//!   Its line breaks are `\n`; a `\r\n` read is one.
//! - `[answers]`: the answers the AI Classifier may give, by `kind`, as the
//!   "Allowed Answers" select picks them ([`super::Classifications`]):
//!   `"yes_no"`, `"yes_no_maybe"` (when missing) or `"yes_no_unsure"`;
//!   `"custom"`, with its answers in `options`, such as `["include",
//!   "exclude"]`; `"any_text"`; `"range"`, whole numbers `from` one `to`
//!   another, either left out for no bound; or `"arktype"`, with a `type`
//!   the select doesn't offer, an arktype definition as the server keeps
//!   one, such as `"string.integer | 'unsure'"`, kept as it is. The AI
//!   filter's settings offer the yes or no kinds' and custom text's answers
//!   to pick, any text's ways to keep text, and a range's slider.
//!
//! Other fields are ignored, and dropped when the app writes the file.
//! Prompt files from before they were TOML, JSON with the same fields, are
//! converted once, at launch (see [`crate::file::convert`]).

use gpui_kit::SharedString;
use serde::{Deserialize, Serialize};
use toml_writer::{ToTomlValue as _, TomlStringBuilder};

use super::{Classifications, Prompt};
use crate::file::toml_error;

/// The format's version, which every file the app writes has.
pub const PROMPT_FILE_VERSION: u32 = 1;

/// A prompt as its file holds it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PromptFile {
    #[serde(default = "first_version")]
    pub version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(default)]
    pub heading: String,
    #[serde(default)]
    pub group: PromptFileGroup,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created: Option<String>,
    #[serde(default)]
    pub answers: Answers,
    pub text: String,
}

fn first_version() -> u32 {
    PROMPT_FILE_VERSION
}

/// The groups of the AI Classifier page, as a file names them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PromptFileGroup {
    #[default]
    Prompts,
    SystematicReviews,
}

/// The answers a prompt allows, as a file holds them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Answers {
    YesNo,
    #[default]
    YesNoMaybe,
    YesNoUnsure,
    Custom {
        options: Vec<String>,
    },
    AnyText,
    Range {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<i64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        to: Option<i64>,
    },
    /// An arktype definition the select doesn't offer.
    Arktype {
        #[serde(rename = "type")]
        definition: String,
    },
}

impl Answers {
    /// The answers of a prompt's answer type, the server's arktype
    /// definition, as the app keeps it: no type is any text, as the
    /// server's judge takes it.
    pub fn of_answer_type(answer_type: Option<&str>) -> Self {
        match Classifications::parse(answer_type) {
            Some(Classifications::YesNo) => Self::YesNo,
            Some(Classifications::YesNoMaybe) => Self::YesNoMaybe,
            Some(Classifications::YesNoUnsure) => Self::YesNoUnsure,
            Some(Classifications::Custom(options)) => Self::Custom { options },
            Some(Classifications::AnyText) => Self::AnyText,
            Some(Classifications::Range { from, to }) => Self::Range { from, to },
            None => Self::Arktype {
                definition: answer_type.unwrap_or_default().trim().to_string(),
            },
        }
    }

    /// As an answer type, such as `'yes' | 'no' | 'maybe'`; none for custom
    /// text with no answers.
    pub fn answer_type(&self) -> Option<String> {
        let classifications = match self {
            Self::YesNo => Classifications::YesNo,
            Self::YesNoMaybe => Classifications::YesNoMaybe,
            Self::YesNoUnsure => Classifications::YesNoUnsure,
            Self::Custom { options } => Classifications::Custom(options.clone()),
            Self::AnyText => Classifications::AnyText,
            &Self::Range { from, to } => Classifications::Range { from, to },
            Self::Arktype { definition } => {
                return (!definition.trim().is_empty()).then(|| definition.clone());
            }
        };
        classifications.answer_type()
    }
}

/// What a prompt file holds before its text, in its order.
#[derive(Serialize)]
struct Head<'a> {
    version: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<&'a str>,
    heading: &'a str,
    group: PromptFileGroup,
    #[serde(skip_serializing_if = "Option::is_none")]
    created: Option<&'a str>,
}

/// The `[answers]` table, as a file ends with it.
#[derive(Serialize)]
struct Tail<'a> {
    answers: &'a Answers,
}

impl PromptFile {
    /// Reads a prompt file's text, or says why it isn't one: TOML that
    /// doesn't parse or doesn't fit the format, at its line and column, or
    /// a later version.
    pub fn parse(text: &str) -> Result<Self, String> {
        let file: Self = toml::from_str(text).map_err(|err| toml_error(text, &err))?;
        file.checked()
    }

    /// Reads the JSON of a prompt file from before they were TOML, or says
    /// why it isn't one, as [`Self::parse`] does.
    pub fn parse_json(text: &str) -> Result<Self, String> {
        let file: Self = serde_json::from_str(text).map_err(|err| err.to_string())?;
        file.checked()
    }

    /// The file, its text's line breaks `\n`, unless it is of a later
    /// version.
    fn checked(mut self) -> Result<Self, String> {
        if self.version > PROMPT_FILE_VERSION {
            return Err(format!(
                "it is version {}, and this app reads version {PROMPT_FILE_VERSION}",
                self.version
            ));
        }
        self.text = self.text.replace("\r\n", "\n");
        Ok(self)
    }

    /// The file's text, TOML ending in a line break: the fields, the text
    /// as a multi-line string if it has lines (see the module's docs), and
    /// the `[answers]` table.
    pub fn to_toml(&self) -> String {
        let head = Head {
            version: self.version,
            id: self.id.as_deref(),
            heading: &self.heading,
            group: self.group,
            created: self.created.as_deref(),
        };
        let tail = Tail {
            answers: &self.answers,
        };
        let text = self.text.replace("\r\n", "\n");
        let string = TomlStringBuilder::new(&text);
        let string = match text.contains('\n') {
            true => string
                .as_ml_literal()
                .unwrap_or_else(|| string.as_ml_basic()),
            false => string.as_default(),
        };
        let head = toml::to_string(&head).expect("a prompt file serializes");
        let tail = toml::to_string(&tail).expect("a prompt file serializes");
        format!("{head}text = {}\n\n{tail}", string.to_toml_value())
    }

    /// A JSON prompt file's text as TOML, or why it isn't a prompt.
    pub fn convert_json(json: &str) -> Result<String, String> {
        Self::parse_json(json).map(|file| file.to_toml())
    }

    /// Its id, unless it has none.
    pub fn id(&self) -> Option<&str> {
        self.id.as_deref().filter(|id| !id.trim().is_empty())
    }

    /// The prompt the file holds, as the app shows it.
    pub fn prompt(&self, id: SharedString) -> Prompt {
        let heading = self.heading.trim();
        Prompt {
            id,
            heading: (!heading.is_empty()).then(|| heading.to_string().into()),
            answer_type: self.answers.answer_type().map(Into::into),
            text: self.text.clone().into(),
            created: self
                .created
                .as_deref()
                .and_then(|created| created.get(..10))
                .map(|day| day.to_string().into()),
            covidence: self.group == PromptFileGroup::SystematicReviews,
        }
    }

    /// Takes on `prompt`'s heading, group, answers and text, its line breaks
    /// `\n`, keeping the rest: its version, id and when it was made.
    pub fn update(&mut self, prompt: &Prompt) {
        self.version = PROMPT_FILE_VERSION;
        self.heading = prompt.heading.as_deref().unwrap_or_default().to_string();
        self.group = match prompt.covidence {
            true => PromptFileGroup::SystematicReviews,
            false => PromptFileGroup::Prompts,
        };
        self.answers = Answers::of_answer_type(prompt.answer_type.as_deref());
        self.text = prompt.text.replace("\r\n", "\n");
    }

    /// A new file for `prompt`, made at `created`.
    pub fn of_prompt(prompt: &Prompt, created: Option<String>) -> Self {
        let mut file = Self {
            version: PROMPT_FILE_VERSION,
            id: Some(prompt.id.to_string()),
            heading: String::new(),
            group: PromptFileGroup::Prompts,
            created,
            answers: Answers::default(),
            text: String::new(),
        };
        file.update(prompt);
        file
    }

    /// When it was made, as a time to sort by: a day counts from its
    /// midnight in UTC; none for a time that isn't one.
    pub fn created_at(&self) -> Option<chrono::DateTime<chrono::Utc>> {
        let created = self.created.as_deref()?.trim();
        chrono::DateTime::parse_from_rfc3339(created)
            .map(|at| at.to_utc())
            .ok()
            .or_else(|| {
                let day = chrono::NaiveDate::parse_from_str(created, "%Y-%m-%d").ok()?;
                Some(day.and_hms_opt(0, 0, 0)?.and_utc())
            })
    }
}

/// The name a new prompt file gets, without its extension: the heading,
/// or with none the text's first line, in lowercase, its runs of other
/// characters than letters and digits made one hyphen, cut to at most 60
/// characters; "prompt" when nothing is left.
pub fn slug(prompt: &Prompt) -> String {
    const MAX: usize = 60;
    let mut slug = String::new();
    for c in prompt.title().chars().flat_map(char::to_lowercase) {
        if c.is_alphanumeric() {
            slug.push(c);
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
        if slug.chars().count() >= MAX {
            break;
        }
    }
    let slug = slug.trim_end_matches('-');
    match slug.is_empty() {
        true => "prompt".to_string(),
        false => slug.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(answers: Answers) -> PromptFile {
        PromptFile {
            version: PROMPT_FILE_VERSION,
            id: Some("0199f6d2-5d4e-7a3b-9c1d-2e3f4a5b6c7d".into()),
            heading: "Population Criteria".into(),
            group: PromptFileGroup::SystematicReviews,
            created: Some("2026-10-17T09:30:00+02:00".into()),
            answers,
            text: "Does the study include adults?\n\nAnswer \"yes\" if it does.".into(),
        }
    }

    #[test]
    fn every_kind_of_answers_round_trips_through_the_file_and_the_answer_type() {
        let kinds = [
            (Answers::YesNo, r#"kind = "yes_no""#, "'yes' | 'no'"),
            (
                Answers::YesNoMaybe,
                r#"kind = "yes_no_maybe""#,
                "'yes' | 'no' | 'maybe'",
            ),
            (
                Answers::YesNoUnsure,
                r#"kind = "yes_no_unsure""#,
                "'yes' | 'no' | 'unsure'",
            ),
            (
                Answers::Custom {
                    options: vec!["include".into(), "exclude".into()],
                },
                "kind = \"custom\"\noptions = [\"include\", \"exclude\"]",
                "'include' | 'exclude'",
            ),
            (Answers::AnyText, r#"kind = "any_text""#, "string"),
            (
                Answers::Range {
                    from: Some(1),
                    to: Some(5),
                },
                "kind = \"range\"\nfrom = 1\nto = 5",
                "1 <= number.integer <= 5",
            ),
            (
                Answers::Range {
                    from: Some(0),
                    to: None,
                },
                "kind = \"range\"\nfrom = 0",
                "number.integer >= 0",
            ),
            (
                Answers::Arktype {
                    definition: "string.integer | 'unsure'".into(),
                },
                "kind = \"arktype\"\ntype = \"string.integer | 'unsure'\"",
                "string.integer | 'unsure'",
            ),
        ];
        for (answers, table, answer_type) in kinds {
            assert_eq!(answers.answer_type().as_deref(), Some(answer_type));
            assert_eq!(Answers::of_answer_type(Some(answer_type)), answers);

            // The whole file reads back as it was written, its answers the
            // table it ends with, and its prompt too.
            let file = file(answers);
            let text = file.to_toml();
            assert!(text.ends_with(&format!("\n[answers]\n{table}\n")), "{text}");
            assert_eq!(PromptFile::parse(&text), Ok(file.clone()));
            assert_eq!(PromptFile::parse(&text).unwrap().to_toml(), text);
            let prompt = file.prompt("an id".into());
            assert_eq!(prompt.answer_type.as_deref(), Some(answer_type));
            let mut again = PromptFile::of_prompt(&prompt, file.created.clone());
            again.id = file.id.clone();
            assert_eq!(again, file);
        }
        // No type is any text, as the server's judge takes it.
        assert_eq!(Answers::of_answer_type(None), Answers::AnyText);
    }

    #[test]
    fn a_file_is_toml_with_the_text_on_lines_of_its_own_and_the_answers_last() {
        let text = file(Answers::YesNoMaybe).to_toml();
        assert_eq!(
            text,
            r#"version = 1
id = "0199f6d2-5d4e-7a3b-9c1d-2e3f4a5b6c7d"
heading = "Population Criteria"
group = "systematic_reviews"
created = "2026-10-17T09:30:00+02:00"
text = '''
Does the study include adults?

Answer "yes" if it does.'''

[answers]
kind = "yes_no_maybe"
"#
        );
        let prompt = file(Answers::YesNoMaybe).prompt("an id".into());
        assert_eq!(prompt.heading.as_deref(), Some("Population Criteria"));
        assert_eq!(prompt.created.as_deref(), Some("2026-10-17"));
        assert!(prompt.covidence);
        assert_eq!(prompt.text.lines().count(), 3);
    }

    #[test]
    fn a_text_is_written_as_typed_its_line_breaks_newlines() {
        let with_text = |text: &str| PromptFile {
            text: text.into(),
            ..file(Answers::YesNo)
        };
        // As a literal string where it can be, its quotes and backslashes
        // as they are, its lines as typed, a line break at its end too.
        for (text, written) in [
            (
                "Is it 'adults'?\nKeep C:\\trials\\ ''too''\n",
                "text = '''\nIs it 'adults'?\nKeep C:\\trials\\ ''too''\n'''\n",
            ),
            (
                "\n\nAfter blank lines",
                "text = '''\n\n\nAfter blank lines'''\n",
            ),
            (
                "Ends in a quote:\n'",
                "text = '''\nEnds in a quote:\n''''\n",
            ),
            // One line is one string.
            ("Is it a trial?", "text = \"Is it a trial?\"\n"),
            ("Say \"yes\"", "text = 'Say \"yes\"'\n"),
            // A basic string where it has `'''` or control characters, with
            // those escaped, its lines as typed.
            (
                "Three '''\nQuotes \"\"\" and \\",
                "text = \"\"\"\nThree '''\nQuotes \"\"\\\" and \\\\\"\"\"\n",
            ),
            (
                "A bell \u{7}\nand a tab\t",
                "text = \"\"\"\nA bell \\u0007\nand a tab\\t\"\"\"\n",
            ),
        ] {
            let toml = with_text(text).to_toml();
            assert!(toml.contains(written), "{text:?} as {toml}");
            assert_eq!(PromptFile::parse(&toml).unwrap().text, text, "{toml}");
        }
        // `\r\n` is `\n`, read or written.
        let toml = with_text("One\r\nTwo\r\n").to_toml();
        assert!(toml.contains("text = '''\nOne\nTwo\n'''\n"), "{toml}");
        let crlf = toml.replace('\n', "\r\n");
        assert_eq!(PromptFile::parse(&crlf).unwrap().text, "One\nTwo\n");
        let json = r#"{"text": "One\r\nTwo\rThree"}"#;
        assert_eq!(
            PromptFile::parse_json(json).unwrap().text,
            "One\nTwo\rThree"
        );
        let file = with_text("One\nTwo\rThree");
        assert_eq!(PromptFile::parse(&file.to_toml()), Ok(file));
    }

    #[test]
    fn a_hand_written_file_needs_only_its_text() {
        let file = PromptFile::parse("text = \"Is it about sepsis?\"\nnote = \"mine\"\n").unwrap();
        assert_eq!(file.version, PROMPT_FILE_VERSION);
        assert_eq!(file.id(), None);
        assert_eq!(file.answers, Answers::YesNoMaybe);
        assert_eq!(file.group, PromptFileGroup::Prompts);
        let prompt = file.prompt("an id".into());
        assert_eq!(prompt.heading, None);
        assert_eq!(prompt.title().as_ref(), "Is it about sepsis?");
        assert_eq!(slug(&prompt), "is-it-about-sepsis");

        // A day is a time to sort by, and so is a moment.
        let day = PromptFile {
            created: Some("2026-10-17".into()),
            ..file.clone()
        };
        let moment = PromptFile {
            created: Some("2026-10-17T00:30:00+02:00".into()),
            ..file
        };
        assert!(moment.created_at() < day.created_at());
    }

    #[test]
    fn files_that_arent_prompts_say_why() {
        assert_eq!(
            PromptFile::parse("heading = \"Open\ntext = \"t\"\n"),
            Err("invalid basic string, expected `\"` at line 1 column 16".into())
        );
        assert!(
            PromptFile::parse("heading = \"No text\"")
                .unwrap_err()
                .contains("missing field `text`")
        );
        assert!(
            PromptFile::parse("text = \"t\"\n\n[answers]\nkind = \"colour\"\n")
                .unwrap_err()
                .contains("unknown variant `colour`")
        );
        assert_eq!(
            PromptFile::parse("version = 2\ntext = \"t\"\n"),
            Err("it is version 2, and this app reads version 1".into())
        );
        // So do JSON files, from before prompt files were TOML.
        assert!(PromptFile::parse_json("{").unwrap_err().contains("EOF"));
        assert!(
            PromptFile::parse_json(r#"{"version": 2, "text": "t"}"#)
                .is_err_and(|err| err.contains("version 2"))
        );
    }

    #[test]
    fn a_slug_is_the_headings_letters_and_digits() {
        let prompt = |heading: &str| {
            file(Answers::YesNo)
                .prompt("id".into())
                .with_heading(heading)
        };
        assert_eq!(
            slug(&prompt("Intervention / Exposure Criteria")),
            "intervention-exposure-criteria"
        );
        assert_eq!(slug(&prompt("  Läkemedel (ATC) ")), "läkemedel-atc");
        assert_eq!(slug(&prompt("somatostatin_2")), "somatostatin-2");
        assert_eq!(slug(&prompt("???")), "prompt");
        assert_eq!(slug(&prompt(&"a".repeat(80))).len(), 60);
    }

    impl Prompt {
        fn with_heading(mut self, heading: &str) -> Self {
            self.heading = Some(heading.to_string().into());
            self
        }
    }
}
