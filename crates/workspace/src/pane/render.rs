//! Drawing the pane: its tabs, tab bar, buttons, menus and drop targets.

use super::*;

impl Pane {
    #[allow(clippy::too_many_arguments)]
    fn render_tab(
        &self,
        ix: usize,
        item: &dyn ItemHandle,
        detail: usize,
        pane_has_focus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let is_active = ix == self.active_item_index;
        let item_id = item.item_id();
        let len = self.items.len();
        let is_pinned = self.is_tab_pinned(ix);
        let is_permanent = item.is_permanent(cx);
        let label_text = item.tab_content_text(cx);
        let accessibility_label = item.tab_accessibility_label(cx);
        let label = item.tab_content(
            TabContentParams {
                detail: Some(detail),
                selected: is_active,
                deemphasized: !pane_has_focus,
            },
            window,
            cx,
        );
        // Zed's tooltip on the tab's content: an editor's full path.
        let label = match item.tab_tooltip_text(cx) {
            Some(tooltip) => div()
                .id(("tab-content", item_id.as_u64()))
                .child(label)
                .tooltip(move |window, cx| Tooltip::new(tooltip.clone()).build(window, cx))
                .into_any_element(),
            None => label,
        };
        // Zed's `render_item_indicator`, where Zed shows the dot for unsaved
        // changes: a dot that says what the item needs, and acts on a click.
        let start_slot = item.tab_indicator(cx).map(|tab_indicator| {
            let tooltip = tab_indicator.tooltip.clone();
            let item = item.boxed_clone();
            div()
                .id(("tab-indicator", item_id.as_u64()))
                .debug_selector(|| format!("tab-indicator-{label_text}"))
                .role(Role::Button)
                .aria_label(format!("{accessibility_label}: {}", tab_indicator.tooltip))
                .flex()
                .items_center()
                .justify_center()
                .size_full()
                .cursor_pointer()
                .child(indicator(tab_indicator.severity, cx))
                .tooltip(move |window, cx| Tooltip::new(tooltip.clone()).build(window, cx))
                .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                .on_click(move |_: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    item.tab_indicator_clicked(window, cx);
                })
                .into_any_element()
        });
        let position = if ix == 0 {
            TabPosition::First
        } else if ix == len - 1 {
            TabPosition::Last
        } else {
            TabPosition::Middle(ix.cmp(&self.active_item_index))
        };

