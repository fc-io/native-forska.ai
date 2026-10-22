//! A prompt's valid classifications, the answers an AI Classifier may give
//! it, as the "Valid Classifications" select on its page picks them: yes or
//! no, with maybe or unsure or neither, text of a list of its own, any text,
//! or a whole number in a range. They are kept as the server keeps a
//! prompt's `type`, the arktype definition its judge checks the answers
//! against, such as `'yes' | 'no' | 'maybe'` or `1 <= number.integer <= 10`.

use gpui_kit::component::IndexPath;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::select::{SearchableVec, Select, SelectEvent, SelectState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::theme;

/// The select's heading, and what screen readers call it.
pub const VALID_CLASSIFICATIONS_LABEL: &str = "Valid Classifications";

/// What the select offers, in its order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClassificationKind {
    YesNo,
    YesNoMaybe,
    YesNoUnsure,
    CustomText,
    AnyText,
    Range,
}

impl ClassificationKind {
    pub const ALL: [Self; 6] = [
        Self::YesNo,
        Self::YesNoMaybe,
        Self::YesNoUnsure,
        Self::CustomText,
        Self::AnyText,
        Self::Range,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::YesNo => "Yes or No",
            Self::YesNoMaybe => "Yes, No or Maybe",
            Self::YesNoUnsure => "Yes, No or Unsure",
            Self::CustomText => "Custom text",
            Self::AnyText => "Any text",
            Self::Range => "Range",
        }
    }

    /// The answers of the yes or no kinds.
    fn values(self) -> Option<&'static [&'static str]> {
        match self {
            Self::YesNo => Some(&["yes", "no"]),
            Self::YesNoMaybe => Some(&["yes", "no", "maybe"]),
            Self::YesNoUnsure => Some(&["yes", "no", "unsure"]),
            _ => None,
        }
    }

    fn index(self) -> IndexPath {
        let ix = Self::ALL.iter().position(|kind| *kind == self);
        IndexPath::default().row(ix.unwrap_or_default())
    }
}

/// The answers a prompt allows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Classifications {
    YesNo,
    YesNoMaybe,
    YesNoUnsure,
    /// Text from a list of its own.
    Custom(Vec<String>),
    AnyText,
    /// A whole number, within either bound there is.
    Range {
        from: Option<i64>,
        to: Option<i64>,
    },
}

/// The arktype keyword of a range's numbers.
const INTEGER: &str = "number.integer";

impl Classifications {
    pub fn kind(&self) -> ClassificationKind {
        match self {
            Self::YesNo => ClassificationKind::YesNo,
            Self::YesNoMaybe => ClassificationKind::YesNoMaybe,
            Self::YesNoUnsure => ClassificationKind::YesNoUnsure,
            Self::Custom(_) => ClassificationKind::CustomText,
            Self::AnyText => ClassificationKind::AnyText,
            Self::Range { .. } => ClassificationKind::Range,
        }
    }

    /// The classifications of an answer type, if the select offers them:
    /// none for one it doesn't, such as `string.integer | 'unsure'`. No
    /// type is any text, as the server's judge takes it.
    pub fn parse(answer_type: Option<&str>) -> Option<Self> {
        let answer_type = answer_type.map(str::trim).unwrap_or_default();
        if matches!(answer_type, "" | "string" | "string | string[]") {
            return Some(Self::AnyText);
        }
        if let Some(values) = literals(answer_type) {
            return Some(Self::of_values(values));
        }
        range(answer_type).map(|(from, to)| Self::Range { from, to })
    }

    /// A list of answers, as one of the yes or no kinds if it is one.
    fn of_values(values: Vec<String>) -> Self {
        let kind = [
            ClassificationKind::YesNo,
            ClassificationKind::YesNoMaybe,
            ClassificationKind::YesNoUnsure,
        ]
        .into_iter()
        .find(|kind| kind.values().is_some_and(|known| *known == values));
        match kind {
            Some(ClassificationKind::YesNo) => Self::YesNo,
            Some(ClassificationKind::YesNoMaybe) => Self::YesNoMaybe,
            Some(ClassificationKind::YesNoUnsure) => Self::YesNoUnsure,
            _ => Self::Custom(values),
        }
    }

