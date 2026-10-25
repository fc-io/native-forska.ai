//! The Filter analysis page's list: its filters, the table of articles and "Load More".

use super::*;
use ui::list_page::checkbox;
use ui::select;

/// The table's heading, and what screen readers call the table.
pub const TABLE_LABEL: &str = "Articles with Judgments";
pub const SEARCH_LABEL: &str = "Search title";
/// What screen readers call the answer filters' selects, together.
pub const ANSWERS_LABEL: &str = "Prompt answer filters";
/// What an answer filter's select reads with no answer picked.
pub const ANSWERS_PLACEHOLDER: &str = "All";
/// The button that makes the answers picked those the analysis keeps, and
/// what it reads once they are.
pub const SAVE_ANSWERS_LABEL: &str = "Save Configuration";
pub const ANSWERS_SAVED_LABEL: &str = "Configuration Saved";
/// What screen readers and the tooltip call the calendar button, which
/// picks the first and last upload days.
pub const DATES_LABEL: &str = "Upload dates";
pub const CLEAR_DATES_LABEL: &str = "Clear Dates";
pub const SELECT_ALL_LABEL: &str = "Select all rows";
pub const LOAD_MORE_LABEL: &str = "Load More";
pub const ALL_LOADED_LABEL: &str = "All Loaded";

/// The table's columns after the checkboxes', by their headers. The title
/// takes what room is left, at least [`TITLE_MIN_WIDTH`]; the others have
/// these widths.
const COLUMNS: [(&str, Option<Rems>); 3] = [
    ("Title", None),
    ("Journal", Some(rems(14.))),
    ("Article Uploaded", Some(rems(7.5))),
];
const CHECKBOX_COLUMN_WIDTH: Rems = rems(2.25);
const TITLE_MIN_WIDTH: Rems = rems(14.);
/// How many lines of a title a row shows.
const TITLE_LINES: usize = 3;
/// The filters' inputs and buttons, as tall as gpui-component's medium ones.
const CONTROL_HEIGHT: Rems = rems(2.);

// MARK: Data

/// The filters and the table, a page of the articles the query keeps at a
/// time: what the AI filter analysis page shows under its header.
pub struct ReviewsView {
    reviews: &'static Reviews,
    query: ReviewQuery,
    /// The indices of the articles the query keeps, in their order.
    results: Vec<usize>,
    /// The pages that show: one, and another for each "Load More".
    pages: usize,
    /// The ids of the checked articles.
    selected: HashSet<SharedString>,
    /// Whether every article the query keeps is selected, shown or not.
    all_matching: bool,
    search: Entity<InputState>,
    /// The calendar under the calendar button, which picks a range of days.
    calendar: Entity<CalendarState>,
    calendar_open: bool,
    /// The AI Classifiers whose answers the selects filter the articles by,
    /// in their order, as the page that holds the view sets them.
    filters: Vec<AnswerFilter>,
    /// Their selects, by their keys.
    answer_selects: HashMap<SharedString, AnswerSelect>,
    /// The answers the analysis keeps of each, shaped as the query's, as
    /// the page sets them: once the query's are the same, they are saved.
    saved_answers: BTreeMap<SharedString, Vec<SharedString>>,
    _subscriptions: Vec<Subscription>,
}

/// What the view asks of the page that holds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReviewsEvent {
    /// "Save Configuration" was clicked: the answers picked are to be those
    /// the analysis keeps.
    SaveAnswers,
}

impl EventEmitter<ReviewsEvent> for ReviewsView {}

/// An answer filter's select, which picks of the answers its prompt allows
/// those to keep.
struct AnswerSelect {
    /// Its filter's place among them, which its debug selectors hold.
    ix: usize,
    /// Its options: the answers its prompt allows.
    answers: Vec<SharedString>,
    state: Entity<MultiSelectState>,
    _subscription: Subscription,
}