        // Zed's end slot: the close button, shown on hover, or on a pinned
        // tab a pin, always shown, that unpins it. A permanent tab has
        // neither. Each is named after the tab, as a row of buttons all
        // called "Close Tab" is ambiguous out of context, as in a screen
        // reader's list.
        let end_slot = if is_permanent {
            None
        } else if is_pinned {
            Some(
                tab_button(("unpin-tab", item_id.as_u64()), icons::PIN, false, cx)
                    .role(Role::Button)
                    .aria_label(format!("Unpin {accessibility_label}"))
                    .debug_selector(|| format!("tab-unpin-{label_text}"))
                    .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                    .on_click(cx.listener(move |pane, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        pane.unpin_item(item_id, window, cx);
                    })),
            )
        } else {
            Some(
                tab_button(("close-tab", item_id.as_u64()), icons::CLOSE, true, cx)
                    .role(Role::Button)
                    .aria_label(format!("Close {accessibility_label}"))
                    .debug_selector(|| format!("tab-close-{label_text}"))
                    .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                    .on_click(cx.listener(move |pane, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        pane.close_item_by_id(item_id, window, cx);
                    })),
            )
        };

        let tab = Tab::new(ElementId::NamedInteger("tab".into(), item_id.as_u64()))
            .debug_selector(|| format!("tab-{label_text}"))
            .role(Role::Tab)
            .aria_label(accessibility_label)
            .aria_selected(is_active)
            .aria_position_in_set(ix + 1)
            .aria_size_of_set(len)
            .position(position)
            .selected(is_active)
            .on_click(cx.listener(move |pane, _: &ClickEvent, window, cx| {
                pane.activate_item(ix, true, true, window, cx);
            }))
            .on_aux_click(cx.listener(move |pane, event: &ClickEvent, window, cx| {
                // As in Zed, a middle click leaves a pinned tab open.
                if event.is_middle_click() && !is_pinned {
                    pane.close_item_by_id(item_id, window, cx);
                    cx.stop_propagation();
                }
            }))
            .when(!is_permanent, |tab| {
                tab.on_drag(
                    DraggedTab {
                        pane: cx.entity(),
                        item: item.boxed_clone(),
                        ix,
                        is_active,
                    },
                    |tab, _, _, cx| cx.new(|_| tab.clone()),
                )
            })
            .drag_over::<DraggedTab>(move |style, dragged_tab, _, cx| {
                let colors = theme::colors(cx);
                let style = style
                    .bg(colors.drop_target_background)
                    .border_color(colors.drop_target_border)
                    .border_0();
                if is_permanent {
                    // Nothing goes in front of it: a drop lands after it.
                    return style.border_r_2();
                }
                match ix.cmp(&dragged_tab.ix) {
                    Ordering::Less => style.border_l_2(),
                    Ordering::Greater => style.border_r_2(),
                    Ordering::Equal => style,
                }
            })
            .on_drop(
                cx.listener(move |pane, dragged_tab: &DraggedTab, window, cx| {
                    pane.drag_split_direction = None;
                    pane.handle_tab_drop(dragged_tab, ix, window, cx);
                }),
            )
            .start_slot(start_slot)
            .when_some(end_slot, |tab, end_slot| tab.end_slot(end_slot))
            .child(label);

        let pane = cx.entity().downgrade();
        let pane_focus = self.focus_handle.clone();
        let split_mode = self.split_menu_mode(cx);
        tab.context_menu(move |menu, _, _| {
            let on = |f: fn(&mut Pane, EntityId, &mut Window, &mut Context<Pane>)| {
                let pane = pane.clone();
                move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                    if let Some(pane) = pane.upgrade() {
                        pane.update(cx, |pane, cx| {
                            f(pane, item_id, window, cx);
                            // Leave focus in the pane, not on a closed item.
                            pane.focus(window, cx);
                        });
                    }
                }
            };
            let split = |direction: SplitDirection| {
                let pane = pane.clone();
                move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                    if let (Some(pane), Some(mode)) = (pane.upgrade(), split_mode) {
                        pane.update(cx, |pane, cx| {
                            if let Some(ix) = pane.index_for_item_id(item_id) {
                                pane.activate_item(ix, true, true, window, cx);
                            }
                            pane.split(direction, mode, window, cx);
                        });
                    }
                }
            };
            let entry = |label: &'static str, action: Box<dyn Action>| {
                menu_entry(label, Some(action), pane_focus.clone())
            };
            let split_entry = |label: &'static str, direction: SplitDirection| {
                let action = split_mode.map(|mode| split_action(direction, mode));
                menu_entry(label, action, pane_focus.clone())
                    .disabled(split_mode.is_none())
                    .on_click(split(direction))
            };
            let menu = menu
                .action_context(pane_focus.clone())
                // As in Zed, "Close" closes a pinned tab too.
                .item(
                    entry("Close", Box::new(CloseActiveItem))
                        .disabled(is_permanent)
                        .on_click(on(|pane, id, window, cx| {
                            pane.close_item_by_id(id, window, cx)
                        })),
                )
                .item(
                    entry("Close Others", Box::new(CloseOtherItems))
                        .disabled(len == 1)
                        .on_click(on(|pane, id, window, cx| {
                            pane.close_other_items(Some(id), window, cx)
                        })),
                )
                .separator()
                .item(
                    entry("Close Left", Box::new(CloseItemsToTheLeft))
                        .disabled(ix == 0)
                        .on_click(on(|pane, id, window, cx| {
                            pane.close_items_to_the_side(Some(id), Side::Left, window, cx)
                        })),
                )
                .item(
                    entry("Close Right", Box::new(CloseItemsToTheRight))
                        .disabled(ix + 1 == len)
                        .on_click(on(|pane, id, window, cx| {
                            pane.close_items_to_the_side(Some(id), Side::Right, window, cx)
                        })),
                )
                .separator()
                .item(
                    entry("Close All", Box::new(CloseAllItems))
                        .on_click(on(|pane, _, window, cx| pane.close_all_items(window, cx))),
                );
            // Zed's pin entries, after the close ones. A permanent tab
            // can't be unpinned.
            let menu = match (is_permanent, is_pinned) {
                (true, _) => menu,
                (false, true) => menu.separator().item(
                    entry("Unpin Tab", Box::new(TogglePinTab)).on_click(on(Pane::unpin_item)),
                ),
                (false, false) => menu
                    .separator()
                    .item(entry("Pin Tab", Box::new(TogglePinTab)).on_click(on(Pane::pin_item))),
            };
            menu.separator()
                .item(split_entry("Split Right", SplitDirection::Right))
                .item(split_entry("Split Left", SplitDirection::Left))
                .item(split_entry("Split Up", SplitDirection::Up))
                .item(split_entry("Split Down", SplitDirection::Down))
        })
    }

    fn render_tab_bar_drop_target(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let pane_id = cx.entity_id();
        div()
            .id("tab-bar-drop-target")
            .debug_selector(move || format!("pane-{pane_id}-tab-bar-drop-target"))
            .min_w_6()
            .h(TAB_CONTAINER_HEIGHT)
            .flex_grow(1.)
            .drag_over::<DraggedTab>(|style, _, _, cx| {
                style.bg(theme::colors(cx).drop_target_background)
            })
            .on_drop(cx.listener(|pane, dragged_tab: &DraggedTab, window, cx| {
                pane.drag_split_direction = None;
                let end = pane.items.len();
                pane.handle_tab_drop(dragged_tab, end, window, cx);
            }))
            .on_click(cx.listener(|_, event: &ClickEvent, window, cx| {
                if event.click_count() == 2 {
                    window.dispatch_action(Box::new(NewProject), cx);
                }
            }))
    }

    fn render_tab_bar_buttons(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        let pane_focus = self.focus_handle.clone();
        let split_mode = self.split_menu_mode(cx);
        let new_menu_focus = pane_focus.clone();
        let pane = cx.entity().downgrade();
        let on_open_change = move |open: &bool, _: &mut Window, cx: &mut App| {
            let open = *open;
            pane.update(cx, |pane, cx| {
                pane.tab_bar_menu_open = open;
                cx.notify();
            })
            .ok();
        };
        let pane_id = cx.entity_id();
        // Labelled with Zed's tooltips for these buttons.
        let split_button = TabBarButton::new("split", icons::SPLIT)
            .role(Role::Button)
            .aria_label("Split Pane")
            .debug_selector(move || format!("pane-{pane_id}-split-button"))
            .disabled(split_mode.is_none());
        div()
            .id("tab-bar-buttons")
            .debug_selector(move || format!("pane-{pane_id}-tab-bar-buttons"))
            .flex()
            .flex_none()
            .items_center()
            .gap_1()
            .px(px(6.))
            .border_b_1()
            .border_l_1()
            .border_color(colors.border)
            .child(
                TabBarButton::new("plus", icons::PLUS)
                    .role(Role::Button)
                    .aria_label("New…")
                    .debug_selector(move || format!("pane-{pane_id}-new-button"))
                    .dropdown_menu_with_anchor(Anchor::TopRight, move |menu: PopupMenu, _, _| {
                        menu.action_context(new_menu_focus.clone())
                            .item(action_entry(
                                "Create New Project…",
                                Box::new(NewProject),
                                &new_menu_focus,
                            ))
                    })
                    .on_open_change(on_open_change.clone()),
            )
            .map(|bar| match split_mode {
                None => bar.child(split_button),
                Some(mode) => bar.child(
                    split_button
                        .dropdown_menu_with_anchor(
                            Anchor::TopRight,
                            move |menu: PopupMenu, _, _| {
                                let entry = |label, direction| {
                                    action_entry(label, split_action(direction, mode), &pane_focus)
                                };
                                menu.action_context(pane_focus.clone())
                                    .item(entry("Split Right", SplitDirection::Right))
                                    .item(entry("Split Left", SplitDirection::Left))
                                    .item(entry("Split Up", SplitDirection::Up))
                                    .item(entry("Split Down", SplitDirection::Down))
                            },
                        )
                        .on_open_change(on_open_change),
                ),
            })
    }

    fn render_tab_bar(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        let pane_has_focus = self.has_focus(window, cx);
        let details = tab_details(&self.items, cx);
        let mut unpinned_tabs: Vec<AnyElement> = self
            .items
            .iter()
            .zip(details)
            .enumerate()
            .map(|(ix, (item, detail))| {
                self.render_tab(ix, item.as_ref(), detail, pane_has_focus, window, cx)
                    .into_any_element()
            })
            .collect();
        let pinned_tabs: Vec<AnyElement> = unpinned_tabs.drain(..self.pinned_tab_count).collect();
        // Zed's single-row tab bar: the pinned tabs stay put while the others
        // scroll, with a border between them once they have scrolled.
        let pinned_tabs = (!pinned_tabs.is_empty()).then(|| {
            let scroll = &self.tab_bar_scroll_handle;
            let scrolled = scroll.offset().x < px(0.) && scroll.max_offset().x > px(2.);
            let active_unpinned = self.active_item_index >= self.pinned_tab_count;
            div()
                .id("pinned-tabs")
                .flex()
                .flex_row()
                .flex_none()
                .children(pinned_tabs)
                .when(scrolled, |tabs| {
                    let tabs = tabs.border_color(colors.border);
                    if active_unpinned {
                        tabs.border_r_2()
                    } else {
                        tabs.border_r_1()
                    }
                })
        });
        let unpinned_tabs = div()
            .id("unpinned-tabs")
            .flex()
            .flex_row()
            .w_full()
            .overflow_x_scroll()
            .track_scroll(&self.tab_bar_scroll_handle)
            .children(unpinned_tabs)
            .child(self.render_tab_bar_drop_target(cx));
        div()
            .id("tab-bar")
            .flex()
            .flex_none()
            .w_full()
            .h(TAB_CONTAINER_HEIGHT)
            .bg(colors.tab_bar_background)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .h_full()
                    .overflow_x_hidden()
                    // The bar's bottom border, which the active tab covers.
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .left_0()
                            .size_full()
                            .border_b_1()
                            .border_color(colors.border),
                    )
                    .child(
                        div()
                            .id("tabs")
                            .role(Role::TabList)
                            .aria_label("Tabs")
                            .aria_orientation(Orientation::Horizontal)
                            .flex()
                            .flex_row()
                            .w_full()
                            .children(pinned_tabs)
                            .child(unpinned_tabs),
                    ),
            )
            .when(pane_has_focus || self.tab_bar_menu_open, |bar| {
                bar.child(self.render_tab_bar_buttons(cx))
            })
    }
}

