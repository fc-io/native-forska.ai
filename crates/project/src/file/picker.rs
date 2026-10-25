//! The dialog File > Open Project… shows: every project in `projects/` by
//! its name ([`super::list_projects`]), the most recently changed first,
//! under a field that filters them as it is typed in, by the letters of
//! the name in order, as Zed's pickers match. Up and Down pick a project,
//! Enter or a click opens it, and Escape closes the dialog. A file that
//! isn't a project is listed with why, greyed out, and doesn't open.

use std::{cell::Cell, path::PathBuf, rc::Rc};

use gpui_kit::base::input::{MoveDown, MoveUp};
use gpui_kit::component::{
    WindowExt as _,
    input::{Input, InputEvent, InputState},
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use ui::theme;

use super::ProjectEntry;

/// What the filter field is called, on screen and to screen readers.
pub const PICKER_SEARCH_LABEL: &str = "Search projects";
/// What screen readers call the list of projects.
const LIST_LABEL: &str = "Projects";

type OnOpen = Rc<dyn Fn(PathBuf, &mut Window, &mut App)>;

/// The projects Open Project… lists, filtered by what is typed, with one
/// picked.
pub struct ProjectPicker {
    entries: Vec<ProjectEntry>,
    query: Entity<InputState>,
    /// The entries the query matches, by index, in order.
    matches: Vec<usize>,
    /// Which of the matches is picked.
    selected: usize,
    on_open: OnOpen,
    _subscription: Subscription,
}

/// Shows Open Project…'s dialog over `window`, listing `entries`. The
/// project picked goes to `on_open` as the dialog closes.
pub fn open_project_picker(
    entries: Vec<ProjectEntry>,
    on_open: impl Fn(PathBuf, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let on_open: OnOpen = Rc::new(on_open);
    let picker = cx.new(|cx| ProjectPicker::new(entries, on_open, window, cx));
    let first = Cell::new(true);
    window.open_dialog(cx, move |dialog, window, cx| {
        if first.replace(false) {
            let query = picker.read(cx).query.clone();
            query.update(cx, |query, cx| query.focus(window, cx));
        }
        dialog
            .title("Open Project")
            .w(px(480.))
            .child(picker.clone())
            .on_ok({
                let picker = picker.clone();
                move |_, window, cx| picker.update(cx, |picker, cx| picker.open(window, cx))
            })
    });
}

impl ProjectPicker {
    fn new(
        entries: Vec<ProjectEntry>,
        on_open: OnOpen,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let query = cx.new(|cx| InputState::new(window, cx).placeholder(PICKER_SEARCH_LABEL));
        let subscription = cx.subscribe(&query, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.filter(cx);
            }
        });
        let mut picker = Self {
            matches: (0..entries.len()).collect(),
            entries,
            query,
            selected: 0,
            on_open,
            _subscription: subscription,
        };
        picker.selected = picker.first_openable();
        picker
    }

    /// The projects listed, as the query filters them.
    pub fn shown(&self) -> Vec<&ProjectEntry> {
        self.matches.iter().map(|&ix| &self.entries[ix]).collect()
    }

    /// The project picked, if any is listed.
    pub fn selected(&self) -> Option<&ProjectEntry> {
        self.matches.get(self.selected).map(|&ix| &self.entries[ix])
    }

    /// The filter field.
    pub fn query(&self) -> &Entity<InputState> {
        &self.query
    }

    fn filter(&mut self, cx: &mut Context<Self>) {
        let query = self.query.read(cx).value().to_lowercase();
        self.matches = (0..self.entries.len())
            .filter(|&ix| is_match(&query, &self.entries[ix].name))
            .collect();
        self.selected = self.first_openable();
        cx.notify();
    }

    /// The first match that opens, or the first.
    fn first_openable(&self) -> usize {
        self.matches
            .iter()
            .position(|&ix| self.entries[ix].error.is_none())
            .unwrap_or(0)
    }

    /// Picks the match `delta` down from the one picked, or up, wrapping
    /// round, as Zed's pickers do.
    pub fn move_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
        let count = self.matches.len() as isize;
        if count > 0 {
            self.selected = (self.selected as isize + delta).rem_euclid(count) as usize;
            cx.notify();
        }
    }

    /// Opens the project picked, unless it isn't one. Returns whether it
    /// did, and so whether the dialog closes.
    fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(entry) = self.selected().filter(|entry| entry.error.is_none()) else {
            return false;
        };
        let (path, on_open) = (entry.path.clone(), self.on_open.clone());
        on_open(path, window, cx);
        true
    }

    fn render_row(&self, ix: usize, entry: &ProjectEntry, cx: &mut Context<Self>) -> AnyElement {
        let colors = theme::colors(cx);
        let selected = ix == self.selected;
        let openable = entry.error.is_none();
        div()
            .id(("project-picker-row", ix))
            .debug_selector(move || format!("project-picker-row-{ix}"))
            .role(Role::ListItem)
            .aria_label(entry.name.clone())
            .aria_selected(selected)
            .when_some(entry.error.clone(), |row, error| {
                row.aria_description(format!("Not a project: {error}"))
            })
            .flex()
            .flex_col()
            .px_2()
            .py_1()
            .rounded(rems(0.25))
            .when(selected, |row| row.bg(colors.element_active))
            .when(openable, |row| {
                row.cursor_pointer()
                    .hover(|row| row.bg(colors.element_hover))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.selected = ix;
                        if this.open(window, cx) {
                            window.close_dialog(cx);
                        }
                    }))
            })
            .child(
                div()
                    .text_color(if openable {
                        colors.text
                    } else {
                        colors.text_disabled
                    })
                    .child(entry.name.clone()),
            )
            .children(entry.error.clone().map(|error| {
                div()
                    .text_xs()
                    .text_color(colors.error)
                    .child(format!("Not a project: {error}"))
            }))
            .into_any_element()
    }
}

