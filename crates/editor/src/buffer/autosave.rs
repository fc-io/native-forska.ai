//! Writing the file without being asked: [`AUTOSAVE_DELAY`] after typing
//! stops, and at once when the editor loses focus, its tab is switched
//! away from or closes, or the window closes or the app quits. A write
//! that fails shows on the tab and is tried again, ever more slowly, until
//! it succeeds.
//!
//! Each write first checks that the file is as it was last read or
//! written. If it changed underneath edits not yet written to it, the
//! buffer keeps its text, the file is left alone, and the tab shows Zed's
//! conflict dot until the user picks one, as Zed's prompt asks
//! ([`CONFLICT_MESSAGE`]).

use std::time::Duration;

use db::{FileRecord, FileStamp};
use futures::{FutureExt as _, future::Shared};

use super::{file::Outcome, *};

/// How long after the last edit the file is written: Zed's
/// `autosave: { after_delay: { milliseconds: 1000 } }`.
pub const AUTOSAVE_DELAY: Duration = Duration::from_secs(1);
/// The first retry after a failed write; each failure doubles it.
const FIRST_RETRY: Duration = Duration::from_secs(1);
/// The longest wait between retries.
const MAX_RETRY: Duration = Duration::from_secs(60);
/// Zed's question about a file changed on disk since editing began.
pub const CONFLICT_MESSAGE: &str =
    "This file has changed on disk since you started editing it. Do you want to overwrite it?";

/// The file as last read or written.
pub(super) struct FileState {
    /// The version of the text the file holds.
    pub(super) version: u64,
    /// The file's stamp then, to notice changes made underneath.
    pub(super) stamp: Option<FileStamp>,
    /// The text it holds.
    pub(super) text: Rope,
}

#[derive(Default)]
pub(super) struct Autosave {
    /// The write [`AUTOSAVE_DELAY`] after the last edit.
    idle: Option<Task<()>>,
    /// The last write started, which the next one and a flush wait for.
    writing: Option<Shared<Task<()>>>,
    /// How many writes have started and finished.
    started: u64,
    finished: u64,
    /// Why the last write failed, until one succeeds.
    error: Option<SharedString>,
    failures: u32,
    retry: Option<Task<()>>,
    /// The file changed underneath unwritten edits: nothing is written
    /// until the user picks a version.
    pub(super) conflict: bool,
    /// The next write overwrites the file, whatever it holds.
    overwrite: bool,
    /// Whether the text may go to the file, where only some texts may.
    pub(super) guard: Option<WriteGuard>,
}

/// Whether a text may be written to the buffer's file: a project's text,
/// say, only while it is a layout. A text it turns down stays in the
/// journal, and the file keeps what it holds until a text it takes.
pub type WriteGuard = Rc<dyn Fn(&str) -> bool>;

impl Buffer {
    /// Whether the file doesn't hold the text: there is a file to write and
    /// it holds an older version, or none yet.
    pub fn has_unwritten_edits(&self) -> bool {
        self.path.is_some()
            && self
                .file
                .as_ref()
                .is_none_or(|file| file.version != self.version)
    }

    /// Why writing the file failed, until a write succeeds.
    pub fn write_error(&self) -> Option<&SharedString> {
        self.autosave.error.as_ref()
    }

    /// Whether the file changed on disk underneath edits not yet written to
    /// it, so the buffer waits for the user to pick one.
    pub fn has_conflict(&self) -> bool {
        self.autosave.conflict
    }

    /// Writes the file only with texts `guard` takes (see [`WriteGuard`]),
    /// and now the text, if it does and the file doesn't hold it.
    pub fn set_write_guard(&mut self, guard: WriteGuard, cx: &mut Context<Self>) {
        self.autosave.guard = Some(guard);
        if self.has_unwritten_edits() {
            self.write_now(cx);
        }
    }

    /// Whether the guard, if there is one, lets the text go to the file.
    fn may_write(&self) -> bool {
        self.autosave
            .guard
            .as_ref()
            .is_none_or(|guard| guard(&self.text.to_string()))
    }

