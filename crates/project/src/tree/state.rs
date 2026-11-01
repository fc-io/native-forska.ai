//! The page's state, and what changes it: branches, row editing, the TOML view and the rows.

use super::*;

impl TreeItem {
    /// A page on a new project kept in memory only, as the end-to-end
    /// tests' window has; the app's windows keep theirs (see
    /// [`crate::file`]).
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self::with_levels(Levels::new(), None, cx)
    }

    /// A page on a new setup whose rows are `levels`, with the sample data
    /// sources and the app's prompts, none of them chosen, and no analyses,
    /// its layout kept in `text`, or a new text.
    pub(crate) fn with_levels(
        levels: Levels,
        text: Option<Entity<Buffer>>,
        cx: &mut Context<Self>,
    ) -> Self {
        let levels = cx.new(|_| levels);
        let data_sources = cx.new(|_| DataSources::sample());
        let library = PromptLibrary::global(cx);
        let ai_classifiers = cx.new(|cx| Prompts::new(library, cx));
        let analyses = cx.new(|_| Analyses::default());
        let layout = cx.new(|cx| {
            TreeLayout::new(
                levels.clone(),
                data_sources.clone(),
                ai_classifiers.clone(),
                analyses.clone(),
                text,
                cx,
            )
        });
        let run = cx.new(|cx| Run::new(layout.clone(), cx));
        let setup = ProjectSetup {
            revision: cx.new(|cx| Revision::new(layout.clone(), &run, cx)),
            run,
            layout,
            levels,
            data_sources,
            ai_classifiers,
            analyses,
        };
        Self::on_setup(setup, true, cx)
    }

    /// A page showing `setup`, which a split's clone shares with the page
    /// it was cloned from.
    pub(super) fn on_setup(setup: ProjectSetup, permanent: bool, cx: &mut Context<Self>) -> Self {
        // The levels show what is chosen on their pages, and the play
        // button whether the TOML applies.
        let observe_setup = [
            cx.observe(&setup.levels, |_, _, cx| cx.notify()),
            cx.observe(&setup.layout, |_, _, cx| cx.notify()),
            cx.observe(&setup.run, |_, _, cx| cx.notify()),
            cx.observe(&setup.revision, |_, _, cx| cx.notify()),
            cx.observe(&setup.data_sources, |_, _, cx| cx.notify()),
            cx.observe(&setup.ai_classifiers, |_, _, cx| cx.notify()),
            cx.observe(&setup.analyses, |_, _, cx| cx.notify()),
            cx.subscribe(&setup.levels, |this, _, removed: &BranchRemoved, cx| {
                this.branch_removed(removed, cx)
            }),
        ];
        Self {
            focus_handle: cx.focus_handle(),
            permanent,
            workspace: None,
            setup,
            editing_rows: false,
            toml: None,
            dragged: None,
            scroll: ScrollHandle::new(),
            edges: Rc::default(),
            edge_flow: Rc::default(),
            actions_hovered: None,
            actions_menu: None,
            highlight: Rc::default(),
            row_bounds: Rc::default(),
            picked: Vec::new(),
            branch_borders: Rc::default(),
            new_row_bands: Rc::default(),
            new_rows: HashMap::new(),
            state: None,
            _observe_state: None,
            _observe_setup: observe_setup,
        }
    }

    /// Where the project is kept, in the app's windows: the journal, and
    /// its file once it has one.
    pub fn project_state(&self) -> Option<&Entity<ProjectState>> {
        self.state.as_ref()
    }

    /// Keeps the project in `state`, whose dot the tab shows.
    pub(crate) fn set_project_state(
        &mut self,
        state: Option<Entity<ProjectState>>,
        cx: &mut Context<Self>,
    ) {
        self._observe_state = state
            .as_ref()
            .map(|state| cx.observe(state, |_, _, cx| cx.notify()));
        self.state = state;
    }

    /// The arrows from the data sources to the AI Classifiers, as the page last
    /// drew them: none while the rows are being edited.
    pub fn edges(&self) -> Vec<Edge> {
        self.edges.borrow().clone()
    }

    /// While the tree runs, how far the last frame's dashes had flowed
    /// along the arrows, within a dash and a gap: none while it doesn't.
    pub fn edge_flow(&self) -> Option<Pixels> {
        self.edge_flow.get()
    }

    /// The id of the row highlighted because the pointer is over its "…"
    /// button or its menu is open: the open menu's row, if there is one.
    pub fn highlighted_row(&self) -> Option<usize> {
        self.actions_menu.or(self.actions_hovered)
    }

    /// The band the page last drew behind the highlighted row, in window
    /// coordinates.
    pub fn row_highlight(&self) -> Option<Bounds<Pixels>> {
        *self.highlight.borrow()
    }

    /// The bands the page last drew behind the inserted rows it marks new,
    /// by row id, in window coordinates.
    pub fn new_row_bands(&self) -> Vec<(usize, Bounds<Pixels>)> {
        self.new_row_bands.borrow().clone()
    }

    /// The borders the page last drew, by branch id, in window coordinates:
    /// the branch shown's first, then those of the branches inside it. None
    /// with only the default branch, or while the TOML shows.
    pub fn branch_borders(&self) -> Vec<(usize, Bounds<Pixels>)> {
        self.branch_borders.borrow().clone()
    }

    /// The id of the branch whose rows the page shows: the one whose tab was
    /// picked, or the default branch.
    pub fn shown(&self, cx: &App) -> Shown<Level> {
        let pick = |set: &BranchSet<Level>| {
            self.last_picked(set.branches.iter().map(|branch| branch.id))
                .unwrap_or(0)
        };
        self.setup.levels.read(cx).tree().shown(&pick)
    }

    /// The place among `tabs` of the one picked last on this page, if any
    /// was.
    fn last_picked(&self, tabs: impl IntoIterator<Item = usize>) -> Option<usize> {
        tabs.into_iter()
            .enumerate()
            .filter_map(|(ix, id)| Some((self.picked.iter().position(|&p| p == id)?, ix)))
            .max()
            .map(|(_, ix)| ix)
    }

    /// The ids of the branches whose tabs the page shows, one for each set of
    /// tabs, from the outside in and the top down.
    pub fn shown_branches(&self, cx: &App) -> Vec<usize> {
        self.shown(cx).sets.iter().map(|set| set.shown).collect()
    }

    /// Shows the tab of the branch `id` in its set, as a click on the tab
    /// does.
    pub fn show_branch(&mut self, id: usize, cx: &mut Context<Self>) {
        let tabs = self.setup.levels.read(cx).tree().tabs_of(id);
        if tabs.is_empty() || self.picked.last() == Some(&id) {
            return;
        }
        self.picked.retain(|&picked| picked != id);
        self.picked.push(id);
        self.clear_row_highlight();
        cx.notify();
    }

    /// Removes the branch `id`, as its tab's close button does (see
    /// [`Levels::remove_branch`]).
    pub fn remove_branch(&mut self, id: usize, cx: &mut Context<Self>) {
        self.setup
            .levels
            .update(cx, |levels, cx| levels.remove_branch(id, cx));
    }

    /// After a branch went from its set: if the page showed it, it shows the
    /// tab left that it showed last, or else the tab left of it, or the one
    /// right of it, as a pane picks the tab to activate when its active tab
    /// closes, after Zed's `activate_on_close: history`.
    fn branch_removed(&mut self, removed: &BranchRemoved, cx: &mut Context<Self>) {
        let BranchRemoved { id, tabs } = removed;
        let Some(ix) = tabs.iter().position(|tab| tab == id) else {
            return;
        };
        let shown = self.last_picked(tabs.iter().copied()).unwrap_or(0) == ix;
        self.picked.retain(|picked| picked != id);
        if !shown {
            return;
        }
        let others: Vec<usize> = tabs.iter().copied().filter(|tab| tab != id).collect();
        let next = self
            .last_picked(others.iter().copied())
            .map(|other| others[other])
            .or_else(|| ix.checked_sub(1).map(|left| tabs[left]))
            .or_else(|| tabs.get(ix + 1).copied());
        if let Some(next) = next {
            self.picked.retain(|&picked| picked != next);
            self.picked.push(next);
        }
        cx.notify();
    }

    /// Whether the rows are being edited.
    pub fn is_editing_rows(&self) -> bool {
        self.editing_rows
    }

    /// The layout as TOML, while the page shows it in the rows' place.
    pub fn toml_view(&self) -> Option<&Entity<TomlView>> {
        self.toml.as_ref()
    }

    /// Shows the layout as TOML in the rows' place, focused, as the `{}`
    /// button does, ending row editing; or, while it shows, the rows
    /// again.
    pub fn toggle_toml(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(view) = self.toml.take() {
            // Closed now rather than once the view is released, so that
            // text that doesn't apply goes as the rows show.
            let id = view.entity_id();
            self.setup
                .layout
                .update(cx, |layout, cx| layout.set_view_open(id, false, cx));
            window.focus(&self.focus_handle, cx);
        } else {
            if self.editing_rows {
                self.toggle_editing_rows(cx);
            }
            self.clear_row_highlight();
            let (layout, page, workspace) = (
                self.setup.layout.clone(),
                cx.entity_id(),
                self.workspace.clone(),
            );
            let view = cx.new(|cx| TomlView::new(layout, page, workspace, window, cx));
            window.focus(&view.read(cx).focus_handle(cx), cx);
            self.toml = Some(view);
        }
        cx.notify();
    }

    /// Turns row editing on or off, as the button in the page's top right
    /// corner does. Its controls take the place of the "…" buttons. Turned
    /// off, the bands of the rows inserted while it was on fade away.
    pub fn toggle_editing_rows(&mut self, cx: &mut Context<Self>) {
        self.editing_rows = !self.editing_rows;
        self.clear_row_highlight();
        if !self.editing_rows {
            let now = cx.background_executor().now();
            for new in self.new_rows.values_mut() {
                if *new == NewRow::Held {
                    *new = NewRow::Fading(now);
                }
            }
        }
        cx.notify();
    }

    /// Marks the row `id`, just inserted on this page, new: its band shows
    /// in full while the rows are being edited, and otherwise fades away
    /// from now.
    fn mark_new(&mut self, id: Option<usize>, cx: &mut Context<Self>) {
        if let Some(id) = id {
            let new = if self.editing_rows {
                NewRow::Held
            } else {
                NewRow::Fading(cx.background_executor().now())
            };
            self.new_rows.insert(id, new);
            cx.notify();
        }
    }

    /// How strongly the band of the row `id` shows: 1 while it is new and
    /// the rows are being edited, then fading to 0, at which it stays, as
    /// for every row not inserted on this page.
    pub fn new_row_opacity(&self, id: usize, cx: &App) -> f32 {
        self.new_rows.get(&id).map_or(0., |new| {
            new.opacity(cx.background_executor().now(), cx.reduce_motion())
        })
    }

    /// Forgets the "…" button hovered and the menu open, as the buttons go.
    /// One that goes from under the pointer reports no hover end.
    pub(super) fn clear_row_highlight(&mut self) {
        self.actions_hovered = None;
        self.actions_menu = None;
    }

    /// What the project is set up with, which the page's split clones and
    /// the agent panel share.
    pub fn setup(&self) -> &ProjectSetup {
        &self.setup
    }

    /// The data sources and which are on.
    pub fn data_sources(&self) -> &Entity<DataSources> {
        &self.setup.data_sources
    }

    /// Whether the tree runs.
    pub fn run(&self) -> &Entity<Run> {
        &self.setup.run
    }

    /// The project's revision.
    pub fn revision(&self) -> &Entity<Revision> {
        &self.setup.revision
    }

    /// The project's layout, which the TOML shows.
    pub fn layout(&self) -> &Entity<TreeLayout> {
        &self.setup.layout
    }

    /// The AI Classifiers' prompts and which each row includes.
    pub fn ai_classifiers(&self) -> &Entity<Prompts> {
        &self.setup.ai_classifiers
    }

    /// The analysis each AI analysis row runs.
    pub fn analyses(&self) -> &Entity<Analyses> {
        &self.setup.analyses
    }

    /// The levels, from the top. The boxes of what the pages have chosen
    /// are not in it: they are the sources that are on in
    /// [`Self::data_sources`], the prompts included in
    /// [`Self::ai_classifiers`] and the analyses in [`Self::analyses`].
    pub fn levels(&self, cx: &App) -> Vec<Level> {
        self.shown(cx).rows
    }

    /// The rows in their branches.
    pub fn tree<'a>(&self, cx: &'a App) -> &'a Tree<Level> {
        self.setup.levels.read(cx).tree()
    }

    /// Inserts a row under the row at `ix` among those shown, in its
    /// sequence, as the first insert button in the gap under it does.
    pub fn insert_level_below(&mut self, ix: usize, cx: &mut Context<Self>) {
        if let Some(above) = self.levels(cx).get(ix).map(|level| level.id) {
            self.insert_level_beside(above, true, 0, cx);
        }
    }

    /// Inserts a row above or below the row `id`, in its sequence or `out`
    /// sets out from it (see [`Levels::insert_beside`]), as its "…" menu's
    /// "Add Row Above" and "Add Row Below" do with none, "Add Row Above
    /// Outside the Branch" with one, and the insert buttons on each side of
    /// the sets' edges in a gap.
    pub fn insert_level_beside(
        &mut self,
        id: usize,
        below: bool,
        out: usize,
        cx: &mut Context<Self>,
    ) {
        let id = self
            .setup
            .levels
            .update(cx, |levels, cx| levels.insert_beside(id, below, out, cx));
        self.mark_new(id, cx);
    }

    /// Inserts a row at the end of every way through the set of the branch
    /// the row `id` ends, as its "…" menu's "Add Row Below in Every Branch"
    /// does (see [`Levels::insert_below_branches`]): each new, the one in
    /// the row's tab under it and the others in the tabs not shown.
    pub fn insert_below_branches(&mut self, id: usize, cx: &mut Context<Self>) {
        let new = self
            .setup
            .levels
            .update(cx, |levels, cx| levels.insert_below_branches(id, cx));
        for id in new {
            self.mark_new(Some(id), cx);
        }
    }

    /// Branches the row `id` and those after it in its sequence, as its "…"
    /// menu's "Branch From Here", or "Add Branch", does (see
    /// [`Levels::add_branch`]): the rows copied give their copies their data
    /// sources, prompts and analyses, and the page shows the new tab, with
    /// the tabs in it that it showed in the original.
    pub fn branch_from_here(&mut self, id: usize, cx: &mut Context<Self>) {
        let added = self
            .setup
            .levels
            .update(cx, |levels, cx| levels.add_branch(id, cx));
        let Some((shown, copies)) = added else {
            return;
        };
        for (from, to) in copies {
            self.setup
                .data_sources
                .update(cx, |sources, cx| sources.copy_row(from, to, cx));
            self.setup
                .ai_classifiers
                .update(cx, |prompts, cx| prompts.copy_row(from, to, cx));
            self.setup
                .analyses
                .update(cx, |analyses, cx| analyses.copy_row(from, to, cx));
        }
        // The copies are picked in the order their originals were.
        let branches: HashMap<usize, usize> = self
            .setup
            .levels
            .read(cx)
            .tree()
            .branches_copied(shown)
            .into_iter()
            .collect();
        let copies: Vec<usize> = self
            .picked
            .iter()
            .filter_map(|branch| branches.get(branch).copied())
            .collect();
        self.picked.extend(copies);
        self.show_branch(shown, cx);
    }

    /// What the row `id`'s "…" menu calls its item that branches from it:
    /// "Add Branch" where that gives a set of two or more tabs another,
    /// else "Branch From Here" (see [`Levels::adds_a_tab`]).
    pub fn branch_label(&self, id: usize, cx: &App) -> &'static str {
        if self.setup.levels.read(cx).adds_a_tab(id) {
            ADD_BRANCH_LABEL
        } else {
            BRANCH_FROM_HERE_LABEL
        }
    }

    /// Shows the Branch Settings page of the branch `branch`, as a row's "…"
    /// menu's "Branch Settings" does for the branch whose tab the row is on.
    pub fn show_branch_settings(
        &mut self,
        branch: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // After this update: activating the page deactivates this tab.
        if let Some(workspace) = self.workspace.clone() {
            let setup = self.setup.clone();
            window.defer(cx, move |window, cx| {
                workspace
                    .update(cx, |workspace, cx| {
                        open_branch_settings(workspace, setup, branch, window, cx)
                    })
                    .ok();
            });
        }
    }

    /// Makes the row `id` an AI Classifier or AI analysis row, as its Row
    /// Settings page does.
    pub fn set_level_kind(&mut self, id: usize, kind: LevelKind, cx: &mut Context<Self>) {
        self.setup
            .levels
            .update(cx, |levels, cx| levels.set_kind(id, kind, cx));
    }

    /// Names the row `id` `name`, as its Row Settings page does.
    pub fn rename_level(&mut self, id: usize, name: SharedString, cx: &mut Context<Self>) {
        self.setup
            .levels
            .update(cx, |levels, cx| levels.rename(id, name, cx));
    }

    /// Removes the row `id`, as an inserted row's remove button and a row's
    /// "Remove Row" do.
    pub fn remove_level(&mut self, id: usize, cx: &mut Context<Self>) {
        self.setup
            .levels
            .update(cx, |levels, cx| levels.remove(id, cx));
        // Its "…" button goes, and the rows under it move up.
        self.clear_row_highlight();
    }

    /// While a row is dragged, takes it a step up or down when the pointer
    /// passes what is next to it that way in its sequence, where the last
    /// frame drew it: another row's middle, and the row goes next to it; a
    /// set's top edge from above, and the row goes into its tab shown,
    /// first; or the top edge of its own branch, and it goes out of it,
    /// above its set (see [`Levels::move_out`]), but never below the set,
    /// which nothing follows. A step at a time, each from where the rows
    /// were drawn after the last, so that it can't skip past an edge.
    pub(super) fn drag_row(&mut self, event: &DragMoveEvent<DraggedRow>, cx: &mut Context<Self>) {
        let dragged = event.drag(cx).clone();
        if dragged.tree != cx.entity_id() {
            return;
        }
        let id = dragged.id;
        if self.dragged != Some(id) {
            self.dragged = Some(id);
            cx.notify();
        }
        let y = event.event.position.y;
        let shown = self.levels(cx);
        let rows = self.row_bounds.borrow().clone();
        let borders = self.branch_borders.borrow().clone();
        let middle = |row: usize| {
            let ix = shown.iter().position(|level| level.id == row)?;
            Some(rows.get(ix)?.center().y)
        };
        let border = |branch: usize| {
            borders
                .iter()
                .find(|(shown, _)| *shown == branch)
                .map(|(_, border)| *border)
        };
        let levels = self.setup.levels.read(cx);
        let step = [true, false].into_iter().find_map(|below| {
            let passed = |at: Pixels| if below { y > at } else { y < at };
            let (step, at) = match levels.next_to(id, below)? {
                Next::Row(target) => (Step::Row(target), middle(target)?),
                // Its border is its tab shown's.
                Next::Set(branches) => {
                    let (branch, border) = branches
                        .into_iter()
                        .find_map(|branch| Some((branch, border(branch)?)))?;
                    let edge = if below { border.top() } else { border.bottom() };
                    (Step::Into(branch), edge)
                }
                Next::Edge => {
                    let border = border(levels.branch_of_row(id)?.id)?;
                    let edge = if below { border.bottom() } else { border.top() };
                    (Step::Out, edge)
                }
                Next::End => return None,
            };
            passed(at).then_some((step, below))
        });
        let Some((step, below)) = step else {
            return;
        };
        self.setup.levels.update(cx, |levels, cx| match step {
            Step::Row(target) => levels.move_level(id, target, below, cx),
            Step::Into(branch) => levels.move_into(id, branch, !below, cx),
            Step::Out => levels.move_out(id, below, cx),
        });
    }

    /// The records each of `levels` receives and forwards, by its boxes.
    pub(super) fn record_counts(&self, levels: &[Level], cx: &App) -> Vec<RecordCounts> {
        let rows: Vec<_> = levels
            .iter()
            .map(|level| {
                let boxes = level
                    .kind
                    .map_or(0, |kind| chosen(kind, level.id, &self.setup, cx).len());
                (level.kind, boxes)
            })
            .collect();
        record_counts(&rows)
    }
}

/// A step a dragged row takes: next to another row, into a set's branch
/// shown, or out of its own branch.
enum Step {
    Row(usize),
    Into(usize),
    Out,
}
