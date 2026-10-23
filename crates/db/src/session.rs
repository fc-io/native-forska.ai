//! What to bring back on launch, by key: the workspace's panes and tabs, as
//! JSON its owner writes and reads.

use rusqlite::{OptionalExtension as _, params};

use crate::{Db, now_millis};

impl Db {
    /// Keeps `value` under `key`, replacing what was there.
    pub fn put_session(&self, key: &str, value: String) {
        let key = key.to_string();
        self.write(move |db| {
            db.execute(
                "INSERT INTO session (key, value, updated_at) VALUES (?1, ?2, ?3)
                 ON CONFLICT (key) DO UPDATE SET value = ?2, updated_at = ?3",
                params![key, value, now_millis()],
            )?;
            Ok(())
        });
    }

    /// What is kept under `key`.
    pub fn session(&self, key: &str) -> Option<String> {
        let key = key.to_string();
        self.read(move |db| {
            db.query_row(
                "SELECT value FROM session WHERE key = ?1",
                params![key],
                |row| row.get(0),
            )
            .optional()
        })
        .unwrap_or(None)
    }
}
