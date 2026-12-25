//! Drawing the window: the title bar, the dock and the centre pane group.

use super::*;

impl Workspace {
    fn render_dock(&self, window: &Window, cx: &App) -> impl IntoElement + use<> {
        let dock = self.left_dock.read(cx);
        div()
            .id("left-dock")
            .debug_selector(|| "left-dock".into())
            .flex()
            .flex_none()
            .overflow_hidden()
            .child(self.left_dock.clone())
            .when(dock.visible_panel().is_some(), |container| {
                let size = dock.active_panel_size(window, cx).unwrap_or_default();
                container
                    .role(Role::Group)
                    .aria_label("Left Dock")
                    .w(size)
                    .min_w(dock.active_panel_min_size(window, cx))
                    // Give way when the window is too narrow, keeping the
                    // stored width for when it widens again.
                    .flex_shrink(1.)
            })
    }

    /// Zed's `PlatformTitleBar`: it moves the window, a double-click zooms
    /// it the platform's way, and on Windows and on Linux with client-side
    /// decorations it holds the window controls. On Linux and Windows the
    /// app's menus come first (see [`crate::application_menu`]). The
    /// window's title, if it has one, shows in its middle (see
    /// [`Workspace::set_title`]).
    fn render_title_bar(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        let background = if cfg!(target_os = "linux") && !window.is_window_active() {
            colors.title_bar_inactive_background
        } else {
            colors.title_bar_background
        };
        let supported = window.window_controls();
        let client_decorated = matches!(window.window_decorations(), Decorations::Client { .. });
        div()
            .id("title-bar")
            .flex()
            .flex_row()
            .items_center()
            .flex_none()
            .w_full()
            .h(TITLE_BAR_HEIGHT)
            .bg(background)
            .window_control_area(WindowControlArea::Drag)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|workspace, _, _, _| workspace.title_bar_should_move = true),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|workspace, _, _, _| workspace.title_bar_should_move = false),
            )
            .on_mouse_down_out(
                cx.listener(|workspace, _, _, _| workspace.title_bar_should_move = false),
            )
            .on_mouse_move(cx.listener(|workspace, _, window, _| {
                if workspace.title_bar_should_move {
                    workspace.title_bar_should_move = false;
                    window.start_window_move();
                }
            }))
            // Windows handles double-clicks on the caption itself.
            .when(cfg!(target_os = "macos"), |bar| {
                bar.on_click(|event, window, _| {
                    if event.click_count() == 2 {
                        window.titlebar_double_click();
                    }
                })
            })
            .when(
                cfg!(target_os = "linux") && supported.maximize && window.is_resizable(),
                |bar| {
                    bar.on_click(|event, window, _| {
                        if event.click_count() == 2 {
                            window.zoom_window();
                        }
                    })
                },
            )
            .when(
                cfg!(target_os = "linux") && client_decorated && supported.window_menu,
                |bar| {
                    bar.on_mouse_down(MouseButton::Right, |event, window, _| {
                        window.show_window_menu(event.position)
                    })
                },
            )
            .children(window_controls::left(window, cx))
            .when(application_menu::shown(cx), |bar| {
                bar.child(
                    div()
                        .flex_none()
                        .pl_2()
                        .child(self.application_menu.clone()),
                )
            })
            .child(
                div()
                    .flex_1()
                    .flex()
                    .justify_center()
                    .overflow_hidden()
                    .when_some(self.title.clone(), |space, title| {
                        space.child(
                            div()
                                .debug_selector(|| "title-bar-title".into())
                                .text_size(theme::TEXT_UI_SIZE)
                                .text_color(colors.text_muted)
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .child(title),
                        )
                    }),
            )
            .children(window_controls::right(window, cx))
    }
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut key_context = KeyContext::new_with_defaults();
        key_context.add("Workspace");
        let colors = theme::colors(cx);
        let this = cx.entity();

        let root = div()
            .key_context(key_context)
            .track_focus(&self.focus_handle)
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .font_family(theme::UI_FONT_FAMILY)
            .text_size(theme::UI_FONT_SIZE)
            .text_color(colors.text)
            .overflow_hidden()
            .on_action(
                cx.listener(|ws, _: &ToggleLeftDock, window, cx| ws.toggle_left_dock(window, cx)),
            )
            .on_action(
                cx.listener(|ws, _: &CloseActiveDock, window, cx| ws.close_active_dock(window, cx)),
            );
        self.add_workspace_actions_listeners(root, window, cx)
            // Zed's zoom, for every page at once: the agent panel, focused,
            // takes the first three itself.
            .on_action(|_: &IncreaseBufferFontSize, _, cx| {
                zoom::update_zoom(cx, |zoom| {
                    zoom.adjust_buffer_font_size(|size| size + ZOOM_STEP)
                })
            })
            .on_action(|_: &DecreaseBufferFontSize, _, cx| {
                zoom::update_zoom(cx, |zoom| {
                    zoom.adjust_buffer_font_size(|size| size - ZOOM_STEP)
                })
            })
            .on_action(|_: &ResetBufferFontSize, _, cx| {
                zoom::update_zoom(cx, Zoom::reset_buffer_font_size)
            })
            .on_action(|_: &ResetAllZoom, _, cx| zoom::update_zoom(cx, Zoom::reset_all))
            .on_action(cx.listener(|ws, _: &NewFile, window, cx| ws.new_file(window, cx)))
            // Only while the active item has never been saved to a file:
            // GPUI greys out a menu item no element on the focused path
            // handles, and its key does nothing.
            .when(self.can_save_active_item(cx), |root| {
                root.on_action(
                    cx.listener(|ws, _: &Save, window, cx| ws.save_active_item(window, cx)),
                )
                .on_action(
                    cx.listener(|ws, _: &SaveAs, window, cx| ws.save_active_item(window, cx)),
                )
            })
            .on_action(cx.listener(|ws, _: &CloseWindow, window, cx| {
                if ws.close_window(window, cx) {
                    window.remove_window();
                }
            }))
            // The Window menu's, as Zed's workspace handles them.
            .on_action(|_: &Minimize, window, _| window.minimize_window())
            .on_action(|_: &ZoomWindow, window, _| window.zoom_window())
            .on_action(
                cx.listener(|ws, _: &ReopenClosedItem, window, cx| {
                    ws.reopen_closed_item(window, cx)
                }),
            )
            .on_action(cx.listener(|ws, _: &CloseActiveItem, window, cx| {
                // With a dock panel focused, cmd-w closes the centre's active
                // item and leaves focus where it is.
                if ws.active_dock(window, cx).is_some() {
                    ws.active_pane
                        .update(cx, |pane, cx| pane.close_active_item(window, cx));
                } else {
                    cx.propagate();
                }
            }))
            .on_action(cx.listener(|ws, _: &CloseAllItemsAndPanes, window, cx| {
                ws.close_all(false, window, cx)
            }))
            .on_action(
                cx.listener(|ws, _: &CloseInactiveTabsAndPanes, window, cx| {
                    ws.close_all(true, window, cx)
                }),
            )
            .on_action(cx.listener(|ws, _: &ActivatePaneLeft, window, cx| {
                ws.activate_pane_in_direction(SplitDirection::Left, window, cx)
            }))
            .on_action(cx.listener(|ws, _: &ActivatePaneRight, window, cx| {
                ws.activate_pane_in_direction(SplitDirection::Right, window, cx)
            }))
            .on_action(cx.listener(|ws, _: &ActivatePaneUp, window, cx| {
                ws.activate_pane_in_direction(SplitDirection::Up, window, cx)
            }))
            .on_action(cx.listener(|ws, _: &ActivatePaneDown, window, cx| {
                ws.activate_pane_in_direction(SplitDirection::Down, window, cx)
            }))
            .on_action(cx.listener(|ws, _: &SwapPaneLeft, _, cx| {
                ws.swap_pane_in_direction(SplitDirection::Left, cx)
            }))
            .on_action(cx.listener(|ws, _: &SwapPaneRight, _, cx| {
                ws.swap_pane_in_direction(SplitDirection::Right, cx)
            }))
            .on_action(cx.listener(|ws, _: &SwapPaneUp, _, cx| {
                ws.swap_pane_in_direction(SplitDirection::Up, cx)
            }))
            .on_action(cx.listener(|ws, _: &SwapPaneDown, _, cx| {
                ws.swap_pane_in_direction(SplitDirection::Down, cx)
            }))
            .on_action(cx.listener(|ws, action: &ActivatePane, window, cx| {
                ws.activate_pane_at_index(action.0, window, cx)
            }))
            .when(application_menu::shown(cx), |root| {
                root.on_action(cx.listener(|ws, _: &OpenApplicationMenu, window, cx| {
                    ws.application_menu
                        .update(cx, |menu, cx| menu.open(0, window, cx))
                }))
            })
            .child(self.render_title_bar(window, cx))
            .child(
                div()
                    .id("workspace")
                    .relative()
                    .flex_1()
                    .w_full()
                    .flex()
                    .flex_row()
                    .overflow_hidden()
                    .bg(colors.background)
                    .border_t_1()
                    .border_color(colors.border)
                    .child(
                        canvas(
                            move |bounds, window, cx| {
                                this.update(cx, |workspace, cx| {
                                    if workspace.bounds != bounds {
                                        workspace.bounds = bounds;
                                        workspace.left_dock.update(cx, |dock, cx| {
                                            dock.clamp_panel_size(bounds.size.width, window, cx)
                                        });
                                    }
                                })
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .size_full(),
                    )
                    .on_drag_move(cx.listener(
                        |ws, event: &DragMoveEvent<DraggedDock>, window, cx| {
                            if ws.previous_dock_drag_coordinates != Some(event.event.position) {
                                ws.previous_dock_drag_coordinates = Some(event.event.position);
                                let size = event.event.position.x - ws.bounds.left();
                                ws.resize_left_dock(size, window, cx);
                            }
                        },
                    ))
                    .child(self.render_dock(window, cx))
                    .child(
                        div()
                            .id("center")
                            .flex()
                            .flex_1()
                            .size_full()
                            .overflow_hidden()
                            .child(self.center.render(cx)),
                    ),
            )
    }
}
