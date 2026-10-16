//! A text buffer: the text of one file, shared by every editor that shows
//! it, like Zed's `language::Buffer`. Editors keep their own cursor and
//! scroll position; the buffer keeps the text, the file and whether the text
//! differs from the file.

use std::{
    collections::HashMap,
    fs,
    io::{self, Write as _},
    ops::Range,
    path::{Path, PathBuf},
    rc::Rc,
    sync::atomic::{AtomicUsize, Ordering},
};

use gpui_kit::component::input::Rope;
use gpui_kit::*;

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
    /// The buffer has a new file, after Save As.
    FileChanged,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum LineEnding {
    #[default]
    Unix,
    Windows,
}

/// The open buffers by file, so a file opened twice shares one buffer, as
/// Zed's project shares one buffer per path.
#[derive(Default)]
struct BufferStore {
    buffers: HashMap<PathBuf, WeakEntity<Buffer>>,
}

impl Global for BufferStore {}

pub struct Buffer {
    text: Rope,
    /// The text as it was last loaded or saved.
    saved_text: Rope,
    path: Option<PathBuf>,
    line_ending: LineEnding,
    dirty: bool,
}

impl EventEmitter<BufferEvent> for Buffer {}

impl Buffer {
    /// A buffer holding `text`, which counts as saved at `path`. Without a
    /// path it is untitled, and any text in it is unsaved.
    pub fn new(text: &str, path: Option<PathBuf>, cx: &mut Context<Self>) -> Self {
        let (text, line_ending) = normalize_line_endings(text);
        let text = Rope::from_str(&text);
        let path = path.map(|path| normalize_path(&path));
        if let Some(path) = &path {
            register(path.clone(), cx.weak_entity(), cx);
        }
        let mut buffer = Self {
            saved_text: if path.is_some() {
                text.clone()
            } else {
                Rope::new()
            },
            text,
            path,
            line_ending,
            dirty: false,
        };
        buffer.dirty = buffer.text != buffer.saved_text;
        buffer
    }

