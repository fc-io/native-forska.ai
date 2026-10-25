//! A text buffer: the text of one file, shared by every editor that shows
//! it, like Zed's `language::Buffer`. Editors keep their own cursor and
//! scroll position; the buffer keeps the text and the file.
//!
//! A buffer with a file saves itself. Each edit goes to the journal in `db`
//! as it is made ([`journal`]), which commits it within
//! `db::COMMIT_INTERVAL`, and the file is written a moment after typing
//! stops, and whenever the editor loses focus, its tab closes or the app
//! quits ([`autosave`]). An untitled buffer lives in the journal alone,
//! until Save or Save As gives it a file ([`Buffer::save_as`]).

mod autosave;
mod file;
mod journal;

use std::{
    collections::HashMap,
    io,
    ops::Range,
    path::{Path, PathBuf},
    rc::Rc,
};

use gpui_kit::component::input::Rope;
use gpui_kit::*;
use workspace::normalize_path;

pub use autosave::{AUTOSAVE_DELAY, CONFLICT_MESSAGE, WriteGuard};
use autosave::{Autosave, FileState};
pub use file::atomic_write;
pub use journal::Document;

/// A replacement: a byte range of the old text and the text that replaces it.
pub type Edit = (Range<usize>, String);

pub enum BufferEvent {
    /// The text changed by `edits`, given in byte offsets of the old text,
    /// in ascending order. `origin` is the editor state that made them and
    /// already shows them.
    Edited {
        origin: Option<EntityId>,
        edits: Rc<[Edit]>,
    },
    /// The buffer has a file, after Save or Save As.
    FileChanged,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum LineEnding {
    #[default]
    Unix,
    Windows,
}

/// The open buffers by file and by journal id, so a file opened twice, or
/// a document a session shows twice, shares one buffer, as Zed's project
/// shares one buffer per path.
#[derive(Default)]
struct BufferStore {
    buffers: HashMap<PathBuf, WeakEntity<Buffer>>,
    by_id: HashMap<SharedString, WeakEntity<Buffer>>,
}

impl Global for BufferStore {}

pub struct Buffer {
    text: Rope,
    path: Option<PathBuf>,
    line_ending: LineEnding,
    /// The document's id in the journal, the same across launches.
    id: SharedString,
    /// How many edits the text has had: each journals as the step from the
    /// version before to this one.
    version: u64,
    /// Whether the journal holds the document. It starts with the first
    /// edit, from the text before it.
    journaled: bool,
    /// The version of the journal's snapshot, after which its edits run.
    snapshot_version: u64,
    /// The file as last read or written, once there is one.
    file: Option<FileState>,
    autosave: Autosave,
}

impl EventEmitter<BufferEvent> for Buffer {}

impl Buffer {
    /// A buffer holding `text`, which counts as what the file at `path`
    /// holds. Without a path it is untitled.
    pub fn new(text: &str, path: Option<PathBuf>, cx: &mut Context<Self>) -> Self {
        let path = path.map(|path| normalize_path(&path));
        let stamp = path
            .as_deref()
            .and_then(|path| db::FileStamp::of(path).ok().flatten());
        Self::with_id(journal::new_id(), text, path, stamp, 0, cx)
    }

    /// A buffer for the document `id` at `version`, holding `text`, which
    /// the file at `path`, stamped `stamp`, holds.
    fn with_id(
        id: SharedString,
        text: &str,
        path: Option<PathBuf>,
        stamp: Option<db::FileStamp>,
        version: u64,
        cx: &mut Context<Self>,
    ) -> Self {
        let (text, line_ending) = normalize_line_endings(text);
        let text = Rope::from_str(&text);
        if let Some(path) = &path {
            register(path.clone(), cx.weak_entity(), cx);
        }
        register_id(id.clone(), cx.weak_entity(), cx);
        Self {
            file: path.is_some().then(|| FileState {
                version,
                stamp,
                text: text.clone(),
            }),
            text,
            path,
            line_ending,
            id,
            version,
            journaled: false,
            snapshot_version: version,
            autosave: Autosave::default(),
        }
    }

    /// The buffer for the file at `path`: the one already open, or one read
    /// in the background, from the journal where it holds edits the file
    /// doesn't.
    pub fn open(path: &Path, cx: &mut App) -> Task<io::Result<Entity<Buffer>>> {
        let path = normalize_path(path);
        if let Some(buffer) = open_buffer(&path, cx) {
            return Task::ready(Ok(buffer));
        }
        journal::load(None, Some(path), cx)
    }

    /// The buffer for the document `id` a session kept, at `path` if it had
    /// a file: the one already open, or one from the journal and the file.
    pub fn open_document(
        id: SharedString,
        path: Option<PathBuf>,
        cx: &mut App,
    ) -> Task<io::Result<Entity<Buffer>>> {
        let path = path.map(|path| normalize_path(&path));
        let open =
            buffer_for_id(&id, cx).or_else(|| path.as_deref().and_then(|p| open_buffer(p, cx)));
        if let Some(buffer) = open {
            return Task::ready(Ok(buffer));
        }
        journal::load(Some(id), path, cx)
    }

