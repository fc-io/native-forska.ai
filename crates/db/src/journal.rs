//! The document journal: each document's text as a snapshot and the edits
//! made since, one row each, so an edit reaches the disk as soon as the
//! writer commits it, whether or not its file has been written. Once the
//! file holds an edit, the snapshot takes its place ([`Db::compact_document`]).
//!
//! Each edit applies to the version before it and makes the next, so the
//! same rows can later go to the server, as a sync's outbox.

use std::{
    collections::HashSet,
    io,
    ops::Range,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

use rusqlite::{OptionalExtension as _, Row, params};

use crate::{Db, now_millis};

/// What tells a file apart from how it was: its modified time and length.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileStamp {
    pub modified_ns: i64,
    pub len: u64,
}

impl FileStamp {
    /// The file's stamp, or `None` when there is no file.
    pub fn of(path: &Path) -> io::Result<Option<FileStamp>> {
        match std::fs::metadata(path) {
            Ok(metadata) => {
                let modified_ns = metadata
                    .modified()?
                    .duration_since(UNIX_EPOCH)
                    .map_or(0, |since| since.as_nanos() as i64);
                Ok(Some(FileStamp {
                    modified_ns,
                    len: metadata.len(),
                }))
            }
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(err) => Err(err),
        }
    }
}

/// The version of a document its file holds, and the file's stamp then.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileRecord {
    pub version: u64,
    pub stamp: Option<FileStamp>,
}

/// A document to journal from here on: its text at `version`.
#[derive(Clone, Debug)]
pub struct NewDocument {
    pub id: String,
    pub path: Option<PathBuf>,
    pub text: String,
    pub version: u64,
    pub file: Option<FileRecord>,
    pub crlf: bool,
}

/// An edit: `range`, in bytes of the text at `base_version`, replaced by
/// `text`, which makes `version`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Operation {
    pub version: u64,
    pub base_version: u64,
    pub range: Range<usize>,
    pub text: String,
}

/// A document as the journal holds it.
#[derive(Clone, Debug)]
pub struct StoredDocument {
    pub id: String,
    pub path: Option<PathBuf>,
    pub snapshot: String,
    pub snapshot_version: u64,
    pub file: Option<FileRecord>,
    pub crlf: bool,
    pub operations: Vec<Operation>,
    pub updated_at: i64,
}

impl StoredDocument {
    /// The text with the edits applied, in order, and its version. A gap
    /// or an edit that doesn't fit stops it there.
    pub fn replay(&self) -> (String, u64) {
        let mut text = self.snapshot.clone();
        let mut version = self.snapshot_version;
        for operation in &self.operations {
            if operation.version <= version {
                continue;
            }
            let range = &operation.range;
            let fits = operation.base_version == version
                && range.start <= range.end
                && range.end <= text.len()
                && text.is_char_boundary(range.start)
                && text.is_char_boundary(range.end);
            if !fits {
                break;
            }
            text.replace_range(range.clone(), &operation.text);
            version = operation.version;
        }
        (text, version)
    }

    /// The version the edits bring it to.
    pub fn version(&self) -> u64 {
        self.replay().1
    }

    /// Whether it holds edits its file doesn't: always for an untitled
    /// document with text.
    pub fn has_unwritten_edits(&self) -> bool {
        match self.file {
            Some(file) => self.version() > file.version,
            None => self.path.is_some() || !self.replay().0.is_empty(),
        }
    }
}

fn path_text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

