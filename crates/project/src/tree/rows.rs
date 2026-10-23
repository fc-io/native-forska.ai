//! Drawing a row: its band, tabs, handle, insert and remove buttons and "…" menu.

use super::*;

impl TreeItem {
    pub(super) fn render_level(
        &self,
        ix: usize,
        levels: &[Level],
        counts: RecordCounts,
        anchors: &Rc<RefCell<Anchors>>,
        view: Option<&GroupView>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let level = &levels[ix];
        let last = levels.len() - 1;
        // The first row has no gap above it; under sets' tabs, its band is a
        // padding under the innermost of their top edges.
        let top = if ix > 0 {
            gap_above(ix, levels, view)
        } else if view.is_some_and(|view| view.starting(0).next().is_some()) {
            GROUP_PADDING + row_band_margin(level) - GROUP_BORDER
        } else {
            Rems::ZERO
        };
        let row = div()
            .id(ElementId::NamedInteger(
                "tree-level".into(),
                level.id as u64,
            ))
            .debug_selector(move || format!("tree-level-{ix}"))
            .role(Role::Group)
            .aria_label(level.label())
            .when_some(level.kind, |row, kind| {
                row.aria_description(kind.description())
            })
            .relative()
            .flex()
            .flex_none()
            .justify_center()
            .w_full()
            .mt(top)
            .when_some(view.filter(|_| ix == last), |row, view| {
                row.mb(view.room_below())
            });
        let (row, content) = match level.kind {
            Some(kind) => {
                let at = RowRef {
                    ix,
                    id: level.id,
                    kind,
                };
                let chosen = self.chosen(at, cx);
                let content = match chosen.len() {
                    0 => RowContent::Add,
                    count => RowContent::Chosen(count),
                };
                (
                    self.render_level_content(row, at, chosen, anchors, cx),
                    content,
                )
            }
            // Its band, while it is new, is painted under the page's
            // groups, across the page.
            None => (
                row.py(INSERTED_ROW_MARGIN).child(
                    // Where a level's first two boxes are, with the place
                    // of its plus after them.
                    div()
                        .debug_selector(move || format!("tree-level-{ix}-content"))
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap(CHOSEN_GAP)
                        .child(self.render_choice_box(ix, level.id, LevelKind::AiClassifiers, cx))
                        .child(self.render_choice_box(ix, level.id, LevelKind::AiAnalysis, cx))
                        .child(div().flex_none().size(ADD_BUTTON_SIZE)),
                ),
                RowContent::Choice,
            ),
        };
        // The name, level with the top of the boxes: inside an inserted
        // row's band. How much room it has depends on the row's width,
        // which is only known once it is laid out: the name is built then.
        // Shown only while the row is highlighted from its "…" button.
        let (name, colors) = (level.name.clone(), theme::colors(cx));
        let name_top = if level.kind.is_none() {
            INSERTED_ROW_MARGIN
        } else {
            Rems::ZERO
        };
        let row = row.when(self.highlighted_row() == Some(level.id), |row| {
            row.child(
                container_query(move |size, window, _| {
                    let width = row_name_width(content, size.width, window.rem_size());
                    render_row_info(ix, name, counts, width, colors, window).pt(name_top)
                })
                .absolute()
                .top_0()
                .left_0(),
            )
        });
        // Every row but the data sources', which stays first, has a handle:
        // dragged past another row, it goes next to it, into or out of
        // groups.
        let rows = self.setup.levels.read(cx);
        let (draggable, removable) = (rows.can_move(level.id), rows.can_remove(level.id));
        let target = level.id;
        row.when(!self.editing_rows, |row| {
            row.child(self.render_row_actions_button(ix, level, cx))
        })
        .when(self.editing_rows && draggable, |row| {
            row.on_drag_move(
                cx.listener(move |this, event, _, cx| this.drag_row_over(target, event, cx)),
            )
            .when(self.is_dragged(level), |row| {
                row.opacity(DRAGGED_ROW_OPACITY)
            })
            .child(self.render_drag_handle(ix, level, cx))
        })
        // The buttons in the gap above the row are the row's, not the one
        // above's, so that they are painted over the band of an inserted
        // row. One inserts a row under the row above, in that row's
        // sequence, and the others outside or inside the sets whose edges
        // are between, one on each side of every edge.
        .when(self.editing_rows && ix > 0, |row| {
            let slots = insert_slots(ix, levels, view);
            row.children(slots.into_iter().enumerate().map(|(n, slot)| {
                let at = slot.middle - top - ROW_CONTROL_SIZE / 2.;
                self.render_insert_button(ix - 1, n, slot, at, cx)
            }))
        })
        // Those under the last row hang from its bottom.
        .when(self.editing_rows && ix == last, |row| {
            let slots = insert_slots(ix + 1, levels, view);
            row.child(
                div()
                    .absolute()
                    .top(relative(1.))
                    .left_0()
                    .right_0()
                    .children(slots.into_iter().enumerate().map(|(n, slot)| {
                        let at = slot.middle - ROW_CONTROL_SIZE / 2.;
                        self.render_insert_button(ix, n, slot, at, cx)
                    })),
            )
        })
        // A row goes if every way through the tabs keeps its data sources
        // row and a row after it, as with its "…" menu's "Remove Row".
        .when(self.editing_rows && removable, |row| {
            row.child(self.render_remove_row_button(ix, level, cx))
        })
        // The tabs of the sets that start on the row, under the first row,
        // go with it, but for a row being dragged, dimmed, with the row
        // above: the sets keep their places.
        .when_some(view.filter(|_| !self.is_dragged(level)), |row, view| {
            row.children(self.render_row_tabs(ix, levels, view, Rems::ZERO, cx))
        })
        .when_some(view.zip(levels.get(ix + 1)), |row, (view, next)| {
            let below = gap_above(ix + 1, levels, Some(view));
            row.when(self.is_dragged(next), |row| {
                row.child(
                    div()
                        .absolute()
                        .top(relative(1.))
                        .left_0()
                        .children(self.render_row_tabs(ix + 1, levels, view, below, cx)),
                )
            })
        })
        .into_any_element()
    }