/// The action behind a split in `mode`, for the split menus.
fn split_action(direction: SplitDirection, mode: SplitMode) -> Box<dyn Action> {
    match (mode, direction) {
        (SplitMode::MovePane, SplitDirection::Left) => Box::new(SplitAndMoveLeft),
        (SplitMode::MovePane, SplitDirection::Right) => Box::new(SplitAndMoveRight),
        (SplitMode::MovePane, SplitDirection::Up) => Box::new(SplitAndMoveUp),
        (SplitMode::MovePane, SplitDirection::Down) => Box::new(SplitAndMoveDown),
        (_, SplitDirection::Left) => Box::new(SplitLeft),
        (_, SplitDirection::Right) => Box::new(SplitRight),
        (_, SplitDirection::Up) => Box::new(SplitUp),
        (_, SplitDirection::Down) => Box::new(SplitDown),
    }
}

/// A menu row with the label and, like Zed's, the action's whole key
/// binding on the right (see [`binding_label`]). gpui-component's own rows
/// show only a binding's first keystroke.
pub fn menu_entry(
    label: &'static str,
    action: Option<Box<dyn Action>>,
    focus: FocusHandle,
) -> PopupMenuItem {
    PopupMenuItem::element(move |window, cx| {
        let binding = action
            .as_ref()
            .and_then(|action| {
                window.highest_precedence_binding_for_action_in(action.as_ref(), &focus)
            })
            .map(|binding| binding_label(&binding));
        div()
            .flex()
            .flex_1()
            .items_center()
            .justify_between()
            .gap_4()
            .child(label)
            .children(binding.map(|binding| {
                div()
                    .text_size(theme::TEXT_UI_SM_SIZE)
                    .text_color(theme::colors(cx).text_muted)
                    .child(binding)
            }))
    })
}