    /// As an answer type, such as `'yes' | 'no'`; none for custom text
    /// with no answers.
    pub fn answer_type(&self) -> Option<String> {
        let list = |values: &[&str]| {
            (!values.is_empty()).then(|| {
                values
                    .iter()
                    .map(|value| quote(value))
                    .collect::<Vec<_>>()
                    .join(" | ")
            })
        };
        match self {
            Self::Custom(values) => list(&values.iter().map(String::as_str).collect::<Vec<_>>()),
            Self::AnyText => Some("string".into()),
            Self::Range { from, to } => Some(match (from, to) {
                (Some(from), Some(to)) => {
                    let (low, high) = (from.min(to), from.max(to));
                    format!("{low} <= {INTEGER} <= {high}")
                }
                (Some(from), None) => format!("{INTEGER} >= {from}"),
                (None, Some(to)) => format!("{INTEGER} <= {to}"),
                (None, None) => INTEGER.into(),
            }),
            known => list(known.kind().values().unwrap_or_default()),
        }
    }

    /// Custom text's answers as its field shows them, comma separated.
    fn custom_text(values: &[String]) -> String {
        values.join(", ")
    }

    /// Custom text's answers from its field: each between commas, trimmed,
    /// once.
    fn custom(text: &str) -> Self {
        let mut values: Vec<String> = Vec::new();
        for value in text.split(',').map(str::trim) {
            if !value.is_empty() && !values.iter().any(|known| known == value) {
                values.push(value.into());
            }
        }
        Self::Custom(values)
    }

    /// As the editor reads them back once it shows them, which joins and
    /// splits custom text's answers on commas.
    pub fn as_shown(self) -> Self {
        match self {
            Self::Custom(values) => Self::custom(&Self::custom_text(&values)),
            other => other,
        }
    }
}

/// `value` as an arktype string literal.
fn quote(value: &str) -> String {
    format!("'{}'", value.replace('\\', "\\\\").replace('\'', "\\'"))
}

/// The string literals of a type such as `'yes' | "no"`, if it is only
/// them.
fn literals(answer_type: &str) -> Option<Vec<String>> {
    let mut values = Vec::new();
    let mut chars = answer_type.chars().peekable();
    loop {
        while chars.next_if(|c| c.is_whitespace()).is_some() {}
        let quote = chars.next().filter(|c| matches!(c, '\'' | '"'))?;
        let mut value = String::new();
        loop {
            match chars.next()? {
                '\\' => value.push(chars.next()?),
                c if c == quote => break,
                c => value.push(c),
            }
        }
        values.push(value);
        while chars.next_if(|c| c.is_whitespace()).is_some() {}
        match chars.next() {
            None => return Some(values),
            Some('|') => {}
            Some(_) => return None,
        }
    }
}

/// The bounds of a range as [`Classifications::answer_type`] writes it,
/// such as `1 <= number.integer <= 10` or `number.integer >= 0`.
fn range(answer_type: &str) -> Option<(Option<i64>, Option<i64>)> {
    let bound = |value: &str| value.parse::<i64>().ok();
    let parts: Vec<&str> = answer_type.split("<=").map(str::trim).collect();
    match parts.as_slice() {
        [INTEGER] => Some((None, None)),
        [from, INTEGER, to] => Some((Some(bound(from)?), Some(bound(to)?))),
        [INTEGER, to] => Some((None, Some(bound(to)?))),
        _ => match answer_type.split(">=").map(str::trim).collect::<Vec<_>>()[..] {
            [INTEGER, from] => Some((Some(bound(from)?), None)),
            _ => None,
        },
    }
}

type KindSelect = SelectState<SearchableVec<SharedString>>;

/// The select of a prompt's valid classifications, with a field for custom
/// text's answers under it while that is picked, and a range's bounds while
/// that is. It notifies on every change.
pub struct ClassificationsEditor {
    kind: Entity<KindSelect>,
    /// The kind picked last, whose answers custom text starts from.
    picked: Option<ClassificationKind>,
    custom: Entity<InputState>,
    from: Entity<InputState>,
    to: Entity<InputState>,
    /// What the select shows while nothing is picked: the answer type it
    /// doesn't offer.
    placeholder: SharedString,
    _subscriptions: Vec<Subscription>,
}