    /// Whether `level` is the row being dragged on this page.
    pub(super) fn is_dragged(&self, level: &Level) -> bool {
        self.dragged == Some(level.id)
    }

    /// The tabs of the sets that start on the first row, in the page's flow
    /// above it: each set's tabs along its border's top edge, from a little
    /// in from its left end, the strips of sets that start together side by
    /// side, each a step down on its own border. When there are more than
    /// fit, they narrow, their names cut short.
    pub(super) fn render_top_tabs(
        &self,
        view: &GroupView,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let starting: Vec<ShownSet> = view.starting(0).cloned().collect();
        let step = GROUP_PADDING + GROUP_TAB_HEIGHT;
        let strips: Vec<_> = starting
            .iter()
            .map(|set| self.render_set_tabs(set, step * set.stair as f32, cx))
            .collect();
        let stairs = strips.len().checked_sub(1)?;
        let margin = GROUP_INSET + GROUP_TAB_INSET - view.inset;
        Some(
            div()
                .debug_selector(|| "tree-group-tabs".into())
                .flex()
                .flex_none()
                .items_start()
                .gap(GROUP_TAB_GAP)
                .h(step * stairs as f32 + GROUP_TAB_HEIGHT + GROUP_BORDER)
                .ml(margin)
                .mr(margin)
                .overflow_hidden()
                .children(strips),
        )
    }

    /// The tabs of the sets that start on the row at `ix`, under the first
    /// row, over its band, from the outermost in: each set's on its border's
    /// top edge, side by side, so that each set's tabs are right of those of
    /// the sets that hold it, and as far down as its top edge is under
    /// theirs. They are placed from the top of what holds them, the row
    /// itself, or `below` it, from the bottom of the row above.
    fn render_row_tabs(
        &self,
        ix: usize,
        levels: &[Level],
        view: &GroupView,
        below: Rems,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        if ix == 0 {
            return None;
        }
        let starting: Vec<ShownSet> = view.starting(ix).cloned().collect();
        let first = starting.first()?;
        let step = view.padding + GROUP_TAB_HEIGHT;
        let left = GROUP_INSET + GROUP_NEST_INSET * first.depth as f32 + GROUP_TAB_INSET;
        let strips: Vec<_> = starting
            .iter()
            .map(|set| self.render_set_tabs(set, step * set.stair as f32, cx))
            .collect();
        Some(
            div()
                .absolute()
                .top(below - row_band_margin(&levels[ix]) - step * starting.len() as f32)
                .left(left - view.inset)
                .flex()
                .items_start()
                .gap(GROUP_TAB_GAP)
                .children(strips),
        )
    }