/// A menu row that dispatches `action` to the pane.
fn action_entry(
    label: &'static str,
    action: Box<dyn Action>,
    focus: &FocusHandle,
) -> PopupMenuItem {
    let focus = focus.clone();
    menu_entry(label, Some(action.boxed_clone()), focus.clone()).on_click(move |_, window, cx| {
        window.focus(&focus, cx);
        window.dispatch_action(action.boxed_clone(), cx);
    })
}

impl Render for Pane {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut key_context = KeyContext::new_with_defaults();
        key_context.add("Pane");
        if self.items.is_empty() {
            key_context.add("EmptyPane");
        }
        let colors = theme::colors(cx);
        let pane_id = cx.entity_id();

        div()
            .flex()
            .flex_col()
            .key_context(key_context)
            .track_focus(&self.focus_handle)
            .size_full()
            .flex_none()
            .overflow_hidden()
            .on_action(cx.listener(|pane, _: &CloseActiveItem, window, cx| {
                pane.close_active_item(window, cx)
            }))
            .on_action(cx.listener(|pane, _: &CloseOtherItems, window, cx| {
                pane.close_other_items(None, window, cx)
            }))
            .on_action(cx.listener(|pane, _: &CloseItemsToTheLeft, window, cx| {
                pane.close_items_to_the_side(None, Side::Left, window, cx)
            }))
            .on_action(cx.listener(|pane, _: &CloseItemsToTheRight, window, cx| {
                pane.close_items_to_the_side(None, Side::Right, window, cx)
            }))
            .on_action(
                cx.listener(|pane, _: &CloseAllItems, window, cx| pane.close_all_items(window, cx)),
            )
            .on_action(cx.listener(|pane, _: &ActivatePreviousItem, window, cx| {
                pane.activate_previous_item(window, cx)
            }))
            .on_action(cx.listener(|pane, _: &ActivateNextItem, window, cx| {
                pane.activate_next_item(window, cx)
            }))
            .on_action(cx.listener(|pane, _: &ActivateLastItem, window, cx| {
                let last = pane.items.len().saturating_sub(1);
                pane.activate_item(last, true, true, window, cx)
            }))
            .on_action(cx.listener(|pane, action: &ActivateItem, window, cx| {
                let ix = action.0.min(pane.items.len().saturating_sub(1));
                pane.activate_item(ix, true, true, window, cx)
            }))
            .on_action(
                cx.listener(|pane, _: &TogglePinTab, window, cx| pane.toggle_pin_tab(window, cx)),
            )
            .on_action(
                cx.listener(|pane, _: &UnpinAllTabs, window, cx| pane.unpin_all_tabs(window, cx)),
            )
            .on_action(
                cx.listener(|pane, _: &SwapItemLeft, window, cx| pane.swap_item_left(window, cx)),
            )
            .on_action(
                cx.listener(|pane, _: &SwapItemRight, window, cx| pane.swap_item_right(window, cx)),
            )
            .on_action(cx.listener(|pane, _: &SplitLeft, window, cx| {
                pane.split(SplitDirection::Left, SplitMode::ClonePane, window, cx)
            }))
            .on_action(cx.listener(|pane, _: &SplitRight, window, cx| {
                pane.split(SplitDirection::Right, SplitMode::ClonePane, window, cx)
            }))
            .on_action(cx.listener(|pane, _: &SplitUp, window, cx| {
                pane.split(SplitDirection::Up, SplitMode::ClonePane, window, cx)
            }))
            .on_action(cx.listener(|pane, _: &SplitDown, window, cx| {
                pane.split(SplitDirection::Down, SplitMode::ClonePane, window, cx)
            }))
            .on_action(cx.listener(|pane, _: &SplitAndMoveLeft, window, cx| {
                pane.split(SplitDirection::Left, SplitMode::MovePane, window, cx)
            }))
            .on_action(cx.listener(|pane, _: &SplitAndMoveRight, window, cx| {
                pane.split(SplitDirection::Right, SplitMode::MovePane, window, cx)
            }))
            .on_action(cx.listener(|pane, _: &SplitAndMoveUp, window, cx| {
                pane.split(SplitDirection::Up, SplitMode::MovePane, window, cx)
            }))
            .on_action(cx.listener(|pane, _: &SplitAndMoveDown, window, cx| {
                pane.split(SplitDirection::Down, SplitMode::MovePane, window, cx)
            }))
            .on_key_down(cx.listener(|_, event: &KeyDownEvent, window, cx| {
                // Escape cancels a tab drag, like Zed's `menu::Cancel`.
                if event.keystroke.key == "escape" && cx.stop_active_drag(window) {
                    cx.stop_propagation();
                }
            }))
            .when(self.active_item().is_some(), |pane| {
                pane.child(self.render_tab_bar(window, cx))
            })
            .child(
                div()
                    .id("pane-content")
                    .debug_selector(move || format!("pane-{pane_id}-content"))
                    .flex_1()
                    .relative()
                    .group("pane-content")
                    .overflow_hidden()
                    .on_drag_move::<DraggedTab>(cx.listener(Self::handle_drag_move))
                    .map(|content| match self.active_item() {
                        Some(item) => content
                            .role(Role::TabPanel)
                            .aria_label(item.tab_accessibility_label(cx))
                            .flex()
                            .flex_col()
                            .size_full()
                            // Every page at the pages' zoom; the tab bar
                            // above stays as it is.
                            .child(
                                zoom::zoomed_page(cx)
                                    .flex()
                                    .flex_col()
                                    .child(item.to_any_view()),
                            ),
                        None => content.size_full().on_click(cx.listener(
                            |_, event: &ClickEvent, window, cx| {
                                if event.click_count() == 2 {
                                    window.dispatch_action(Box::new(NewProject), cx);
                                }
                            },
                        )),
                    })
                    .child(
                        // Where a dropped tab will go: the half it splits
                        // off, or the whole pane to move into it.
                        div()
                            .invisible()
                            .absolute()
                            .bg(colors.drop_target_background)
                            .group_drag_over::<DraggedTab>("pane-content", |style| style.visible())
                            .on_drop(cx.listener(|pane, dragged_tab: &DraggedTab, window, cx| {
                                let ix = pane.active_item_index;
                                pane.handle_tab_drop(dragged_tab, ix, window, cx);
                            }))
                            .map(|overlay| {
                                let half = relative(0.5);
                                match self.drag_split_direction {
                                    None => overlay.top_0().right_0().bottom_0().left_0(),
                                    Some(SplitDirection::Up) => {
                                        overlay.top_0().left_0().right_0().h(half)
                                    }
                                    Some(SplitDirection::Down) => {
                                        overlay.left_0().bottom_0().right_0().h(half)
                                    }
                                    Some(SplitDirection::Left) => {
                                        overlay.top_0().left_0().bottom_0().w(half)
                                    }
                                    Some(SplitDirection::Right) => {
                                        overlay.top_0().bottom_0().right_0().w(half)
                                    }
                                }
                            }),
                    ),
            )
    }
}

impl Render for DraggedTab {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let label = self.item.tab_content(
            TabContentParams {
                detail: None,
                selected: false,
                deemphasized: false,
            },
            window,
            cx,
        );
        Tab::new("dragged-tab")
            .selected(self.is_active)
            .font_family(theme::UI_FONT_FAMILY)
            .text_size(theme::TEXT_UI_SIZE)
            .child(label)
    }
}