impl ReviewsView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::with_query(ReviewQuery::default(), window, cx)
    }

    /// The view with `query`'s filters, as a split's clone starts.
    pub fn with_query(query: ReviewQuery, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let reviews = Reviews::sample();
        let value = SharedString::from(query.search.clone());
        let search = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Type a title and press Search")
                .default_value(value)
        });
        let range = Date::Range(query.from, query.to);
        let calendar = cx.new(|cx| {
            let mut calendar = CalendarState::new(window, cx);
            calendar.set_date(range, window, cx);
            calendar
        });
        let subscriptions = vec![
            // Enter searches, as the Search button does.
            cx.subscribe(&search, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.submit_search(cx);
                }
            }),
            // The calendar says once a range's last day is picked: it
            // applies, and the calendar closes.
            cx.subscribe(&calendar, |this, _, event: &CalendarEvent, cx| {
                let CalendarEvent::Selected(Date::Range(from, to)) = *event else {
                    return;
                };
                this.calendar_open = false;
                this.update_query(|query| (query.from, query.to) = (from, to), cx);
                cx.notify();
            }),
        ];
        Self {
            results: query.apply(&reviews.articles, &[]),
            reviews,
            query,
            pages: 1,
            selected: HashSet::new(),
            all_matching: false,
            search,
            calendar,
            calendar_open: false,
            filters: Vec::new(),
            answer_selects: HashMap::new(),
            saved_answers: BTreeMap::new(),
            _subscriptions: subscriptions,
        }
    }

    /// Sets the AI Classifiers whose answers the selects filter the
    /// articles by, a select for each, which picks the answers of the
    /// query's that its prompt still allows. A filter whose answers change
    /// gets a select anew, and one that is gone takes its answers along.
    pub fn set_answer_filters(
        &mut self,
        filters: Vec<AnswerFilter>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if filters == self.filters {
            return;
        }
        self.answer_selects.retain(|key, select| {
            filters
                .get(select.ix)
                .is_some_and(|filter| &filter.key == key && filter.answers == select.answers)
        });
        let mut query = self.query.clone();
        query.retain_answers(&filters);
        for (ix, filter) in filters.iter().enumerate() {
            if self.answer_selects.contains_key(&filter.key) {
                continue;
            }
            let picked = query.answers.get(&filter.key).cloned().unwrap_or_default();
            let selector = format!("reviews-answers-{ix}");
            let state = multi_select::state(&filter.answers, &picked, &selector, window, cx);
            let key = filter.key.clone();
            let subscription =
                cx.subscribe(&state, move |this, _, event: &MultiSelectEvent, cx| {
                    let MultiSelectEvent::Change(picked) = event else {
                        return;
                    };
                    let Some(filter) = this
                        .filters
                        .iter()
                        .find(|filter| filter.key == key)
                        .cloned()
                    else {
                        return;
                    };
                    this.update_query(|query| query.pick_answers(&filter, picked), cx);
                });
            let select = AnswerSelect {
                ix,
                answers: filter.answers.clone(),
                state,
                _subscription: subscription,
            };
            self.answer_selects.insert(filter.key.clone(), select);
        }
        self.filters = filters;
        self.results = query.apply(&self.reviews.articles, &self.filters);
        if query != self.query {
            self.query = query;
            self.pages = 1;
            self.selected.clear();
            self.all_matching = false;
        }
        cx.notify();
    }

    /// The AI Classifiers whose answers the selects filter the articles by.
    pub fn answer_filters(&self) -> &[AnswerFilter] {
        &self.filters
    }

    /// The select of the answer filter `key`.
    pub fn answer_select(&self, key: &str) -> Option<&Entity<MultiSelectState>> {
        self.answer_selects.get(key).map(|select| &select.state)
    }

    /// Sets the answers the analysis keeps of each answer filter, shaped as
    /// the query's.
    pub fn set_saved_answers(
        &mut self,
        saved: BTreeMap<SharedString, Vec<SharedString>>,
        cx: &mut Context<Self>,
    ) {
        if saved != self.saved_answers {
            self.saved_answers = saved;
            cx.notify();
        }
    }

    /// Whether the answers picked are those the analysis keeps.
    pub fn answers_saved(&self) -> bool {
        self.query.answers == self.saved_answers
    }

    /// Picks in each select the answers the analysis keeps, as the page
    /// does as it opens.
    pub fn pick_saved_answers(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let saved = self.saved_answers.clone();
        self.update_query(|query| query.answers = saved, cx);
        for (key, select) in &self.answer_selects {
            let picked = self.query.answers.get(key).cloned().unwrap_or_default();
            select.state.update(cx, |state, cx| {
                state.set_selected_values(&picked, window, cx)
            });
        }
    }

    /// Asks the page to make the answers picked those the analysis keeps.
    pub fn save_answers(&mut self, cx: &mut Context<Self>) {
        cx.emit(ReviewsEvent::SaveAnswers);
    }

    pub fn query(&self) -> &ReviewQuery {
        &self.query
    }

    /// The articles the query keeps.
    pub fn results(&self) -> impl ExactSizeIterator<Item = &Article> {
        self.results.iter().map(|&ix| &self.reviews.articles[ix])
    }

    /// How many of them show: the pages loaded's worth.
    pub fn shown(&self) -> usize {
        (self.pages * PAGE_LIMIT).min(self.results.len())
    }

    /// The ids of the checked articles.
    pub fn selected(&self) -> &HashSet<SharedString> {
        &self.selected
    }

    /// Whether every article the query keeps is selected.
    pub fn all_matching(&self) -> bool {
        self.all_matching
    }

    /// The title search's field.
    pub fn search(&self) -> &Entity<InputState> {
        &self.search
    }

    /// The calendar that picks the upload days.
    pub fn calendar(&self) -> &Entity<CalendarState> {
        &self.calendar
    }

    /// Whether the calendar shows, under its button.
    pub fn calendar_open(&self) -> bool {
        self.calendar_open
    }

    /// Changes the query with `change`. A change lists the articles anew,
    /// from the first page, none selected, as the web page does.
    pub fn update_query(&mut self, change: impl FnOnce(&mut ReviewQuery), cx: &mut Context<Self>) {
        let mut query = self.query.clone();
        change(&mut query);
        if query == self.query {
            return;
        }
        self.results = query.apply(&self.reviews.articles, &self.filters);
        self.query = query;
        self.pages = 1;
        self.selected.clear();
        self.all_matching = false;
        cx.notify();
    }

    /// Searches the titles for what the search field holds.
    pub fn submit_search(&mut self, cx: &mut Context<Self>) {
        let search = self.search.read(cx).value().trim().to_string();
        self.update_query(|query| query.search = search, cx);
    }

    /// Forgets the days picked, in the calendar too.
    pub fn clear_dates(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.calendar.update(cx, |calendar, cx| {
            calendar.set_date(Date::Range(None, None), window, cx)
        });
        self.calendar_open = false;
        self.update_query(|query| (query.from, query.to) = (None, None), cx);
        cx.notify();
    }

    /// Shows another page, if any are left.
    pub fn load_more(&mut self, cx: &mut Context<Self>) {
        if self.shown() < self.results.len() {
            self.pages += 1;
            cx.notify();
        }
    }

    /// Checks or unchecks the article `id`.
    pub fn toggle_row(&mut self, id: SharedString, cx: &mut Context<Self>) {
        if !self.selected.remove(&id) {
            self.selected.insert(id);
        } else {
            self.all_matching = false;
        }
        cx.notify();
    }

    fn shown_ids(&self) -> impl Iterator<Item = &SharedString> {
        self.results().take(self.shown()).map(|article| &article.id)
    }

    /// Whether every shown article is checked, some are or none.
    fn shown_selection(&self) -> Toggled {
        let checked = self
            .shown_ids()
            .filter(|id| self.selected.contains(*id))
            .count();
        match checked {
            0 => Toggled::False,
            checked if checked == self.shown() => Toggled::True,
            _ => Toggled::Mixed,
        }
    }

    /// Checks every shown article, or once they all are, unchecks them.
    pub fn toggle_all_shown(&mut self, cx: &mut Context<Self>) {
        let ids: Vec<SharedString> = self.shown_ids().cloned().collect();
        if self.shown_selection() == Toggled::True {
            for id in &ids {
                self.selected.remove(id);
            }
            self.all_matching = false;
        } else {
            self.selected.extend(ids);
        }
        cx.notify();
    }

    /// Selects every article the query keeps, shown or not.
    pub fn select_all_matching(&mut self, cx: &mut Context<Self>) {
        self.all_matching = true;
        cx.notify();
    }

    // MARK: Rendering

    /// The filters: the title search and the calendar button.
    fn render_filters(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        div()
            .debug_selector(|| "reviews-filters".into())
            .flex()
            .child(
                div()
                    .flex()
                    .flex_1()
                    .max_w(rems(38.))
                    .items_end()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .flex_col()
                            .gap_1()
                            .child(label(SEARCH_LABEL, colors))
                            .child(Input::new(&self.search).aria_label(SEARCH_LABEL)),
                    )
                    .child(
                        button("reviews-search-button", "Search", colors)
                            .debug_selector(|| "reviews-search-button".into())
                            .on_click(
                                cx.listener(|this, _: &ClickEvent, _, cx| this.submit_search(cx)),
                            ),
                    )
                    .child(self.render_dates(cx)),
            )
    }

    /// The calendar button: a calendar icon, then the days picked, if any.
    /// It opens a calendar under it, where a day picks the first upload day
    /// and the next the last, and "Clear Dates" forgets them.
    fn render_dates(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        let picked = self.query.dates_label();
        let view = cx.entity().downgrade();
        let calendar = self.calendar.clone();
        let clear = picked.is_some();
        let content_view = view.clone();
        div()
            .debug_selector(|| "reviews-dates".into())
            .flex_none()
            .child(
                Popover::new("reviews-dates")
                    .open(self.calendar_open)
                    .on_open_change(move |open, _, cx| {
                        let open = *open;
                        view.update(cx, |this, cx| {
                            this.calendar_open = open;
                            cx.notify();
                        })
                        .ok();
                    })
                    .trigger(
                        Button::new("reviews-dates-button")
                            .icon(Icon::default().data(icons::CALENDAR))
                            .when_some(picked, |button, picked| button.label(picked))
                            .tooltip(DATES_LABEL),
                    )
                    .content(move |_, _, _| {
                        let view = content_view.clone();
                        div()
                            .debug_selector(|| "reviews-calendar".into())
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(Calendar::new(&calendar))
                            .when(clear, |content| {
                                content.child(
                                    div().flex().justify_end().child(
                                        button("reviews-clear-dates", CLEAR_DATES_LABEL, colors)
                                            .debug_selector(|| "reviews-clear-dates".into())
                                            .on_click(move |_, window, cx| {
                                                view.update(cx, |this, cx| {
                                                    this.clear_dates(window, cx)
                                                })
                                                .ok();
                                            }),
                                    ),
                                )
                            })
                    }),
            )
    }

    /// The answer filters' selects, at the top, side by side as far as they
    /// fit, each under its prompt's heading, then "Save Configuration",
    /// which makes the answers picked those the analysis keeps, and once
    /// they are reads "Configuration Saved"; a line under them parts them
    /// from the search, the count and the table. None while no AI
    /// Classifier's prompt allows a list of answers.
    fn render_answers(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        if self.answer_selects.is_empty() {
            return None;
        }
        let colors = theme::colors(cx);
        let selects: Vec<AnyElement> = self
            .filters
            .iter()
            .filter_map(|filter| {
                let select = self.answer_selects.get(&filter.key)?;
                let selector = format!("reviews-answers-{}", select.ix);
                let element = div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .w(select::WIDTH)
                    .min_w_0()
                    .child(label(filter.label.clone(), colors).truncate())
                    .child(multi_select::render(
                        &select.state,
                        selector,
                        filter.label.clone(),
                        ANSWERS_PLACEHOLDER,
                        colors,
                    ));
                Some(element.into_any_element())
            })
            .collect();
        let save = if self.answers_saved() {
            disabled_button("reviews-save-answers", ANSWERS_SAVED_LABEL, colors)
        } else {
            button("reviews-save-answers", SAVE_ANSWERS_LABEL, colors)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.save_answers(cx)))
        };
        Some(
            div()
                .id("reviews-answers")
                .debug_selector(|| "reviews-answers".into())
                .role(Role::Group)
                .aria_label(ANSWERS_LABEL)
                .flex()
                .flex_wrap()
                .items_end()
                .gap_4()
                .pb_4()
                .border_b_1()
                .border_color(colors.border_variant)
                .children(selects)
                .child(save.debug_selector(|| "reviews-save-answers".into())),
        )
    }

    /// The table's heading: how many articles show of how many.
    fn render_heading(&self, colors: theme::ThemeColors) -> impl IntoElement + use<> {
        let total = self.results.len();
        let count = match total {
            0 => "0".to_string(),
            total => format!("Showing 1-{} of {}", self.shown(), thousands(total)),
        };
        div()
            .debug_selector(|| "reviews-heading".into())
            .flex()
            .gap_1()
            .text_color(colors.text)
            .child(div().font_weight(FontWeight::SEMIBOLD).child(TABLE_LABEL))
            .child(
                div()
                    .debug_selector(|| "reviews-count".into())
                    .child(format!("({count})")),
            )
    }

    /// The bar over and under the table: once rows are checked, what to do
    /// with them; then "Load More".
    fn render_toolbar(
        &self,
        place: &'static str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        let some_selected = !self.selected.is_empty() || self.all_matching;
        let more = self.shown() < self.results.len();
        let actions = some_selected.then(|| {
            div()
                .flex()
                .gap_2()
                .child(button(
                    SharedString::from(format!("reviews-{place}-add")),
                    "Add to sub-project",
                    colors,
                ))
                .child(button(
                    SharedString::from(format!("reviews-{place}-pdfs")),
                    "Download PDFs for selected",
                    colors,
                ))
        });
        let load_more = if more {
            button(
                SharedString::from(format!("reviews-{place}-load-more")),
                LOAD_MORE_LABEL,
                colors,
            )
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.load_more(cx)))
        } else {
            disabled_button(
                SharedString::from(format!("reviews-{place}-load-more")),
                ALL_LOADED_LABEL,
                colors,
            )
        };
        div()
            .debug_selector(move || format!("reviews-{place}-toolbar"))
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .min_h(CONTROL_HEIGHT)
            .child(div().children(actions))
            .child(load_more.debug_selector(move || format!("reviews-{place}-load-more")))
    }

    /// Once every shown row is checked: how many, and a link that selects
    /// every article the query keeps, or that they all are.
    fn render_selection_note(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        if self.shown_selection() != Toggled::True {
            return None;
        }
        let colors = theme::colors(cx);
        let total = self.results.len();
        let note = div()
            .debug_selector(|| "reviews-selection".into())
            .flex()
            .items_center()
            .gap_2()
            .text_size(theme::TEXT_UI_SM_SIZE)
            .text_color(colors.text);
        Some(if self.all_matching {
            note.child(format!(
                "All {} articles matching the filters are selected.",
                thousands(total)
            ))
        } else {
            note.child(format!("{} rows selected", self.selected.len()))
                .when(total > self.selected.len(), |note| {
                    let text = format!("Select all {} articles", thousands(total));
                    note.child(
                        div()
                            .id("reviews-select-matching")
                            .debug_selector(|| "reviews-select-matching".into())
                            .role(Role::Link)
                            .aria_label(text.clone())
                            .focusable()
                            .text_color(colors.text_accent)
                            .cursor_pointer()
                            .hover(|style| style.underline())
                            .focus_visible(|style| style.underline())
                            .child(text)
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.select_all_matching(cx)
                            })),
                    )
                })
        })
    }

    /// The table: a header row, then a row for each shown article. Wider
    /// than the pane, it scrolls sideways.
    fn render_table(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        let header = div()
            .id("reviews-header")
            .debug_selector(|| "reviews-header".into())
            .role(Role::Row)
            .flex()
            .items_center()
            .bg(colors.elevated_surface_background)
            .text_size(theme::TEXT_UI_SM_SIZE)
            .text_color(colors.text_muted)
            .child(
                div()
                    .id("reviews-column-select")
                    .role(Role::ColumnHeader)
                    .aria_label("Select")
                    .flex()
                    .flex_none()
                    .justify_center()
                    .w(CHECKBOX_COLUMN_WIDTH)
                    .child(
                        checkbox(
                            "reviews-select-all",
                            SELECT_ALL_LABEL.into(),
                            self.shown_selection(),
                            false,
                            colors,
                        )
                        .debug_selector(|| "reviews-select-all".into())
                        .on_click(
                            cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_all_shown(cx)),
                        ),
                    ),
            )
            .children(COLUMNS.into_iter().enumerate().map(|(ix, (name, width))| {
                cell(
                    ElementId::NamedInteger("reviews-column".into(), ix as u64),
                    width,
                )
                .role(Role::ColumnHeader)
                .aria_label(name)
                .py_2()
                .font_weight(FontWeight::SEMIBOLD)
                .child(name)
            }));
        let rows = self
            .results()
            .take(self.shown())
            .enumerate()
            .map(|(ix, article)| self.render_row(ix, article, cx).into_any_element())
            .collect::<Vec<_>>();
        let min_width = COLUMNS
            .iter()
            .map(|(_, width)| width.unwrap_or(TITLE_MIN_WIDTH).0)
            .sum::<f32>()
            + CHECKBOX_COLUMN_WIDTH.0;
        div()
            .id("reviews-table")
            .debug_selector(|| "reviews-table".into())
            .role(Role::Table)
            .aria_label(TABLE_LABEL)
            .w_full()
            .overflow_x_scroll()
            // A vertical scroll over it scrolls the page, not the table.
            .restrict_scroll_to_axis()
            .rounded(rems(0.375))
            .border_1()
            .border_color(colors.border_variant)
            .child(
                div()
                    .min_w(rems(min_width))
                    .flex()
                    .flex_col()
                    .child(header)
                    .children(rows),
            )
    }

    /// The row of the `ix`th shown article.
    fn render_row(
        &self,
        ix: usize,
        article: &Article,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        let id = article.id.clone();
        let title = article.title();
        let checked = self.all_matching || self.selected.contains(&article.id);
        let dash = || div().text_color(colors.text_disabled).child("—");
        let text_or_dash = |text: Option<SharedString>| match text {
            Some(text) => div().truncate().child(text),
            None => dash(),
        };
        let mut cells = COLUMNS.into_iter().enumerate().map(|(column, (_, width))| {
            cell(
                ElementId::NamedInteger(format!("reviews-row-{ix}-cell").into(), column as u64),
                width,
            )
            .role(Role::Cell)
            .py_2p5()
        });
        let mut next = || cells.next().expect("a cell for each column");
        let badges = article.badges();
        let title_cell = next()
            .flex()
            .flex_col()
            .gap_1p5()
            .child(
                div()
                    .debug_selector(move || format!("reviews-row-{ix}-title"))
                    .text_color(colors.text)
                    .line_clamp(TITLE_LINES)
                    .text_ellipsis()
                    .child(title.clone()),
            )
            .when(!badges.is_empty(), |cell| {
                cell.child(
                    div().flex().flex_wrap().gap_1p5().children(
                        badges
                            .into_iter()
                            .map(|(label, tone)| badge(label, tone, colors)),
                    ),
                )
            });
        let journal = next().child(text_or_dash(article.journal_title.clone()));
        let uploaded = next().whitespace_nowrap().child(match article.uploaded() {
            Some(day) => div().child(day.format("%Y-%m-%d").to_string()),
            None => div().text_color(colors.text_disabled).child("No date"),
        });
        div()
            .id(ElementId::NamedInteger("reviews-row".into(), ix as u64))
            .debug_selector(move || format!("reviews-row-{ix}"))
            .role(Role::Row)
            .aria_label(title)
            .aria_row_index(ix + 1)
            .flex()
            .items_center()
            .border_t_1()
            .border_color(colors.border_variant)
            .text_color(colors.text)
            .hover(|style| style.bg(colors.ghost_element_hover))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .justify_center()
                    .w(CHECKBOX_COLUMN_WIDTH)
                    .child(
                        checkbox(
                            ElementId::NamedInteger("reviews-row-check".into(), ix as u64),
                            "Select".into(),
                            checked.into(),
                            false,
                            colors,
                        )
                        .debug_selector(move || format!("reviews-row-{ix}-check"))
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, _, cx| this.toggle_row(id.clone(), cx),
                        )),
                    ),
            )
            .child(title_cell)
            .child(journal)
            .child(uploaded)
    }

    /// What shows when the query keeps nothing.
    fn render_empty(&self, colors: theme::ThemeColors) -> impl IntoElement + use<> {
        div()
            .debug_selector(|| "reviews-empty".into())
            .flex()
            .flex_col()
            .items_center()
            .gap_1()
            .p_8()
            .rounded(rems(0.375))
            .border_1()
            .border_color(colors.border_variant)
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(colors.text)
                    .child("No articles found for these filters"),
            )
            .child(
                div()
                    .text_size(theme::TEXT_UI_SM_SIZE)
                    .text_color(colors.text_muted)
                    .child("Try another search or wider dates."),
            )
    }
}