    /// A set's tabs, `top` down, side by side: the one shown in its group's
    /// colour, joining the border, and the others tinted with theirs,
    /// stopping at it.
    fn render_set_tabs(
        &self,
        set: &ShownSet,
        top: Rems,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let first = set.tabs.first().map_or(0, |(id, _)| *id);
        let tabs: Vec<_> = set
            .tabs
            .iter()
            .map(|(id, name)| self.render_group_tab(*id, name.clone(), *id == set.shown, cx))
            .collect();
        div()
            .id(ElementId::NamedInteger(
                "tree-group-set".into(),
                first as u64,
            ))
            .debug_selector(move || format!("tree-group-set-{first}"))
            .role(Role::TabList)
            .aria_label(GROUP_TABS_LABEL)
            .flex()
            .flex_none()
            .items_start()
            .gap(GROUP_TAB_GAP)
            .mt(top)
            .children(tabs)
    }

    /// The tab of the group `id`, named `name`: a click shows its rows in
    /// its set's place. Shown, it is in the group's colour and reaches over
    /// the border's edge; otherwise it is tinted with its colour, and stops
    /// at the edge.
    fn render_group_tab(
        &self,
        id: usize,
        name: SharedString,
        shown: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        let color = theme::group_color(id);
        let tint = |amount: f32| colors.editor_background.blend(color.opacity(amount));
        let label = if name.is_empty() {
            SharedString::from(UNNAMED_GROUP_LABEL)
        } else {
            name.clone()
        };
        let text = if shown {
            colors.editor_background
        } else {
            color
        };
        // Named after the tab, as a pane tab's close button is, since a row
        // of buttons all called "Remove Group" is ambiguous out of context.
        let close = div()
            .id(ElementId::NamedInteger(
                "tree-group-tab-close".into(),
                id as u64,
            ))
            .debug_selector(move || format!("tree-group-{id}-tab-close"))
            .role(Role::Button)
            .aria_label(format!("Remove {label}"))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(GROUP_TAB_CLOSE_SIZE)
            .rounded_sm()
            .cursor_pointer()
            .hover(|style| style.bg(text.opacity(GROUP_TAB_CLOSE_HOVER)))
            .active(|style| style.bg(text.opacity(GROUP_TAB_CLOSE_ACTIVE)))
            .invisible()
            .group_hover(GROUP_TAB_HOVER_GROUP, |style| style.visible())
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                // Not a click on the tab too, which would show it first.
                cx.stop_propagation();
                window.focus(&this.focus_handle, cx);
                this.remove_group(id, cx)
            }))
            .child(
                Icon::default()
                    .data(icons::CLOSE)
                    .size(theme::TEXT_UI_SM_SIZE)
                    .text_color(text),
            );
        div()
            .id(ElementId::NamedInteger("tree-group-tab".into(), id as u64))
            .debug_selector(move || format!("tree-group-{id}-tab"))
            .group(GROUP_TAB_HOVER_GROUP)
            .role(Role::Tab)
            .aria_label(label)
            .aria_selected(shown)
            .focusable()
            .flex()
            .items_center()
            .gap_1()
            .min_w(GROUP_TAB_MIN_WIDTH)
            .max_w(GROUP_TAB_MAX_WIDTH)
            .pl_2()
            .pr_1()
            .rounded_t(GROUP_TAB_RADIUS)
            .text_size(theme::TEXT_UI_SM_SIZE)
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(text)
            .map(|tab| {
                if shown {
                    tab.h(GROUP_TAB_HEIGHT + GROUP_BORDER).bg(color)
                } else {
                    tab.h(GROUP_TAB_HEIGHT)
                        .bg(tint(GROUP_TAB_TINT))
                        .cursor_pointer()
                        .hover(|style| style.bg(tint(GROUP_TAB_HOVER_TINT)))
                }
            })
            .focus_visible(|style| style.border_1().border_color(colors.border_focused))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                // The page keeps the focus as the rows under the tab change.
                window.focus(&this.focus_handle, cx);
                this.show_group(id, cx)
            }))
            .child(
                div()
                    .debug_selector(move || format!("tree-group-{id}-tab-label"))
                    .min_w_0()
                    .truncate()
                    .child(name),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(GROUP_TAB_CLOSE_SLOT)
                    .child(close),
            )
    }

    /// A level's boxes: what its page has chosen, or its add box and
    /// description.
    fn render_level_content(
        &self,
        row: Stateful<Div>,
        at: RowRef,
        chosen: Vec<Chosen>,
        anchors: &Rc<RefCell<Anchors>>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        if !chosen.is_empty() {
            // How many boxes fit beside the plus depends on the row's width,
            // which is only known once it is laid out: the row is built then.
            let anchors = anchors.clone();
            let tree = cx.entity();
            let line = container_query(move |size, window, cx| {
                let rem_size = window.rem_size();
                tree.update(cx, |this, cx| {
                    this.render_chosen_line(at, chosen, size, rem_size, anchors, cx)
                })
            });
            return row.px(NODE_GAP).child(line.h(NODE_HEIGHT));
        }
        // Whether the description fits depends on the row's width, which
        // is only known once it is laid out: the row is built then. At its
        // longest the description is shorter than the box.
        let tree = cx.entity();
        let line = container_query(move |size, window, cx| {
            let rem_size = window.rem_size();
            tree.update(cx, |this, cx| this.render_add_line(at, size, rem_size, cx))
        });
        row.child(line.h(NODE_HEIGHT))
    }

    /// A level's add box and, to its right, the description in a narrow
    /// wrapping column, centred together in `size`, at `rem_size`. The
    /// description shows only where it fits clear of the row's controls at
    /// either end, and not while editing rows, when its place is kept so the
    /// add box stays where it was; where it doesn't fit, the box is centred
    /// alone.
    fn render_add_line(
        &self,
        at: RowRef,
        size: Size<Pixels>,
        rem_size: Pixels,
        cx: &mut Context<Self>,
    ) -> Div {
        let colors = theme::colors(cx);
        let RowRef { ix, kind, .. } = at;
        let fits = description_fits(size.width, rem_size);
        let description = fits.then(|| {
            div()
                .flex_none()
                .w(DESCRIPTION_WIDTH)
                .when(!self.editing_rows, |this| {
                    this.debug_selector(move || format!("tree-level-{ix}-description"))
                        .text_size(theme::TEXT_UI_SIZE)
                        .text_color(colors.text_muted)
                        .child(
                            div()
                                .debug_selector(move || format!("tree-level-{ix}-description-text"))
                                .w_full()
                                .child(kind.description()),
                        )
                })
        });
        div()
            .flex()
            .justify_center()
            .items_center()
            .w(size.width)
            .h(size.height)
            .child(
                div()
                    .debug_selector(move || format!("tree-level-{ix}-content"))
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(DESCRIPTION_GAP)
                    .child(self.render_add_box(at, cx))
                    .children(description),
            )
    }

    /// One of an inserted row's two add boxes, which say what the row can
    /// hold. A click makes the row one and shows its Row Settings page.
    fn render_choice_box(
        &self,
        ix: usize,
        id: usize,
        kind: LevelKind,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let slug = match kind {
            LevelKind::DataSources => "data-source",
            LevelKind::AiClassifiers => "ai-classifier",
            LevelKind::AiAnalysis => "ai-analysis",
        };
        add_box(
            theme::colors(cx),
            SharedString::from(format!("tree-choice-{ix}-{slug}")).into(),
            format!("tree-level-{ix}-add-{slug}"),
            kind.add_label(),
        )
        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
            this.choose_kind(id, kind, window, cx)
        }))
    }

    /// While editing rows, a handle at the right end of a row to drag it
    /// up or down by, centred on the row.
    fn render_drag_handle(
        &self,
        ix: usize,
        level: &Level,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        let dragged = DraggedRow {
            tree: cx.entity_id(),
            id: level.id,
        };
        row_control_slot().right(ROW_HANDLES_INSET).child(
            // Filled, so the dots don't show between the handle's bars.
            row_control(self.control_fill(level, cx), colors)
                .id(ElementId::NamedInteger(
                    "tree-drag-row".into(),
                    level.id as u64,
                ))
                .debug_selector(move || format!("tree-level-{ix}-drag-handle"))
                .role(Role::Button)
                .aria_label(SharedString::from(format!("Move {}", row_name(level))))
                .focusable()
                .cursor_grab()
                .on_drag(dragged, |row, _, _, cx| cx.new(|_| row.clone()))
                .child(
                    Icon::default()
                        .data(icons::DRAG_HANDLE)
                        .size(ROW_CONTROL_ICON_SIZE),
                ),
        )
    }

    /// While editing rows, the `n`th button from the top in the gap under
    /// the row at `ix`, `top` down from the top of what holds it, in the
    /// column of handles, that inserts a row in its place, `slot`: an add
    /// button's dashed frame. Next to an inserted row, whose band leaves
    /// half a gap, it overlaps the band. The first is "tree-level-<ix>-insert-below",
    /// and the others "tree-level-<ix>-insert-below-<n>".
    fn render_insert_button(
        &self,
        ix: usize,
        n: usize,
        slot: InsertSlot,
        top: Rems,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        let InsertSlot {
            id,
            below,
            out,
            label,
            ..
        } = slot;
        let frame = div()
            .absolute()
            .top(top)
            .right(ROW_HANDLES_INSET)
            .flex()
            .items_center()
            .justify_center()
            .size(ROW_CONTROL_SIZE)
            .rounded(ROW_CONTROL_RADIUS)
            .border_1()
            .border_color(colors.node_border)
            .bg(colors.node_background);
        add_style(frame, colors)
            .id(ElementId::NamedInteger(
                format!("tree-insert-row-{n}").into(),
                id as u64,
            ))
            .debug_selector(move || match n {
                0 => format!("tree-level-{ix}-insert-below"),
                n => format!("tree-level-{ix}-insert-below-{n}"),
            })
            .role(Role::Button)
            .aria_label(label)
            .focusable()
            .focus_visible(|style| style.border_color(colors.border_focused))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                // The button gives way to the new row's handle: the page
                // keeps the focus.
                window.focus(&this.focus_handle, cx);
                this.insert_level_beside(id, below, out, cx)
            }))
            .child(
                Icon::default()
                    .data(icons::ROW_INSERT)
                    .size(ROW_CONTROL_ICON_SIZE),
            )
    }

    /// While editing rows, a button right of a row's handle, or of where
    /// its handle would be, at the page's edge, that removes the row.
    fn render_remove_row_button(
        &self,
        ix: usize,
        level: &Level,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        let id = level.id;
        row_control_slot().right(ROW_CONTROLS_INSET).child(
            row_control(self.control_fill(level, cx), colors)
                .id(ElementId::NamedInteger("tree-remove-row".into(), id as u64))
                .debug_selector(move || format!("tree-level-{ix}-remove-row"))
                .role(Role::Button)
                .aria_label(SharedString::from(format!("Remove {}", row_name(level))))
                .focusable()
                .cursor_pointer()
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    // The page keeps the focus as the button goes.
                    window.focus(&this.focus_handle, cx);
                    this.remove_level(id, cx)
                }))
                .child(
                    Icon::default()
                        .data(icons::CLOSE)
                        .size(ROW_CONTROL_ICON_SIZE),
                ),
        )
    }

    /// The fill of the row `level`'s controls.
    fn control_fill(&self, level: &Level, cx: &App) -> Hsla {
        control_background(self.new_row_opacity(level.id, cx), theme::colors(cx))
    }

    /// Unless the rows are being edited, a button at the right end of every
    /// row, where a row's remove button is while they are, for a
    /// menu of the row's actions, opening under it towards the page: "Add
    /// Row Above" and "Add Row Below", which add a row to the row's sequence,
    /// on a row that starts a group of a set of tabs "Add Row Above Outside
    /// the Group" before them, and on one that ends it "Add Row Below
    /// Outside the Group" after them, which add a row next to the group's
    /// set, in the sequence that holds it (see [`Levels::insert_beside`]),
    /// those adding above disabled on a data sources row, then "Row Settings",
    /// which shows the Row Settings page, then "Group Row" and "Group From
    /// Here Down", which group the row, or it and the rows after it in its
    /// sequence (see [`Levels::add_group`]), "Group From Here Down" disabled
    /// where there is nothing under the row to group, as on the last row,
    /// and with two or more groups
    /// "Group Settings", which shows the Group Settings page of the group
    /// whose tab the row is on, and last "Remove Row", disabled where every
    /// way through the tabs wouldn't keep a data sources row and a row after
    /// it, and left out on a data sources row that can't go. While the
    /// pointer is over it or its menu is open, its row is highlighted.
    fn render_row_actions_button(
        &self,
        ix: usize,
        level: &Level,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        let id = level.id;
        // Set while true, and cleared only by the row that set it, as the
        // next row's button may report its start before this one its end.
        let track = |state: fn(&mut Self) -> &mut Option<usize>| {
            cx.listener(move |this: &mut Self, on: &bool, _, cx| {
                let state = state(this);
                if *on {
                    *state = Some(id);
                } else if *state == Some(id) {
                    *state = None;
                }
                cx.notify();
            })
        };
        let (on_hover, on_open_change) = (
            track(|this| &mut this.actions_hovered),
            track(|this| &mut this.actions_menu),
        );
        let button = row_control(self.control_fill(level, cx), colors)
            .id(ElementId::NamedInteger(
                "tree-row-actions".into(),
                level.id as u64,
            ))
            .debug_selector(move || format!("tree-level-{ix}-actions"))
            .role(Role::Button)
            .aria_label(SharedString::from(format!(
                "Actions for {}",
                row_name(level)
            )))
            .focusable()
            .cursor_pointer()
            .on_hover(on_hover)
            .child(
                Icon::default()
                    .data(icons::ELLIPSIS)
                    .size(ROW_CONTROL_ICON_SIZE),
            );
        let (workspace, focus) = (self.workspace.clone(), self.focus_handle.clone());
        let (tree, setup) = (cx.weak_entity(), self.setup.clone());
        // No row goes above the first, and the first stays, with a row
        // under it.
        let rows = setup.levels.read(cx);
        let (removable, grouped) = (rows.can_remove(id), rows.group_count() > 1);
        let down = rows.can_group_from_here_down(id);
        let edges = (rows.at_group_edge(id, false), rows.at_group_edge(id, true));
        let sources = level.kind == Some(LevelKind::DataSources);
        row_control_slot().right(ROW_CONTROLS_INSET).child(
            RowActionsButton {
                base: button,
                open: false,
            }
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu: PopupMenu, _, _| {
                let add = |label, below: bool, outside: bool| {
                    let tree = tree.clone();
                    menu_entry(label, None, focus.clone())
                        .disabled(!below && sources)
                        .on_click(move |_, _, cx| {
                            let out = usize::from(outside);
                            tree.update(cx, |tree, cx| {
                                tree.insert_level_beside(id, below, out, cx)
                            })
                            .ok();
                        })
                };
                let group = |label, down: bool| {
                    let tree = tree.clone();
                    menu_entry(label, None, focus.clone()).on_click(move |_, _, cx| {
                        tree.update(cx, |tree, cx| {
                            if down {
                                tree.group_from_here_down(id, cx)
                            } else {
                                tree.group_row(id, cx)
                            }
                        })
                        .ok();
                    })
                };
                let group_settings = {
                    let tree = tree.clone();
                    menu_entry(GROUP_SETTINGS_TITLE, None, focus.clone()).on_click(
                        move |_, window, cx| {
                            tree.update(cx, |tree, cx| {
                                let group = tree.setup.levels.read(cx).group_of_row(id);
                                if let Some(group) = group.map(|group| group.id) {
                                    tree.show_group_settings(group, window, cx)
                                }
                            })
                            .ok();
                        },
                    )
                };
                let (workspace, setup) = (workspace.clone(), setup.clone());
                let remove = {
                    let tree = tree.clone();
                    menu_entry("Remove Row", None, focus.clone())
                        .disabled(!removable)
                        .on_click(move |_, window, cx| {
                            tree.update(cx, |tree, cx| {
                                // The page keeps the focus as the "…"
                                // button, which had it, goes.
                                window.focus(&tree.focus_handle, cx);
                                tree.remove_level(id, cx)
                            })
                            .ok();
                        })
                };
                menu.when(edges.0, |menu| {
                    menu.item(add(ADD_ROW_ABOVE_OUTSIDE_LABEL, false, true))
                })
                .item(add("Add Row Above", false, false))
                .item(add("Add Row Below", true, false))
                .when(edges.1, |menu| {
                    menu.item(add(ADD_ROW_BELOW_OUTSIDE_LABEL, true, true))
                })
                .separator()
                .item(
                    menu_entry(ROW_SETTINGS_TITLE, None, focus.clone()).on_click(
                        move |_, window, cx| {
                            if let Some(workspace) =
                                workspace.as_ref().and_then(WeakEntity::upgrade)
                            {
                                let setup = setup.clone();
                                workspace.update(cx, |workspace, cx| {
                                    open_row_settings(workspace, setup, id, window, cx)
                                });
                            }
                        },
                    ),
                )
                .separator()
                .item(group(GROUP_ROW_LABEL, false))
                .item(group(GROUP_FROM_HERE_DOWN_LABEL, true).disabled(!down))
                .when(grouped, |menu| menu.item(group_settings))
                .when(removable || !sources, |menu| menu.separator().item(remove))
            })
            .on_open_change(on_open_change),
        )
    }
}
