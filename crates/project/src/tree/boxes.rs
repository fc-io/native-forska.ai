//! A row's boxes: the chosen ones, the add box and plus button, and an
//! analysis's or a human classification's buttons.

use super::*;

/// The height of a human classification box's line under its name: a line
/// of its text, as GPUI spaces lines by default.
const BOX_LINE_HEIGHT: Rems = rems(0.75 * 1.618);

/// What a box's eye, cog wheel and "…" menu show: an analysis's pages, or a
/// human classification box's.
#[derive(Clone, Copy)]
enum BoxPages {
    Analysis(Analysis),
    Human(HumanKind),
}

impl BoxPages {
    fn name(self) -> &'static str {
        match self {
            Self::Analysis(analysis) => analysis.name(),
            Self::Human(kind) => kind.name(),
        }
    }

    fn show_label(self) -> &'static str {
        match self {
            Self::Analysis(analysis) => analysis.show_label(),
            Self::Human(kind) => kind.show_label(),
        }
    }

    fn settings_label(self) -> &'static str {
        match self {
            Self::Analysis(analysis) => analysis.settings_label(),
            Self::Human(kind) => kind.settings_label(),
        }
    }

    fn remove_label(self) -> &'static str {
        match self {
            Self::Analysis(_) => REMOVE_ANALYSIS_LABEL,
            Self::Human(_) => REMOVE_HUMAN_LABEL,
        }
    }
}

/// What a level's line of boxes shows, laid out in `size` at `rem_size`:
/// the boxes chosen, and the records the row receives and keeps, which the
/// boxes of Count records and Deduplicate count.
pub(super) struct ChosenLine {
    pub(super) chosen: Vec<Chosen>,
    pub(super) counts: RecordCounts,
    pub(super) size: Size<Pixels>,
    pub(super) rem_size: Pixels,
}

