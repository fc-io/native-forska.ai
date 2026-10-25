//! A text editor tab, after Zed's `Editor` with its default settings, built
//! on gpui-component's code editor.
//!
//! A [`Buffer`] holds the text and the file; an [`Editor`] shows a buffer.
//! Splitting an editor opens a second editor on the same buffer, as in Zed:
//! edits show in both, and each keeps its own cursor and scroll position.
//! gpui-component's editor state owns its text, so each editor copies the
//! buffer's: an edit in one goes to the buffer, which passes it on to the
//! others. [`init`] makes the editor what the workspace opens files in.
//!
//! A buffer with a file journals each edit and writes its file by itself
//! (see [`Buffer`]), so it has nothing to save. Save and Save As apply only
//! to an untitled buffer: the save dialog, starting in the user folder
//! ([`set_save_directory`]), gives it its first file, and the tab is that
//! file's from then on. An untitled editor's tab shows Zed's unsaved dot;
//! one with a file shows a dot only when the file can't be written, or
//! changed on disk under edits not yet written to it.
//!
//! It depends on `db`, `ui` and `workspace`.

mod buffer;

use std::{
    collections::HashSet,
    path::{Component, Path, PathBuf},
    rc::Rc,
};

use gpui_kit::base::input::{DiagnosticColors, InputEditorStyle};
use gpui_kit::component::button::{Button, ButtonRounded, ButtonVariants as _};
use gpui_kit::component::input::{
    Editor as CodeEditor, EditorState, InputEvent as EditorInputEvent, TabSize,
};
use gpui_kit::component::{ActiveTheme as _, IconName, Selectable as _, Sizable as _};
use gpui_kit::*;

pub use buffer::{
    AUTOSAVE_DELAY, Buffer, BufferEvent, CONFLICT_MESSAGE, Document, Edit, WriteGuard,
    atomic_write, diff, map_offset,
};

use ui::{theme, zoom};
use workspace::{
    CLOSED_ITEM_MAX_AGE_MS, Item, ItemHandle, SerializedItem, Severity, TabIndicator, Workspace,
};

/// Zed's `tab_size` default.
pub const TAB_SIZE: usize = 4;
/// The language gpui-component highlights nothing in.
const PLAIN_TEXT: &str = "text";

/// The kind the session keeps editors under.
const SERIALIZED_KIND: &str = "editor";

/// Makes an editor what the workspace opens a file in (see
/// [`Workspace::open_paths`](workspace::Workspace::open_paths)): one on the
/// file's buffer, the open one or one read from disk, and brings back the
/// editors a session kept.
pub fn init(cx: &mut App) {
    workspace::register_path_opener(cx, |path, window, cx| {
        let open = Buffer::open(path, cx);
        open_editor(open, window, cx)
    });
    workspace::register_item_deserializer(cx, SERIALIZED_KIND, |data, window, cx| {
        let id = data.get("document").and_then(|id| id.as_str());
        let Some(id) = id else {
            return Task::ready(Err(anyhow::anyhow!("an editor without a document")));
        };
        let path = data
            .get("path")
            .and_then(|path| path.as_str())
            .map(PathBuf::from);
        let open = Buffer::open_document(id.to_string().into(), path, cx);
        open_editor(open, window, cx)
    });
}

/// Where Save on an untitled buffer starts.
struct SaveDirectory(PathBuf);

impl Global for SaveDirectory {}

/// Makes `directory` where the save dialog starts for an untitled buffer:
/// the user folder, which the project crate sets. Without one it starts in
/// the home directory, as Zed's does without a project.
pub fn set_save_directory(directory: PathBuf, cx: &mut App) {
    cx.set_global(SaveDirectory(directory));
}

fn save_directory(cx: &App) -> PathBuf {
    cx.try_global::<SaveDirectory>()
        .map(|directory| directory.0.clone())
        .unwrap_or_else(home_dir)
}