    /// The buffer for the file at `path`: the one already open, or a new
    /// one read from disk in the background.
    pub fn open(path: &Path, cx: &mut App) -> Task<io::Result<Entity<Buffer>>> {
        let path = normalize_path(path);
        if let Some(buffer) = open_buffer(&path, cx) {
            return Task::ready(Ok(buffer));
        }
        let load = cx.background_executor().spawn({
            let path = path.clone();
            async move { fs::read(&path) }
        });
        cx.spawn(async move |cx| {
            let text = String::from_utf8(load.await?).map_err(|_| {
                io::Error::new(io::ErrorKind::InvalidData, "the file is not UTF-8 text")
            })?;
            Ok(cx.update(|cx| {
                // Another open of the same file may have finished first.
                open_buffer(&path, cx)
                    .unwrap_or_else(|| cx.new(|cx| Buffer::new(&text, Some(path), cx)))
            }))
        })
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

    /// The text differs from the file, or an untitled buffer has text.
    pub fn is_dirty(&self) -> bool {
        self.dirty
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
    pub(crate) fn update_from_editor(
        &mut self,
        text: &Rope,
        origin: EntityId,
        cx: &mut Context<Self>,
    ) {
        if let Some(edit) = diff(&self.text, text) {
            self.text = text.clone();
            self.edited(Some(origin), vec![edit], cx);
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
        for (range, text) in edits.iter().rev() {
            self.text.remove(range.clone());
            self.text.insert(range.start, text);
        }
        self.edited(None, edits, cx);
    }

    /// Replaces the whole text, as one edit of the part that changes.
    pub fn set_text(&mut self, text: &str, cx: &mut Context<Self>) {
        if let Some(edit) = diff(&self.text, &Rope::from_str(text)) {
            self.edit(vec![edit], cx);
        }
    }

    fn edited(&mut self, origin: Option<EntityId>, edits: Vec<Edit>, cx: &mut Context<Self>) {
        self.dirty = self.text != self.saved_text;
        cx.emit(BufferEvent::Edited {
            origin,
            edits: edits.into(),
        });
        cx.notify();
    }

    /// Writes the text to the buffer's file, after Zed's default
    /// `remove_trailing_whitespace_on_save` (except in Markdown, where
    /// trailing spaces break lines) and `ensure_final_newline_on_save`.
    pub fn save(&mut self, cx: &mut Context<Self>) -> Task<io::Result<()>> {
        let Some(path) = self.path.clone() else {
            return Task::ready(Err(io::Error::new(
                io::ErrorKind::NotFound,
                "the buffer has no file",
            )));
        };
        if self.language() != Some("markdown") {
            let edits = trailing_whitespace_edits(&self.text);
            self.edit(edits, cx);
        }
        let edits = final_newline_edits(&self.text);
        self.edit(edits, cx);

        let snapshot = self.text.clone();
        let mut contents = snapshot.to_string();
        if self.line_ending == LineEnding::Windows {
            contents = contents.replace('\n', "\r\n");
        }
        let write = cx
            .background_executor()
            .spawn(async move { atomic_write(&path, contents.as_bytes()) });
        cx.spawn(async move |this, cx| {
            write.await?;
            this.update(cx, |this, cx| {
                this.saved_text = snapshot;
                this.dirty = this.text != this.saved_text;
                cx.notify();
            })
            .ok();
            Ok(())
        })
    }

    /// Makes `path` the buffer's file and saves there.
    pub fn save_as(&mut self, path: PathBuf, cx: &mut Context<Self>) -> Task<io::Result<()>> {
        let path = normalize_path(&path);
        if let Some(old) = self.path.take() {
            unregister(&old, cx.entity_id(), cx);
        }
        register(path.clone(), cx.weak_entity(), cx);
        self.path = Some(path);
        cx.emit(BufferEvent::FileChanged);
        self.save(cx)
    }

    /// Zed's reload after "Don't Save": the text goes back to the file's,
    /// or to the last saved text if the file can't be read, and an untitled
    /// buffer empties.
    pub fn discard_changes(&mut self, cx: &mut Context<Self>) {
        let text = self
            .path
            .as_ref()
            .and_then(|path| fs::read_to_string(path).ok())
            .map(|text| normalize_line_endings(&text).0)
            .unwrap_or_else(|| self.saved_text.to_string());
        self.saved_text = Rope::from_str(&text);
        self.set_text(&text, cx);
        self.dirty = self.text != self.saved_text;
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

/// The path with symbolic links and `..` resolved, so one file has one
/// buffer. A file that doesn't exist yet keeps its name in its resolved
/// directory.
pub fn normalize_path(path: &Path) -> PathBuf {
    if let Ok(path) = fs::canonicalize(path) {
        return path;
    }
    match (path.parent(), path.file_name()) {
        (Some(parent), Some(name)) if !parent.as_os_str().is_empty() => fs::canonicalize(parent)
            .map(|parent| parent.join(name))
            .unwrap_or_else(|_| path.to_path_buf()),
        _ => path.to_path_buf(),
    }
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

/// Edits that remove the spaces and tabs at the end of each line.
fn trailing_whitespace_edits(text: &Rope) -> Vec<Edit> {
    let mut edits = Vec::new();
    let mut line_start = 0;
    let content = text.to_string();
    for line in content.split_inclusive('\n') {
        let body = line.strip_suffix('\n').unwrap_or(line);
        let trimmed = body.trim_end_matches([' ', '\t']);
        if trimmed.len() < body.len() {
            edits.push((
                line_start + trimmed.len()..line_start + body.len(),
                String::new(),
            ));
        }
        line_start += line.len();
    }
    edits
}

/// The edit that leaves a text ending in one newline and no other
/// whitespace, unless it is blank.
fn final_newline_edits(text: &Rope) -> Vec<Edit> {
    let content = text.to_string();
    let trimmed = content.trim_end_matches(['\n', ' ', '\t']);
    if trimmed.is_empty() || &content[trimmed.len()..] == "\n" {
        return Vec::new();
    }
    vec![(trimmed.len()..content.len(), "\n".to_string())]
}

/// Writes `contents` to a temporary file next to `path`, then renames it
/// over `path`, so the file is never half written. The file keeps its
/// permissions.
pub fn atomic_write(path: &Path, contents: &[u8]) -> io::Result<()> {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let name = path
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "the path has no file name"))?;
    let dir = match path.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir,
        _ => Path::new("."),
    };
    let temp = dir.join(format!(
        ".{}.{}-{}.tmp",
        name.to_string_lossy(),
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let result = (|| {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)?;
        file.write_all(contents)?;
        file.sync_all()?;
        drop(file);
        if let Ok(metadata) = fs::metadata(path) {
            fs::set_permissions(&temp, metadata.permissions())?;
        }
        fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

#[cfg(test)]
mod tests {
    use gpui_kit::component::input::Rope;

    use super::{Edit, diff, final_newline_edits, map_offset, trailing_whitespace_edits};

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
    fn on_save_edits_follow_zeds_defaults() {
        let text = Rope::from_str("a  \nb\t\n\nc ");
        let edits = trailing_whitespace_edits(&text);
        assert_eq!(
            edits,
            vec![
                (1..3, String::new()),
                (5..6, String::new()),
                (9..10, String::new())
            ]
        );
        assert_eq!(
            final_newline_edits(&Rope::from_str("a\n\n\n")),
            vec![(1..4, "\n".to_string())]
        );
        assert_eq!(
            final_newline_edits(&Rope::from_str("a\n")),
            Vec::<Edit>::new()
        );
        assert_eq!(
            final_newline_edits(&Rope::from_str("a")),
            vec![(1..1, "\n".to_string())]
        );
        assert_eq!(final_newline_edits(&Rope::new()), Vec::<Edit>::new());
    }
}