impl TreeItem {
    /// A level's chosen boxes, then its plus button, on one line centred
    /// in `size`, at `rem_size`: as many boxes as fit beside the plus, the
    /// last of them standing for the rest, which stack under it. Where the
    /// boxes end up anchors the arrows; a stack's leave from its bottom.
    /// While editing rows the plus is hidden, its place kept so the boxes
    /// stay put.
    pub(super) fn render_chosen_line(
        &self,
        at: RowRef,
        line: ChosenLine,
        anchors: Rc<RefCell<Anchors>>,
        cx: &mut Context<Self>,
    ) -> Div {
        let ChosenLine {
            chosen,
            counts,
            size,
            rem_size,
        } = line;
        let RowRef { ix, .. } = at;
        let shown = boxes_shown(chosen.len(), size.width, rem_size);
        let stacked = chosen.len() - shown;
        let stack_offset = STACK_OFFSET.to_pixels(rem_size);
        let record = move |bounds: Vec<Bounds<Pixels>>, _: &mut Window, _: &mut App| {
            let mut boxes: Vec<_> = bounds.into_iter().take(shown).collect();
            if stacked > 0
                && let Some(last) = boxes.last_mut()
            {
                last.size.height += stack_offset;
            }
            anchors.borrow_mut().rows.insert(ix, boxes);
        };
        let boxes: Vec<AnyElement> = chosen
            .into_iter()
            .take(shown)
            .enumerate()
            .map(|(n, chosen)| {
                let more = (n + 1 == shown && stacked > 0).then_some(stacked);
                self.render_chosen_box(at, n, chosen, more, counts, cx)
                    .into_any_element()
            })
            .collect();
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
                    .gap(CHOSEN_GAP)
                    .on_children_prepainted(record)
                    .children(boxes)
                    .child(if self.editing_rows {
                        div().flex_none().size(ADD_BUTTON_SIZE).into_any_element()
                    } else {
                        self.render_add_button(at, cx).into_any_element()
                    }),
            )
    }

    /// An empty box with a big plus and the level's add label, which opens
    /// the level's page.
    pub(super) fn render_add_box(
        &self,
        at: RowRef,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let RowRef { ix, kind, .. } = at;
        add_box(
            theme::colors(cx),
            ElementId::NamedInteger("tree-add".into(), ix as u64),
            format!("tree-level-{ix}-add"),
            kind.add_label(),
        )
        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.add(at, window, cx)))
    }

    /// The add box shrunk to a plus-minus sign, right of a level's boxes.
    fn render_add_button(&self, at: RowRef, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let RowRef { ix, kind, .. } = at;
        let colors = theme::colors(cx);
        let frame = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(ADD_BUTTON_SIZE)
            .rounded(NODE_RADIUS)
            .border_1()
            .border_color(colors.node_border)
            .bg(colors.node_background);
        add_style(frame, colors)
            .id(ElementId::NamedInteger("tree-add-button".into(), ix as u64))
            .debug_selector(move || format!("tree-level-{ix}-add-button"))
            .role(Role::Button)
            .aria_label(kind.edit_label())
            .focusable()
            .focus_visible(|style| style.border_color(colors.border_focused))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.add(at, window, cx)))
            .child(
                Icon::default()
                    .data(icons::PLUS_MINUS)
                    .size(ADD_BUTTON_ICON_SIZE),
            )
    }

    /// What a level's page has chosen (see [`chosen`]).
    pub(super) fn chosen(&self, at: RowRef, cx: &App) -> Vec<Chosen> {
        chosen(at.kind, at.id, &self.setup, cx)
    }

    /// Takes a box's choice back on its level's page: switches the source
    /// off, leaves the prompt out of the row, or leaves the row with no
    /// analysis.
    fn unchoose(&mut self, at: RowRef, key: &SharedString, cx: &mut Context<Self>) {
        match at.kind {
            LevelKind::DataSources => self
                .setup
                .data_sources
                .update(cx, |sources, cx| sources.disable(at.id, key, cx)),
            LevelKind::AiClassifiers => self
                .setup
                .ai_classifiers
                .update(cx, |prompts, cx| prompts.exclude(at.id, key, cx)),
            LevelKind::HumanClassifiers => self
                .setup
                .human_classifiers
                .update(cx, |humans, cx| humans.set(at.id, None, cx)),
            LevelKind::AiAnalysis => self
                .setup
                .analyses
                .update(cx, |analyses, cx| analyses.set(at.id, None, cx)),
        }
    }

    /// Something chosen on the level's page: a box with its name, and over
    /// its top right corner, shown on hover, a button that takes it out.
    /// With `more` boxes that don't fit after it, one outline under it
    /// stands for them, and it says how many there are under its name. An
    /// analysis's box has its square buttons under its name (see
    /// [`Self::render_analysis_buttons`]), but one that shows counts has
    /// those of the records its row receives and keeps, `received` (see
    /// [`Analysis::box_counts`]), and opens its settings page.
    fn render_chosen_box(
        &self,
        at: RowRef,
        n: usize,
        chosen: Chosen,
        more: Option<usize>,
        received: RecordCounts,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let RowRef { ix, kind, .. } = at;
        let colors = theme::colors(cx);
        let Chosen {
            key,
            name,
            analysis,
            human,
            range,
        } = chosen;
        // A prompt's box, on an AI Classifier row, opens its page, and the
        // box of an analysis that shows counts its settings page; the other
        // analyses' buttons open their pages.
        let counted = analysis.filter(|analysis| analysis.shows_counts());
        let opens = kind == LevelKind::AiClassifiers || counted.is_some();
        let open = key.clone();
        let more = more.map(|count| SharedString::from(kind.more_label(count)));
        let counts: Vec<(Option<&'static str>, SharedString)> = counted
            .map(|analysis| analysis.box_counts(received))
            .unwrap_or_default()
            .into_iter()
            .map(|(label, count)| (label, format_count(count).into()))
            .collect();
        let pages = match (analysis, human) {
            (Some(analysis), _) if !analysis.shows_counts() => Some(BoxPages::Analysis(analysis)),
            (_, Some(kind)) => Some(BoxPages::Human(kind)),
            _ => None,
        };
        let buttons = pages.map(|pages| self.render_box_buttons(at, n, pages, cx));
        // A human classification box says under its name how many of its
        // records are decided, or of their conflicts settled, and a data
        // source's the records it imports for the row.
        let line = human
            .and_then(|_| {
                let setup = &self.setup;
                let humans = setup.human_classifiers.read(cx);
                let (human, decided) = (humans.human(at.id)?.clone(), humans.decided(at.id));
                let above = human_classifiers::judges_above(setup, at.id, cx);
                let articles = received_articles(setup, at.id, cx);
                Some(human_classifiers::count_line(
                    &human, &decided, &above, &articles,
                ))
            })
            .map(SharedString::from)
            .or(range);
        // The stack is painted first, under the box. The button is the
        // box's sibling, painted after it, not its child: GPUI paints an
        // element's border over its children, and the box's corner must not
        // show through the button.
        div()
            .relative()
            .flex_none()
            .group(NODE_GROUP)
            .when(more.is_some(), |this| {
                this.child(
                    div()
                        .debug_selector(move || format!("tree-level-{ix}-node-{n}-stack"))
                        .absolute()
                        .top(STACK_OFFSET)
                        .left(STACK_INSET)
                        .right(STACK_INSET)
                        .h(NODE_HEIGHT)
                        .rounded(NODE_RADIUS)
                        .border(NODE_BORDER)
                        .border_color(colors.node_border)
                        .bg(colors.node_background),
                )
            })
            .child(
                node_box(colors)
                    .id(SharedString::from(format!("tree-node-{ix}-{key}")))
                    .debug_selector(move || format!("tree-level-{ix}-node-{n}"))
                    .role(if opens { Role::Button } else { Role::Group })
                    .aria_label(name.clone())
                    .when(opens, |this| {
                        this.focusable()
                            .cursor_pointer()
                            .focus_visible(|style| style.border_color(colors.border_focused))
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                match counted {
                                    Some(analysis) => {
                                        this.show_analysis_settings(at, analysis, window, cx)
                                    }
                                    None => this.open_prompt(at, open.clone(), window, cx),
                                }
                            }))
                    })
                    .when_some(more.clone(), |this, more| this.aria_description(more))
                    .when_some(line.clone(), |this, line| this.aria_description(line))
                    .when(!counts.is_empty(), |this| {
                        let lines: Vec<String> = counts
                            .iter()
                            .map(|(label, count)| match label {
                                Some(label) => format!("{label}: {count}"),
                                None => format!("{count} records"),
                            })
                            .collect();
                        this.aria_description(SharedString::from(lines.join(", ")))
                    })
                    .flex_col()
                    .gap_1()
                    .px_3()
                    .text_color(colors.text)
                    .hover(|style| style.border_color(colors.node_hover_border))
                    .child(
                        div()
                            .debug_selector(move || format!("tree-level-{ix}-node-{n}-label"))
                            .w_full()
                            .text_center()
                            .line_clamp(NODE_NAME_LINES)
                            .text_ellipsis()
                            .child(name.clone()),
                    )
                    .when_some(line, |this, line| {
                        // The line's parts, " · " apart, whole: one that
                        // doesn't fit wraps out of sight rather than being
                        // cut, as a screening's reviewers do, which its page
                        // and the description above still say.
                        let parts: Vec<String> = line
                            .split(" \u{b7} ")
                            .enumerate()
                            .map(|(k, part)| match k {
                                0 => part.to_string(),
                                _ => format!("\u{b7} {part}"),
                            })
                            .collect();
                        this.child(
                            div()
                                .debug_selector(move || format!("tree-level-{ix}-node-{n}-line"))
                                .w_full()
                                .h(BOX_LINE_HEIGHT)
                                .overflow_hidden()
                                .flex()
                                .flex_wrap()
                                .justify_center()
                                .gap_x_1()
                                .line_height(BOX_LINE_HEIGHT)
                                .text_size(theme::TEXT_UI_SM_SIZE)
                                .text_color(colors.text_muted)
                                .children(
                                    parts
                                        .into_iter()
                                        .map(|part| div().max_w_full().truncate().child(part)),
                                ),
                        )
                    })
                    .when_some(more, |this, more| {
                        this.child(
                            div()
                                .debug_selector(move || format!("tree-level-{ix}-node-{n}-more"))
                                .w_full()
                                .text_center()
                                .text_size(theme::TEXT_UI_SM_SIZE)
                                .text_color(colors.text_muted)
                                .child(more),
                        )
                    })
                    .when(!counts.is_empty(), |this| {
                        let lines = counts.into_iter().enumerate().map(|(k, (label, count))| {
                            div()
                                .debug_selector(move || {
                                    format!("tree-level-{ix}-node-{n}-count-{k}")
                                })
                                .flex()
                                .gap_1()
                                .when_some(label, |line, label| {
                                    line.text_size(theme::TEXT_UI_SM_SIZE)
                                        .child(div().text_color(colors.text_muted).child(label))
                                })
                                .child(div().font_weight(FontWeight::SEMIBOLD).child(count))
                        });
                        this.child(
                            div()
                                .debug_selector(move || format!("tree-level-{ix}-node-{n}-count"))
                                .w_full()
                                .flex()
                                .flex_col()
                                .items_center()
                                .children(lines),
                        )
                    })
                    .when_some(buttons, |this, buttons| this.gap_2().child(buttons)),
            )
            .child(
                div()
                    .id(SharedString::from(format!("tree-node-remove-{ix}-{key}")))
                    .debug_selector(move || format!("tree-level-{ix}-node-{n}-remove"))
                    .role(Role::Button)
                    .aria_label(SharedString::from(format!("Remove {name}")))
                    .focusable()
                    // Centred on the box's top right corner.
                    .absolute()
                    .top(-REMOVE_BUTTON_SIZE / 2.)
                    .right(-REMOVE_BUTTON_SIZE / 2.)
                    .flex()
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
                    .group_hover(NODE_GROUP, |style| style.opacity(1.))
                    .hover(|style| style.opacity(1.).text_color(colors.text))
                    .focus_visible(|style| style.opacity(1.).border_color(colors.border_focused))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        // The box under the button would take the click
                        // too, and open its page.
                        cx.stop_propagation();
                        this.unchoose(at, &key, cx)
                    }))
                    .child(Icon::default().data(icons::CLOSE).size(REMOVE_ICON_SIZE)),
            )
    }

    /// An Analysis or transformation box's or a human classification box's
    /// square buttons, side by side under its name: an eye that shows its
    /// page, a cog wheel that shows its settings page, and a "…" button
    /// whose menu does the same, for a human classification box shows its
    /// page at random too, or takes it out of the row.
    fn render_box_buttons(
        &self,
        at: RowRef,
        n: usize,
        pages: BoxPages,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let RowRef { ix, id, .. } = at;
        let colors = theme::colors(cx);
        let button = |name: &'static str, icon, label: SharedString| {
            node_button(
                ElementId::NamedInteger(format!("tree-node-{name}").into(), id as u64),
                icon,
                label,
                colors,
            )
            .debug_selector(move || format!("tree-level-{ix}-node-{n}-{name}"))
        };
        let show = button("show", icons::EYE, pages.show_label().into()).on_click(cx.listener(
            move |this, _: &ClickEvent, window, cx| this.show_pages(at, pages, false, window, cx),
        ));
        let settings = button("settings", icons::SETTINGS, pages.settings_label().into()).on_click(
            cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.show_pages(at, pages, true, window, cx)
            }),
        );
        let actions = button(
            "actions",
            icons::ELLIPSIS,
            format!("Actions for {}", pages.name()).into(),
        );
        let (tree, focus) = (cx.weak_entity(), self.focus_handle.clone());
        let actions = RowActionsButton {
            base: actions,
            open: false,
        }
        .dropdown_menu_with_anchor(Anchor::TopLeft, move |menu: PopupMenu, _, _| {
            type Action = fn(&mut TreeItem, RowRef, BoxPages, &mut Window, &mut Context<TreeItem>);
            let entry = |label, action: Action| {
                let tree = tree.clone();
                menu_entry(label, None, focus.clone()).on_click(move |_, window, cx| {
                    tree.update(cx, |tree, cx| action(tree, at, pages, window, cx))
                        .ok();
                })
            };
            let menu = menu.item(entry(pages.show_label(), |tree, at, pages, window, cx| {
                tree.show_pages(at, pages, false, window, cx)
            }));
            // A human classification box's page at random, a record at a
            // time.
            let menu = match pages {
                BoxPages::Human(kind) => menu
                    .item(entry(kind.at_random_label(), |tree, at, _, window, cx| {
                        tree.show_at_random(at, window, cx)
                    })),
                BoxPages::Analysis(_) => menu,
            };
            menu.item(entry(
                pages.settings_label(),
                |tree, at, pages, window, cx| tree.show_pages(at, pages, true, window, cx),
            ))
            .separator()
            .item(entry(
                pages.remove_label(),
                |tree, at, pages, window, cx| {
                    // The page keeps the focus as the "…" button, which had
                    // it, goes.
                    window.focus(&tree.focus_handle, cx);
                    tree.unchoose(at, &pages.name().into(), cx)
                },
            ))
        });
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(NODE_BUTTON_GAP)
            .child(show)
            .child(settings)
            .child(actions)
    }

    /// Opens the page of the prompt whose id is `id` in the row `at`, an AI
    /// Classifier row, or shows the open one.
    fn open_prompt(
        &mut self,
        at: RowRef,
        id: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (Some(workspace), Some(prompts)) =
            (self.workspace.clone(), self.setup.prompts(at.kind).cloned())
        else {
            return;
        };
        let RowRef { id: row, kind, .. } = at;
        // After this update: activating the page deactivates this tab.
        window.defer(cx, move |window, cx| {
            workspace
                .update(cx, |workspace, cx| {
                    let shown = id.clone();
                    workspace.show_or_add_item(
                        move |page: &PromptPage| {
                            *page.id() == shown && page.row() == row && page.kind() == kind
                        },
                        move |window, cx| PromptPage::new(id, row, kind, prompts, window, cx),
                        window,
                        cx,
                    )
                })
                .ok();
        });
    }

    /// Makes the inserted row `id` a `kind` row, as its Row Settings page
    /// does, and shows that page, the type picked.
    pub(super) fn choose_kind(
        &mut self,
        id: usize,
        kind: LevelKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.setup
            .levels
            .update(cx, |levels, cx| levels.set_kind(id, kind, cx));
        // After this update: activating the page deactivates this tab.
        if let Some(workspace) = self.workspace.clone() {
            let setup = self.setup.clone();
            window.defer(cx, move |window, cx| {
                workspace
                    .update(cx, |workspace, cx| {
                        open_row_settings(workspace, setup, id, window, cx)
                    })
                    .ok();
            });
        }
    }

    /// Reports a click on a level's add box or plus button, and opens the
    /// row's level page or shows the open one.
    fn add(&mut self, at: RowRef, window: &mut Window, cx: &mut Context<Self>) {
        cx.emit(at.kind.add_event());
        self.open_level_page(at, window, cx);
    }

    /// Opens the row's level page or shows the open one, as its plus button
    /// does.
    fn open_level_page(&mut self, at: RowRef, window: &mut Window, cx: &mut Context<Self>) {
        self.in_workspace(window, cx, move |workspace, setup, window, cx| {
            open_level_page(workspace, at.kind, at.id, setup, window, cx)
        });
    }

    /// Shows the page of the box of the row `at`, as its eye button does,
    /// or with `settings`, its settings page, as its cog wheel does: the
    /// open one, or a new one.
    fn show_pages(
        &mut self,
        at: RowRef,
        pages: BoxPages,
        settings: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.in_workspace(window, cx, move |workspace, setup, window, cx| {
            let row = at.id;
            match (pages, settings) {
                (BoxPages::Analysis(analysis), false) => {
                    open_analysis_page(workspace, setup, row, analysis, window, cx)
                }
                (BoxPages::Analysis(analysis), true) => {
                    open_analysis_settings(workspace, setup, row, analysis, window, cx)
                }
                (BoxPages::Human(_), false) => {
                    open_human_page(workspace, setup, row, None, window, cx)
                }
                (BoxPages::Human(_), true) => {
                    open_human_settings(workspace, setup, row, window, cx)
                }
            }
        });
    }

    /// Shows the page of the human classification box of the row `at` at
    /// random, as its "…" menu's item does: the open one, or a new one.
    fn show_at_random(&mut self, at: RowRef, window: &mut Window, cx: &mut Context<Self>) {
        self.in_workspace(window, cx, move |workspace, setup, window, cx| {
            open_human_page(
                workspace,
                setup,
                at.id,
                Some(HumanView::AtRandom),
                window,
                cx,
            )
        });
    }

    /// Shows the settings page of `analysis`, which the row `at` runs, as
    /// its box's cog wheel does: the open one, or a new one.
    fn show_analysis_settings(
        &mut self,
        at: RowRef,
        analysis: Analysis,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.in_workspace(window, cx, move |workspace, setup, window, cx| {
            open_analysis_settings(workspace, setup, at.id, analysis, window, cx)
        });
    }

    /// Runs `open` on the workspace with the setup, after this update:
    /// activating the page it opens deactivates this tab.
    fn in_workspace(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
        open: impl FnOnce(&mut Workspace, ProjectSetup, &mut Window, &mut Context<Workspace>) + 'static,
    ) {
        if let Some(workspace) = self.workspace.clone() {
            let setup = self.setup.clone();
            window.defer(cx, move |window, cx| {
                workspace
                    .update(cx, |workspace, cx| open(workspace, setup, window, cx))
                    .ok();
            });
        }
    }
}