/// An editor on the buffer `open` resolves to.
fn open_editor(
    open: Task<std::io::Result<Entity<Buffer>>>,
    window: &mut Window,
    cx: &mut App,
) -> Task<anyhow::Result<Box<dyn ItemHandle>>> {
    window.spawn(cx, async move |cx| {
        let buffer = open.await?;
        cx.update(|window, cx| {
            Box::new(cx.new(|cx| Editor::new(buffer, window, cx))) as Box<dyn ItemHandle>
        })
    })
}

/// Opens, after the active pane's tabs, every file the journal holds edits
/// for that the file doesn't and no tab shows, here or in another window's
/// session, such as a project window's: their tabs closed while the
/// file couldn't be written, or the app stopped before it was. Each writes
/// itself, or shows why it can't. Documents `owned` picks out are shown by
/// something other than an editor, as a project's text is, and left alone.
pub fn open_unwritten(
    workspace: &Workspace,
    owned: impl Fn(&str) -> bool,
    window: &mut Window,
    cx: &mut App,
) -> Task<()> {
    let Some(db) = db::Db::global(cx) else {
        return Task::ready(());
    };
    let pane = workspace.active_pane().clone();
    let mut shown: HashSet<SharedString> = workspace
        .panes()
        .iter()
        .flat_map(|pane| pane.read(cx).items().cloned().collect::<Vec<_>>())
        .filter_map(|item| item.to_any_view().downcast::<Editor>().ok())
        .map(|editor| editor.read(cx).buffer.read(cx).id().clone())
        .collect();
    // Another window's tabs, such as a project window's, show their own,
    // open or once it opens again.
    let others = Workspace::saved_sessions(cx)
        .into_iter()
        .filter(|(key, _)| key != workspace.session_key())
        .flat_map(|(_, session)| session.items(false));
    shown.extend(others.filter_map(|item| document_of(&item)).map(Into::into));
    let documents = db.unwritten_documents();
    let opens: Vec<_> = documents
        .into_iter()
        .filter(|document| !shown.contains(document.id.as_str()) && !owned(&document.id))
        .map(|document| {
            let open = Buffer::open_document(document.id.into(), document.path, cx);
            open_editor(open, window, cx)
        })
        .collect();
    window.spawn(cx, async move |cx| {
        for open in opens {
            match open.await {
                Ok(item) => {
                    pane.update_in(cx, |pane, window, cx| {
                        let end = pane.items_len();
                        pane.add_item(item, false, false, Some(end), window, cx)
                    })
                    .ok();
                }
                Err(err) => eprintln!("forska: couldn't open a file the journal holds: {err}"),
            }
        }
    })
}

/// Lets the journal drop the documents nothing needs any more: those that
/// no editor a session keeps, open or closed, shows, this window's or
/// another's, nor `keep` names, such as the projects' texts, and whose
/// files hold all their edits, and any untouched for as long as closed
/// tabs are kept.
pub fn collect_garbage(workspace: &Workspace, keep: impl IntoIterator<Item = String>, cx: &App) {
    let Some(db) = db::Db::global(cx) else {
        return;
    };
    let others = Workspace::saved_sessions(cx)
        .into_iter()
        .filter(|(key, _)| key != workspace.session_key())
        .flat_map(|(_, session)| session.items(true));
    let keep: HashSet<String> = workspace
        .session_items(cx)
        .into_iter()
        .chain(others)
        .filter_map(|item| document_of(&item))
        .chain(keep)
        .collect();
    db.retain_documents(keep, CLOSED_ITEM_MAX_AGE_MS);
}

/// The document an editor the session keeps shows, if `item` is one.
fn document_of(item: &SerializedItem) -> Option<String> {
    if item.kind != SERIALIZED_KIND {
        return None;
    }
    Some(item.data.get("document")?.as_str()?.to_string())
}

pub struct Editor {
    buffer: Entity<Buffer>,
    state: Entity<EditorState>,
    _subscriptions: Vec<Subscription>,
}

