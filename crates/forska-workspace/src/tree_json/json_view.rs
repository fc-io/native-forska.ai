//! A 🔬 page's JSON view: the code editor and the error under it.

use super::*;

/// A 🔬 page's layout as JSON, in a code editor, which the page shows in
/// its levels' place while its `{}` button is pressed.
pub struct JsonView {
    layout: Entity<TreeLayout>,
    state: Entity<EditorState>,
    /// The 🔬 page showing the view, which is open while the page is in a
    /// pane.
    page: EntityId,
    /// The workspace whose panes are watched for whether the page is in
    /// one.
    workspace: Option<WeakEntity<Workspace>>,
    _observe_workspace: Option<Subscription>,
    _subscriptions: [Subscription; 3],
}

impl JsonView {
    /// A view on `layout`'s text for the 🔬 page `page`, with its cursor at
    /// the start. The page is in one of `workspace`'s panes, if it is
    /// given; otherwise, the view is open once the page is added to one
    /// (see [`Self::added_to_workspace`]).
    pub fn new(
        layout: Entity<TreeLayout>,
        page: EntityId,
        workspace: Option<WeakEntity<Workspace>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let text = layout.read(cx).text().clone();
        let value = text.read(cx).text().to_string();
        let state = cx.new(|cx| {
            EditorState::new(window, cx)
                .language("json")
                .tab_size(TabSize {
                    tab_size: JSON_TAB_SIZE,
                    hard_tabs: false,
                })
                .soft_wrap(false)
                .line_number(true)
                .default_value(value)
        });
        let subscriptions = [
            // Typed here: to the text, which the layout takes in.
            cx.subscribe_in(&state, window, |this, state, event: &InputEvent, _, cx| {
                if let InputEvent::Change = event {
                    let (value, origin) = (state.read(cx).text().clone(), state.entity_id());
                    let text = this.layout.read(cx).text().clone();
                    text.update(cx, |text, cx| text.update_from_editor(&value, origin, cx));
                }
            }),
            // Written elsewhere: in another view, or from the layout.
            cx.subscribe_in(
                &text,
                window,
                |this, text, event: &BufferEvent, window, cx| {
                    if let BufferEvent::Edited { origin, edits } = event
                        && *origin != Some(this.state.entity_id())
                    {
                        let value = text.read(cx).text().clone();
                        this.state.update(cx, |state, cx| {
                            editor::apply_buffer_edits(state, &value, edits, window, cx)
                        });
                    }
                },
            ),
            // Whether the text applies.
            cx.observe(&layout, |_, _, cx| cx.notify()),
        ];
        let id = cx.entity_id();
        cx.on_release(move |this, cx| {
            this.layout
                .update(cx, |layout, cx| layout.set_view_open(id, false, cx))
        })
        .detach();
        let mut view = Self {
            layout,
            state,
            page,
            workspace: None,
            _observe_workspace: None,
            _subscriptions: subscriptions,
        };
        if let Some(workspace) = workspace {
            view.watch(workspace, cx);
        }
        view
    }

    /// A second view on the same text for the 🔬 page `page`, a split's
    /// clone, at the same selection and scroll position, as a split editor
    /// is.
    pub fn split(&self, page: EntityId, window: &mut Window, cx: &mut App) -> Entity<Self> {
        let (selection, scroll) = {
            let state = self.state.read(cx);
            (state.selected_range(), state.scroll_offset())
        };
        let layout = self.layout.clone();
        cx.new(|cx| {
            let view = Self::new(layout, page, None, window, cx);
            view.state.update(cx, |state, cx| {
                state.set_selected_range(selection, cx);
                state.set_scroll_offset(scroll, cx);
            });
            view
        })
    }

    /// The layout the view shows.
    pub fn layout(&self) -> &Entity<TreeLayout> {
        &self.layout
    }

    /// gpui-component's state for the view's editor: its text, cursor and
    /// scroll.
    pub fn state(&self) -> &Entity<EditorState> {
        &self.state
    }

    /// The text the view shows.
    pub fn text(&self, cx: &App) -> String {
        self.state.read(cx).text().to_string()
    }

    /// Takes in that the view's 🔬 page was added to one of `workspace`'s
    /// panes.
    pub fn added_to_workspace(&mut self, workspace: &Workspace, cx: &mut Context<Self>) {
        self.watch(workspace.weak_handle(), cx);
    }

    /// Watches `workspace`'s panes, which notify it as tabs come and go,
    /// for whether the page is still in one, which it is now: a tab moved
    /// to another pane stays open, and a closed one is kept to reopen.
    fn watch(&mut self, workspace: WeakEntity<Workspace>, cx: &mut Context<Self>) {
        if self.workspace.is_none() {
            self._observe_workspace = workspace
                .upgrade()
                .map(|entity| cx.observe(&entity, |this, _, cx| this.update_open(cx)));
            self.workspace = Some(workspace);
        }
        let id = cx.entity_id();
        self.layout
            .update(cx, |layout, cx| layout.set_view_open(id, true, cx));
    }

    /// Tells the layout whether the page is in one of the workspace's panes.
    fn update_open(&mut self, cx: &mut Context<Self>) {
        let (id, page) = (cx.entity_id(), self.page);
        let open = self
            .workspace
            .as_ref()
            .and_then(WeakEntity::upgrade)
            .is_some_and(|workspace| {
                workspace
                    .read(cx)
                    .panes()
                    .iter()
                    .any(|pane| pane.read(cx).items().any(|item| item.item_id() == page))
            });
        self.layout
            .update(cx, |layout, cx| layout.set_view_open(id, open, cx));
    }
}

impl Focusable for JsonView {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.state.read(cx).focus_handle(cx)
    }
}

impl Render for JsonView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme::colors(cx);
        let error = self.layout.read(cx).error().cloned();
        div()
            .id("tree-json")
            .debug_selector(|| "tree-json".into())
            .size_full()
            .flex()
            .flex_col()
            .bg(colors.editor_background)
            .child(
                editor::render_code_editor(&self.state, JSON_LABEL.into(), cx)
                    .flex_1()
                    .min_h_0(),
            )
            .when_some(error, |view, error| {
                let message = SharedString::from(format!("Not applied: {error}"));
                view.child(
                    div()
                        .id("tree-json-error")
                        .debug_selector(|| "tree-json-error".into())
                        .role(Role::Status)
                        .aria_label(message.clone())
                        .flex_none()
                        .px_3()
                        .py_1()
                        .border_t_1()
                        .border_color(colors.border)
                        .text_size(theme::TEXT_UI_SM_SIZE)
                        .text_color(colors.error)
                        .child(message),
                )
            })
    }
}
