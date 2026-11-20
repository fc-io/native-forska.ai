//! A level's page: the page an add box or plus button opens for its row.

use super::*;

/// Shows the page of `kind` for the row `row`, as its add box does: the
/// open one, in the active pane first, else a new one after the active
/// pane's active tab.
pub fn open_level_page(
    workspace: &mut Workspace,
    kind: LevelKind,
    row: usize,
    setup: ProjectSetup,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    workspace.show_or_add_item(
        |page: &LevelPage| page.kind == kind && page.row == row,
        |window, cx| LevelPage::new(kind, row, setup, window, cx),
        window,
        cx,
    );
}

/// A level's page, opened from its add box. The Data Source page lists the
/// data sources to switch on, the AI Classifier page the prompts the row
/// includes and new ones to write, the Human classification page the kinds
/// of box, of which the row holds one, and the Analysis or transformation
/// page the analyses, of which the row runs one at a time.
pub struct LevelPage {
    kind: LevelKind,
    /// The id of the row whose add box opened it.
    row: usize,
    setup: ProjectSetup,
    focus_handle: FocusHandle,
    _observe: [Subscription; 4],
}

impl LevelPage {
    pub fn new(
        kind: LevelKind,
        row: usize,
        setup: ProjectSetup,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        if kind == LevelKind::AiClassifiers {
            setup
                .ai_classifiers
                .update(cx, |classifiers, cx| classifiers.ensure_draft(window, cx));
        }
        Self {
            kind,
            row,
            _observe: [
                cx.observe(&setup.data_sources, |_, _, cx| cx.notify()),
                cx.observe(&setup.ai_classifiers, |_, _, cx| cx.notify()),
                cx.observe(&setup.human_classifiers, |_, _, cx| cx.notify()),
                cx.observe(&setup.analyses, |_, _, cx| cx.notify()),
            ],
            setup,
            focus_handle: cx.focus_handle(),
        }
    }

    pub fn kind(&self) -> LevelKind {
        self.kind
    }

    /// The id of the row the page is for.
    pub fn row(&self) -> usize {
        self.row
    }
}

impl EventEmitter<DataSourcesPageEvent> for LevelPage {}

impl Focusable for LevelPage {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Item for LevelPage {
    fn tab_content_text(&self, _: &App) -> SharedString {
        self.kind.page_title().into()
    }

    fn can_split(&self) -> bool {
        true
    }

    fn clone_on_split(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<Entity<Self>> {
        let (kind, row, setup) = (self.kind, self.row, self.setup.clone());
        Some(cx.new(|cx| Self::new(kind, row, setup, window, cx)))
    }
}

impl Render for LevelPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = div()
            .id("level-page")
            .track_focus(&self.focus_handle)
            .size_full()
            .bg(theme::colors(cx).editor_background);
        match self.kind {
            LevelKind::DataSources => page.child(data_sources::render_page(
                &self.setup.data_sources,
                self.row,
                &self.focus_handle,
                window,
                cx,
            )),
            LevelKind::AiClassifiers => page.child(ai_classifiers::render_page(
                &self.setup.ai_classifiers,
                self.row,
                cx,
            )),
            LevelKind::HumanClassifiers => page.child(human_classifiers::render_page(
                &self.setup.human_classifiers,
                self.row,
                cx,
            )),
            LevelKind::AiAnalysis => {
                page.child(analyses::render_page(&self.setup.analyses, self.row, cx))
            }
        }
    }
}