impl Editor {
    /// An editor showing `buffer`, with its cursor at the start.
    pub fn new(buffer: Entity<Buffer>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (text, language, soft_wrap) = {
            let buffer = buffer.read(cx);
            (
                buffer.text().to_string(),
                buffer.language(),
                buffer.soft_wrap(),
            )
        };
        let state = cx.new(|cx| {
            EditorState::new(window, cx)
                .language(language.unwrap_or(PLAIN_TEXT))
                .tab_size(TabSize {
                    tab_size: TAB_SIZE,
                    hard_tabs: false,
                })
                .soft_wrap(soft_wrap)
                .line_number(true)
                .default_value(text)
        });
        let focus_handle = state.read(cx).focus_handle(cx);
        let subscriptions = vec![
            cx.subscribe_in(&state, window, Self::handle_state_event),
            cx.subscribe_in(&buffer, window, Self::handle_buffer_event),
            cx.observe(&buffer, |_, _, cx| cx.notify()),
            // Losing focus writes the file; so does the window going to the
            // back, and coming to the front looks for changes made to it.
            cx.on_focus_out(&focus_handle, window, |editor, _, _, cx| {
                editor.buffer.update(cx, |buffer, cx| buffer.write_now(cx));
            }),
            cx.observe_window_activation(window, |editor, window, cx| {
                let active = window.is_window_active();
                editor.buffer.update(cx, |buffer, cx| {
                    if active {
                        buffer.check_file(cx);
                    } else {
                        buffer.write_now(cx);
                    }
                });
            }),
        ];
        Self {
            buffer,
            state,
            _subscriptions: subscriptions,
        }
    }

    /// An editor on a new, empty, untitled buffer.
    pub fn untitled(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let buffer = cx.new(|cx| Buffer::new("", None, cx));
        Self::new(buffer, window, cx)
    }

    pub fn buffer(&self) -> &Entity<Buffer> {
        &self.buffer
    }

    /// Asks Zed's question about a file changed on disk under edits not yet
    /// written to it: "Overwrite" keeps the buffer's text and writes it,
    /// "Discard" takes the file's, leaving the buffer's in its undo history.
    pub fn resolve_conflict(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        resolve_conflict(&self.buffer, window, cx);
    }

    /// gpui-component's state for this editor: its text, cursor and scroll.
    pub fn state(&self) -> &Entity<EditorState> {
        &self.state
    }

    /// The text this editor shows.
    pub fn text(&self, cx: &App) -> String {
        self.state.read(cx).text().to_string()
    }

    /// The selection, as byte offsets into the text.
    pub fn selected_range(&self, cx: &App) -> std::ops::Range<usize> {
        self.state.read(cx).selected_range()
    }

    fn handle_state_event(
        &mut self,
        state: &Entity<EditorState>,
        event: &EditorInputEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let EditorInputEvent::Change = event {
            let text = state.read(cx).text().clone();
            let origin = state.entity_id();
            self.buffer.update(cx, |buffer, cx| {
                buffer.update_from_editor(&text, origin, cx)
            });
        }
    }

    fn handle_buffer_event(
        &mut self,
        buffer: &Entity<Buffer>,
        event: &BufferEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            BufferEvent::Edited { origin, edits } => {
                if *origin != Some(self.state.entity_id()) {
                    let text = buffer.read(cx).text().clone();
                    self.state.update(cx, |state, cx| {
                        apply_buffer_edits(state, &text, edits, window, cx)
                    });
                }
            }
            BufferEvent::FileChanged => {
                let (language, soft_wrap) = {
                    let buffer = buffer.read(cx);
                    (buffer.language(), buffer.soft_wrap())
                };
                self.state.update(cx, |state, cx| {
                    state.set_highlighter(language.unwrap_or(PLAIN_TEXT), cx);
                    state.set_soft_wrap(soft_wrap, window, cx);
                });
            }
        }
        cx.notify();
    }
}

