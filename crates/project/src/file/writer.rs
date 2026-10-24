//! A file that writes itself ([`FileWriter`]): given what it is to hold, it
//! is written on the background executor, at most once every
//! [`WRITE_INTERVAL`] while that keeps changing, so that typing doesn't
//! write at each keystroke. A write goes to a temporary file renamed over
//! the file (`editor::atomic_write`), one write at a time and in the order
//! they were started, and one that fails is tried again after 1, 2, 4…
//! seconds, up to a minute apart. What is pending is written as the app
//! quits. The prompt files are written so; a project's file is written as
//! an editor's is (see [`super::ProjectState`]).

use std::{
    io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

use editor::atomic_write;
use gpui_kit::*;

/// The most often a file is written while what it is to hold keeps
/// changing.
pub const WRITE_INTERVAL: Duration = Duration::from_millis(500);
/// How long a failed write waits before it is tried again, at first and at
/// the most.
const FIRST_RETRY: Duration = Duration::from_secs(1);
const MAX_RETRY: Duration = Duration::from_secs(60);

/// A file written again by itself as what it is to hold changes.
pub struct FileWriter {
    path: PathBuf,
    writer: Arc<Writer>,
    /// The number of the last write started, and of the last that landed.
    started: u64,
    landed: u64,
    /// What the file holds, as far as is known: what it held when this
    /// took it on, or the last written.
    written: Option<String>,
    /// What the write under way writes, until it lands or fails.
    writing: Option<String>,
    /// What the file is to hold.
    contents: Option<String>,
    /// The wait for the next write, then the write.
    write: Option<Task<()>>,
    /// After a write failed, how long the next waits.
    retry: Option<Duration>,
    _quit: Subscription,
}

/// Writes a file, one write at a time and in the order they were started:
/// one started before another that has landed is dropped, so that it can't
/// land over it.
struct Writer {
    path: PathBuf,
    landed: Mutex<u64>,
}

impl Writer {
    fn write(&self, number: u64, contents: &str) -> io::Result<()> {
        let mut landed = self.landed.lock().unwrap_or_else(|err| err.into_inner());
        if number <= *landed {
            return Ok(());
        }
        atomic_write(&self.path, contents.as_bytes())?;
        *landed = number;
        Ok(())
    }
}

impl FileWriter {
    /// Keeps the file at `path`, which holds `written`, or nothing known.
    pub fn new(path: PathBuf, written: Option<String>, cx: &mut Context<Self>) -> Self {
        // A quit the app didn't start, as from the Dock, still writes what
        // is pending, within GPUI's shutdown time.
        let quit = cx.on_app_quit(|this, _| {
            this.write_now();
            async {}
        });
        Self {
            writer: Arc::new(Writer {
                path: path.clone(),
                landed: Mutex::new(0),
            }),
            path,
            started: 0,
            landed: 0,
            written,
            writing: None,
            contents: None,
            write: None,
            retry: None,
            _quit: quit,
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// What the file holds, as far as is known.
    pub fn written(&self) -> Option<&str> {
        self.written.as_deref()
    }

    /// Whether the file holds what it is to hold.
    pub fn is_written(&self) -> bool {
        self.unwritten().is_none()
    }

    /// Whether `text` is what this writer wrote, is writing or is to
    /// write, to tell its own writes from another program's.
    pub fn holds(&self, text: &str) -> bool {
        [&self.written, &self.writing, &self.contents]
            .into_iter()
            .any(|known| known.as_deref() == Some(text))
    }

    /// What the file is to hold, while it doesn't hold it.
    fn unwritten(&self) -> Option<&String> {
        self.contents
            .as_ref()
            .filter(|contents| self.written.as_ref() != Some(*contents))
    }

    /// Makes `contents` what the file is to hold: unless a write is waiting
    /// already, one waits [`WRITE_INTERVAL`], or after a failure longer,
    /// then writes what is to be written by then.
    pub fn set(&mut self, contents: String, cx: &mut Context<Self>) {
        self.contents = Some(contents);
        self.schedule(cx);
    }

    /// Writes nothing more until something is set again: what was to be
    /// written is dropped.
    pub fn cancel(&mut self) {
        self.contents = None;
    }

    /// Takes in that the file holds `text`, as another program left it:
    /// nothing it was to hold is written over it.
    pub fn reset(&mut self, text: String) {
        self.written = Some(text);
        self.contents = None;
    }

    fn schedule(&mut self, cx: &mut Context<Self>) {
        if self.write.is_some() || self.unwritten().is_none() {
            return;
        }
        let wait = self.retry.unwrap_or(WRITE_INTERVAL);
        self.write = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            let write = this.update(cx, |this, cx| {
                let contents = this.unwritten()?.clone();
                Some(this.start(contents, cx))
            });
            if let Ok(Some(write)) = write {
                write.await;
            }
            // What changed meanwhile, or failed, is written next.
            this.update(cx, |this, cx| {
                this.write = None;
                this.schedule(cx);
            })
            .ok();
        }));
    }

    /// Writes `contents` on the background executor. Resolves once it has
    /// landed, or failed.
    fn start(&mut self, contents: String, cx: &mut Context<Self>) -> Task<()> {
        self.started += 1;
        self.writing = Some(contents.clone());
        let (writer, number) = (self.writer.clone(), self.started);
        let write = cx.background_spawn({
            let contents = contents.clone();
            async move { writer.write(number, &contents) }
        });
        cx.spawn(async move |this, cx| {
            let result = write.await;
            this.update(cx, |this, _| this.landed(number, contents, result))
                .ok();
        })
    }

    /// Takes in how the write `number` of `contents` went.
    fn landed(&mut self, number: u64, contents: String, result: io::Result<()>) {
        if number == self.started {
            self.writing = None;
        }
        match result {
            Ok(()) => {
                if number > self.landed {
                    self.landed = number;
                    self.written = Some(contents);
                }
                self.retry = None;
            }
            Err(err) => {
                eprintln!("forska: couldn't write {}: {err}", self.path.display());
                let retry = self.retry.map_or(FIRST_RETRY, |retry| retry * 2);
                self.retry = Some(retry.min(MAX_RETRY));
            }
        }
    }

    /// Writes what is pending now, as a window closes. Resolves once it
    /// has landed, or failed.
    pub fn flush(&mut self, cx: &mut Context<Self>) -> Task<()> {
        let Some(contents) = self.unwritten().cloned() else {
            return Task::ready(());
        };
        self.write = None;
        self.start(contents, cx)
    }

    /// Writes what is pending at once, on this thread, as the app quits.
    pub fn write_now(&mut self) {
        if let Some(contents) = self.unwritten().cloned() {
            self.write = None;
            self.started += 1;
            let result = self.writer.write(self.started, &contents);
            self.landed(self.started, contents, result);
        }
    }
}
