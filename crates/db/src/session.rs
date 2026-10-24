//! What to bring back on launch, by key: each window's panes and tabs, and
//! the project windows that were open, as JSON their owners write and read.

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

    /// Forgets what is kept under `key`.
    pub fn delete_session(&self, key: &str) {
        let key = key.to_string();
        self.write(move |db| {
            db.execute("DELETE FROM session WHERE key = ?1", params![key])?;
            Ok(())
        });
    }

    /// Every key starting with `prefix` and what is kept under it, by key.
    pub fn sessions_with_prefix(&self, prefix: &str) -> Vec<(String, String)> {
        let prefix = prefix.to_string();
        self.read(move |db| {
            let mut statement = db.prepare(
                "SELECT key, value FROM session WHERE substr(key, 1, length(?1)) = ?1
                 ORDER BY key",
            )?;
            statement
                .query_map(params![prefix], |row| Ok((row.get(0)?, row.get(1)?)))?
                .collect()
        })
        .unwrap_or_default()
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