/// Asks Zed's question about `buffer`'s file changed on disk under edits
/// not yet written to it (see [`Editor::resolve_conflict`]), for an editor
/// or another tab on a buffer, as the 🔬 tab is on its project's text.
pub fn resolve_conflict(buffer: &Entity<Buffer>, window: &mut Window, cx: &mut App) {
    if !buffer.read(cx).has_conflict() {
        return;
    }
    let answer = window.prompt(
        PromptLevel::Warning,
        CONFLICT_MESSAGE,
        None,
        &["Overwrite", "Discard", "Cancel"],
        cx,
    );
    let buffer = buffer.clone();
    cx.spawn(async move |cx| match answer.await {
        Ok(0) => buffer.update(cx, |buffer, cx| buffer.overwrite(cx)),
        Ok(1) => {
            let reload = buffer.update(cx, |buffer, cx| buffer.reload(cx));
            if let Err(err) = reload.await {
                eprintln!("forska: couldn't read the file back: {err}");
            }
        }
        _ => {}
    })
    .detach();
}

/// Brings `state` to `text`, the buffer's text after `edits`, keeping its
/// selection on the same text and its scroll position where they were.
pub fn apply_buffer_edits(
    state: &mut EditorState,
    text: &gpui_kit::component::input::Rope,
    edits: &[Edit],
    window: &mut Window,
    cx: &mut Context<EditorState>,
) {
    let Some((range, new_text)) = diff(state.text(), text) else {
        return;
    };
    let selection = state.selected_range();
    let scroll = state.scroll_offset();
    state.set_selected_range(range, cx);
    state.replace(new_text, window, cx);
    let len = state.text().len();
    let start = map_offset(selection.start, edits).min(len);
    let end = map_offset(selection.end, edits).min(len);
    state.set_selected_range(start..end, cx);
    state.set_scroll_offset(scroll, cx);
}

impl Focusable for Editor {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.state.read(cx).focus_handle(cx)
    }
}

impl Item for Editor {
    fn tab_content_text(&self, cx: &App) -> SharedString {
        self.buffer.read(cx).title()
    }

    fn tab_disambiguation_text(&self, detail: usize, cx: &App) -> SharedString {
        match self.buffer.read(cx).path() {
            Some(path) => path_tail(path, detail + 1).into(),
            None => self.tab_content_text(cx),
        }
    }

    fn tab_description(&self, detail: usize, cx: &App) -> Option<SharedString> {
        let parent = self.buffer.read(cx).path()?.parent()?;
        let description = path_tail(parent, detail);
        (!description.is_empty()).then(|| description.into())
    }

    fn tab_tooltip_text(&self, cx: &App) -> Option<SharedString> {
        let buffer = self.buffer.read(cx);
        match buffer.path() {
            Some(path) => Some(compact_path(path).into()),
            None => Some(buffer.title()),
        }
    }

    fn can_split(&self) -> bool {
        true
    }

