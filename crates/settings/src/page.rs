//! The Settings and Project Settings pages, and the actions that open them.

use super::*;

/// Handles Open Settings and Open Project Settings on every workspace.
pub fn init(cx: &mut App) {
    cx.observe_new(|workspace: &mut Workspace, _, _| {
        workspace
            .register_action(|workspace, _: &OpenSettings, window, cx| {
                open_settings(workspace, SettingsScope::User, window, cx)
            })
            .register_action(|workspace, _: &OpenProjectSettings, window, cx| {
                open_settings(workspace, SettingsScope::Project, window, cx)
            });
    })
    .detach();
}

/// Zed's Open Settings and Open Project Settings: the page for `scope`,
/// opened in the active pane or shown where it is open.
pub fn open_settings(
    workspace: &mut Workspace,
    scope: SettingsScope,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    workspace.show_or_add_item(
        |page: &SettingsPage| page.scope() == scope,
        |window, cx| SettingsPage::new(scope, window, cx),
        window,
        cx,
    );
}

type ModelSelect = SelectState<SearchableVec<Model>>;

/// The label of Settings' switch for [`UserSettings::continue_playing`].
pub const CONTINUE_PLAYING_LABEL: &str = "Continue playing on open";

pub struct SettingsPage {
    scope: SettingsScope,
    focus_handle: FocusHandle,
    user: Entity<UserSettings>,
    providers: Entity<Providers>,
    project: Entity<ProjectSettings>,
    /// The project page's model selects, one for each role.
    model_selects: Vec<(ModelRole, Entity<ModelSelect>)>,
    _subscriptions: Vec<Subscription>,
}

impl SettingsPage {
    pub fn new(scope: SettingsScope, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let SettingsStore {
            user,
            providers,
            project,
        } = SettingsStore::get(cx);
        let mut subscriptions = vec![
            cx.observe(&user, |_, _, cx| cx.notify()),
            cx.observe(&providers, |_, _, cx| cx.notify()),
            cx.observe(&project, |_, _, cx| cx.notify()),
        ];
        let roles: &[ModelRole] = match scope {
            SettingsScope::User => &[],
            SettingsScope::Project => &ModelRole::ALL,
        };
        let model_selects = roles.iter().map(|&role| {
            let (models, picked) = {
                let project = project.read(cx);
                let picked = project
                    .model(role)
                    .and_then(|id| project.models().iter().position(|model| &model.id == id));
                (project.models().to_vec(), picked)
            };
            let select = cx.new(|cx| {
                SelectState::new(
                    SearchableVec::new(models),
                    picked.map(|row| IndexPath::default().row(row)),
                    window,
                    cx,
                )
            });
            let project = project.downgrade();
            subscriptions.push(cx.subscribe(
                &select,
                move |_, _, event: &SelectEvent<SearchableVec<Model>>, cx| {
                    let SelectEvent::Confirm(Some(id)) = event else {
                        return;
                    };
                    project
                        .update(cx, |project, cx| project.set_model(role, id.clone(), cx))
                        .ok();
                },
            ));
            (role, select)
        });
        let model_selects = model_selects.collect();
        Self {
            scope,
            focus_handle: cx.focus_handle(),
            user,
            providers,
            project,
            model_selects,
            _subscriptions: subscriptions,
        }
    }

    pub fn scope(&self) -> SettingsScope {
        self.scope
    }

    /// The user's settings the Settings page edits.
    pub fn user(&self) -> &Entity<UserSettings> {
        &self.user
    }

    /// The providers the Settings page lists.
    pub fn providers(&self) -> &Entity<Providers> {
        &self.providers
    }

    /// The project settings the Project Settings page edits.
    pub fn project(&self) -> &Entity<ProjectSettings> {
        &self.project
    }

