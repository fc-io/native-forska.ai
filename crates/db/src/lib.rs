//! The app's local database: one SQLite file in the platform's app data
//! directory (`FORSKA_DATA_DIR` overrides it), in WAL mode with
//! `synchronous=FULL` and, on macOS, `fullfsync`, so a commit is on the
//! disk itself and not just in its cache when it returns.
//!
//! One background thread owns the connection and does every write, as
//! "State and retries" in `AGENTS.md` prescribes. Writes queue up and commit
//! together, at most every [`COMMIT_INTERVAL`]: a write after a quiet spell
//! commits at once, and writes that keep coming commit a batch each
//! interval, so typing reaches the disk within about that long, without
//! waiting for a pause. Reads go through the same thread, after what is
//! queued, so they see every earlier write.
//!
//! It holds the document journal ([`journal`]), the open tabs
//! ([`session`]), the mutation outbox ([`outbox`]) and your decisions on
//! the records of the projects' human classification rows
//! ([`human_decisions`]); the `Store` tables to come go here too
//! ([`schema`]).
//!
//! It depends on no other crate of the app.

pub mod human_decisions;
pub mod journal;
pub mod outbox;
mod schema;
pub mod session;

use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    thread::JoinHandle,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use gpui_kit::{App, Global};
use rusqlite::{Connection, Transaction, TransactionBehavior};

pub use human_decisions::HumanDecision;
pub use journal::{FileRecord, FileStamp, NewDocument, Operation, StoredDocument};
pub use outbox::Mutation;
pub use rusqlite;

/// The longest a write waits in the queue before it commits, while writes
/// keep coming: what a power cut can lose of what was typed.
pub const COMMIT_INTERVAL: Duration = Duration::from_millis(150);

/// The database file's name in the data directory.
pub const FILE_NAME: &str = "forska.db";

type WriteFn = Box<dyn FnOnce(&Transaction) -> rusqlite::Result<()> + Send>;
type ReadFn = Box<dyn FnOnce(&Connection) + Send>;

enum Command {
    Write(WriteFn),
    /// Commits what is queued, then answers.
    Flush(Sender<()>),
    /// Commits what is queued, then reads.
    Read(ReadFn),
    Shutdown,
}

/// A handle on the database. Clones share the writer; the last one to drop
/// commits what is queued and stops it.
#[derive(Clone)]
pub struct Db {
    inner: Arc<Inner>,
}

struct Inner {
    path: PathBuf,
    sender: Mutex<Sender<Command>>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

struct GlobalDb(Db);

impl Global for GlobalDb {}

/// The environment variable that names the data directory in place of the
/// platform's.
pub const DATA_DIR_ENV: &str = "FORSKA_DATA_DIR";

/// Where the app keeps its data: `FORSKA_DATA_DIR`, or `forska.ai` in the
/// platform's local app data directory (`~/Library/Application Support` on
/// macOS, `$XDG_DATA_HOME` or `~/.local/share` on Linux, `%LOCALAPPDATA%` on
/// Windows). On Windows it is the local one, not `%APPDATA%`, as Zed's is:
/// the database is written all the time and is this machine's, so it stays
/// out of a roaming profile. Beside the database are the app folders, the
/// project files and the AI Classifier prompts (see `project::app_folders`).
pub fn data_dir() -> Option<PathBuf> {
    resolve_data_dir(std::env::var_os(DATA_DIR_ENV), dirs::data_local_dir())
}

/// [`data_dir`] from the value of `FORSKA_DATA_DIR` and the platform's local
/// app data directory: an empty value counts as none.
pub fn resolve_data_dir(env: Option<OsString>, local: Option<PathBuf>) -> Option<PathBuf> {
    if let Some(dir) = env.filter(|dir| !dir.is_empty()) {
        return Some(PathBuf::from(dir));
    }
    local.map(|dir| dir.join("forska.ai"))
}

/// Whether `FORSKA_DATA_DIR` names the data directory.
pub fn data_dir_is_set() -> bool {
    std::env::var_os(DATA_DIR_ENV).is_some_and(|dir| !dir.is_empty())
}

/// Moves the database of builds that kept it in `%APPDATA%\forska.ai` into
/// `dir`, [`data_dir`]'s, unless `dir` has one already. Only Windows had
/// it elsewhere, and only without `FORSKA_DATA_DIR`; elsewhere this does
/// nothing.
pub fn adopt_roaming_database(dir: &Path) {
    if !cfg!(windows) || data_dir_is_set() {
        return;
    }
    let Some(roaming) = dirs::data_dir().map(|dir| dir.join("forska.ai")) else {
        return;
    };
    if let Err(err) = move_database(&roaming, dir) {
        eprintln!(
            "forska: couldn't move the database from {} to {}: {err}",
            roaming.display(),
            dir.display()
        );
    }
}

/// Moves the database in `from`, its WAL and shared-memory files with it,
/// into `to`, unless `to` has a database already or `from` has none.
/// Returns whether it moved one.
pub fn move_database(from: &Path, to: &Path) -> std::io::Result<bool> {
    if from == to || !from.join(FILE_NAME).exists() || to.join(FILE_NAME).exists() {
        return Ok(false);
    }
    std::fs::create_dir_all(to)?;
    // The WAL and shared-memory files first, so that the database never
    // arrives without the commits its WAL holds.
    for suffix in ["-wal", "-shm", ""] {
        let name = format!("{FILE_NAME}{suffix}");
        if from.join(&name).exists() {
            std::fs::rename(from.join(&name), to.join(&name))?;
        }
    }
    Ok(true)
}

/// Milliseconds since the Unix epoch, as the tables record times.
pub fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as i64)
}

