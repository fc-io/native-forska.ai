//! Drawing the panel: its toolbar, the empty thread, the messages and the composer.

use super::*;

impl AgentPanel {
    fn render_toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        let empty = self.entries.is_empty();
        let title = self.title();
        div()
            .id("agent-toolbar")
            .role(Role::Toolbar)
            .aria_label("Agent Panel Toolbar")
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .gap_2()
            .h(TOOLBAR_HEIGHT)
            .pl_2()
            .pr_1()
            .bg(colors.tab_bar_background)
            .border_b_1()
            .border_color(colors.border)
            .child(
                div()
                    .id("agent-thread-title")
                    .debug_selector(|| "agent-thread-title".into())
                    .role(Role::Label)
                    .aria_label(title.clone())
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(theme::TEXT_UI_SIZE)
                    .text_color(if empty {
                        colors.text_muted
                    } else {
                        colors.text
                    })
                    .child(title),
            )
            .child(
                icon_button("agent-new-thread", icons::PLUS, "New Thread", colors)
                    .debug_selector(|| "agent-new-thread".into())
                    .on_click(cx.listener(|this, _, window, cx| this.new_thread(window, cx))),
            )
    }

    fn render_empty_state(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        let questions = EXAMPLE_QUESTIONS.iter().enumerate().map(|(ix, question)| {
            div()
                .id(("agent-example", ix))
                .debug_selector(move || format!("agent-example-{ix}"))
                .role(Role::Button)
                .aria_label(*question)
                .w_full()
                .px_2()
                .py_1p5()
                .rounded_md()
                .border_1()
                .border_color(colors.border_variant)
                .text_size(theme::TEXT_UI_SM_SIZE)
                .text_color(colors.text)
                .cursor_pointer()
                .hover(|style| style.bg(colors.ghost_element_hover))
                .active(|style| style.bg(colors.ghost_element_active))
                .child(*question)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.send(question.to_string(), cx);
                    window.focus(&this.composer.focus_handle(cx), cx);
                }))
        });
        div()
            .id("agent-empty-state")
            .debug_selector(|| "agent-empty-state".into())
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .justify_center()
            .gap_3()
            .px_4()
            .py_4()
            .overflow_hidden()
            .child(
                div()
                    .text_size(theme::TEXT_UI_SIZE)
                    .text_color(colors.text)
                    .child("Ask about this project"),
            )
            .child(
                div()
                    .text_size(theme::TEXT_UI_SM_SIZE)
                    .text_color(colors.text_muted)
                    .child(
                        "Answers come from what the app holds: the 🔬 tree and its rows, the \
                         data sources, the prompts, the settings and the open files.",
                    ),
            )
            .child(
                div()
                    .id("agent-examples")
                    .role(Role::List)
                    .aria_label("Example questions")
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .children(questions),
            )
    }

    fn render_thread(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        div()
            .id("agent-thread")
            .debug_selector(|| "agent-thread".into())
            .role(Role::Log)
            .aria_label(THREAD_LABEL)
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(
                list(
                    self.list.clone(),
                    cx.processor(|this, ix: usize, window, cx| {
                        this.render_entry(ix, window, cx).into_any_element()
                    }),
                )
                .size_full()
                .pt_1(),
            )
            .vertical_scrollbar(&self.list)
    }

    fn render_entry(&self, ix: usize, _: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let colors = theme::colors(cx);
        let last = ix + 1 == self.entries.len();
        let Some(entry) = self.entries.get(ix) else {
            return Empty.into_any_element();
        };
        let base = div()
            .id(("agent-entry", ix))
            .debug_selector(move || format!("agent-entry-{ix}"))
            .role(Role::Group)
            .aria_label(entry.label())
            .w_full();
        match entry {
            // Zed's user message: a bordered box on the editor's background.
            ThreadEntry::User { text } => base
                .pt_2()
                .pb_3()
                .px_2()
                .child(
                    div()
                        .py_3()
                        .px_2()
                        .rounded_md()
                        .bg(colors.editor_background)
                        .border_1()
                        .border_color(colors.border)
                        .shadow_md()
                        .font_family(theme::BUFFER_FONT_FAMILY)
                        .text_size(zoom::zoom(cx).agent_buffer_font_size())
                        .text_color(colors.text)
                        .child(text.clone()),
                )
                .into_any_element(),
            // Zed's assistant message: Markdown, with no bubble.
            ThreadEntry::Assistant {
                text,
                markdown,
                state,
            } => {
                let streaming = matches!(state, AnswerState::Streaming { .. });
                let status = match state {
                    AnswerState::Streaming { thinking: true } => Some("Thinking…"),
                    AnswerState::Streaming { thinking: false } => Some("Generating…"),
                    AnswerState::Stopped => Some("Stopped"),
                    AnswerState::Done => None,
                };
                let reduce_motion = cx.reduce_motion();
                base.px_5()
                    .py_1p5()
                    .when(last, |entry| entry.pb_4())
                    .flex()
                    .flex_col()
                    .gap_2()
                    .text_size(theme::TEXT_UI_SIZE)
                    .text_color(colors.text)
                    .when(!text.is_empty(), |entry| {
                        entry.child(
                            TextView::new(markdown)
                                .style(markdown_style())
                                .stream_fade(streaming && !reduce_motion)
                                .selectable(true),
                        )
                    })
                    .children(status.map(|status| {
                        let label = div()
                            .id(("agent-status", ix))
                            .role(Role::Status)
                            .aria_label(status)
                            .text_size(theme::TEXT_UI_SM_SIZE)
                            .text_color(colors.text_muted)
                            .child(status);
                        if streaming && !reduce_motion {
                            label
                                .with_animation(
                                    ("agent-status-pulse", ix),
                                    Animation::new(PULSE)
                                        .repeat()
                                        .with_easing(pulsating_between(0.4, 1.)),
                                    |label, delta| label.opacity(delta),
                                )
                                .into_any_element()
                        } else {
                            label.into_any_element()
                        }
                    }))
                    .into_any_element()
            }
            // Zed's error callout, in the thread.
            ThreadEntry::Error { message } => base
                .px_2()
                .py_2()
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .p_2()
                        .rounded_md()
                        .bg(colors.error.opacity(0.08))
                        .border_1()
                        .border_color(colors.error.opacity(0.3))
                        .child(
                            Icon::default()
                                .data(icons::X_CIRCLE)
                                .size(theme::TEXT_UI_SIZE)
                                .text_color(colors.error)
                                .flex_none()
                                .mt(rems(0.125)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .min_w_0()
                                .child(
                                    div()
                                        .text_size(theme::TEXT_UI_SM_SIZE)
                                        .text_color(colors.text)
                                        .child("An Error Happened"),
                                )
                                .child(
                                    div()
                                        .text_size(theme::TEXT_UI_SM_SIZE)
                                        .text_color(colors.text_muted)
                                        .child(message.clone()),
                                ),
                        ),
                )
                .into_any_element(),
        }
    }

    fn render_composer(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        let generating = self.is_generating();
        let can_send = !self.composer_text(cx).trim().is_empty();
        // Zed's stop button is tinted with the error colour, and its send
        // button filled, in the accent colour, or muted with nothing to send.
        let send = if generating {
            icon_button("agent-stop", icons::STOP, STOP_LABEL, colors)
                .debug_selector(|| "agent-stop".into())
                .colors(
                    colors.error,
                    colors.error.opacity(0.15),
                    colors.error.opacity(0.25),
                )
                .on_click(cx.listener(|this, _, _, cx| this.stop(cx)))
        } else if can_send {
            icon_button("agent-send", icons::SEND, SEND_LABEL, colors)
                .debug_selector(|| "agent-send".into())
                .colors(
                    colors.text_accent,
                    colors.element_background,
                    colors.ghost_element_hover,
                )
                .on_click(cx.listener(|this, _, window, cx| this.chat(window, cx)))
        } else {
            icon_button("agent-send", icons::SEND, SEND_LABEL, colors)
                .debug_selector(|| "agent-send".into())
                .colors(
                    colors.icon_disabled,
                    colors.element_background,
                    colors.element_background,
                )
                .disabled()
        };
        div()
            .id("agent-composer")
            .debug_selector(|| "agent-composer".into())
            .flex()
            .flex_col()
            .flex_none()
            .gap_2()
            .px_2()
            .py_2()
            .bg(colors.editor_background)
            .when(!self.entries.is_empty(), |composer| {
                composer.border_t_1().border_color(colors.border)
            })
            .child(
                div()
                    .relative()
                    .child(textarea::auto_grow(&self.composer, |textarea| {
                        textarea
                            .appearance(false)
                            .aria_label(COMPOSER_LABEL)
                            .font_family(theme::BUFFER_FONT_FAMILY)
                            .text_size(zoom::zoom(cx).agent_buffer_font_size())
                    }))
                    .when(self.composer_text(cx).is_empty(), |this| {
                        this.child(composer_placeholder(cx))
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap_1()
                    .child(self.render_model_picker(cx))
                    .child(send),
            )
    }

    fn render_model_picker(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let label: SharedString = self
            .model
            .as_ref()
            .map_or("Select a Model".into(), |model| model.label.clone());
        let models = self.models.clone();
        let picked = self.model.as_ref().map(|model| model.id.clone());
        let panel = cx.weak_entity();
        ModelPickerButton {
            base: div().id("agent-model-picker"),
            label,
            open: false,
        }
        .dropdown_menu_with_anchor(Anchor::BottomRight, move |menu: PopupMenu, _, _| {
            models.iter().fold(menu, |menu, model| {
                let (id, panel) = (model.id.clone(), panel.clone());
                menu.item(
                    PopupMenuItem::new(model.label.clone())
                        .checked(picked.as_ref() == Some(&model.id))
                        .on_click(move |_, _, cx| {
                            panel.update(cx, |panel, cx| panel.pick_model(&id, cx)).ok();
                        }),
                )
            })
        })
    }
}

/// The answers' Markdown style: gpui-component's, with its table cells'
/// padding, `px_3`, set rather than left to it. Left unset, gpui-base sizes
/// a table's columns for 24px of padding, which `px_3` is only at the
/// 16px rem; set, it measures the padding at the panel's zoom, so that the
/// columns fit their text at any size.
fn markdown_style() -> TextViewStyle {
    TextViewStyle::default().table_cell(StyleRefinement::default().px_3())
}

/// The empty composer's [`PLACEHOLDER`], wrapped at the composer's width as
/// typed text is, as Zed's message editor wraps its placeholder.
/// gpui-component's own placeholder doesn't wrap: gpui-base's text element
/// shapes it a line at a time with no wrap width (`layout_lines`), so a
/// narrow panel cut it off. This one lies over the textarea, where its
/// text starts and in its font and colour, inside a default-size input's
/// padding; it has no hitbox, so clicks reach the textarea.
fn composer_placeholder(cx: &App) -> impl IntoElement {
    let size = gpui_kit::component::Size::Medium;
    div()
        .absolute()
        .inset_0()
        .overflow_hidden()
        .pt(size.input_py())
        .pl(size.input_px())
        .pr(size.input_px() + TEXTAREA_WRAP_MARGIN)
        .font_family(theme::BUFFER_FONT_FAMILY)
        .text_size(zoom::zoom(cx).agent_buffer_font_size())
        .line_height(TEXTAREA_LINE_HEIGHT)
        .text_color(cx.theme().muted_foreground)
        .child(
            div()
                .debug_selector(|| "agent-composer-placeholder".into())
                .child(PLACEHOLDER),
        )
}

impl Render for AgentPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme::colors(cx);
        let mut key_context = KeyContext::new_with_defaults();
        key_context.add("AgentPanel");
        let panel = div()
            .id("agent-panel")
            .key_context(key_context)
            .track_focus(&self.focus_handle)
            .role(Role::Group)
            .aria_label(PANEL_LABEL)
            .size_full()
            .flex()
            .flex_col()
            .bg(colors.panel_background)
            .on_action(cx.listener(|this, _: &NewThread, window, cx| this.new_thread(window, cx)))
            // Zed's agent panel zooms itself, its UI and buffer font sizes
            // together, rather than the pages; Reset All Zoom goes on to
            // the workspace.
            .on_action(|_: &IncreaseBufferFontSize, _, cx| {
                zoom::update_zoom(cx, |zoom| zoom.adjust_agent_font_sizes(ZOOM_STEP))
            })
            .on_action(|_: &DecreaseBufferFontSize, _, cx| {
                zoom::update_zoom(cx, |zoom| zoom.adjust_agent_font_sizes(-ZOOM_STEP))
            })
            .on_action(|_: &ResetBufferFontSize, _, cx| {
                zoom::update_zoom(cx, Zoom::reset_agent_font_sizes)
            })
            // The composer sends on enter (its `PressEnter`) and passes the
            // action on; taken here, it isn't typed as a new line too, even
            // with nothing to send.
            .on_action(|_: &text_input::Enter, _, _| {})
            // Zed's escape in the message editor: stop the answer.
            .on_action(cx.listener(|this, _: &text_input::Escape, _, cx| {
                if this.is_generating() {
                    this.stop(cx);
                } else {
                    cx.propagate();
                }
            }))
            .child(self.render_toolbar(cx))
            .map(|panel| {
                if self.entries.is_empty() {
                    panel.child(self.render_empty_state(cx))
                } else {
                    panel.child(self.render_thread(cx))
                }
            })
            .child(self.render_composer(cx));
        // The panel at its own zoom, its UI font size as its rem size.
        WithRemSize::new(zoom::zoom(cx).agent_ui_font_size())
            .size_full()
            .text_size(rems(1.))
            .child(panel)
    }
}