impl Db {
    /// Starts journaling a document, or starts it again from `document`,
    /// dropping the edits it held.
    pub fn put_document(&self, document: NewDocument) {
        self.write(move |db| {
            let now = now_millis();
            db.execute(
                "DELETE FROM operations WHERE document_id = ?1",
                params![document.id],
            )?;
            db.execute(
                "INSERT INTO documents (id, path, snapshot, snapshot_version, file_version,
                     file_modified_ns, file_len, crlf, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9)
                 ON CONFLICT (id) DO UPDATE SET path = ?2, snapshot = ?3,
                     snapshot_version = ?4, file_version = ?5, file_modified_ns = ?6,
                     file_len = ?7, crlf = ?8, updated_at = ?9",
                params![
                    document.id,
                    document.path.as_deref().map(path_text),
                    document.text,
                    document.version as i64,
                    document.file.map(|file| file.version as i64),
                    document
                        .file
                        .and_then(|file| file.stamp)
                        .map(|stamp| stamp.modified_ns),
                    document
                        .file
                        .and_then(|file| file.stamp)
                        .map(|stamp| stamp.len as i64),
                    document.crlf,
                    now,
                ],
            )?;
            Ok(())
        });
    }

    /// Journals an edit to the document `id`.
    pub fn record_operation(&self, id: &str, operation: Operation) {
        let id = id.to_string();
        self.write(move |db| {
            let now = now_millis();
            db.execute(
                "INSERT OR REPLACE INTO operations
                     (document_id, version, base_version, start, end, text, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    id,
                    operation.version as i64,
                    operation.base_version as i64,
                    operation.range.start as i64,
                    operation.range.end as i64,
                    operation.text,
                    now,
                ],
            )?;
            db.execute(
                "UPDATE documents SET updated_at = ?2 WHERE id = ?1",
                params![id, now],
            )?;
            Ok(())
        });
    }

    /// Makes `text`, the document's text at `version`, its snapshot, and
    /// drops the edits it holds. With `file`, records that the file holds
    /// that version, as after it was written.
    pub fn compact_document(&self, id: &str, version: u64, text: String, file: Option<FileRecord>) {
        let id = id.to_string();
        self.write(move |db| {
            db.execute(
                "UPDATE documents SET snapshot = ?2, snapshot_version = ?3,
                     file_version = COALESCE(?4, file_version),
                     file_modified_ns = CASE WHEN ?4 IS NULL THEN file_modified_ns ELSE ?5 END,
                     file_len = CASE WHEN ?4 IS NULL THEN file_len ELSE ?6 END,
                     updated_at = ?7
                 WHERE id = ?1",
                params![
                    id,
                    text,
                    version as i64,
                    file.map(|file| file.version as i64),
                    file.and_then(|file| file.stamp)
                        .map(|stamp| stamp.modified_ns),
                    file.and_then(|file| file.stamp)
                        .map(|stamp| stamp.len as i64),
                    now_millis(),
                ],
            )?;
            db.execute(
                "DELETE FROM operations WHERE document_id = ?1 AND version <= ?2",
                params![id, version as i64],
            )?;
            Ok(())
        });
    }

    /// Gives the document `id` a file, or takes it away.
    pub fn set_document_path(&self, id: &str, path: Option<&Path>) {
        let (id, path) = (id.to_string(), path.map(path_text));
        self.write(move |db| {
            db.execute(
                "UPDATE documents SET path = ?2, updated_at = ?3 WHERE id = ?1",
                params![id, path, now_millis()],
            )?;
            Ok(())
        });
    }

    /// Gives the document `id` the id `to`, with its edits, in place of any
    /// document `to` named before.
    pub fn rename_document(&self, id: &str, to: &str) {
        let (id, to) = (id.to_string(), to.to_string());
        if id == to {
            return;
        }
        self.write(move |db| {
            db.execute("DELETE FROM documents WHERE id = ?1", params![to])?;
            db.execute(
                "INSERT INTO documents (id, path, snapshot, snapshot_version, file_version,
                     file_modified_ns, file_len, crlf, created_at, updated_at)
                 SELECT ?2, path, snapshot, snapshot_version, file_version,
                     file_modified_ns, file_len, crlf, created_at, ?3
                 FROM documents WHERE id = ?1",
                params![id, to, now_millis()],
            )?;
            db.execute(
                "UPDATE operations SET document_id = ?2 WHERE document_id = ?1",
                params![id, to],
            )?;
            db.execute("DELETE FROM documents WHERE id = ?1", params![id])?;
            Ok(())
        });
    }

    /// Forgets the document `id` and its edits.
    pub fn delete_document(&self, id: &str) {
        let id = id.to_string();
        self.write(move |db| {
            db.execute("DELETE FROM documents WHERE id = ?1", params![id])?;
            Ok(())
        });
    }

    /// The document `id`, as the journal holds it.
    pub fn document(&self, id: &str) -> Option<StoredDocument> {
        let id = id.to_string();
        self.read(move |db| {
            let document = db
                .query_row(
                    &format!("SELECT {DOCUMENT_COLUMNS} FROM documents WHERE id = ?1"),
                    params![id],
                    document_from_row,
                )
                .optional()?;
            document
                .map(|document| with_operations(db, document))
                .transpose()
        })
        .unwrap_or_else(|err| {
            eprintln!("forska: reading a document from the journal failed: {err}");
            None
        })
    }

    /// The most recently edited document for the file at `path`.
    pub fn document_for_path(&self, path: &Path) -> Option<StoredDocument> {
        let path = path_text(path);
        self.read(move |db| {
            let document = db
                .query_row(
                    &format!(
                        "SELECT {DOCUMENT_COLUMNS} FROM documents WHERE path = ?1
                         ORDER BY updated_at DESC LIMIT 1"
                    ),
                    params![path],
                    document_from_row,
                )
                .optional()?;
            document
                .map(|document| with_operations(db, document))
                .transpose()
        })
        .unwrap_or(None)
    }

    /// The documents with files that hold edits their files don't, as
    /// after a crash, or a write that kept failing until the tab closed.
    pub fn unwritten_documents(&self) -> Vec<StoredDocument> {
        self.read(|db| {
            let mut statement = db.prepare(&format!(
                "SELECT {DOCUMENT_COLUMNS} FROM documents WHERE path IS NOT NULL
                 AND EXISTS (SELECT 1 FROM operations WHERE document_id = documents.id
                     AND version > COALESCE(documents.file_version, -1))
                 ORDER BY updated_at"
            ))?;
            let documents: Vec<StoredDocument> = statement
                .query_map([], document_from_row)?
                .collect::<rusqlite::Result<_>>()?;
            documents
                .into_iter()
                .map(|document| with_operations(db, document))
                .collect()
        })
        .unwrap_or_default()
    }

    /// Drops the documents not in `keep` that lose nothing by going: those
    /// whose files hold all their edits, and any last edited more than
    /// `max_age_ms` ago.
    pub fn retain_documents(&self, keep: HashSet<String>, max_age_ms: i64) {
        self.write(move |db| {
            let cutoff = now_millis() - max_age_ms;
            let mut statement = db.prepare(&format!("SELECT {DOCUMENT_COLUMNS} FROM documents"))?;
            let documents: Vec<StoredDocument> = statement
                .query_map([], document_from_row)?
                .collect::<rusqlite::Result<_>>()?;
            drop(statement);
            for document in documents {
                if keep.contains(&document.id) {
                    continue;
                }
                let document = with_operations(db, document)?;
                if !document.has_unwritten_edits() || document.updated_at < cutoff {
                    db.execute("DELETE FROM documents WHERE id = ?1", params![document.id])?;
                }
            }
            Ok(())
        });
    }
}