    /// Settings' Projects section: a heading over a row with the switch
    /// that turns [`UserSettings::continue_playing`] on and off, its label
    /// and what it does on its left.
    fn render_projects(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        let on = self.user.read(cx).continue_playing;
        let user = self.user.downgrade();
        let switch = div()
            .id("continue-playing-enabled")
            .debug_selector(|| "continue-playing-enabled".into())
            .role(Role::Switch)
            .aria_label(CONTINUE_PLAYING_LABEL)
            .aria_toggled(if on { Toggled::True } else { Toggled::False })
            .focusable()
            .flex_none()
            .rounded_full()
            .cursor_pointer()
            .on_click(move |_, _, cx| {
                user.update(cx, |user, cx| user.set_continue_playing(!on, cx))
                    .ok();
            })
            .child(list_page::render_switch(
                "continue-playing".into(),
                on,
                colors,
            ));
        div()
            .debug_selector(|| "projects-settings".into())
            .flex()
            .flex_col()
            .gap_2()
            .child(list_page::section_heading("Projects", None, colors))
            .child(
                list_page::group_rows("projects-settings-list".into(), "Projects", colors).child(
                    div()
                        .debug_selector(|| "continue-playing".into())
                        .flex()
                        .items_center()
                        .gap_3()
                        .px_3()
                        .py_2()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap_0p5()
                                .child(div().text_color(colors.text).child(CONTINUE_PLAYING_LABEL))
                                .child(
                                    div()
                                        .text_size(theme::TEXT_UI_SM_SIZE)
                                        .text_color(colors.text_muted)
                                        .child(
                                            "A project that was playing when it closed plays \
                                             again when it opens.",
                                        ),
                                ),
                        )
                        .child(switch),
                ),
            )
    }

    /// Settings' Providers section: a heading with the "Add Provider" button
    /// on its right, then a row for each provider with its kind, a switch
    /// to turn it on or off, its details and its buttons.
    fn render_providers(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        let providers = self.providers.read(cx).providers().to_vec();
        let last = providers.len().saturating_sub(1);
        let rows: Vec<AnyElement> = providers
            .into_iter()
            .enumerate()
            .map(|(ix, provider)| {
                self.render_provider(ix, provider, ix == last, cx)
                    .into_any_element()
            })
            .collect();
        div()
            .debug_selector(|| "providers".into())
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_start()
                    .justify_between()
                    .gap_3()
                    .child(list_page::section_heading(
                        "Providers",
                        Some("Open a provider to update its settings and manage its models."),
                        colors,
                    ))
                    .child(list_page::header_button(
                        "add-provider-button",
                        "Add Provider",
                        colors,
                    )),
            )
            .child(
                list_page::group_rows("providers-list".into(), "Providers", colors).children(rows),
            )
    }

    fn render_provider(
        &self,
        ix: usize,
        provider: Provider,
        last: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        let providers = self.providers.downgrade();
        let id = provider.id.clone();
        let switch = div()
            .id(ElementId::NamedInteger(
                "provider-enabled".into(),
                ix as u64,
            ))
            .debug_selector(move || format!("provider-{ix}-enabled"))
            .role(Role::Switch)
            .aria_label(SharedString::from(format!("{} enabled", provider.label)))
            .aria_toggled(if provider.enabled {
                Toggled::True
            } else {
                Toggled::False
            })
            .focusable()
            .flex_none()
            .rounded_full()
            .cursor_pointer()
            .on_click(move |_, _, cx| {
                providers
                    .update(cx, |providers, cx| providers.toggle(&id, cx))
                    .ok();
            })
            .child(list_page::render_switch(
                format!("provider-{ix}").into(),
                provider.enabled,
                colors,
            ));
        let details: Vec<AnyElement> = provider
            .details
            .iter()
            .map(|(key, value)| {
                div()
                    .w(relative(0.5))
                    .min_w_0()
                    .flex()
                    .gap_1()
                    .pr_3()
                    .child(div().flex_none().text_color(colors.text_muted).child(*key))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_color(colors.text)
                            .child(value.clone()),
                    )
                    .into_any_element()
            })
            .collect();
        let buttons: Vec<AnyElement> = ["Open", "Test", "Sync Models", "Remove"]
            .into_iter()
            .map(|label| {
                list_page::text_button(
                    SharedString::from(format!("provider-{ix}-{label}")),
                    label,
                    colors,
                )
                .into_any_element()
            })
            .collect();
        div()
            .id(ElementId::NamedInteger("provider".into(), ix as u64))
            .debug_selector(move || format!("provider-{ix}"))
            .role(Role::Group)
            .aria_label(provider.label.clone())
            .flex()
            .flex_col()
            .gap_2()
            .px_3()
            .py_2()
            .when(!last, |row| {
                row.border_b_1().border_color(colors.border_variant)
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_color(colors.text)
                            .child(provider.label.clone()),
                    )
                    .child(
                        div()
                            .flex_none()
                            .px_1p5()
                            .rounded(rems(0.25))
                            .bg(colors.element_background)
                            .text_size(theme::TEXT_UI_SM_SIZE)
                            .text_color(colors.text_muted)
                            .child(provider.kind.clone()),
                    )
                    .child(div().flex_1())
                    .child(switch),
            )
            .child(
                div()
                    .debug_selector(move || format!("provider-{ix}-details"))
                    .flex()
                    .flex_wrap()
                    .gap_y_1()
                    .text_size(theme::TEXT_UI_SM_SIZE)
                    .children(details),
            )
            .when_some(provider.error.clone(), |row, error| {
                row.child(
                    div()
                        .text_size(theme::TEXT_UI_SM_SIZE)
                        .text_color(colors.text_muted)
                        .child(error),
                )
            })
            .child(div().flex().gap_1().children(buttons))
    }

    /// A Project Settings section for a model role: its heading over
    /// "Using model:" and a select of the models.
    fn render_model_section(
        role: ModelRole,
        models: &Entity<ModelSelect>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let colors = theme::colors(cx);
        let name = role.name();
        div()
            .debug_selector(move || name.into())
            .flex()
            .flex_col()
            .gap_2()
            .child(list_page::section_heading(role.title(), None, colors))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_3()
                    .py_2()
                    .rounded(rems(0.375))
                    .border_1()
                    .border_color(colors.border_variant)
                    .child(
                        div()
                            .debug_selector(move || format!("{name}-label"))
                            .flex_none()
                            .text_color(colors.text)
                            .child("Using model:"),
                    )
                    .child(
                        div()
                            .debug_selector(move || format!("{name}-model"))
                            .flex_1()
                            .min_w_0()
                            .child(select::button(
                                Select::new(models)
                                    .accessibility_label(format!("{}: using model", role.title()))
                                    .placeholder("Pick a model"),
                                colors,
                            )),
                    ),
            )
    }
}

impl Focusable for SettingsPage {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Item for SettingsPage {
    fn tab_content_text(&self, _: &App) -> SharedString {
        self.scope.title().into()
    }

    fn can_split(&self) -> bool {
        true
    }

    fn clone_on_split(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<Entity<Self>> {
        let scope = self.scope;
        Some(cx.new(|cx| Self::new(scope, window, cx)))
    }
}

impl Render for SettingsPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme::colors(cx);
        let sections: Vec<AnyElement> = match self.scope {
            SettingsScope::User => vec![
                self.render_projects(cx).into_any_element(),
                self.render_providers(cx).into_any_element(),
            ],
            SettingsScope::Project => self
                .model_selects
                .clone()
                .iter()
                .map(|(role, select)| {
                    Self::render_model_section(*role, select, cx).into_any_element()
                })
                .collect(),
        };
        div()
            .id("settings-page")
            .track_focus(&self.focus_handle)
            .size_full()
            .child(list_page::render_page(
                match self.scope {
                    SettingsScope::User => "settings",
                    SettingsScope::Project => "project-settings",
                },
                self.scope.title(),
                Some(self.scope.summary().into()),
                None,
                sections,
                colors,
            ))
    }
}
