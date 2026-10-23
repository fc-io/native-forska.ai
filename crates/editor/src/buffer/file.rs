//! Writing a buffer's file so that a crash or power cut leaves either the
//! old file or the new one, never half of one, and reading it back.

use std::{
    fs,
    io::{self, Write as _},
    path::Path,
    sync::atomic::{AtomicUsize, Ordering},
};

use db::FileStamp;
use gpui_kit::component::input::Rope;

use super::normalize_line_endings;

/// Writes `contents` to a temporary file next to `path`, syncs it, renames
/// it over `path` and syncs the directory, so the file is never half
/// written and the rename itself survives a power cut. The file keeps its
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
        // On macOS, Rust's `sync_all` is `F_FULLFSYNC`, which flushes the
        // drive's cache too.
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
    result?;
    sync_dir(dir)
}

/// Syncs the directory, so the rename into it is on disk.
#[cfg(unix)]
fn sync_dir(dir: &Path) -> io::Result<()> {
    fs::File::open(dir)?.sync_all()
}

/// Windows has no directory fsync that works without extra rights; NTFS
/// journals the rename itself.
#[cfg(not(unix))]
fn sync_dir(_dir: &Path) -> io::Result<()> {
    Ok(())
}

/// What a write found.
pub(super) enum Outcome {
    /// It wrote the file, which now has this stamp.
    Written(Option<FileStamp>),
    /// The file had changed underneath since it was last read or written,
    /// so it was left alone.
    Conflict,
}

/// The file's text with LF line endings, or `None` when there is no file.
pub(super) fn read_text(path: &Path) -> io::Result<Option<String>> {
    match fs::read(path) {
        Ok(bytes) => {
            let text = String::from_utf8(bytes).map_err(|_| {
                io::Error::new(io::ErrorKind::InvalidData, "the file is not UTF-8 text")
            })?;
            Ok(Some(text))
        }
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(err),
    }
}

/// Whether the file at `path` still holds what it held when it was
/// stamped `stamp` with `text`: its stamp is the same, or its text is.
/// A file that is gone counts as unchanged, so writing brings it back.
pub(super) fn unchanged(path: &Path, stamp: Option<FileStamp>, text: &Rope) -> io::Result<bool> {
    let current = FileStamp::of(path)?;
    if current.is_none() || current == stamp {
        return Ok(true);
    }
    Ok(read_text(path)?.is_some_and(|on_disk| normalize_line_endings(&on_disk).0 == *text))
}

/// Writes `contents` to `path`, unless `expected`, the stamp and text the
/// file had when last read or written, shows it changed underneath since.
pub(super) fn write(
    path: &Path,
    contents: &str,
    expected: Option<(Option<FileStamp>, Rope)>,
) -> io::Result<Outcome> {
    if let Some((stamp, text)) = expected
        && !unchanged(path, stamp, &text)?
    {
        return Ok(Outcome::Conflict);
    }
    atomic_write(path, contents.as_bytes())?;
    Ok(Outcome::Written(FileStamp::of(path)?))
}