    /// The document's id in the journal.
    pub fn id(&self) -> &SharedString {
        &self.id
    }

    /// Gives the document the id `id`, in the journal too, in place of any
    /// document that had it: a project's, named for its file, once Move
    /// To… gives it another.
    pub fn set_id(&mut self, id: SharedString, cx: &mut Context<Self>) {
        if id == self.id {
            return;
        }
        if let Some(db) = db::Db::global(cx) {
            if self.journaled {
                db.rename_document(&self.id, &id);
            } else {
                db.delete_document(&id);
            }
        }
        let this = cx.entity_id();
        let store = cx.default_global::<BufferStore>();
        if store
            .by_id
            .get(&self.id)
            .is_some_and(|buffer| buffer.entity_id() == this)
        {
            store.by_id.remove(&self.id);
        }
        self.id = id.clone();
        register_id(id, cx.weak_entity(), cx);
    }

    /// How many edits the text has had.
    pub fn version(&self) -> u64 {
        self.version
    }

    pub fn text(&self) -> &Rope {
        &self.text
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub fn file_name(&self) -> Option<SharedString> {
        let name = self.path.as_ref()?.file_name()?;
        Some(name.to_string_lossy().into_owned().into())
    }

    /// Zed's `MultiBuffer::title`: the file name, or for an untitled buffer
    /// its first line, up to 40 characters with runs of whitespace
    /// collapsed, or "untitled" while it is empty.
    pub fn title(&self) -> SharedString {
        if let Some(name) = self.file_name() {
            return name;
        }
        let mut title = String::new();
        let mut count = 0;
        let mut previous_was_space = false;
        for ch in self.text.chars().skip_while(|ch| ch.is_whitespace()) {
            if ch == '\n' || count >= 40 {
                break;
            }
            if ch.is_whitespace() {
                if !previous_was_space {
                    title.push(' ');
                    count += 1;
                    previous_was_space = true;
                }
            } else {
                title.push(ch);
                count += 1;
                previous_was_space = false;
            }
        }
        let title = title.trim_end();
        if title.is_empty() {
            "untitled".into()
        } else {
            title.to_string().into()
        }
    }

    /// The tree-sitter language for the file's extension, or `None` for
    /// plain text.
    pub fn language(&self) -> Option<&'static str> {
        let extension = self.path.as_ref()?.extension()?.to_str()?;
        Some(match extension.to_ascii_lowercase().as_str() {
            "md" | "markdown" => "markdown",
            "json" => "json",
            "toml" => "toml",
            "yaml" | "yml" => "yaml",
            _ => return None,
        })
    }

    /// Zed's `soft_wrap` for the language: `editor_width` for Markdown and
    /// plain text, and its default, `none`, for the rest.
    pub fn soft_wrap(&self) -> bool {
        matches!(self.language(), None | Some("markdown"))
    }

    /// Takes the text of an editor the user just edited, `origin`.
    pub fn update_from_editor(&mut self, text: &Rope, origin: EntityId, cx: &mut Context<Self>) {
        if let Some(edit) = diff(&self.text, text) {
            let before = std::mem::replace(&mut self.text, text.clone());
            self.edited(Some(origin), &before, vec![edit], cx);
        }
    }

    /// Applies `edits`, byte ranges of the current text in ascending order
    /// that don't overlap, with their replacements.
    pub fn edit(&mut self, edits: Vec<Edit>, cx: &mut Context<Self>) {
        let edits: Vec<Edit> = edits
            .into_iter()
            .filter(|(range, text)| !range.is_empty() || !text.is_empty())
            .collect();
        if edits.is_empty() {
            return;
        }
        let before = self.text.clone();
        for (range, text) in edits.iter().rev() {
            self.text.remove(range.clone());
            self.text.insert(range.start, text);
        }
        self.edited(None, &before, edits, cx);
    }

    /// Replaces the whole text, as one edit of the part that changes.
    pub fn set_text(&mut self, text: &str, cx: &mut Context<Self>) {
        if let Some(edit) = diff(&self.text, &Rope::from_str(text)) {
            self.edit(vec![edit], cx);
        }
    }

