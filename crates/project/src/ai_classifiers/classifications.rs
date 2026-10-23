//! A prompt's allowed answers, those an AI Classifier may give it, as the
//! "Allowed Answers" select on its page picks them: yes or no, with maybe or
//! unsure or neither, text of a list of its own, one to a row, any text, or a
//! whole number in a range. They are kept as the server keeps a
//! prompt's `type`, the arktype definition its judge checks the answers
//! against, such as `'yes' | 'no' | 'maybe'` or `1 <= number.integer <= 10`.

use gpui_kit::component::IndexPath;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::select::{SearchableVec, Select, SelectEvent, SelectState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use ui::{icons, list_page, theme};

use crate::ai_classifiers::icon_button;

/// The select's heading, and what screen readers call it.
pub const ALLOWED_ANSWERS_LABEL: &str = "Allowed Answers";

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
/// The most whole numbers a range offers to pick from one by one.
pub const MAX_PICKED_NUMBERS: i64 = 20;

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

    /// Custom text's answers from its rows: each trimmed, once, and none
    /// for an empty row.
    fn custom<'a>(rows: impl IntoIterator<Item = &'a str>) -> Self {
        let mut values: Vec<String> = Vec::new();
        for value in rows.into_iter().map(str::trim) {
            if !value.is_empty() && !values.iter().any(|known| known == value) {
                values.push(value.into());
            }
        }
        Self::Custom(values)
    }

    /// The answers to pick from, one by one, as the AI filter's settings
    /// offer them: the yes or no kinds' and custom text's, and a range's
    /// whole numbers while there are at most [`MAX_PICKED_NUMBERS`]. None
    /// for any text, a wider range or custom text with no answers.
    pub fn answers(&self) -> Option<Vec<SharedString>> {
        let answers: Vec<SharedString> = match self {
            Self::Custom(values) => {
                let mut answers: Vec<SharedString> = Vec::new();
                for value in values {
                    if !answers.iter().any(|answer| answer == value) {
                        answers.push(value.clone().into());
                    }
                }
                answers
            }
            Self::AnyText => return None,
            Self::Range {
                from: Some(from),
                to: Some(to),
            } => {
                let (low, high) = (*from.min(to), *from.max(to));
                if high.saturating_sub(low) >= MAX_PICKED_NUMBERS {
                    return None;
                }
                (low..=high).map(|n| n.to_string().into()).collect()
            }
            Self::Range { .. } => return None,
            known => known
                .kind()
                .values()
                .unwrap_or_default()
                .iter()
                .map(|value| SharedString::from(*value))
                .collect(),
        };
        (!answers.is_empty()).then_some(answers)
    }

    /// As the editor reads them back once it shows them, with custom
    /// text's answers trimmed and once each.
    pub fn as_shown(self) -> Self {
        match self {
            Self::Custom(values) => Self::custom(values.iter().map(String::as_str)),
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

/// What the button under custom text's rows says and screen readers read.
pub const ADD_CLASSIFICATION_LABEL: &str = "Add Classification";

/// One of custom text's rows: a classification to edit.
struct CustomRow {
    input: Entity<InputState>,
    _subscription: Subscription,
}

/// The select of a prompt's allowed answers, with custom text's
/// answers under it while that is picked, one to a row, each with a button
/// that removes it and "Add Classification" under them, and a range's bounds
/// while that is. It notifies on every change.
pub struct ClassificationsEditor {
    kind: Entity<KindSelect>,
    /// The kind picked last, whose answers custom text starts from.
    picked: Option<ClassificationKind>,
    /// Always at least one.
    custom: Vec<CustomRow>,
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
            cx.subscribe(&from, |_, _, _: &InputEvent, cx| cx.notify()),
            cx.subscribe(&to, |_, _, _: &InputEvent, cx| cx.notify()),
        ];
        let mut editor = Self {
            kind,
            picked: None,
            custom: Vec::new(),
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

    /// Custom text's rows, a classification each.
    pub fn custom_rows(&self) -> Vec<Entity<InputState>> {
        self.custom.iter().map(|row| row.input.clone()).collect()
    }

    /// A row for custom text, holding `value`. Enter in it adds another
    /// under it.
    fn custom_row(&self, value: &str, window: &mut Window, cx: &mut Context<Self>) -> CustomRow {
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Classification")
                .default_value(value.to_string())
        });
        let subscription = cx.subscribe_in(
            &input,
            window,
            |this, input, event: &InputEvent, window, cx| {
                if let InputEvent::PressEnter { .. } = event {
                    let ix = this.custom.iter().position(|row| row.input == *input);
                    this.add_custom_row(ix.map(|ix| ix + 1), window, cx);
                }
                cx.notify();
            },
        );
        CustomRow {
            input,
            _subscription: subscription,
        }
    }

    /// Custom text's rows holding `values`, or one empty row if there are
    /// none.
    fn set_custom_rows(&mut self, values: &[&str], window: &mut Window, cx: &mut Context<Self>) {
        let values = if values.is_empty() { &[""][..] } else { values };
        self.custom = values
            .iter()
            .map(|value| self.custom_row(value, window, cx))
            .collect();
    }

    /// Adds an empty row for custom text at `at`, else last, and focuses
    /// it.
    pub fn add_custom_row(
        &mut self,
        at: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let row = self.custom_row("", window, cx);
        row.input.update(cx, |input, cx| input.focus(window, cx));
        let at = at.unwrap_or(self.custom.len()).min(self.custom.len());
        self.custom.insert(at, row);
        cx.notify();
    }

    /// Removes custom text's row `ix`, unless it is the last one, and
    /// focuses the row that takes its place, else the one above, so the
    /// page keeps the focus its button had.
    pub fn remove_custom_row(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.custom.len() > 1 && ix < self.custom.len() {
            self.custom.remove(ix);
            let next = &self.custom[ix.min(self.custom.len() - 1)].input;
            next.update(cx, |input, cx| input.focus(window, cx));
            cx.notify();
        }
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
            Some(_) => "Pick the allowed answers".into(),
            None => answer_type.unwrap_or_default().to_string().into(),
        };
        let (custom, from, to) = match &classifications {
            Some(Classifications::Custom(values)) => (values.as_slice(), None, None),
            Some(Classifications::Range { from, to }) => (&[][..], *from, *to),
            _ => (&[][..], None, None),
        };
        let custom: Vec<&str> = custom.iter().map(String::as_str).collect();
        self.set_custom_rows(&custom, window, cx);
        let number = |bound: Option<i64>| bound.map(|n| n.to_string()).unwrap_or_default();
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
            ClassificationKind::CustomText
                if self.custom.iter().all(|row| empty(&row.input, cx)) =>
            {
                if let Some(values) = self.picked.and_then(ClassificationKind::values) {
                    self.set_custom_rows(values, window, cx);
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
                let values: Vec<SharedString> = self
                    .custom
                    .iter()
                    .map(|row| row.input.read(cx).value())
                    .collect();
                Classifications::custom(values.iter().map(SharedString::as_ref))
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

impl ClassificationsEditor {
    /// Custom text's rows, each an input with a button on its right that
    /// removes it while there are others, then "Add Classification".
    fn render_custom(&self, colors: theme::ThemeColors, cx: &Context<Self>) -> impl IntoElement {
        let removable = self.custom.len() > 1;
        let rows = self.custom.iter().enumerate().map(|(ix, row)| {
            let weak = cx.entity().downgrade();
            let n = ix + 1;
            div()
                .debug_selector(move || format!("allowed-answers-custom-{ix}"))
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(Input::new(&row.input).aria_label(format!("Classification {n}"))),
                )
                .when(removable, |line| {
                    line.child(
                        icon_button(
                            ElementId::NamedInteger("remove-classification".into(), ix as u64),
                            icons::CLOSE,
                            format!("Remove classification {n}").into(),
                            colors,
                        )
                        .debug_selector(move || format!("allowed-answers-custom-{ix}-remove"))
                        .on_click(move |_, window, cx| {
                            weak.update(cx, |editor, cx| editor.remove_custom_row(ix, window, cx))
                                .ok();
                        }),
                    )
                })
        });
        let weak = cx.entity().downgrade();
        div()
            .debug_selector(|| "allowed-answers-custom".into())
            .flex()
            .flex_col()
            .items_start()
            .gap_2()
            .children(rows.map(|row| row.w_full()))
            .child(
                list_page::header_button(
                    "add-classification-button",
                    ADD_CLASSIFICATION_LABEL,
                    colors,
                )
                .on_click(move |_, window, cx| {
                    weak.update(cx, |editor, cx| editor.add_custom_row(None, window, cx))
                        .ok();
                }),
            )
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
                .debug_selector(move || format!("allowed-answers-{name}"))
                .w(rems(8.))
                .child(Input::new(input).aria_label(text))
        };
        div()
            .debug_selector(|| "allowed-answers".into())
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .debug_selector(|| "allowed-answers-select".into())
                    .child(
                        Select::new(&self.kind)
                            .accessibility_label(ALLOWED_ANSWERS_LABEL)
                            .placeholder(self.placeholder.clone()),
                    ),
            )
            .when(
                self.picked == Some(ClassificationKind::CustomText),
                |editor| editor.child(self.render_custom(colors, cx)),
            )
            .when(self.picked == Some(ClassificationKind::Range), |editor| {
                editor.child(
                    div()
                        .debug_selector(|| "allowed-answers-range".into())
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
    fn custom_text_takes_each_rows_text_once() {
        assert_eq!(
            Classifications::custom([" include", "exclude", "", "include ", "unclear, maybe"]),
            Classifications::Custom(vec![
                "include".into(),
                "exclude".into(),
                "unclear, maybe".into()
            ])
        );
        assert_eq!(
            Classifications::custom(["yes", "no"]),
            Classifications::Custom(vec!["yes".into(), "no".into()])
        );
    }

    #[test]
    fn the_answers_to_pick_are_the_lists_and_narrow_ranges() {
        let answers = |answer_type: &str| {
            parse(answer_type)
                .and_then(|classifications| classifications.answers())
                .map(|answers| answers.iter().map(ToString::to_string).collect::<Vec<_>>())
        };
        assert_eq!(
            answers("'yes' | 'no' | 'maybe'").unwrap(),
            ["yes", "no", "maybe"]
        );
        assert_eq!(
            answers("'include' | 'exclude' | 'include'").unwrap(),
            ["include", "exclude"]
        );
        assert_eq!(
            answers("3 <= number.integer <= 1").unwrap(),
            ["1", "2", "3"]
        );
        assert_eq!(answers("0 <= number.integer <= 19").unwrap().len(), 20);
        assert_eq!(answers("0 <= number.integer <= 20"), None);
        assert_eq!(answers("number.integer >= 1"), None);
        assert_eq!(answers("string"), None);
    }
}