    /// Writes the file [`AUTOSAVE_DELAY`] from now, unless another edit
    /// comes first; an untitled buffer's journal is compacted instead.
    pub(super) fn schedule_write(&mut self, cx: &mut Context<Self>) {
        self.autosave.idle = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(AUTOSAVE_DELAY).await;
            this.update(cx, |this, cx| this.write_now(cx)).ok();
        }));
    }

    /// Writes what the file doesn't hold yet, now: on focus loss, a tab
    /// switch or close. An untitled buffer compacts its journal instead.
    pub fn write_now(&mut self, cx: &mut Context<Self>) {
        self.autosave.idle = None;
        if self.path.is_none() {
            let text = self.text.clone();
            self.compact(self.version, &text, None, cx);
            return;
        }
        let needed = self.has_unwritten_edits() || self.autosave.error.is_some();
        if !needed || self.autosave.conflict || !self.may_write() {
            return;
        }
        self.autosave.retry = None;
        self.autosave.started += 1;
        let previous = self.autosave.writing.take();
        let task = cx.spawn(async move |this, cx| {
            if let Some(previous) = previous {
                previous.await;
            }
            // What to write, as it is once the write before has finished.
            let next = this.update(cx, |this, _| this.next_write()).ok().flatten();
            if let Some((path, version, text, contents, expected)) = next {
                let result = cx
                    .background_spawn(async move { file::write(&path, &contents, expected) })
                    .await;
                this.update(cx, |this, cx| this.finish_write(version, text, result, cx))
                    .ok();
            }
            this.update(cx, |this, _| this.autosave.finished += 1).ok();
        });
        self.autosave.writing = Some(task.shared());
    }

    /// The write to make now, if one is still needed: the path, the version
    /// and its text, the file's contents, and what the file should still
    /// hold, unless it is to be overwritten.
    #[allow(clippy::type_complexity)]
    fn next_write(
        &mut self,
    ) -> Option<(
        PathBuf,
        u64,
        Rope,
        String,
        Option<(Option<FileStamp>, Rope)>,
    )> {
        let path = self.path.clone()?;
        let needed = self.has_unwritten_edits() || self.autosave.error.is_some();
        if !needed || self.autosave.conflict || !self.may_write() {
            return None;
        }
        let mut contents = self.text.to_string();
        if self.line_ending == LineEnding::Windows {
            contents = contents.replace('\n', "\r\n");
        }
        let expected = if std::mem::take(&mut self.autosave.overwrite) {
            None
        } else {
            self.file
                .as_ref()
                .map(|file| (file.stamp, file.text.clone()))
        };
        Some((path, self.version, self.text.clone(), contents, expected))
    }

    fn finish_write(
        &mut self,
        version: u64,
        text: Rope,
        result: io::Result<Outcome>,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok(Outcome::Written(stamp)) => {
                self.autosave.error = None;
                self.autosave.failures = 0;
                let record = FileRecord { version, stamp };
                self.compact(version, &text, Some(record), cx);
                self.file = Some(FileState {
                    version,
                    stamp,
                    text,
                });
            }
            Ok(Outcome::Conflict) => self.autosave.conflict = true,
            Err(err) => {
                self.autosave.error = Some(err.to_string().into());
                self.autosave.failures += 1;
                let delay = FIRST_RETRY
                    .saturating_mul(1 << (self.autosave.failures - 1).min(6))
                    .min(MAX_RETRY);
                self.autosave.retry = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(delay).await;
                    this.update(cx, |this, cx| this.write_now(cx)).ok();
                }));
            }
        }
        cx.notify();
    }

    /// Writes what is pending now, and resolves once the file holds it, the
    /// write has failed, or a conflict holds it back.
    pub fn flush(&mut self, cx: &mut Context<Self>) -> impl Future<Output = ()> + use<> {
        self.write_now(cx);
        let writing = self.autosave.writing.clone();
        async move {
            if let Some(writing) = writing {
                writing.await;
            }
        }
    }

    /// Tries a failed write again now.
    pub fn retry_write(&mut self, cx: &mut Context<Self>) {
        if self.autosave.error.is_some() {
            self.write_now(cx);
        }
    }

    /// Looks at the file on disk, as the window comes to the front: a
    /// buffer the file holds all of takes its new text, as Zed reloads one;
    /// one with edits the file doesn't hold, under a file that changed,
    /// has a conflict.
    pub fn check_file(&mut self, cx: &mut Context<Self>) {
        let (Some(path), Some(file)) = (self.path.clone(), self.file.as_ref()) else {
            return;
        };
        if self.autosave.conflict || self.is_writing() {
            return;
        }
        let (stamp, text) = (file.stamp, file.text.clone());
        let read = cx.background_spawn(async move {
            match file::unchanged(&path, stamp, &text) {
                Ok(true) | Err(_) => None,
                Ok(false) => {
                    let stamp = FileStamp::of(&path).ok().flatten();
                    let on_disk = file::read_text(&path).ok().flatten()?;
                    Some((normalize_line_endings(&on_disk).0, stamp))
                }
            }
        });
        cx.spawn(async move |this, cx| {
            let Some((on_disk, stamp)) = read.await else {
                return;
            };
            this.update(cx, |this, cx| this.file_changed(on_disk, stamp, cx))
                .ok();
        })
        .detach();
    }

    /// Whether a write is under way, whose own change to the file isn't
    /// one made underneath.
    fn is_writing(&self) -> bool {
        self.autosave.started != self.autosave.finished
    }

    fn file_changed(&mut self, on_disk: String, stamp: Option<FileStamp>, cx: &mut Context<Self>) {
        let Some(file) = &self.file else {
            return;
        };
        if self.is_writing() {
            return;
        }
        if file.text == on_disk {
            if let Some(file) = &mut self.file {
                file.stamp = stamp;
            }
        } else if self.has_unwritten_edits() {
            self.autosave.conflict = true;
            cx.notify();
        } else {
            self.take_file_text(on_disk, stamp, cx);
        }
    }

    /// Makes `on_disk`, the file's text, the buffer's, as an edit the
    /// journal records, and the file's version.
    fn take_file_text(
        &mut self,
        on_disk: String,
        stamp: Option<FileStamp>,
        cx: &mut Context<Self>,
    ) {
        self.set_text(&on_disk, cx);
        self.autosave.idle = None;
        let text = self.text.clone();
        let record = FileRecord {
            version: self.version,
            stamp,
        };
        self.compact(self.version, &text, Some(record), cx);
        self.file = Some(FileState {
            version: self.version,
            stamp,
            text,
        });
        cx.notify();
    }

    /// Settles a conflict with the buffer's text: Zed's "Overwrite".
    pub fn overwrite(&mut self, cx: &mut Context<Self>) {
        if self.autosave.conflict {
            self.autosave.conflict = false;
            self.autosave.overwrite = true;
            self.write_now(cx);
            cx.notify();
        }
    }

    /// Settles a conflict with the file's text: Zed's "Discard". The
    /// buffer's text stays in its undo history.
    pub fn reload(&mut self, cx: &mut Context<Self>) -> Task<io::Result<()>> {
        let Some(path) = self.path.clone() else {
            return Task::ready(Ok(()));
        };
        let read = cx.background_spawn(async move {
            let stamp = FileStamp::of(&path)?;
            let text = file::read_text(&path)?.unwrap_or_default();
            io::Result::Ok((normalize_line_endings(&text).0, stamp))
        });
        cx.spawn(async move |this, cx| {
            let (on_disk, stamp) = read.await?;
            this.update(cx, |this, cx| {
                this.autosave.conflict = false;
                this.take_file_text(on_disk, stamp, cx);
            })
            .ok();
            Ok(())
        })
    }

    /// Moves the buffer's file to `path`, or gives an untitled buffer its
    /// first file there, and writes it: macOS's Move To…. It isn't a save;
    /// the buffer is saved all along.
    pub fn move_to(&mut self, path: PathBuf, cx: &mut Context<Self>) -> Task<io::Result<()>> {
        let path = normalize_path(&path);
        if self.path.as_deref() == Some(path.as_path()) {
            return Task::ready(Ok(()));
        }
        let old = self.path.clone();
        let rename = cx.background_spawn({
            let path = path.clone();
            async move {
                let Some(old) = old.filter(|old| old.exists()) else {
                    return io::Result::Ok(false);
                };
                // Across volumes a rename fails; the write below makes the
                // new file and the old one goes after.
                Ok(match std::fs::rename(&old, &path) {
                    Ok(()) => true,
                    Err(_) => {
                        std::fs::remove_file(&old).ok();
                        false
                    }
                })
            }
        });
        cx.spawn(async move |this, cx| {
            let renamed = rename.await?;
            let flushed = this.update(cx, |this, cx| {
                if let Some(old) = this.path.take() {
                    unregister(&old, cx.entity_id(), cx);
                }
                register(path.clone(), cx.weak_entity(), cx);
                this.path = Some(path.clone());
                match (&mut this.file, renamed) {
                    // The renamed file holds what it did, now here.
                    (Some(file), true) => file.stamp = FileStamp::of(&path).ok().flatten(),
                    _ => {
                        this.file = None;
                        this.autosave.overwrite = true;
                    }
                }
                this.autosave.conflict = false;
                if let Some(db) = db::Db::global(cx)
                    && this.journaled
                {
                    db.set_document_path(&this.id, Some(&path));
                }
                cx.emit(BufferEvent::FileChanged);
                cx.notify();
                this.flush(cx)
            });
            let closed = || io::Error::other("the buffer closed");
            flushed.map_err(|_| closed())?.await;
            this.read_with(cx, |this, _| match this.write_error() {
                Some(err) => Err(io::Error::other(err.to_string())),
                None => Ok(()),
            })
            .map_err(|_| closed())?
        })
    }
}