/// Whether `name` has the letters of `query`, lowercase, in order.
fn is_match(query: &str, name: &str) -> bool {
    let mut name = name.to_lowercase().chars().collect::<Vec<_>>().into_iter();
    query
        .chars()
        .filter(|c| !c.is_whitespace())
        .all(|c| name.any(|n| n == c))
}

impl Render for ProjectPicker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme::colors(cx);
        let rows: Vec<AnyElement> = self
            .matches
            .clone()
            .into_iter()
            .enumerate()
            .map(|(ix, entry)| {
                let entry = self.entries[entry].clone();
                self.render_row(ix, &entry, cx)
            })
            .collect();
        let empty = match self.entries.is_empty() {
            true => "No projects yet. Create one with File > Create New Project….",
            false => "No project matches.",
        };
        div()
            .flex()
            .flex_col()
            .gap_2()
            // Up and Down pick a project, not a place in the field.
            .capture_action(cx.listener(|this, _: &MoveUp, _, cx| {
                this.move_selection(-1, cx);
                cx.stop_propagation();
            }))
            .capture_action(cx.listener(|this, _: &MoveDown, _, cx| {
                this.move_selection(1, cx);
                cx.stop_propagation();
            }))
            .child(Input::new(&self.query).aria_label(PICKER_SEARCH_LABEL))
            .child(
                div()
                    .id("project-picker-list")
                    .role(Role::List)
                    .aria_label(LIST_LABEL)
                    .flex()
                    .flex_col()
                    .max_h(px(320.))
                    .overflow_y_scroll()
                    .when(rows.is_empty(), |list| {
                        list.child(
                            div()
                                .debug_selector(|| "project-picker-empty".into())
                                .py_2()
                                .text_sm()
                                .text_color(colors.text_muted)
                                .child(empty),
                        )
                    })
                    .children(rows),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::is_match;

    #[test]
    fn a_query_matches_the_letters_of_a_name_in_order() {
        assert!(is_match("", "Anything"));
        assert!(is_match("vit", "Vitamin Trial"));
        assert!(is_match("vt", "Vitamin Trial"));
        assert!(is_match("vitamin trial", "Vitamin Trial"));
        assert!(!is_match("tv", "Vitamin Trial"));
        assert!(!is_match("x", "Vitamin Trial"));
    }
}