    /// Journals the edits that turned `before` into the text, and writes
    /// the file once typing stops.
    fn edited(
        &mut self,
        origin: Option<EntityId>,
        before: &Rope,
        edits: Vec<Edit>,
        cx: &mut Context<Self>,
    ) {
        self.journal_edits(before, &edits, cx);
        self.schedule_write(cx);
        cx.emit(BufferEvent::Edited {
            origin,
            edits: edits.into(),
        });
        cx.notify();
    }
}

/// Records `buffer` as the open buffer for `path`. The store holds weak
/// handles, so closed buffers drop out of it.
fn register(path: PathBuf, buffer: WeakEntity<Buffer>, cx: &mut App) {
    let store = cx.default_global::<BufferStore>();
    store.buffers.retain(|_, buffer| buffer.upgrade().is_some());
    store.buffers.insert(path, buffer);
}

fn unregister(path: &Path, buffer_id: EntityId, cx: &mut App) {
    let store = cx.default_global::<BufferStore>();
    if store
        .buffers
        .get(path)
        .is_some_and(|buffer| buffer.entity_id() == buffer_id)
    {
        store.buffers.remove(path);
    }
}

fn open_buffer(path: &Path, cx: &App) -> Option<Entity<Buffer>> {
    cx.try_global::<BufferStore>()?.buffers.get(path)?.upgrade()
}

fn register_id(id: SharedString, buffer: WeakEntity<Buffer>, cx: &mut App) {
    let store = cx.default_global::<BufferStore>();
    store.by_id.retain(|_, buffer| buffer.upgrade().is_some());
    store.by_id.insert(id, buffer);
}

fn buffer_for_id(id: &str, cx: &App) -> Option<Entity<Buffer>> {
    cx.try_global::<BufferStore>()?.by_id.get(id)?.upgrade()
}

/// The text with CRLF line endings turned into LF, as Zed keeps them, and
/// the line ending to write back.
fn normalize_line_endings(text: &str) -> (String, LineEnding) {
    if text.contains("\r\n") {
        (text.replace("\r\n", "\n"), LineEnding::Windows)
    } else {
        (text.to_string(), LineEnding::Unix)
    }
}

/// The smallest single edit that turns `old` into `new`: the byte range of
/// `old` between their common prefix and suffix, and what replaces it there.
pub fn diff(old: &Rope, new: &Rope) -> Option<Edit> {
    let (old_len, new_len) = (old.len(), new.len());
    let mut prefix = old
        .bytes()
        .zip(new.bytes())
        .take_while(|(a, b)| a == b)
        .count();
    if prefix == old_len && prefix == new_len {
        return None;
    }
    prefix = old.floor_char_boundary(prefix);
    let max_suffix = old_len.min(new_len) - prefix;
    let mut old_bytes = old.bytes_at(old_len).reversed();
    let mut new_bytes = new.bytes_at(new_len).reversed();
    let mut suffix = 0;
    while suffix < max_suffix {
        match (old_bytes.next(), new_bytes.next()) {
            (Some(a), Some(b)) if a == b => suffix += 1,
            _ => break,
        }
    }
    let old_end = old.ceil_char_boundary(old_len - suffix);
    let new_end = new_len - (old_len - old_end);
    Some((prefix..old_end, new.slice(prefix..new_end).to_string()))
}

/// Where `offset` in the old text is after `edits`, which are in ascending
/// order. An offset inside a replaced range keeps its place in the new text
/// as far as that reaches; one at the start of an edit stays before it.
pub fn map_offset(offset: usize, edits: &[Edit]) -> usize {
    let mut delta: isize = 0;
    for (range, text) in edits {
        if offset <= range.start {
            break;
        }
        if offset < range.end {
            let inside = (offset - range.start).min(text.len());
            return (range.start as isize + delta) as usize + inside;
        }
        delta += text.len() as isize - range.len() as isize;
    }
    (offset as isize + delta).max(0) as usize
}

#[cfg(test)]
mod tests {
    use gpui_kit::component::input::Rope;

    use super::{Edit, diff, map_offset, normalize_line_endings};

    fn apply(old: &str, edit: &Edit) -> String {
        let mut text = old.to_string();
        text.replace_range(edit.0.clone(), &edit.1);
        text
    }

    #[test]
    fn diff_finds_the_changed_part() {
        let cases = [
            ("hello world", "hello brave world"),
            ("abc", "abd"),
            ("abc", ""),
            ("", "abc"),
            ("aaaa", "aaa"),
            ("héllo", "hällo"),
            ("ab😀cd", "ab😁cd"),
            ("one\ntwo\n", "one\nthree\ntwo\n"),
        ];
        for (old, new) in cases {
            let edit = diff(&Rope::from_str(old), &Rope::from_str(new)).unwrap();
            assert_eq!(apply(old, &edit), new, "{old:?} -> {new:?}: {edit:?}");
        }
        assert_eq!(diff(&Rope::from_str("same"), &Rope::from_str("same")), None);
        let edit = diff(
            &Rope::from_str("hello world"),
            &Rope::from_str("hello brave world"),
        );
        assert_eq!(edit, Some((6..6, "brave ".into())));
    }

    #[test]
    fn map_offset_follows_the_text() {
        let edits = vec![(2..4, "xyz".to_string()), (8..8, "!".to_string())];
        assert_eq!(map_offset(0, &edits), 0);
        assert_eq!(map_offset(2, &edits), 2, "at an edit's start, before it");
        assert_eq!(map_offset(3, &edits), 3, "inside the replaced range");
        assert_eq!(map_offset(4, &edits), 5);
        assert_eq!(map_offset(8, &edits), 9);
        assert_eq!(map_offset(9, &edits), 11);
    }

    #[test]
    fn crlf_reads_as_lf_and_is_remembered() {
        let (text, ending) = normalize_line_endings("a\r\nb\r\n");
        assert_eq!(text, "a\nb\n");
        assert_eq!(ending, super::LineEnding::Windows);
        assert_eq!(normalize_line_endings("a\nb").1, super::LineEnding::Unix);
    }
}
