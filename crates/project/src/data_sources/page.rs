//! The Data Source page: the sources added to the row in their groups, each
//! a row whose click edits its dates and with a remove ×, or a line saying
//! there are none yet,
//! under a header with the "Add Data Source" button and its menu, and the
//! date range form above them while it is open.

use super::*;

/// What the Data Source page reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DataSourcesPageEvent {
    /// A kind of source was picked from the "Add Data Source" menu. Nothing
    /// handles it yet.
    Add(NewDataSource),
    /// A locked source was picked from the menu. Nothing handles it yet.
    Locked(LockedSource),
}

/// How long the "Add Data Source" menu stays open once the pointer has left
/// both it and the button, so that crossing the gap between them, or
/// overshooting the menu's edge, doesn't close it.
pub const ADD_MENU_CLOSE_DELAY: Duration = Duration::from_millis(150);
/// A locked source's lock, and the least space between it and the name.
pub const ADD_MENU_LOCK_SIZE: Rems = rems(1.);
pub const ADD_MENU_LOCK_GAP: Rems = rems(1.);
/// Between the "Add Data Source" button and its menu.
const ADD_MENU_OFFSET: Rems = rems(0.25);
/// What screen readers call an added source's row, a button opening its
/// date range form, before the source's name.
pub const EDIT_DATES_LABEL: &str = "Edit dates of";
/// What they call the × on an added source's row, which removes it, before
/// the source's name.
pub const REMOVE_SOURCE_LABEL: &str = "Remove";
/// The × on an added source's row, as the 🔬 tree's boxes have.
const REMOVE_BUTTON_SIZE: Rems = rems(1.25);
const REMOVE_BUTTON_BORDER: Rems = rems(0.09375);
const REMOVE_ICON_SIZE: Rems = rems(0.875);
/// What the page says while no source is added to the row.
pub const NO_SOURCES_TEXT: &str = "No data sources yet. Add one with Add Data Source.";

/// Builds the "Add Data Source" menu as it opens, so its checks are current.
type BuildMenu = Rc<dyn Fn(&mut Window, &mut App) -> Entity<PopupMenu>>;

/// The "Add Data Source" menu's state. Hovering the button opens the menu,
/// which stays open while the pointer is over the button or the menu. A
/// click on the button, or enter or space, keeps it open and focuses it for
/// the keys, until an entry is picked, escape is pressed, or a click lands
/// outside it or on the button again.
#[derive(Default)]
struct AddMenu {
    /// The menu, while it is open.
    menu: Option<Entity<PopupMenu>>,
    /// Whether a click keeps it open.
    pinned: bool,
    over_button: bool,
    over_menu: bool,
    /// Set as the button is pressed while the menu is open. The menu takes
    /// the press for one outside it and dismisses itself before the button
    /// sees it; the button's click decides instead.
    pressed: bool,
    close: Option<Task<()>>,
    _dismissed: Option<Subscription>,
    /// Held while open, as gpui-component's popovers do, so that what steps
    /// aside for an open popup does.
    _popup: Option<DeferredPopover>,
}

impl AddMenu {
    fn is_open(&self) -> bool {
        self.menu.is_some()
    }

    fn open(&mut self, build: &BuildMenu, window: &mut Window, cx: &mut Context<Self>) {
        self.close = None;
        if self.is_open() {
            return;
        }
        let menu = build(window, cx);
        self._dismissed = Some(cx.subscribe(&menu, |this, _, _: &DismissEvent, cx| {
            if !std::mem::take(&mut this.pressed) {
                this.dismiss(cx);
            }
        }));
        self._popup = Some(GlobalState::register_deferred_popover(cx));
        self.menu = Some(menu);
        cx.notify();
    }

    fn dismiss(&mut self, cx: &mut Context<Self>) {
        *self = Self {
            over_button: self.over_button,
            ..Self::default()
        };
        cx.notify();
    }

    fn hover_button(
        &mut self,
        hovered: bool,
        build: &BuildMenu,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.over_button = hovered;
        if hovered {
            self.open(build, window, cx);
        } else {
            self.pressed = false;
            self.close_later(cx);
        }
    }

