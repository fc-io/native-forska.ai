//! The date range form, which opens above the Data Source page's list as a
//! Europe PMC source is picked from the "Add Data Source" menu, or an added
//! source's "Edit Dates" is clicked. It asks, as the web app's "Add Data
//! Source" page does, for the "Date Range": "Date From", and "Date To" or,
//! checked as it opens for a new source, "Up to today (ongoing)". "Add
//! Data Source" switches the source on with the range, "Save" sets an
//! added source's, and "Cancel" leaves everything as it was. This is the
//! project's only date range: the web app's project creation asks for
//! another, which the app doesn't.

use gpui_kit::component::Disableable as _;
use gpui_kit::component::calendar;
use gpui_kit::component::date_picker::{DatePicker, DatePickerState};

use super::*;

/// How the form and the boxes write a date, as the web app does.
pub const DATE_FORMAT: &str = "%Y-%m-%d";
/// The checkbox that leaves the range open, up to today.
pub const ONGOING_LABEL: &str = "Up to today (ongoing)";
/// What the form says when "Date From" is empty.
pub const NO_START_ERROR: &str = "Pick the first date to import from";
/// What the form says when "Date To" is empty and the range isn't ongoing.
pub const NO_END_ERROR: &str = "Pick the last date to import, or import up to today";
/// What the form says when the range ends before it starts, as the web
/// app does.
pub const END_BEFORE_START_ERROR: &str = "Start date must be on or before the end date";
/// What the form says under "Date Range".
const RANGE_DESCRIPTION: &str =
    "The records this source imports for the project. It is the project's only date range.";
/// Each date picker's width.
const PICKER_WIDTH: Rems = rems(12.);

/// The form that sets the date range of the source `route` on the row
/// `row`, open on the row's Data Source page.
pub struct DateRangeForm {
    pub row: usize,
    pub route: SharedString,
    /// Whether the source was on as the form opened: it saves the range
    /// rather than adding the source.
    pub editing: bool,
    pub from: Entity<DatePickerState>,
    pub to: Entity<DatePickerState>,
    /// Whether the range runs up to today, leaving "Date To" out.
    pub ongoing: bool,
    /// Why the last confirm didn't take, if it didn't.
    pub error: Option<&'static str>,
}

impl DateRangeForm {
    /// Picks `from` and `to` in the date pickers, as the calendars do.
    pub fn pick(
        &self,
        from: Option<NaiveDate>,
        to: Option<NaiveDate>,
        window: &mut Window,
        cx: &mut App,
    ) {
        for (picker, date) in [(&self.from, from), (&self.to, to)] {
            picker.update(cx, |picker, cx| {
                picker.set_date(calendar::Date::Single(date), window, cx)
            });
        }
    }

    /// The date picked in `picker`, if any.
    fn picked(picker: &Entity<DatePickerState>, cx: &App) -> Option<NaiveDate> {
        match picker.read(cx).date() {
            calendar::Date::Single(date) => date,
            calendar::Date::Range(from, _) => from,
        }
    }

    /// The range picked, or why there is none.
    pub fn range(&self, cx: &App) -> Result<DateRange, &'static str> {
        let from = Self::picked(&self.from, cx).ok_or(NO_START_ERROR)?;
        let to = match self.ongoing {
            true => None,
            false => Some(Self::picked(&self.to, cx).ok_or(NO_END_ERROR)?),
        };
        if to.is_some_and(|to| to < from) {
            return Err(END_BEFORE_START_ERROR);
        }
        Ok(DateRange { from, to })
    }
}