    /// Zed's split clones the editor: a second view on the same buffer, at
    /// the same selection and scroll position.
    fn clone_on_split(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<Entity<Self>> {
        let (selection, scroll) = {
            let state = self.state.read(cx);
            (state.selected_range(), state.scroll_offset())
        };
        let buffer = self.buffer.clone();
        Some(cx.new(|cx| {
            let editor = Editor::new(buffer, window, cx);
            editor.state.update(cx, |state, cx| {
                state.set_selected_range(selection, cx);
                state.set_scroll_offset(scroll, cx);
            });
            editor
        }))
    }

    /// Zed's unsaved dot while the buffer is untitled, its conflict dot, in
    /// its warning color, while the file changed on disk under edits not yet
    /// written to it, and a red one while writing the file fails.
    fn tab_indicator(&self, cx: &App) -> Option<TabIndicator> {
        let buffer = self.buffer.read(cx);
        if buffer.path().is_none() {
            return Some(TabIndicator::unsaved());
        }
        let name = buffer.title();
        if buffer.has_conflict() {
            return Some(TabIndicator {
                severity: Severity::Warning,
                tooltip: format!(
                    "{name} changed on disk since you started editing it. Click to keep \
                     one version."
                )
                .into(),
            });
        }
        let err = buffer.write_error()?;
        Some(TabIndicator {
            severity: Severity::Error,
            tooltip: format!("Couldn't write {name}: {err}. Retrying; click to retry now.").into(),
        })
    }

    fn tab_indicator_clicked(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let buffer = self.buffer.read(cx);
        let (untitled, conflict) = (buffer.path().is_none(), buffer.has_conflict());
        if untitled {
            self.save_as(window, cx);
        } else if conflict {
            self.resolve_conflict(window, cx);
        } else {
            self.buffer.update(cx, |buffer, cx| buffer.retry_write(cx));
        }
    }

    fn can_save_as(&self, cx: &App) -> bool {
        self.buffer.read(cx).path().is_none()
    }

    /// Asks where in the save dialog, starting in the user folder, and
    /// gives the untitled buffer its first file there. A failed write says
    /// why.
    fn save_as(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.buffer.read(cx).title();
        let picked = cx.prompt_for_new_path(&save_directory(cx), Some(&name));
        let buffer = self.buffer.clone();
        cx.spawn_in(window, async move |_, cx| {
            let Some(path) = picked.await.ok().and_then(Result::ok).flatten() else {
                return;
            };
            let saved = buffer.update(cx, |buffer, cx| buffer.save_as(path, cx));
            if let Err(err) = saved.await {
                let answer = cx.update(|window, cx| {
                    window.prompt(
                        PromptLevel::Critical,
                        &format!("Couldn't save the file: {err}"),
                        None,
                        &["OK"],
                        cx,
                    )
                });
                if let Ok(answer) = answer {
                    answer.await.ok();
                }
            }
        })
        .detach();
    }

    /// Switching away from the tab, or closing it, writes the file.
    fn deactivated(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.buffer.update(cx, |buffer, cx| buffer.write_now(cx));
    }

    fn flush(&mut self, _: &mut Window, cx: &mut Context<Self>) -> Task<()> {
        let flush = self.buffer.update(cx, |buffer, cx| buffer.flush(cx));
        cx.background_spawn(flush)
    }

    fn serialize(&self, cx: &App) -> Option<SerializedItem> {
        let buffer = self.buffer.read(cx);
        Some(SerializedItem {
            kind: SERIALIZED_KIND.into(),
            data: serde_json::json!({
                "document": buffer.id().as_ref(),
                "path": buffer.path().map(|path| path.to_string_lossy()),
            }),
        })
    }

    fn abs_path(&self, cx: &App) -> Option<PathBuf> {
        self.buffer.read(cx).path().map(Path::to_path_buf)
    }
}

/// gpui-component's editor style with One Dark's `editor.foreground` for
/// the text and `editor.line_number` for the gutter. gpui-component takes
/// both from the UI palette, which menus share.
fn one_dark_editor_style(cx: &App) -> InputEditorStyle {
    let theme = cx.theme();
    let status = &theme.highlight_theme.style.status;
    InputEditorStyle {
        foreground: rgb(0xacb2be).into(),
        muted_foreground: rgb(0x4e5a5f).into(),
        background: theme::colors(cx).editor_background,
        border: theme.border,
        selection: theme.selection,
        caret: theme.caret,
        diagnostics: DiagnosticColors {
            error: status.error(cx),
            warning: status.warning(cx),
            info: status.info(cx),
            hint: status.hint(cx),
        },
        highlight_styles: theme.highlight_theme.clone(),
        editor_invisible: theme.highlight_theme.style.editor_invisible,
        editor_active_line: theme.highlight_theme.style.editor_active_line,
        editor_gutter_background: theme.highlight_theme.style.editor_gutter_background,
        // gpui-component's fold chevrons.
        fold_icon_renderer: Some(Rc::new(|ix, is_folded| {
            Button::new(("fold-icon", ix))
                .ghost()
                .icon(if is_folded {
                    IconName::ChevronRight
                } else {
                    IconName::ChevronDown
                })
                .xsmall()
                .rounded(ButtonRounded::Small)
                .size(rems(0.875))
                .selected(is_folded)
                .into_any_element()
        })),
    }
}

impl Render for Editor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // A multi-line text area named after the file, for screen readers
        // and the end-to-end tests.
        let label = self.buffer.read(cx).title();
        render_code_editor(&self.state, label, cx)
    }
}