impl ClassificationsEditor {
    /// Shows the classifications of `answer_type`, or, if the select
    /// doesn't offer them, nothing picked over the type itself.
    pub fn new(answer_type: Option<&str>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let labels = ClassificationKind::ALL.map(|kind| SharedString::from(kind.label()));
        let kind =
            cx.new(|cx| SelectState::new(SearchableVec::new(labels.to_vec()), None, window, cx));
        let custom = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Classifications, separated by commas")
        });
        let whole = |value: &str, _: &mut App| {
            value.is_empty() || value == "-" || value.parse::<i64>().is_ok()
        };
        let bound = |placeholder: &'static str, window: &mut Window, cx: &mut App| {
            cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder(placeholder)
                    .validate(whole)
            })
        };
        let from = bound("From", window, cx);
        let to = bound("To", window, cx);
        let subscriptions = vec![
            cx.subscribe_in(
                &kind,
                window,
                |this, _, event: &SelectEvent<SearchableVec<SharedString>>, window, cx| {
                    let SelectEvent::Confirm(Some(label)) = event else {
                        return;
                    };
                    if let Some(kind) = ClassificationKind::ALL
                        .into_iter()
                        .find(|kind| kind.label() == label.as_ref())
                    {
                        this.picked_kind(kind, window, cx);
                    }
                },
            ),
            cx.subscribe(&custom, |_, _, _: &InputEvent, cx| cx.notify()),
            cx.subscribe(&from, |_, _, _: &InputEvent, cx| cx.notify()),
            cx.subscribe(&to, |_, _, _: &InputEvent, cx| cx.notify()),
        ];
        let mut editor = Self {
            kind,
            picked: None,
            custom,
            from,
            to,
            placeholder: SharedString::default(),
            _subscriptions: subscriptions,
        };
        editor.set_answer_type(answer_type, window, cx);
        editor
    }

    /// The select of the kind.
    pub fn kind_select(&self) -> &Entity<KindSelect> {
        &self.kind
    }

    /// Custom text's answers, comma separated.
    pub fn custom(&self) -> &Entity<InputState> {
        &self.custom
    }

    /// A range's lower bound.
    pub fn from(&self) -> &Entity<InputState> {
        &self.from
    }

    /// A range's upper bound.
    pub fn to(&self) -> &Entity<InputState> {
        &self.to
    }

    /// Shows the classifications of `answer_type`, as [`Self::new`] does.
    pub fn set_answer_type(
        &mut self,
        answer_type: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let classifications = Classifications::parse(answer_type);
        self.placeholder = match classifications {
            Some(_) => "Pick the valid classifications".into(),
            None => answer_type.unwrap_or_default().to_string().into(),
        };
        let (custom, from, to) = match &classifications {
            Some(Classifications::Custom(values)) => {
                (Classifications::custom_text(values), None, None)
            }
            Some(Classifications::Range { from, to }) => (String::new(), *from, *to),
            _ => Default::default(),
        };
        let number = |bound: Option<i64>| bound.map(|n| n.to_string()).unwrap_or_default();
        self.custom
            .update(cx, |input, cx| input.set_value(custom, window, cx));
        self.from
            .update(cx, |input, cx| input.set_value(number(from), window, cx));
        self.to
            .update(cx, |input, cx| input.set_value(number(to), window, cx));
        self.picked = classifications.as_ref().map(Classifications::kind);
        let index = self.picked.map(ClassificationKind::index);
        self.kind.update(cx, |select, cx| {
            select.set_selected_index(index, window, cx)
        });
        cx.notify();
    }

    /// Picking custom text starts it from the yes or no answers picked
    /// before, and a range from 1 to 10, unless they have some already.
    fn picked_kind(
        &mut self,
        kind: ClassificationKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let empty = |input: &Entity<InputState>, cx: &App| input.read(cx).value().trim().is_empty();
        match kind {
            ClassificationKind::CustomText if empty(&self.custom, cx) => {
                if let Some(values) = self.picked.and_then(ClassificationKind::values) {
                    let text = values.join(", ");
                    self.custom
                        .update(cx, |input, cx| input.set_value(text, window, cx));
                }
            }
            ClassificationKind::Range if empty(&self.from, cx) && empty(&self.to, cx) => {
                self.from
                    .update(cx, |input, cx| input.set_value("1", window, cx));
                self.to
                    .update(cx, |input, cx| input.set_value("10", window, cx));
            }
            _ => {}
        }
        self.picked = Some(kind);
        cx.notify();
    }

    /// The classifications picked, as the fields hold them; none while
    /// nothing is.
    pub fn classifications(&self, cx: &App) -> Option<Classifications> {
        let bound = |input: &Entity<InputState>| input.read(cx).value().trim().parse::<i64>().ok();
        Some(match self.picked? {
            ClassificationKind::YesNo => Classifications::YesNo,
            ClassificationKind::YesNoMaybe => Classifications::YesNoMaybe,
            ClassificationKind::YesNoUnsure => Classifications::YesNoUnsure,
            ClassificationKind::CustomText => {
                Classifications::custom(&self.custom.read(cx).value())
            }
            ClassificationKind::AnyText => Classifications::AnyText,
            ClassificationKind::Range => Classifications::Range {
                from: bound(&self.from),
                to: bound(&self.to),
            },
        })
    }

    /// The answer type to save in place of `saved`: `saved` itself unless
    /// the classifications differ from those it shows, so a type written
    /// otherwise, or one the select doesn't offer, stays as it is.
    pub fn answer_type(&self, saved: Option<&str>, cx: &App) -> Option<String> {
        let shown = Classifications::parse(saved).map(Classifications::as_shown);
        match self.classifications(cx) {
            Some(picked)
                if shown
                    .as_ref()
                    .is_none_or(|shown| shown.answer_type() != picked.answer_type()) =>
            {
                picked.answer_type()
            }
            _ => saved.map(str::to_string),
        }
    }

    /// Whether the classifications differ from those of `saved`.
    pub fn is_edited(&self, saved: Option<&str>, cx: &App) -> bool {
        self.answer_type(saved, cx).as_deref() != saved
    }
}

