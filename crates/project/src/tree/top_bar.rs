//! The page's top bar: its buttons, the TOML view and the run bar.

use super::*;

impl TreeItem {
    /// The page's top right corner: the button that shows the layout as
    /// TOML, then the one that turns row editing on and off, centred over
    /// the column of remove buttons, each shown pressed while it is on.
    pub(super) fn render_top_right_buttons(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let (toml, editing) = (self.toml.is_some(), self.editing_rows);
        let toggled = |on: bool| if on { Toggled::True } else { Toggled::False };
        div()
            .absolute()
            .top((TOP_BAR_HEIGHT - EDIT_ROWS_BUTTON_SIZE) / 2.)
            .right(ROW_CONTROLS_INSET + (ROW_CONTROL_SIZE - EDIT_ROWS_BUTTON_SIZE) / 2.)
            .flex()
            .gap(TOP_BAR_BUTTON_GAP)
            .child(
                TabBarButton::new("tree-show-toml", icons::BRACES)
                    .debug_selector(|| "tree-show-toml".into())
                    .role(Role::Button)
                    .aria_label("Show TOML")
                    .aria_toggled(toggled(toml))
                    .selected(toml)
                    .on_click(
                        cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.toggle_toml(window, cx)
                        }),
                    ),
            )
            .child(
                // Shown pressed while the rows are being edited; while the
                // TOML shows, it shows the rows again, being edited.
                TabBarButton::new("tree-edit-rows", icons::TABLE_INSERT_ROW)
                    .debug_selector(|| "tree-edit-rows".into())
                    .role(Role::Button)
                    .aria_label("Edit Rows")
                    .aria_toggled(toggled(editing))
                    .selected(editing)
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        if this.toml.is_some() {
                            this.toggle_toml(window, cx);
                        }
                        this.toggle_editing_rows(cx)
                    })),
            )
    }

    /// The page while the `{}` button is pressed: the strip of buttons
    /// along its top, where they are over the rows, then the layout as
    /// TOML under it, with no rows, arrows or band drawn.
    pub(super) fn render_toml(
        &self,
        toml: Entity<TomlView>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        self.edges.borrow_mut().clear();
        self.edge_flow.set(None);
        *self.highlight.borrow_mut() = None;
        self.branch_borders.borrow_mut().clear();
        self.new_row_bands.borrow_mut().clear();
        let colors = theme::colors(cx);
        div()
            .id("tree-item")
            .track_focus(&self.focus_handle)
            .size_full()
            .flex()
            .flex_col()
            .bg(colors.editor_background)
            .child(
                div()
                    .debug_selector(|| "tree-top-bar".into())
                    .relative()
                    .flex_none()
                    .w_full()
                    .h(TOP_BAR_HEIGHT)
                    .border_b_1()
                    .border_color(colors.border_variant)
                    .child(self.render_run_bar(cx))
                    .child(self.render_top_right_buttons(cx)),
            )
            .child(div().flex_1().min_h_0().child(toml))
    }

    /// The page's top left corner: the play button, the size of the one
    /// that edits the rows and as far in, or while the tree runs, the pause
    /// button, shown once there is something to run, and from then on a
    /// disabled stop sign while there is nothing; and right of it, or of its
    /// place, the project's revision, once the tree has first run.
    pub(super) fn render_run_bar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        let run = self.setup.run.clone();
        let (can_run, shown, running) = {
            let run = run.read(cx);
            (run.can_run(cx), run.is_shown(), run.is_running())
        };
        let button = if can_run {
            let (icon, label) = if running {
                (icons::PAUSE, "Pause")
            } else {
                (icons::PLAY, "Play")
            };
            TabBarButton::new("tree-run", icon)
                .debug_selector(|| "tree-run".into())
                .role(Role::Button)
                .aria_label(label)
                .on_click(move |_, _, cx| run.update(cx, |run, cx| run.toggle(cx)))
                .into_any_element()
        } else if shown {
            TabBarButton::new("tree-run-stopped", icons::STOP)
                .debug_selector(|| "tree-run-stopped".into())
                .role(Role::Button)
                .aria_label("Nothing to run")
                .disabled(true)
                .into_any_element()
        } else {
            div()
                .flex_none()
                .size(EDIT_ROWS_BUTTON_SIZE)
                .into_any_element()
        };
        let revision = self.setup.revision.read(cx);
        let value = |selector: &'static str, color: Hsla, text: SharedString| {
            div()
                .debug_selector(move || selector.into())
                .text_color(color)
                .child(text)
        };
        div()
            .absolute()
            .top((TOP_BAR_HEIGHT - EDIT_ROWS_BUTTON_SIZE) / 2.)
            .left(ROW_CONTROLS_INSET + (ROW_CONTROL_SIZE - EDIT_ROWS_BUTTON_SIZE) / 2.)
            .h(EDIT_ROWS_BUTTON_SIZE)
            .flex()
            .items_center()
            .gap(REVISION_GAP)
            .child(button)
            .when(revision.is_shown(), |bar| {
                bar.child(
                    div()
                        .debug_selector(|| "tree-revision".into())
                        .flex()
                        .flex_none()
                        .gap_1()
                        .text_size(theme::TEXT_UI_SM_SIZE)
                        .text_color(colors.text_muted)
                        .child("Revision:")
                        .child(value(
                            "tree-revision-number",
                            colors.revision_number,
                            revision.number().to_string().into(),
                        ))
                        .child(value(
                            "tree-revision-hash",
                            colors.revision,
                            revision.hash().clone(),
                        )),
                )
            })
    }
}
