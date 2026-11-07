//! Your decisions on the records of a project's human classification rows,
//! by project, row and article: yours, as you screen a record or resolve a
//! conflict, beside the sample's or a file's. They are kept here and not in
//! the project's layout, which a decision would change, pausing its run,
//! and which thousands of them would fill. A project's decisions move with
//! it to another file and go with it.

use rusqlite::params;

use crate::{Db, now_millis};

/// A decision kept: the answer to the article `article` on the row `row`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HumanDecision {
    pub row: usize,
    pub article: String,
    /// "yes", "no" or "maybe".
    pub answer: String,
    /// When it was made, in milliseconds since the Unix epoch.
    pub decided_at: i64,
}

impl Db {
    /// Keeps `answer` as the decision on the article `article` of the row
    /// `row` of the project `project`, in place of the one before.
    pub fn put_human_decision(&self, project: &str, row: usize, article: &str, answer: &str) {
        let (project, article, answer) =
            (project.to_string(), article.to_string(), answer.to_string());
        self.write(move |db| {
            db.execute(
                "INSERT INTO human_decisions (project, row, article, answer, decided_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT (project, row, article) DO UPDATE SET answer = ?4, decided_at = ?5",
                params![project, row as i64, article, answer, now_millis()],
            )?;
            Ok(())
        });
    }

    /// The decisions of the project `project`, by row, then article.
    pub fn human_decisions(&self, project: &str) -> Vec<HumanDecision> {
        let project = project.to_string();
        self.read(move |db| {
            let mut statement = db.prepare(
                "SELECT row, article, answer, decided_at FROM human_decisions
                 WHERE project = ?1 ORDER BY row, article",
            )?;
            statement
                .query_map(params![project], |row| {
                    Ok(HumanDecision {
                        row: row.get::<_, i64>(0)? as usize,
                        article: row.get(1)?,
                        answer: row.get(2)?,
                        decided_at: row.get(3)?,
                    })
                })?
                .collect()
        })
        .unwrap_or_else(|err| {
            eprintln!("forska: reading the human decisions failed: {err}");
            Vec::new()
        })
    }

    /// Keeps the decisions of the project `from` under `to`, where it has
    /// moved, in place of any `to` had.
    pub fn move_human_decisions(&self, from: &str, to: &str) {
        if from == to {
            return;
        }
        let (from, to) = (from.to_string(), to.to_string());
        self.write(move |db| {
            db.execute(
                "DELETE FROM human_decisions WHERE project = ?1",
                params![to],
            )?;
            db.execute(
                "UPDATE human_decisions SET project = ?2 WHERE project = ?1",
                params![from, to],
            )?;
            Ok(())
        });
    }

    /// Forgets the decisions of the project `project`, or with `row`, those
    /// of that row alone.
    pub fn forget_human_decisions(&self, project: &str, row: Option<usize>) {
        let project = project.to_string();
        self.write(move |db| {
            match row {
                Some(row) => db.execute(
                    "DELETE FROM human_decisions WHERE project = ?1 AND row = ?2",
                    params![project, row as i64],
                )?,
                None => db.execute(
                    "DELETE FROM human_decisions WHERE project = ?1",
                    params![project],
                )?,
            };
            Ok(())
        });
    }
}
