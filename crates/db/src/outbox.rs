//! The mutation outbox ("State and retries" in `AGENTS.md`): a change to
//! the server's data, such as an edit to a prompt, is applied to the
//! in-memory model at once and queued here, in the same commit as the
//! journal's edits, so it survives a crash. Launch applies what is still
//! pending over the server's data. Replaying it to the server, with
//! `backon`, and rolling back on a permanent error come with the API.
//!
//! A change replaces the pending change to the same thing (`kind` and
//! `key`), as each carries the whole new state, so typing queues one row
//! per prompt, not one per key.

use rusqlite::params;

use crate::{Db, now_millis};

/// A change waiting for the server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mutation {
    pub id: i64,
    /// What it changes, such as `"prompt.edit"`.
    pub kind: String,
    /// Which one, such as the prompt's id.
    pub key: String,
    /// The change, as JSON.
    pub payload: String,
    pub created_at: i64,
}

impl Db {
    /// Queues a change, replacing the pending change of the same `kind`
    /// to the same `key`.
    pub fn enqueue_mutation(&self, kind: &str, key: &str, payload: String) {
        let (kind, key) = (kind.to_string(), key.to_string());
        self.write(move |db| {
            db.execute(
                "INSERT INTO outbox (kind, entity_key, payload, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?4)
                 ON CONFLICT (kind, entity_key) WHERE status = 'pending'
                 DO UPDATE SET payload = ?3, updated_at = ?4",
                params![kind, key, payload, now_millis()],
            )?;
            Ok(())
        });
    }

    /// The pending changes of `kind`, oldest first.
    pub fn pending_mutations(&self, kind: &str) -> Vec<Mutation> {
        let kind = kind.to_string();
        self.read(move |db| {
            let mut statement = db.prepare(
                "SELECT id, kind, entity_key, payload, created_at FROM outbox
                 WHERE status = 'pending' AND kind = ?1 ORDER BY id",
            )?;
            statement
                .query_map(params![kind], |row| {
                    Ok(Mutation {
                        id: row.get(0)?,
                        kind: row.get(1)?,
                        key: row.get(2)?,
                        payload: row.get(3)?,
                        created_at: row.get(4)?,
                    })
                })?
                .collect()
        })
        .unwrap_or_else(|err| {
            eprintln!("forska: reading the outbox failed: {err}");
            Vec::new()
        })
    }
}