impl Db {
    /// Opens the database at `path`, creating it and its directory, and
    /// brings its tables up to date.
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        Self::open_with_interval(path, COMMIT_INTERVAL)
    }

    /// [`Self::open`], committing at most every `interval`.
    pub fn open_with_interval(path: &Path, interval: Duration) -> rusqlite::Result<Self> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|err| {
                rusqlite::Error::SqliteFailure(
                    rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CANTOPEN),
                    Some(format!("create {}: {err}", dir.display())),
                )
            })?;
        }
        let mut connection = Connection::open(path)?;
        configure(&connection)?;
        schema::migrate(&mut connection)?;
        let (sender, receiver) = mpsc::channel();
        let thread = std::thread::Builder::new()
            .name("db-writer".into())
            .spawn(move || run(connection, receiver, interval))
            .expect("start the database writer");
        Ok(Self {
            inner: Arc::new(Inner {
                path: path.to_path_buf(),
                sender: Mutex::new(sender),
                thread: Mutex::new(Some(thread)),
            }),
        })
    }

    /// The database the app opened, if it opened one.
    pub fn global(cx: &App) -> Option<Db> {
        cx.try_global::<GlobalDb>().map(|db| db.0.clone())
    }

    /// Makes this the app's database.
    pub fn set_global(self, cx: &mut App) {
        cx.set_global(GlobalDb(self));
    }

    /// Forgets the app's database; it stops once no handle is left.
    pub fn remove_global(cx: &mut App) {
        if cx.has_global::<GlobalDb>() {
            cx.remove_global::<GlobalDb>();
        }
    }

    pub fn path(&self) -> &Path {
        &self.inner.path
    }

    fn send(&self, command: Command) -> bool {
        let sender = self
            .inner
            .sender
            .lock()
            .unwrap_or_else(|err| err.into_inner());
        sender.send(command).is_ok()
    }

    /// Queues a write. It commits with the others queued, within
    /// [`COMMIT_INTERVAL`]; a failing one is logged and the rest commit.
    pub fn write(&self, write: impl FnOnce(&Transaction) -> rusqlite::Result<()> + Send + 'static) {
        self.send(Command::Write(Box::new(write)));
    }

    /// Commits what is queued now. Waits up to `timeout` for it and returns
    /// whether it committed in time.
    pub fn flush(&self, timeout: Duration) -> bool {
        let (sender, receiver) = mpsc::channel();
        self.send(Command::Flush(sender)) && receiver.recv_timeout(timeout).is_ok()
    }

    /// Reads, after every write queued so far has committed. Blocks until
    /// the writer gets to it.
    pub fn read<T: Send + 'static>(
        &self,
        read: impl FnOnce(&Connection) -> rusqlite::Result<T> + Send + 'static,
    ) -> rusqlite::Result<T> {
        let (sender, receiver) = mpsc::channel();
        let sent = self.send(Command::Read(Box::new(move |connection| {
            sender.send(read(connection)).ok();
        })));
        let stopped = || rusqlite::Error::InvalidQuery;
        if !sent {
            return Err(stopped());
        }
        receiver.recv().unwrap_or_else(|_| Err(stopped()))
    }
}

