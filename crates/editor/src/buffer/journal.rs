//! The buffer's side of the journal: each edit goes to `db` as it is made,
//! and a buffer opens from the journal where it holds edits its file
//! doesn't, as after a crash or a power cut.

use std::path::{Path, PathBuf};

use db::{Db, FileRecord, FileStamp, NewDocument, Operation, StoredDocument};

use super::*;

/// A new document id: a UUIDv7, so ids sort by when they were made.
pub(super) fn new_id() -> SharedString {
    uuid::Uuid::now_v7().to_string().into()
}

/// What a document opens from: the journal's copy and the file.
pub(super) struct Sources {
    stored: Option<StoredDocument>,
    /// The file's text and its stamp, read before it, or `None` when there
    /// is no file.
    disk: Option<(String, Option<FileStamp>)>,
}

/// Reads what the document `id`, or the file at `path`, opens from. A file
/// that can't be read fails, unless the journal holds edits for it.
fn read_sources(id: Option<&str>, path: Option<&Path>, db: Option<Db>) -> io::Result<Sources> {
    let stored = db.and_then(|db| match (id, path) {
        (Some(id), _) => db.document(id),
        (None, Some(path)) => db.document_for_path(path),
        (None, None) => None,
    });
    let path = path.or_else(|| stored.as_ref()?.path.as_deref());
    let disk = match path {
        Some(path) => {
            let stamp = FileStamp::of(path)?;
            match file::read_text(path) {
                Ok(Some(text)) => Some((text, stamp)),
                Ok(None)
                    if stored
                        .as_ref()
                        .is_some_and(StoredDocument::has_unwritten_edits) =>
                {
                    None
                }
                Ok(None) => {
                    return Err(io::Error::new(io::ErrorKind::NotFound, "the file is gone"));
                }
                Err(err) => return Err(err),
            }
        }
        None => None,
    };
    Ok(Sources { stored, disk })
}

/// A document as the journal and its file hold it, read to open a buffer
/// on ([`Buffer::open_read`]), off the main thread, where what it opens
/// with can be looked at first.
pub struct Document {
    id: Option<SharedString>,
    path: Option<PathBuf>,
    sources: Sources,
}

impl Document {
    /// Reads the document `id`, or the file at `path`, from the journal
    /// `db` and the file. A file that can't be read fails, unless the
    /// journal holds edits for it.
    pub fn read(
        id: Option<SharedString>,
        path: Option<PathBuf>,
        db: Option<Db>,
    ) -> io::Result<Self> {
        let path = path.map(|path| normalize_path(&path));
        let sources = read_sources(id.as_deref(), path.as_deref(), db)?;
        Ok(Self { id, path, sources })
    }

    /// The text a buffer opens with: the journal's where it holds edits the
    /// file doesn't, or for an untitled document, and else the file's.
    pub fn text(&self) -> String {
        match &self.sources.stored {
            Some(stored) if stored.path.is_none() || stored.has_unwritten_edits() => {
                stored.replay().0
            }
            _ => self.file_text().unwrap_or_default(),
        }
    }

    /// What the file holds, with its line breaks `\n`, if there is one.
    pub fn file_text(&self) -> Option<String> {
        let (text, _) = self.sources.disk.as_ref()?;
        Some(normalize_line_endings(text).0)
    }

    /// Whether the journal holds the document.
    pub fn is_journaled(&self) -> bool {
        self.sources.stored.is_some()
    }
}

/// Opens the document `id`, or the file at `path`, in the background.
pub(super) fn load(
    id: Option<SharedString>,
    path: Option<PathBuf>,
    cx: &mut App,
) -> Task<io::Result<Entity<Buffer>>> {
    let db = Db::global(cx);
    let read = cx
        .background_executor()
        .spawn(async move { Document::read(id, path, db) });
    cx.spawn(async move |cx| {
        let document = read.await?;
        Ok(cx.update(|cx| Buffer::open_read(document, None, cx)))
    })
}

impl Buffer {
    /// The buffer for `document`: the one open on it, or else one holding
    /// what it was read with. With `guard`, the file is written only with
    /// texts it takes, from the start.
    pub fn open_read(document: Document, guard: Option<WriteGuard>, cx: &mut App) -> Entity<Self> {
        let Document { id, path, sources } = document;
        // Another open of the same document may have finished first.
        let open = id
            .as_deref()
            .and_then(|id| buffer_for_id(id, cx))
            .or_else(|| path.as_deref().and_then(|path| open_buffer(path, cx)));
        match open {
            Some(buffer) => {
                if let Some(guard) = guard {
                    buffer.update(cx, |buffer, cx| buffer.set_write_guard(guard, cx));
                }
                buffer
            }
            None => cx.new(|cx| Buffer::from_sources(id, path, sources, guard, cx)),
        }
    }