const DOCUMENT_COLUMNS: &str = "id, path, snapshot, snapshot_version, file_version, \
     file_modified_ns, file_len, crlf, updated_at";

fn document_from_row(row: &Row) -> rusqlite::Result<StoredDocument> {
    let file_version: Option<i64> = row.get(4)?;
    let modified_ns: Option<i64> = row.get(5)?;
    let len: Option<i64> = row.get(6)?;
    let stamp = modified_ns.zip(len).map(|(modified_ns, len)| FileStamp {
        modified_ns,
        len: len as u64,
    });
    Ok(StoredDocument {
        id: row.get(0)?,
        path: row.get::<_, Option<String>>(1)?.map(PathBuf::from),
        snapshot: row.get(2)?,
        snapshot_version: row.get::<_, i64>(3)? as u64,
        file: file_version.map(|version| FileRecord {
            version: version as u64,
            stamp,
        }),
        crlf: row.get(7)?,
        operations: Vec::new(),
        updated_at: row.get(8)?,
    })
}

fn with_operations(
    db: &rusqlite::Connection,
    mut document: StoredDocument,
) -> rusqlite::Result<StoredDocument> {
    let mut statement = db.prepare(
        "SELECT version, base_version, start, end, text FROM operations
         WHERE document_id = ?1 ORDER BY version",
    )?;
    document.operations = statement
        .query_map(params![document.id], |row| {
            Ok(Operation {
                version: row.get::<_, i64>(0)? as u64,
                base_version: row.get::<_, i64>(1)? as u64,
                range: row.get::<_, i64>(2)? as usize..row.get::<_, i64>(3)? as usize,
                text: row.get(4)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(document)
}