    fn hover_menu(&mut self, hovered: bool, cx: &mut Context<Self>) {
        self.over_menu = hovered;
        if hovered {
            self.close = None;
        } else {
            self.close_later(cx);
        }
    }

    /// Closes the menu after [`ADD_MENU_CLOSE_DELAY`], unless the pointer
    /// is back over the button or the menu by then.
    fn close_later(&mut self, cx: &mut Context<Self>) {
        if self.pinned || self.over_button || self.over_menu || !self.is_open() {
            return;
        }
        self.close = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(ADD_MENU_CLOSE_DELAY).await;
            this.update(cx, |this, cx| {
                if !this.pinned && !this.over_button && !this.over_menu {
                    this.dismiss(cx);
                }
            })
            .ok();
        }));
    }

    fn click(&mut self, build: &BuildMenu, window: &mut Window, cx: &mut Context<Self>) {
        self.pressed = false;
        if self.pinned {
            self.dismiss(cx);
            return;
        }
        self.open(build, window, cx);
        self.pinned = true;
        if let Some(menu) = &self.menu {
            menu.focus_handle(cx).focus(window, cx);
        }
    }
}

/// The Data Source page's content for the data sources row `row`: a header
/// with the "Add Data Source" button top right, then the date range form
/// while it is open for the row, then the sources added to the row by
/// group or, while there are none and no source is being added,
/// [`NO_SOURCES_TEXT`]. `focus` is the page's, which takes the focus back
/// as the form closes.
pub fn render_page<V: EventEmitter<DataSourcesPageEvent>>(
    sources: &Entity<DataSources>,
    row: usize,
    focus: &FocusHandle,
    window: &mut Window,
    cx: &mut Context<V>,
) -> impl IntoElement + use<V> {
    let colors = theme::colors(cx);
    let model = sources.read(cx);
    let form = model.form().filter(|form| form.row == row);
    let adding = form.is_some_and(|form| !form.editing);
    let form = form.map(|form| {
        let title = model.form_title(form);
        form::render_form(sources, form, title, focus, colors).into_any_element()
    });
    let added = model.added_groups(row);
    let empty = (added.is_empty() && !adding).then(|| {
        div()
            .debug_selector(|| "data-sources-empty".into())
            .px_1()
            .text_color(colors.text_muted)
            .child(NO_SOURCES_TEXT)
            .into_any_element()
    });
    let groups: Vec<AnyElement> = form
        .into_iter()
        .chain(empty)
        .chain(added.into_iter().map(|(group, rows)| {
            render_group(sources, row, model, group, rows, focus, colors).into_any_element()
        }))
        .collect();
    let button = render_add_button(sources, row, window, cx);
    list_page::render_page(
        "data-sources",
        "Data sources",
        None,
        Some(button.into_any_element()),
        groups,
        colors,
    )
}