impl Render for ReviewsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme::colors(cx);
        let found = !self.results.is_empty();
        div()
            .debug_selector(|| "reviews".into())
            .flex()
            .flex_col()
            .gap_4()
            .children(self.render_answers(cx))
            .child(self.render_filters(cx))
            .child(self.render_heading(colors))
            .child(self.render_toolbar("top", cx))
            .children(self.render_selection_note(cx))
            .map(|view| {
                if found {
                    view.child(self.render_table(cx))
                        .child(self.render_toolbar("bottom", cx))
                } else {
                    view.child(self.render_empty(colors))
                }
            })
    }
}

/// A table cell `width` wide, or for the title, what is left.
fn cell(id: ElementId, width: Option<Rems>) -> Stateful<Div> {
    div().id(id).px_3().min_w_0().map(|cell| match width {
        Some(width) => cell.w(width).flex_none(),
        None => cell.flex_1().min_w(TITLE_MIN_WIDTH),
    })
}

/// A small rounded label in a tinted box.
fn badge(label: SharedString, tone: Tone, colors: theme::ThemeColors) -> Div {
    div()
        .flex_none()
        .px_2()
        .py(rems(0.0625))
        .rounded_full()
        .bg(tone.background(colors))
        .text_size(theme::TEXT_UI_SM_SIZE)
        .text_color(tone.foreground(colors))
        .whitespace_nowrap()
        .child(label)
}