impl Drop for Inner {
    fn drop(&mut self) {
        let sender = self.sender.lock().unwrap_or_else(|err| err.into_inner());
        sender.send(Command::Shutdown).ok();
        drop(sender);
        let thread = self
            .thread
            .lock()
            .unwrap_or_else(|err| err.into_inner())
            .take();
        if let Some(thread) = thread {
            thread.join().ok();
        }
    }
}

/// WAL, so reads don't wait on writes; `synchronous=FULL`, so each commit
/// syncs the log; and `fullfsync`, as a plain fsync on macOS leaves the
/// data in the drive's cache, where a power cut loses it. Other platforms
/// ignore the last two.
fn configure(connection: &Connection) -> rusqlite::Result<()> {
    connection.pragma_update(None, "journal_mode", "WAL")?;
    connection.pragma_update(None, "synchronous", "FULL")?;
    connection.pragma_update(None, "fullfsync", "ON")?;
    connection.pragma_update(None, "checkpoint_fullfsync", "ON")?;
    connection.pragma_update(None, "foreign_keys", "ON")?;
    connection.busy_timeout(Duration::from_secs(5))?;
    Ok(())
}

/// The writer: waits for writes, and commits them in batches at most every
/// `interval`, the first after a quiet spell at once.
fn run(mut connection: Connection, receiver: Receiver<Command>, interval: Duration) {
    let mut writer = Writer {
        pending: Vec::new(),
        last_commit: None,
    };
    let mut next: Option<Command> = None;
    loop {
        let command = match next.take() {
            Some(command) => command,
            None if writer.pending.is_empty() => match receiver.recv() {
                Ok(command) => command,
                Err(_) => break,
            },
            None => {
                let due = writer
                    .last_commit
                    .map_or_else(Instant::now, |at| at + interval);
                match receiver.recv_timeout(due.saturating_duration_since(Instant::now())) {
                    Ok(command) => command,
                    Err(RecvTimeoutError::Timeout) => {
                        writer.commit(&mut connection);
                        continue;
                    }
                    Err(RecvTimeoutError::Disconnected) => break,
                }
            }
        };
        match command {
            Command::Write(write) => {
                writer.pending.push(write);
                // Whatever else is already queued goes in the same batch.
                while let Ok(command) = receiver.try_recv() {
                    match command {
                        Command::Write(write) => writer.pending.push(write),
                        other => {
                            next = Some(other);
                            break;
                        }
                    }
                }
                let quiet = writer.last_commit.is_none_or(|at| at.elapsed() >= interval);
                if quiet {
                    writer.commit(&mut connection);
                }
            }
            Command::Flush(answer) => {
                writer.commit(&mut connection);
                answer.send(()).ok();
            }
            Command::Read(read) => {
                writer.commit(&mut connection);
                read(&connection);
            }
            Command::Shutdown => break,
        }
    }
    writer.commit(&mut connection);
}

struct Writer {
    pending: Vec<WriteFn>,
    last_commit: Option<Instant>,
}

impl Writer {
    fn commit(&mut self, connection: &mut Connection) {
        if !self.pending.is_empty() {
            commit_batch(connection, &mut self.pending);
            self.last_commit = Some(Instant::now());
        }
    }
}

/// Runs the queued writes in one transaction and commits it. A write that
/// fails is logged and left out; the others still commit.
fn commit_batch(connection: &mut Connection, pending: &mut Vec<WriteFn>) {
    let result = (|| {
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        for write in pending.drain(..) {
            transaction.execute_batch("SAVEPOINT queued")?;
            match write(&transaction) {
                Ok(()) => transaction.execute_batch("RELEASE queued")?,
                Err(err) => {
                    eprintln!("forska: a database write failed: {err}");
                    transaction.execute_batch("ROLLBACK TO queued; RELEASE queued")?;
                }
            }
        }
        transaction.commit()
    })();
    pending.clear();
    if let Err(err) = result {
        eprintln!("forska: committing to the database failed: {err}");
    }
}