/// The "Add Data Source" button, with its menu under it, right-aligned.
fn render_add_button<V: EventEmitter<DataSourcesPageEvent>>(
    sources: &Entity<DataSources>,
    row: usize,
    window: &mut Window,
    cx: &mut Context<V>,
) -> impl IntoElement + use<V> {
    let colors = theme::colors(cx);
    let state = window.use_keyed_state("add-data-source-menu", cx, |_, _| AddMenu::default());
    let menu = state.read(cx).menu.clone();
    let build: BuildMenu = {
        let (sources, page) = (sources.downgrade(), cx.weak_entity());
        Rc::new(move |window, cx| {
            let Some(model) = sources.upgrade() else {
                return PopupMenu::build(window, cx, |menu, _, _| menu);
            };
            let entries = model.read(cx).add_menu_entries();
            let items: Vec<_> = entries
                .into_iter()
                .enumerate()
                .map(|(ix, entry)| add_menu_item(ix, entry, &model, row, page.clone(), cx))
                .collect();
            PopupMenu::build(window, cx, move |menu, _, _| {
                // A separator between each two sections.
                let mut section = None;
                items.into_iter().fold(menu, |menu, (entry, item)| {
                    let parted = section.is_some_and(|section| section != entry.section());
                    section = Some(entry.section());
                    menu.when(parted, PopupMenu::separator).item(item)
                })
            })
        })
    };
    let on_hover = {
        let (state, build) = (state.clone(), build.clone());
        move |hovered: &bool, window: &mut Window, cx: &mut App| {
            state.update(cx, |state, cx| {
                state.hover_button(*hovered, &build, window, cx)
            })
        }
    };
    let on_press = {
        let state = state.clone();
        move |_: &MouseDownEvent, _: &mut Window, cx: &mut App| {
            state.update(cx, |state, _| state.pressed = state.is_open())
        }
    };
    let on_click = {
        let state = state.clone();
        move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
            state.update(cx, |state, cx| state.click(&build, window, cx))
        }
    };
    let button = list_page::header_button("add-data-source-button", "Add Data Source", colors)
        .aria_expanded(menu.is_some())
        .when(menu.is_some(), |button| button.bg(colors.element_hover))
        .on_hover(on_hover)
        .capture_any_mouse_down(on_press)
        .on_click(on_click);
    Popup::new("add-data-source-popup", button)
        .anchor(Anchor::TopRight)
        .offset(ADD_MENU_OFFSET.to_pixels(window.rem_size()))
        .when_some(menu, |popup, menu| {
            popup.content(
                div()
                    .debug_selector(|| "add-data-source-menu".into())
                    .relative()
                    .child(menu)
                    // The menu blocks the mouse from what is under it, its
                    // container too: the pointer over it is seen from above,
                    // without blocking it.
                    .child(
                        div()
                            .id("add-data-source-menu-hover")
                            .absolute()
                            .inset_0()
                            .on_hover(move |hovered, _, cx| {
                                state.update(cx, |state, cx| state.hover_menu(*hovered, cx))
                            }),
                    ),
            )
        })
}

/// The menu's entry `ix`: a source opens the date range form, which adds
/// it or, checked as it is added, edits its range, and a locked source or a
/// kind of source is reported to `page`. A locked source's entry has a lock
/// at its right end.
fn add_menu_item<V: EventEmitter<DataSourcesPageEvent>>(
    ix: usize,
    entry: AddMenuEntry,
    sources: &Entity<DataSources>,
    row: usize,
    page: WeakEntity<V>,
    cx: &App,
) -> (AddMenuEntry, PopupMenuItem) {
    let (label, locked) = (entry.label(), matches!(entry, AddMenuEntry::Locked(_)));
    let lock_color = theme::colors(cx).icon_muted;
    let item = PopupMenuItem::element(move |_, _| {
        div()
            .debug_selector(move || format!("add-data-source-menu-{ix}"))
            .flex_1()
            .flex()
            .items_center()
            .gap(ADD_MENU_LOCK_GAP)
            .child(div().flex_1().child(label.clone()))
            .when(locked, |this| {
                this.child(
                    div()
                        .debug_selector(move || format!("add-data-source-menu-{ix}-lock"))
                        .flex_none()
                        .text_color(lock_color)
                        .child(Icon::default().data(icons::LOCK).size(ADD_MENU_LOCK_SIZE)),
                )
            })
    });
    let report = move |event| {
        move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            page.update(cx, |_, cx| cx.emit(event)).ok();
        }
    };
    let item = match &entry {
        AddMenuEntry::Source { route, .. } => {
            let on = sources.read(cx).is_enabled(row, route);
            let (sources, route) = (sources.downgrade(), route.clone());
            item.checked(on).on_click(move |_, window, cx| {
                sources
                    .update(cx, |sources, cx| sources.open_form(row, &route, window, cx))
                    .ok();
            })
        }
        &AddMenuEntry::Locked(source) => {
            item.on_click(report(DataSourcesPageEvent::Locked(source)))
        }
        &AddMenuEntry::New(kind) => item.on_click(report(DataSourcesPageEvent::Add(kind))),
    };
    (entry, item)
}

fn render_group(
    sources: &Entity<DataSources>,
    row: usize,
    model: &DataSources,
    group: ImportGroup,
    rows: Vec<(usize, &DataSource)>,
    focus: &FocusHandle,
    colors: theme::ThemeColors,
) -> impl IntoElement + use<> {
    let last = rows.len().saturating_sub(1);
    let rows: Vec<AnyElement> = rows
        .into_iter()
        .enumerate()
        .map(|(position, (ix, source))| {
            let subtitle = model.subtitle(row, source);
            let last = position == last;
            render_row(sources, row, ix, source, subtitle, last, focus, colors).into_any_element()
        })
        .collect();
    let id = SharedString::from(format!("data-source-group-{}", group.label()));
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(list_page::group_label(group.label(), colors))
        .child(list_page::group_rows(id, group.label(), colors).children(rows))
}

