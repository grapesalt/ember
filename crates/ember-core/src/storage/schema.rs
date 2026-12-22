use rusqlite::Connection;

use crate::{Error, Result};

/// The version of [`SCHEMA`]. After a release, a schema change must raise this
/// and teach [`apply`] to upgrade existing databases.
const SCHEMA_VERSION: i64 = 2;

/// Instants are in microseconds since the Unix epoch. A to-do's due date and
/// time are local, as ISO 8601 text.
const SCHEMA: &str = "
CREATE TABLE todo (
    todo_id      BLOB PRIMARY KEY,
    todo_title   TEXT NOT NULL,
    todo_desc    TEXT,
    created_at   INTEGER NOT NULL,
    due_date     TEXT,
    due_time     TEXT,
    -- The due date and time last chosen, before any deferral.
    chosen_date  TEXT,
    chosen_time  TEXT,
    -- How the to-do repeats, such as `days:7` or `months:1:31`, if it does.
    repeat       TEXT,
    -- The to-do created when this repeating one was finished, if it still
    -- exists.
    next_id      BLOB REFERENCES todo (todo_id) ON DELETE SET NULL,
    priority     INTEGER NOT NULL CHECK (priority IN (0, 1, 2)),
    deferred     INTEGER NOT NULL CHECK (deferred >= 0),
    completed_at INTEGER,
    revision     INTEGER NOT NULL CHECK (revision >= 0),
    updated_at   INTEGER NOT NULL,
    CHECK (due_time IS NULL OR due_date IS NOT NULL),
    CHECK (repeat IS NULL OR due_date IS NOT NULL)
);

CREATE INDEX todo_completed ON todo (completed_at)
    WHERE completed_at IS NOT NULL;

CREATE TABLE task (
    task_id    BLOB PRIMARY KEY,
    task_title TEXT NOT NULL,
    task_desc  TEXT,
    start_time INTEGER NOT NULL,
    end_time   INTEGER CHECK (end_time >= start_time),
    todo_id    BLOB REFERENCES todo (todo_id) ON DELETE SET NULL,
    -- 0 is tracked and 1 manual.
    kind       INTEGER NOT NULL CHECK (kind IN (0, 1, 2)),
    revision   INTEGER NOT NULL CHECK (revision >= 0),
    updated_at INTEGER NOT NULL,
    -- Only a tracked task can be running.
    CHECK (end_time IS NOT NULL OR kind = 0)
);

CREATE UNIQUE INDEX task_running ON task ((end_time IS NULL))
    WHERE end_time IS NULL;
CREATE INDEX task_todo ON task (todo_id);
-- For reading the tasks of a period, and a page of tasks at a time.
CREATE INDEX task_start ON task (start_time);
CREATE INDEX task_end ON task (end_time);

-- Notifications already sent: a kind, the task or to-do they were about, and
-- what made them due, so the same one is never sent twice.
CREATE TABLE notified (
    kind    TEXT NOT NULL,
    subject BLOB NOT NULL,
    key     TEXT NOT NULL,
    PRIMARY KEY (kind, subject, key)
);

-- A single row of values the core needs across restarts.
CREATE TABLE state (
    id             INTEGER PRIMARY KEY CHECK (id = 0),
    heartbeat      INTEGER,
    suspended_task BLOB
);
INSERT INTO state (id) VALUES (0);

-- Settings that differ from their defaults, by name.
CREATE TABLE settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
";

/// Creates the schema in a new database, upgrades an older one, and refuses an
/// unknown version.
pub(super) fn apply(connection: &Connection) -> Result<()> {
    let transaction = connection.unchecked_transaction()?;
    let found =
        transaction.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    match found {
        0 => {
            transaction.execute_batch(SCHEMA)?;
            transaction.pragma_update(None, "user_version", SCHEMA_VERSION)?;
        }
        // Version 2 has no away time, which was kind 2.
        1 => {
            transaction.execute("DELETE FROM task WHERE kind = 2", [])?;
            transaction.pragma_update(None, "user_version", SCHEMA_VERSION)?;
        }
        SCHEMA_VERSION => {}
        _ => return Err(Error::UnsupportedDatabase(found)),
    }
    transaction.commit()?;
    Ok(())
}
