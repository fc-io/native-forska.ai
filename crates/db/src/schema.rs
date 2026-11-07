//! The tables, brought up to date in order by `PRAGMA user_version`. Add a
//! migration at the end; never change one that has shipped.

use rusqlite::Connection;

const MIGRATIONS: &[&str] = &[
    // 1: the document journal, the session and the mutation outbox.
    r#"
    -- A document: a file's or an untitled buffer's text. `snapshot` is its
    -- text at `snapshot_version`; the operations after it bring it up to
    -- date. For a file, the snapshot is what the file held at
    -- `file_version`, as last read or written, with the file's modified
    -- time and length then, to notice changes made underneath.
    CREATE TABLE documents (
        id TEXT PRIMARY KEY NOT NULL,
        path TEXT,
        snapshot TEXT NOT NULL,
        snapshot_version INTEGER NOT NULL,
        file_version INTEGER,
        file_modified_ns INTEGER,
        file_len INTEGER,
        crlf INTEGER NOT NULL DEFAULT 0,
        created_at INTEGER NOT NULL,
        updated_at INTEGER NOT NULL
    );
    CREATE INDEX documents_by_path ON documents (path);

    -- An edit: the byte range of the text at `base_version` and what
    -- replaces it, which makes `version`. Kept until a snapshot or a file
    -- holds it, and the outbox of a document to sync later.
    CREATE TABLE operations (
        document_id TEXT NOT NULL REFERENCES documents (id) ON DELETE CASCADE,
        version INTEGER NOT NULL,
        base_version INTEGER NOT NULL,
        start INTEGER NOT NULL,
        end INTEGER NOT NULL,
        text TEXT NOT NULL,
        created_at INTEGER NOT NULL,
        PRIMARY KEY (document_id, version)
    ) WITHOUT ROWID;

    -- What to bring back on launch, such as each window's tabs, as JSON.
    CREATE TABLE session (
        key TEXT PRIMARY KEY NOT NULL,
        value TEXT NOT NULL,
        updated_at INTEGER NOT NULL
    );

    -- Changes to the server's data made here, applied locally at once and
    -- kept until the server has them. A pending change to the same thing
    -- replaces the one before it.
    CREATE TABLE outbox (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        kind TEXT NOT NULL,
        entity_key TEXT NOT NULL,
        payload TEXT NOT NULL,
        status TEXT NOT NULL DEFAULT 'pending',
        attempts INTEGER NOT NULL DEFAULT 0,
        created_at INTEGER NOT NULL,
        updated_at INTEGER NOT NULL
    );
    CREATE UNIQUE INDEX outbox_pending ON outbox (kind, entity_key)
        WHERE status = 'pending';
    "#,
    // 2: your decisions on human classification rows.
    r#"
    -- A decision you made on a record of a project's human classification
    -- row: `project` is the id the journal keeps the project's text under,
    -- `row` the row's id in its layout, `article` the id of the article the
    -- record is of and `answer` "yes", "no" or "maybe". Kept here, not in
    -- the layout, so a decision neither pauses the run nor makes a
    -- revision, and thousands of them stay out of the project's file.
    CREATE TABLE human_decisions (
        project TEXT NOT NULL,
        row INTEGER NOT NULL,
        article TEXT NOT NULL,
        answer TEXT NOT NULL,
        decided_at INTEGER NOT NULL,
        PRIMARY KEY (project, row, article)
    ) WITHOUT ROWID;
    "#,
];

pub(crate) fn migrate(connection: &mut Connection) -> rusqlite::Result<()> {
    let version: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
    for (ix, migration) in MIGRATIONS.iter().enumerate().skip(version as usize) {
        let transaction = connection.transaction()?;
        transaction.execute_batch(migration)?;
        transaction.pragma_update(None, "user_version", ix as i64 + 1)?;
        transaction.commit()?;
    }
    Ok(())
}