/// A date picker writing dates as [`DATE_FORMAT`] does, `date` picked.
fn date_picker(
    date: Option<NaiveDate>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<DatePickerState> {
    cx.new(|cx| {
        let mut picker = DatePickerState::new(window, cx).date_format(DATE_FORMAT);
        picker.set_date(calendar::Date::Single(date), window, cx);
        picker
    })
}

impl DataSources {
    /// The date range form, while it is open.
    pub fn form(&self) -> Option<&DateRangeForm> {
        self.form.as_ref()
    }

    /// Opens the form for the source `route` on the row `row`, with the
    /// range it has there.
    pub fn open_form(
        &mut self,
        row: usize,
        route: &SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let editing = self.is_enabled(row, route);
        let range = self
            .date_range(row, route)
            .unwrap_or_else(DateRange::databases);
        self.form = Some(DateRangeForm {
            row,
            route: route.clone(),
            editing,
            from: date_picker(Some(range.from), window, cx),
            to: date_picker(range.to, window, cx),
            ongoing: range.to.is_none(),
            error: None,
        });
        cx.notify();
    }

    /// Checks or unchecks the form's "Up to today (ongoing)".
    pub fn set_ongoing(&mut self, ongoing: bool, cx: &mut Context<Self>) {
        if let Some(form) = &mut self.form {
            form.ongoing = ongoing;
            form.error = None;
            cx.notify();
        }
    }

    /// Closes the form, changing nothing.
    pub fn close_form(&mut self, cx: &mut Context<Self>) {
        if self.form.take().is_some() {
            cx.notify();
        }
    }

    /// Gives the form's source the range picked and switches it on, and
    /// closes the form; or, if the range isn't whole, says why on the form.
    pub fn confirm_form(&mut self, cx: &mut Context<Self>) {
        let Some(form) = &mut self.form else {
            return;
        };
        match form.range(cx) {
            Ok(range) => {
                let (row, route) = (form.row, form.route.clone());
                self.form = None;
                self.set_date_range(row, &route, range, cx);
                self.enabled.entry(row).or_default().insert(route);
            }
            Err(error) => form.error = Some(error),
        }
        cx.notify();
    }
}

/// The form, for the source called `name`, as a bordered box above the
/// page's list. Its buttons give the focus back to the page, `focus`, as
/// they close it.
pub(super) fn render_form(
    sources: &Entity<DataSources>,
    form: &DateRangeForm,
    name: SharedString,
    focus: &FocusHandle,
    colors: theme::ThemeColors,
) -> impl IntoElement + use<> {
    let (weak, focus) = (sources.downgrade(), focus.clone());
    let update = move |change: fn(&mut DataSources, &mut Context<DataSources>)| {
        let (weak, focus) = (weak.clone(), focus.clone());
        move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
            weak.update(cx, change).ok();
            if weak
                .upgrade()
                .is_some_and(|sources| sources.read(cx).form().is_none())
            {
                focus.focus(window, cx);
            }
        }
    };
    let ongoing = form.ongoing;
    let (title, confirm) = match form.editing {
        true => (format!("Date range of {name}"), "Save"),
        false => (format!("Add {name}"), "Add Data Source"),
    };
    let field = |label: &'static str, selector: &'static str, picker, disabled| {
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .text_size(theme::TEXT_UI_SM_SIZE)
                    .text_color(colors.text_muted)
                    .child(label),
            )
            .child(
                div().debug_selector(move || selector.into()).child(
                    DatePicker::new(picker)
                        .placeholder("YYYY-MM-DD")
                        .w(PICKER_WIDTH)
                        .disabled(disabled),
                ),
            )
    };
    let toggle = {
        let weak = sources.downgrade();
        move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            weak.update(cx, |sources, cx| sources.set_ongoing(!ongoing, cx))
                .ok();
        }
    };
    div()
        .id("data-source-form")
        .debug_selector(|| "data-source-form".into())
        .role(Role::Group)
        .aria_label(SharedString::from(title.clone()))
        .flex()
        .flex_col()
        .gap_3()
        .p_3()
        .rounded(rems(0.375))
        .border_1()
        .border_color(colors.border)
        .bg(colors.elevated_surface_background)
        .child(
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .px_1()
                .child(
                    div()
                        .debug_selector(|| "data-source-form-title".into())
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(colors.text)
                        .child(title),
                )
                .child(
                    div()
                        .text_size(theme::TEXT_UI_SM_SIZE)
                        .text_color(colors.text_muted)
                        .font_family(theme::BUFFER_FONT_FAMILY)
                        .child(form.route.clone()),
                ),
        )
        .child(list_page::section_heading(
            "Date Range",
            Some(RANGE_DESCRIPTION),
            colors,
        ))
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap_4()
                .px_1()
                .child(field(
                    "Date From",
                    "data-source-form-from",
                    &form.from,
                    false,
                ))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(field("Date To", "data-source-form-to", &form.to, ongoing))
                        .child(
                            list_page::checkbox(
                                "data-source-form-ongoing",
                                ONGOING_LABEL.into(),
                                if ongoing {
                                    Toggled::True
                                } else {
                                    Toggled::False
                                },
                                true,
                                colors,
                            )
                            .debug_selector(|| "data-source-form-ongoing".into())
                            .text_size(theme::TEXT_UI_SM_SIZE)
                            .on_click(toggle),
                        ),
                ),
        )
        .when_some(form.error, |this, error| {
            this.child(
                div()
                    .id("data-source-form-error")
                    .debug_selector(|| "data-source-form-error".into())
                    .role(Role::Alert)
                    .aria_label(error)
                    .px_1()
                    .text_size(theme::TEXT_UI_SM_SIZE)
                    .text_color(colors.error)
                    .child(error),
            )
        })
        .child(
            div()
                .flex()
                .justify_end()
                .gap_2()
                .child(
                    list_page::text_button("data-source-form-cancel", "Cancel", colors)
                        .debug_selector(|| "data-source-form-cancel".into())
                        .on_click(update(DataSources::close_form)),
                )
                .child(
                    list_page::text_button("data-source-form-confirm", confirm, colors)
                        .debug_selector(|| "data-source-form-confirm".into())
                        .border_color(colors.switch_on_background)
                        .bg(colors.switch_on_background)
                        .text_color(colors.editor_background)
                        .on_click(update(DataSources::confirm_form)),
                ),
        )
}
