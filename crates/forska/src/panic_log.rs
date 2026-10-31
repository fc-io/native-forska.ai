//! Writes each panic to a log file, as a shipped app has no terminal to
//! print it to. The `dist` profile aborts on a panic on any thread, so the
//! hook is the last code that runs: it writes what panicked, where, and a
//! backtrace, then the default hook prints the panic to stderr as before.
//! `docs/production-builds.md` ("Panics") tells how to read the backtrace.

use std::{
    backtrace::Backtrace,
    fmt::Write as _,
    fs::{self, File, OpenOptions},
    io::{self, Write as _},
    panic::{self, PanicHookInfo},
    path::{Path, PathBuf},
};

use chrono::SecondsFormat;

/// The size past which the next panic starts the log over, so an app that
/// panics at every launch doesn't fill the disk.
pub const MAX_LEN: u64 = 1 << 20;

/// Where panics are written: `~/Library/Logs/forska.ai/panics.log` on macOS,
/// where Console lists it, and `logs/panics.log` in the data directory on
/// other platforms, or in `FORSKA_DATA_DIR` when that is set.
pub fn path() -> Option<PathBuf> {
    let dir = if cfg!(target_os = "macos") && !db::data_dir_is_set() {
        dirs::home_dir()?.join("Library/Logs/forska.ai")
    } else {
        db::data_dir()?.join("logs")
    };
    Some(dir.join("panics.log"))
}

/// Writes every panic from now on to the log at `path`, then passes it to
/// the hook that was set before.
pub fn install(path: PathBuf) {
    let previous = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        let entry = entry(info, &Backtrace::force_capture());
        if let Err(err) = append(&path, &entry) {
            eprintln!(
                "forska: couldn't write the panic to {}: {err}",
                path.display()
            );
        }
        previous(info);
    }));
}

/// The panic's entry: when and in which build, the thread, where and what,
/// and the backtrace with each frame's address, which a stripped build
/// can't name. On macOS the executable's slide follows, which turns the
/// addresses into the binary's own.
fn entry(info: &PanicHookInfo, backtrace: &Backtrace) -> String {
    let mut entry = String::new();
    let now = chrono::Local::now().to_rfc3339_opts(SecondsFormat::Secs, false);
    let version = env!("CARGO_PKG_VERSION");
    let (os, arch) = (std::env::consts::OS, std::env::consts::ARCH);
    let _ = writeln!(entry, "--- {now}, forska.ai {version} on {os} {arch}");
    let thread = std::thread::current();
    let thread = thread.name().unwrap_or("<unnamed>");
    let location = info
        .location()
        .map(|at| format!(" at {at}"))
        .unwrap_or_default();
    let _ = writeln!(entry, "thread '{thread}' panicked{location}:");
    let message = info.payload_as_str().unwrap_or("Box<dyn Any>");
    let _ = writeln!(entry, "{message}");
    #[cfg(target_os = "macos")]
    {
        // SAFETY: dyld's function takes any index, and 0 is the executable.
        let slide = unsafe { _dyld_get_image_vmaddr_slide(0) };
        let _ = writeln!(entry, "slide: {slide:#x}");
    }
    let _ = writeln!(entry, "stack backtrace:\n{backtrace:#}");
    entry
}

#[cfg(target_os = "macos")]
unsafe extern "C" {
    /// How far from its built address dyld loaded the image at `index`.
    fn _dyld_get_image_vmaddr_slide(index: u32) -> isize;
}

/// Adds `entry` to the end of the log at `path`, in one write, so panics on
/// two threads at once don't interleave. A log past [`MAX_LEN`] starts over.
pub fn append(path: &Path, entry: &str) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut file = if fs::metadata(path).is_ok_and(|log| log.len() > MAX_LEN) {
        File::create(path)?
    } else {
        OpenOptions::new().create(true).append(true).open(path)?
    };
    file.write_all(entry.as_bytes())
}