/// `state` in gpui-component's code editor, in the buffer font and One
/// Dark's editor colors, with Zed's editor keys: what an editor tab shows.
/// Screen readers call the text area `label`.
pub fn render_code_editor(
    state: &Entity<EditorState>,
    label: SharedString,
    cx: &App,
) -> Stateful<Div> {
    let colors = theme::colors(cx);
    let mut key_context = KeyContext::new_with_defaults();
    key_context.add("Editor");
    key_context.set("mode", "full");
    let style_state = state.clone();
    div()
        .id("editor")
        .key_context(key_context)
        .relative()
        .size_full()
        .bg(colors.editor_background)
        // gpui-component sets its style while it lays the editor out; this
        // replaces it before the editor prepaints, which is when the editor
        // reads it.
        .child(
            canvas(
                move |_, _, cx| {
                    let style = one_dark_editor_style(cx);
                    style_state.update(cx, |state, _| state.set_editor_style(style));
                },
                |_, _, _, _| {},
            )
            .absolute()
            .size_0(),
        )
        .child(
            CodeEditor::new(state)
                .appearance(false)
                .bordered(false)
                .size_full()
                .font_family(theme::BUFFER_FONT_FAMILY)
                .text_size(zoom::zoom(cx).buffer_font_size())
                .line_height(relative(theme::BUFFER_LINE_HEIGHT))
                .aria_label(label),
        )
}

/// The last `count` components of `path`, joined with the platform's
/// separator: the whole path when it has fewer.
fn path_tail(path: &Path, count: usize) -> String {
    let components: Vec<_> = path
        .components()
        .filter(|component| matches!(component, Component::Normal(_)))
        .collect();
    if count >= components.len() {
        return path.to_string_lossy().into_owned();
    }
    components[components.len() - count..]
        .iter()
        .map(|component| component.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join(std::path::MAIN_SEPARATOR_STR)
}

/// The home directory, where Save starts for an untitled buffer without a
/// user folder, as Zed's save dialog does without a project.
fn home_dir() -> PathBuf {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .map(PathBuf::from)
        .filter(|home| !home.as_os_str().is_empty())
        .unwrap_or_else(|| PathBuf::from("."))
}

/// The path with the home directory shown as `~`, as Zed's tooltips show it.
fn compact_path(path: &Path) -> String {
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" });
    if let Some(home) = home
        .map(PathBuf::from)
        .filter(|home| !home.as_os_str().is_empty())
        && let Ok(rest) = path.strip_prefix(&home)
        && !cfg!(windows)
    {
        return Path::new("~").join(rest).to_string_lossy().into_owned();
    }
    path.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::path_tail;

    #[test]
    fn path_tails_disambiguate_tabs() {
        let path = Path::new("/home/me/notes/src/main.rs");
        let sep = std::path::MAIN_SEPARATOR_STR;
        assert_eq!(path_tail(path, 1), "main.rs");
        assert_eq!(path_tail(path, 2), format!("src{sep}main.rs"));
        assert_eq!(path_tail(path.parent().unwrap(), 1), "src");
        assert_eq!(path_tail(Path::new("/a"), 3), "/a");
    }
}