/// An added source's row: its name, the line under it (see
/// [`DataSources::subtitle`]), and a remove × at its right, shown on hover
/// as the 🔬 tree's boxes show theirs, which takes it off the row, giving
/// the focus back to the page, `focus`, as its button goes. A source with
/// a date range is a button too, opening its date range form.
#[allow(clippy::too_many_arguments)]
fn render_row(
    sources: &Entity<DataSources>,
    row: usize,
    ix: usize,
    source: &DataSource,
    subtitle: Option<Subtitle>,
    last: bool,
    focus: &FocusHandle,
    colors: theme::ThemeColors,
) -> impl IntoElement + use<> {
    let name = source.display_name();
    let dated = source.date_range.is_some();
    let edit = {
        let (sources, route) = (sources.downgrade(), source.route.clone());
        move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
            sources
                .update(cx, |sources, cx| sources.open_form(row, &route, window, cx))
                .ok();
        }
    };
    let remove = {
        let (sources, route) = (sources.downgrade(), source.route.clone());
        let focus = focus.clone();
        move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
            focus.focus(window, cx);
            sources
                .update(cx, |sources, cx| {
                    // The form editing it would add it back.
                    if sources
                        .form()
                        .is_some_and(|form| form.row == row && form.route == route)
                    {
                        sources.close_form(cx);
                    }
                    sources.disable(row, &route, cx)
                })
                .ok();
        }
    };
    let group = SharedString::from(format!("data-source-row-{ix}"));
    list_page::list_row(
        ElementId::NamedInteger("data-source".into(), ix as u64),
        name.clone(),
        last,
        colors,
    )
    .debug_selector(move || format!("data-source-{ix}"))
    .group(group.clone())
    .items_center()
    .when(dated, |row| {
        row.role(Role::Button)
            .aria_label(SharedString::from(format!("{EDIT_DATES_LABEL} {name}")))
            .focusable()
            .cursor_pointer()
            .hover(|style| style.bg(colors.ghost_element_hover))
            .active(|style| style.bg(colors.element_active))
            .focus_visible(|style| style.bg(colors.ghost_element_hover))
            .on_click(edit)
    })
    .child(
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .truncate()
                    .text_color(colors.text)
                    .child(source.display_name()),
            )
            .when_some(subtitle, |text, subtitle| {
                let line = div()
                    .truncate()
                    .text_size(theme::TEXT_UI_SM_SIZE)
                    .text_color(colors.text_muted);
                text.child(match subtitle {
                    Subtitle::DateRange(range) => line.child(range),
                    Subtitle::Route(route) => {
                        line.font_family(theme::BUFFER_FONT_FAMILY).child(route)
                    }
                })
            }),
    )
    .child(
        div()
            .id(ElementId::NamedInteger(
                "data-source-remove".into(),
                ix as u64,
            ))
            .debug_selector(move || format!("data-source-{ix}-remove"))
            .role(Role::Button)
            // Named after the source, as the 🔬 tree's remove buttons are: a
            // list of buttons all called "Remove" is ambiguous out of context.
            .aria_label(SharedString::from(format!("{REMOVE_SOURCE_LABEL} {name}")))
            .focusable()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(REMOVE_BUTTON_SIZE)
            .rounded_full()
            .border(REMOVE_BUTTON_BORDER)
            .border_color(colors.node_hover_border)
            .bg(colors.node_remove_background)
            .text_color(colors.text_muted)
            .cursor_pointer()
            .opacity(0.)
            .group_hover(group, |style| style.opacity(1.))
            .hover(|style| style.opacity(1.).text_color(colors.text))
            .focus_visible(|style| style.opacity(1.).border_color(colors.border_focused))
            .on_click(move |event, window, cx| {
                // The row under it would take the click too, and open its
                // form.
                cx.stop_propagation();
                remove(event, window, cx)
            })
            .child(Icon::default().data(icons::CLOSE).size(REMOVE_ICON_SIZE)),
    )
}
