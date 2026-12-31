use std::fs;
use std::path::Path;

use rusqlite::Connection;

use crate::error::AppError;

pub struct Database {
    conn: Connection,
}

impl Database {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, AppError> {
        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }

        let conn = Connection::open(path)?;
        Self::init(conn)
    }

    pub fn open_in_memory() -> Result<Self, AppError> {
        let conn = Connection::open_in_memory()?;
        Self::init(conn)
    }

    pub(crate) fn conn(&self) -> &Connection {
        &self.conn
    }

    pub(crate) fn conn_mut(&mut self) -> &mut Connection {
        &mut self.conn
    }

    fn init(conn: Connection) -> Result<Self, AppError> {
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA busy_timeout = 5000;

             CREATE TABLE IF NOT EXISTS day_scores (
                 date         TEXT PRIMARY KEY,
                 physical     INTEGER NOT NULL DEFAULT 0 CHECK (physical >= 0),
                 intellectual INTEGER NOT NULL DEFAULT 0 CHECK (intellectual >= 0),
                 mild_bad     INTEGER NOT NULL DEFAULT 0 CHECK (mild_bad >= 0),
                 severe_bad   INTEGER NOT NULL DEFAULT 0 CHECK (severe_bad >= 0)
             );

             CREATE TABLE IF NOT EXISTS tasks (
                 id             INTEGER PRIMARY KEY AUTOINCREMENT,
                 title          TEXT NOT NULL CHECK (length(trim(title)) > 0),
                 reward         TEXT NOT NULL CHECK (reward IN ('physical', 'intellectual')),
                 schedule_kind  TEXT NOT NULL CHECK (schedule_kind IN ('one_time', 'monthly')),
                 deadline       TEXT,
                 completed_on   TEXT,
                 day_of_month   INTEGER CHECK (day_of_month IS NULL OR (day_of_month BETWEEN 1 AND 31)),
                 start_cycle    TEXT,
                 next_due_cycle TEXT,
                 CHECK (
                     (schedule_kind = 'one_time'
                         AND day_of_month IS NULL
                         AND start_cycle IS NULL
                         AND next_due_cycle IS NULL)
                     OR
                     (schedule_kind = 'monthly'
                         AND deadline IS NULL
                         AND completed_on IS NULL
                         AND start_cycle IS NOT NULL
                         AND next_due_cycle IS NOT NULL)
                 )
             );

             CREATE TABLE IF NOT EXISTS task_completions (
                 id           INTEGER PRIMARY KEY AUTOINCREMENT,
                 task_id      INTEGER NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
                 completed_on TEXT NOT NULL,
                 cycle        TEXT,
                 reward       TEXT NOT NULL CHECK (reward IN ('physical', 'intellectual'))
             );",
        )?;

        Ok(Self { conn })
    }
}