    /// The buffer `sources` hold: the journal's text where it holds edits
    /// the file doesn't, or for an untitled document, and else the file's.
    fn from_sources(
        id: Option<SharedString>,
        path: Option<PathBuf>,
        sources: Sources,
        guard: Option<WriteGuard>,
        cx: &mut Context<Self>,
    ) -> Self {
        let Sources { stored, disk } = sources;
        match stored {
            Some(stored) if stored.path.is_none() || stored.has_unwritten_edits() => {
                Self::restored(stored, disk, guard, cx)
            }
            stored => {
                let path = path.or_else(|| stored.as_ref()?.path.clone());
                let (text, stamp) = disk.unwrap_or_default();
                // The file is the truth. The same document goes on, a
                // version further when the file changed since.
                let (id, version) = match &stored {
                    Some(stored) => {
                        let same = normalize_line_endings(&text).0 == stored.snapshot;
                        let version = stored.version() + u64::from(!same);
                        (stored.id.clone().into(), version)
                    }
                    None => (id.unwrap_or_else(new_id), 0),
                };
                let mut buffer = Self::with_id(id, &text, path, stamp, version, cx);
                buffer.autosave.guard = guard;
                buffer
            }
        }
    }

    /// The document as the journal holds it, with its edits. If the file
    /// changed underneath the edits it doesn't hold, the buffer keeps both:
    /// its text is the journal's and the file is left alone until the user
    /// picks one (see [`Buffer::has_conflict`]).
    fn restored(
        stored: StoredDocument,
        disk: Option<(String, Option<FileStamp>)>,
        guard: Option<WriteGuard>,
        cx: &mut Context<Self>,
    ) -> Self {
        let (text, version) = stored.replay();
        let id: SharedString = stored.id.clone().into();
        let mut buffer = Self::with_id(id, &text, stored.path.clone(), None, version, cx);
        buffer.autosave.guard = guard;
        buffer.line_ending = if stored.crlf {
            LineEnding::Windows
        } else {
            LineEnding::Unix
        };
        buffer.journaled = true;
        buffer.snapshot_version = stored.snapshot_version;
        buffer.file = stored.file.map(|recorded| {
            let snapshot = Rope::from_str(&stored.snapshot);
            let stamp = match &disk {
                Some((on_disk, stamp)) => {
                    let unchanged = *stamp == recorded.stamp
                        || normalize_line_endings(on_disk).0 == stored.snapshot;
                    if !unchanged {
                        buffer.autosave.conflict = true;
                    }
                    if unchanged { *stamp } else { recorded.stamp }
                }
                None => None,
            };
            FileState {
                version: recorded.version,
                stamp,
                text: snapshot,
            }
        });
        // The journal is ahead of the file: write it.
        if buffer.path.is_some() && buffer.has_unwritten_edits() {
            buffer.write_now(cx);
        }
        buffer
    }

    /// Journals `edits`, which turned `before` into the text, as one
    /// operation each, starting the document from `before` if the journal
    /// doesn't hold it yet.
    pub(super) fn journal_edits(&mut self, before: &Rope, edits: &[Edit], cx: &App) {
        let db = Db::global(cx);
        if let Some(db) = &db
            && !self.journaled
        {
            db.put_document(NewDocument {
                id: self.id.to_string(),
                path: self.path.clone(),
                text: before.to_string(),
                version: self.version,
                file: self.file_record(),
                crlf: self.line_ending == LineEnding::Windows,
            });
            self.journaled = true;
            self.snapshot_version = self.version;
        }
        // In the order they apply, last first, so each range is in the text
        // the one before left.
        for (range, text) in edits.iter().rev() {
            self.version += 1;
            if let Some(db) = &db {
                db.record_operation(
                    &self.id,
                    Operation {
                        version: self.version,
                        base_version: self.version - 1,
                        range: range.clone(),
                        text: text.clone(),
                    },
                );
            }
        }
    }

    /// What the journal records of the file: the version it holds.
    pub(super) fn file_record(&self) -> Option<FileRecord> {
        self.file.as_ref().map(|file| FileRecord {
            version: file.version,
            stamp: file.stamp,
        })
    }

    /// Makes `text`, the text at `version`, the journal's snapshot, dropping
    /// the edits up to it; with `file`, records that the file holds it.
    pub(super) fn compact(
        &mut self,
        version: u64,
        text: &Rope,
        file: Option<FileRecord>,
        cx: &App,
    ) {
        if !self.journaled || (self.snapshot_version >= version && file.is_none()) {
            return;
        }
        if let Some(db) = Db::global(cx) {
            db.compact_document(&self.id, version, text.to_string(), file);
            self.snapshot_version = version;
        }
    }
}