/// A filter's name.
fn label(text: impl Into<SharedString>, colors: theme::ThemeColors) -> Div {
    let text: SharedString = text.into();
    div()
        .text_size(theme::TEXT_UI_SM_SIZE)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(colors.text_muted)
        .child(text)
}

/// A button as tall as the filters' inputs, holding `label`. The caller
/// adds what a click does.
fn button(
    id: impl Into<ElementId>,
    label: &'static str,
    colors: theme::ThemeColors,
) -> Stateful<Div> {
    button_frame(id, label, colors)
        .focusable()
        .text_color(colors.text)
        .cursor_pointer()
        .hover(|style| style.bg(colors.element_hover))
        .active(|style| style.bg(colors.element_active))
        .focus_visible(|style| style.border_color(colors.border_focused))
}

/// [`button`] dimmed and inert.
fn disabled_button(
    id: impl Into<ElementId>,
    label: &'static str,
    colors: theme::ThemeColors,
) -> Stateful<Div> {
    button_frame(id, label, colors).text_color(colors.text_disabled)
}

fn button_frame(
    id: impl Into<ElementId>,
    label: &'static str,
    colors: theme::ThemeColors,
) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .flex()
        .flex_none()
        .items_center()
        .h(CONTROL_HEIGHT)
        .px_3()
        .rounded(rems(0.375))
        .border_1()
        .border_color(colors.border)
        .bg(colors.element_background)
        .whitespace_nowrap()
        .child(label)
}