impl Render for ClassificationsEditor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme::colors(cx);
        let label = |text: &'static str| {
            div()
                .text_size(theme::TEXT_UI_SM_SIZE)
                .text_color(colors.text_muted)
                .child(text)
        };
        let bound = |name: &'static str, text: &'static str, input: &Entity<InputState>| {
            div()
                .debug_selector(move || format!("valid-classifications-{name}"))
                .w(rems(8.))
                .child(Input::new(input).aria_label(text))
        };
        div()
            .debug_selector(|| "valid-classifications".into())
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .debug_selector(|| "valid-classifications-select".into())
                    .child(
                        Select::new(&self.kind)
                            .accessibility_label(VALID_CLASSIFICATIONS_LABEL)
                            .placeholder(self.placeholder.clone()),
                    ),
            )
            .when(
                self.picked == Some(ClassificationKind::CustomText),
                |editor| {
                    editor.child(
                        div()
                            .debug_selector(|| "valid-classifications-custom".into())
                            .child(Input::new(&self.custom).aria_label("Custom classifications")),
                    )
                },
            )
            .when(self.picked == Some(ClassificationKind::Range), |editor| {
                editor.child(
                    div()
                        .debug_selector(|| "valid-classifications-range".into())
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(label("From"))
                        .child(bound("from", "From", &self.from))
                        .child(label("to"))
                        .child(bound("to", "To", &self.to)),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::Classifications;

    fn parse(answer_type: &str) -> Option<Classifications> {
        Classifications::parse(Some(answer_type))
    }

    #[test]
    fn answer_types_parse_to_the_selects_kinds() {
        assert_eq!(parse("'yes' | 'no'"), Some(Classifications::YesNo));
        assert_eq!(
            parse("'yes' | 'no' | 'maybe'"),
            Some(Classifications::YesNoMaybe)
        );
        assert_eq!(
            parse("\"yes\"|\"no\"|\"unsure\""),
            Some(Classifications::YesNoUnsure)
        );
        assert_eq!(
            parse("'include' | 'it\\'s unclear'"),
            Some(Classifications::Custom(vec![
                "include".into(),
                "it's unclear".into()
            ]))
        );
        assert_eq!(Classifications::parse(None), Some(Classifications::AnyText));
        assert_eq!(parse("string"), Some(Classifications::AnyText));
        assert_eq!(
            parse("1 <= number.integer <= 10"),
            Some(Classifications::Range {
                from: Some(1),
                to: Some(10)
            })
        );
        assert_eq!(
            parse("number.integer >= -3"),
            Some(Classifications::Range {
                from: Some(-3),
                to: None
            })
        );
        assert_eq!(parse("string.integer | 'unsure'"), None);
        assert_eq!(parse("'yes' | string"), None);
    }

    #[test]
    fn classifications_write_answer_types_that_parse_back() {
        let all = [
            Classifications::YesNo,
            Classifications::YesNoMaybe,
            Classifications::YesNoUnsure,
            Classifications::Custom(vec!["a 'b'".into(), "c\\d".into()]),
            Classifications::AnyText,
            Classifications::Range {
                from: Some(0),
                to: Some(5),
            },
            Classifications::Range {
                from: None,
                to: Some(5),
            },
            Classifications::Range {
                from: None,
                to: None,
            },
        ];
        for classifications in all {
            let answer_type = classifications.answer_type();
            assert_eq!(
                Classifications::parse(answer_type.as_deref()),
                Some(classifications)
            );
        }
        assert_eq!(
            Classifications::YesNoUnsure.answer_type().as_deref(),
            Some("'yes' | 'no' | 'unsure'")
        );
        assert_eq!(Classifications::Custom(Vec::new()).answer_type(), None);
    }

    #[test]
    fn custom_text_is_split_on_commas() {
        assert_eq!(
            Classifications::custom(" include, exclude,, include ,unclear "),
            Classifications::Custom(vec!["include".into(), "exclude".into(), "unclear".into()])
        );
        assert_eq!(
            Classifications::custom("yes, no"),
            Classifications::Custom(vec!["yes".into(), "no".into()])
        );
    }
}
