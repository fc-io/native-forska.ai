//! The page as a workspace item, and how it renders.

use super::*;

impl EventEmitter<TreeEvent> for TreeItem {}

impl Focusable for TreeItem {
    /// The TOML's editor while it shows, so that activating the tab
    /// focuses it.
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match &self.toml {
            Some(toml) => toml.read(cx).focus_handle(cx),
            None => self.focus_handle.clone(),
        }
    }
}

impl Item for TreeItem {
    fn tab_content_text(&self, _: &App) -> SharedString {
        TREE_TITLE.into()
    }

    fn tab_accessibility_label(&self, _: &App) -> SharedString {
        TREE_LABEL.into()
    }

    fn is_permanent(&self) -> bool {
        self.permanent
    }

    fn can_split(&self) -> bool {
        true
    }

    /// A second page on the same setup, as Zed's split opens a second
    /// editor on the same buffer, showing the TOML if the page does.
    fn clone_on_split(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<Entity<Self>> {
        let (setup, toml) = (self.setup.clone(), self.toml.clone());
        let (picked, state) = (self.picked.clone(), self.state.clone());
        Some(cx.new(|cx| {
            let mut page = Self::on_setup(setup, false, cx);
            page.picked = picked;
            page.set_project_state(state, cx);
            let id = cx.entity_id();
            page.toml = toml.map(|toml| toml.update(cx, |toml, cx| toml.split(id, window, cx)));
            page
        }))
    }

    fn added_to_workspace(
        &mut self,
        workspace: &mut Workspace,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.workspace = Some(workspace.weak_handle());
        if let Some(toml) = &self.toml {
            toml.update(cx, |toml, cx| toml.added_to_workspace(workspace, cx));
        }
    }

    fn deactivated(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.clear_row_highlight();
        cx.notify();
    }

    /// The project's dot: Zed's unsaved one while it has no file, its
    /// conflict dot while the file changed on disk under changes not yet
    /// written to it, and a red one while writing the file fails.
    fn tab_indicator(&self, cx: &App) -> Option<TabIndicator> {
        self.state.as_ref()?.read(cx).indicator(cx)
    }

    /// Saves the project to a file, settles a conflict or writes again now,
    /// as its dot says.
    fn tab_indicator_clicked(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(state) = self.state.clone() else {
            return;
        };
        if state.read(cx).path(cx).is_none() {
            self.save_project(window, cx);
        } else {
            state.update(cx, |state, cx| state.indicator_clicked(window, cx));
        }
    }

    /// Only the untitled project, kept in the journal alone, has anything
    /// to save; one with a file writes it by itself.
    fn can_save_as(&self, cx: &App) -> bool {
        self.state
            .as_ref()
            .is_some_and(|state| state.read(cx).path(cx).is_none())
    }

    fn save_as(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.save_project(window, cx);
    }

    /// Writes the project file now if it doesn't hold the layout yet, as
    /// the window closes or the app quits.
    fn flush(&mut self, _: &mut Window, cx: &mut Context<Self>) -> Task<()> {
        match &self.state {
            Some(state) => state.update(cx, |state, cx| state.flush(cx)),
            None => Task::ready(()),
        }
    }
}

impl Render for TreeItem {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(toml) = self.toml.clone() {
            return self.render_toml(toml, cx).into_any_element();
        }
        let colors = theme::colors(cx);
        let dot_color = colors.border;
        let edge_color = colors.edge;
        // Filled in as the levels are prepainted, which GPUI does for the
        // whole page before it paints any of it, so the arrows, painted
        // before the boxes, already know where the boxes are.
        let anchors = Rc::new(RefCell::new(Anchors::default()));
        // A drag that ended, wherever it was dropped, leaves no row dimmed.
        if !cx.has_active_drag() {
            self.dragged = None;
        }
        let shown = self.shown(cx);
        let rows = shown.rows.clone();
        // New rows' bands that have faded, or whose rows are gone, are
        // forgotten; while one fades, the page is drawn again each frame.
        let (now, reduce_motion) = (cx.background_executor().now(), cx.reduce_motion());
        self.new_rows.retain(|id, new| {
            new.opacity(now, reduce_motion) > 0. && rows.iter().any(|level| level.id == *id)
        });
        if self
            .new_rows
            .values()
            .any(|new| matches!(new, NewRow::Fading(_)))
        {
            window.request_animation_frame();
        }
        let counts = self.record_counts(&rows, cx);
        // The rows of the tabs shown, and the sets they are in, with room
        // for the insert buttons on each side of their edges while editing
        // rows.
        let view = BranchView::new(&shown, self.editing_rows);
        let levels: Vec<_> = (0..rows.len())
            .map(|ix| self.render_level(ix, &rows, counts[ix], &anchors, view.as_ref(), cx))
            .collect();
        // The branches' borders, painted over the rows' bands and under the
        // arrows, from where the rows shown were laid out.
        let inserted: Vec<bool> = rows.iter().map(|level| level.kind.is_none()).collect();
        let branch_borders = self.branch_borders.clone();
        // The bands of the inserted rows that are new, as strongly as they
        // show, and half that for a row being dragged, which is dimmed.
        let new_bands: Vec<(usize, usize, f32)> = (0..rows.len())
            .filter(|&ix| rows[ix].kind.is_none())
            .filter_map(|ix| {
                let level = &rows[ix];
                let band = self.new_row_opacity(level.id, cx);
                let dimmed = self.editing_rows && self.is_dragged(level);
                let band = if dimmed {
                    band * DRAGGED_ROW_OPACITY
                } else {
                    band
                };
                (band > 0.).then_some((ix, level.id, band))
            })
            .collect();
        let new_row_bands = self.new_row_bands.clone();
        let drawn = self.edges.clone();
        let show_edges = !self.editing_rows;
        // While the tree runs, the arrows' dashes flow, drawn again each
        // frame, or stay still with reduced motion asked for.
        let flow = self.setup.run.read(cx).running_since().map(|since| {
            if reduce_motion {
                return px(0.);
            }
            window.request_animation_frame();
            let rem_size = window.rem_size();
            let speed = f32::from(EDGE_FLOW_SPEED.to_pixels(rem_size));
            let flowed = now.saturating_duration_since(since).as_secs_f32() * speed;
            px(flowed % (f32::from(EDGE_DASH.to_pixels(rem_size)) * 2.))
        });
        self.edge_flow.set(flow.filter(|_| show_edges));
        // The highlighted row's band, painted under the border and the
        // arrows, from where the rows shown were laid out, by their places
        // among them.
        let row_bounds = self.row_bounds.clone();
        let highlighted = self
            .highlighted_row()
            .and_then(|id| rows.iter().position(|level| level.id == id))
            .map(|ix| (ix, rows[ix].kind.is_none()));
        let (highlight, highlight_color) = (self.highlight.clone(), colors.inserted_row_background);
        let scroll = self.scroll.clone();
        // The rows shown are a padding in from the innermost border, and
        // the tabs over the first come first.
        let (inset, tabs) = match &view {
            Some(view) => (view.inset, self.render_top_tabs(view, cx)),
            None => (Rems::ZERO, None),
        };
        let skipped = usize::from(tabs.is_some());
        div()
            .id("tree-item")
            .track_focus(&self.focus_handle)
            .size_full()
            .bg(colors.editor_background)
            .child(
                // The grid, which scrolls with the levels.
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| {
                        paint_dot_grid(bounds, scroll.offset(), dot_color, window)
                    },
                )
                .size_full(),
            )
            .child(
                // The levels, stacked over the grid, with as much page under
                // the last as over the first, scrolling when they don't fit.
                // The buttons in its top corners scroll with them.
                div()
                    .id("tree-levels")
                    .debug_selector(|| "tree-levels".into())
                    .track_scroll(&self.scroll)
                    .overflow_y_scroll()
                    // A row dragged by its handle, wherever the pointer is.
                    .when(self.editing_rows, |levels| {
                        levels.on_drag_move(
                            cx.listener(|this, event, _, cx| this.drag_row(event, cx)),
                        )
                    })
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .flex()
                    .flex_col()
                    .child(
                        // The arrows, under the boxes, hidden while editing
                        // rows, over the branch's border, and it over the
                        // rows' bands, which span the page. In the scrolling
                        // levels, so that the page's edge clips them as it
                        // does the boxes.
                        canvas(|_, _, _| {}, {
                            let row_bounds = row_bounds.clone();
                            move |page, _, window, _| {
                                let rem_size = window.rem_size();
                                let rows = row_bounds.borrow();
                                let across = |band: Bounds<Pixels>| {
                                    Bounds::from_corners(
                                        point(page.left(), band.top()),
                                        point(page.right(), band.bottom()),
                                    )
                                };
                                let bands: Vec<_> = new_bands
                                    .iter()
                                    .filter_map(|&(ix, id, opacity)| {
                                        let band = across(*rows.get(ix)?);
                                        window.paint_quad(fill(
                                            band,
                                            highlight_color.opacity(opacity),
                                        ));
                                        Some((id, band))
                                    })
                                    .collect();
                                *new_row_bands.borrow_mut() = bands;
                                let band = highlighted.and_then(|(ix, inserted)| {
                                    Some(across(row_band(*rows.get(ix)?, inserted, rem_size)))
                                });
                                if let Some(band) = band {
                                    window.paint_quad(fill(band, highlight_color));
                                }
                                *highlight.borrow_mut() = band;
                                let borders: Vec<_> = view
                                    .iter()
                                    .flat_map(|view| {
                                        view.sets.iter().filter_map(|set| {
                                            let border =
                                                view.border(set, page, &rows, &inserted, rem_size)?;
                                            Some((set.shown, border))
                                        })
                                    })
                                    .collect();
                                for &(id, bounds) in &borders {
                                    window.paint_quad(quad(
                                        bounds,
                                        BRANCH_RADIUS.to_pixels(rem_size),
                                        transparent_black(),
                                        BRANCH_BORDER.to_pixels(rem_size),
                                        theme::branch_color(id),
                                        BorderStyle::Solid,
                                    ));
                                }
                                // The borders' top and bottom edges and the tops
                                // of their tabs, which the arrows run together
                                // clear of.
                                let tab = BRANCH_TAB_HEIGHT.to_pixels(rem_size);
                                let lines: Vec<_> = borders
                                    .iter()
                                    .flat_map(|(_, border)| {
                                        [border.top() - tab, border.top(), border.bottom()]
                                    })
                                    .collect();
                                *branch_borders.borrow_mut() = borders;
                                let edges = if show_edges {
                                    anchors.borrow().edges(&lines, rem_size)
                                } else {
                                    Vec::new()
                                };
                                paint_edges(&edges, edge_color, flow, window);
                                *drawn.borrow_mut() = edges;
                            }
                        })
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full(),
                    )
                    .child(
                        // Padded in a column of its own: GPUI would count
                        // the scrolling element's top padding twice in how
                        // far it scrolls. The tabs are as far under the
                        // strip of buttons as the buttons are under the
                        // page's top.
                        div()
                            .flex()
                            .flex_col()
                            .flex_none()
                            .w_full()
                            .pt(if tabs.is_some() {
                                TOP_BAR_HEIGHT + BRANCH_PADDING
                            } else {
                                LEVELS_TOP
                            })
                            .pb(LEVELS_TOP)
                            .px(inset)
                            .on_children_prepainted(move |bounds, _, _| {
                                *row_bounds.borrow_mut() =
                                    bounds.into_iter().skip(skipped).collect()
                            })
                            .children(tabs)
                            .children(levels),
                    )
                    .child(self.render_run_bar(cx))
                    .child(self.render_top_right_buttons(cx)),
            )
            .into_any_element()
    }
}
