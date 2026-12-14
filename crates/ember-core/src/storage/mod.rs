//! Storage: the SQLite database behind the core.
//!
//! This covers opening the database, running transactions, and reading and
//! writing to-dos, tasks and the values kept across restarts. The
//! rules about that data live with the types, and the tables are defined in
//! `schema`. Nothing here is visible outside the crate.

mod schema;

use std::path::Path;
use std::str::FromStr;

use jiff::Timestamp;
use jiff::civil::{Date, Time};
use rusqlite::types::Type;
use rusqlite::{
    Connection, OptionalExtension, Row, Transaction, TransactionBehavior,
    params,
};
use uuid::Uuid;

use crate::{Error, Priority, Result, Task, TaskKind, Todo, TodoKind};

const TODO_COLUMNS: &str = "todo_id, todo_title, todo_desc, created_at, due_date, priority, deferred, completed_at, revision, due_time, repeat";
const TASK_COLUMNS: &str = "task_id, task_title, task_desc, start_time, end_time, todo_id, kind, revision";

/// The SQLite database. It only reads and writes; the rules live elsewhere.
pub(crate) struct Db {
    connection: Connection,
}

impl Db {
    pub(crate) fn open(path: &Path) -> Result<Self> {
        let connection = Connection::open(path)?;
        connection.pragma_update(None, "foreign_keys", true)?;
        schema::apply(&connection)?;
        // Set after the version check, so an unsupported database is not changed.
        connection.pragma_update(None, "journal_mode", "WAL")?;
        connection.pragma_update(None, "synchronous", "FULL")?;
        Ok(Self { connection })
    }

    /// Runs `work` so that all of its writes are saved, or none.
    pub(crate) fn transaction<T>(
        &self,
        work: impl FnOnce() -> Result<T>,
    ) -> Result<T> {
        let transaction = Transaction::new_unchecked(
            &self.connection,
            TransactionBehavior::Immediate,
        )?;
        let value = work()?;
        transaction.commit()?;
        Ok(value)
    }

    pub(crate) fn todo(&self, id: Uuid) -> Result<Option<Todo>> {
        let sql = format!("SELECT {TODO_COLUMNS} FROM todo WHERE todo_id = ?1");
        Ok(self
            .connection
            .query_row(&sql, [id], read_todo)
            .optional()?)
    }

    /// All to-dos, oldest first.
    pub(crate) fn todos(&self) -> Result<Vec<Todo>> {
        let sql = format!(
            "SELECT {TODO_COLUMNS} FROM todo ORDER BY created_at, todo_id"
        );
        self.list(&sql, [], read_todo)
    }

    /// Unfinished to-dos with a due date, earliest first, then by priority.
    pub(crate) fn scheduled_todos(&self) -> Result<Vec<Todo>> {
        let sql = format!(
            "SELECT {TODO_COLUMNS} FROM todo
             WHERE completed_at IS NULL AND due_date IS NOT NULL
             ORDER BY due_date, due_time, priority, todo_id"
        );
        self.list(&sql, [], read_todo)
    }

    /// Unfinished to-dos, by priority, then due date and time, undated last.
    pub(crate) fn open_todos(&self) -> Result<Vec<Todo>> {
        let sql = format!(
            "SELECT {TODO_COLUMNS} FROM todo WHERE completed_at IS NULL
             ORDER BY priority, due_date IS NULL, due_date,
                 due_time IS NULL, due_time, created_at, todo_id"
        );
        self.list(&sql, [], read_todo)
    }

    pub(crate) fn save_todo(
        &self,
        todo: &Todo,
        updated_at: Timestamp,
    ) -> Result<()> {
        self.connection.execute(
            "INSERT INTO todo (todo_id, todo_title, todo_desc, created_at,
                 due_date, priority, deferred, completed_at, updated_at,
                 revision, due_time, repeat, chosen_date, chosen_time)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?5, ?11)
             ON CONFLICT (todo_id) DO UPDATE SET
                 todo_title = ?2, todo_desc = ?3, due_date = ?5, priority = ?6,
                 deferred = ?7, completed_at = ?8, updated_at = ?9,
                 revision = ?10, due_time = ?11, repeat = ?12",
            params![
                todo.todo_id,
                todo.todo_title,
                todo.todo_desc,
                todo.created_at.as_microsecond(),
                todo.due_date.map(|date| date.to_string()),
                priority_to_sql(todo.priority),
                todo.deferred,
                todo.completed_at.map(Timestamp::as_microsecond),
                updated_at.as_microsecond(),
                todo.revision,
                todo.due_time.map(|time| time.to_string()),
                match todo.kind {
                    TodoKind::Manual => None,
                    TodoKind::Repeating(repeat) => Some(repeat.to_string()),
                },
            ],
        )?;
        Ok(())
    }

    /// The due date and time last chosen for a to-do.
    pub(crate) fn chosen_due(
        &self,
        id: Uuid,
    ) -> Result<(Option<Date>, Option<Time>)> {
        Ok(self.connection.query_row(
            "SELECT chosen_date, chosen_time FROM todo WHERE todo_id = ?1",
            [id],
            |row| Ok((optional_text(row, 0)?, optional_text(row, 1)?)),
        )?)
    }

    pub(crate) fn set_chosen_due(
        &self,
        id: Uuid,
        date: Option<Date>,
        time: Option<Time>,
    ) -> Result<()> {
        self.connection.execute(
            "UPDATE todo SET chosen_date = ?2, chosen_time = ?3
             WHERE todo_id = ?1",
            params![
                id,
                date.map(|date| date.to_string()),
                time.map(|time| time.to_string()),
            ],
        )?;
        Ok(())
    }

    pub(crate) fn delete_todo(&self, id: Uuid, now: Timestamp) -> Result<()> {
        // Unlink first, so the tasks record when they changed.
        self.connection.execute(
            "UPDATE task SET todo_id = NULL, revision = revision + 1, updated_at = ?2
             WHERE todo_id = ?1",
            params![id, now.as_microsecond()],
        )?;
        self.connection
            .execute("DELETE FROM todo WHERE todo_id = ?1", [id])?;
        self.forget_notified(id)
    }

    pub(crate) fn task(&self, id: Uuid) -> Result<Option<Task>> {
        let sql = format!("SELECT {TASK_COLUMNS} FROM task WHERE task_id = ?1");
        Ok(self
            .connection
            .query_row(&sql, [id], read_task)
            .optional()?)
    }

    /// All tasks, latest start first.
    pub(crate) fn tasks(&self) -> Result<Vec<Task>> {
        let sql = format!(
            "SELECT {TASK_COLUMNS} FROM task
             ORDER BY start_time DESC, task_id DESC"
        );
        self.list(&sql, [], read_task)
    }

    /// The distinct titles of tasks other than away time, most recently
    /// started first.
    pub(crate) fn recent_titles(&self) -> Result<Vec<String>> {
        self.list(
            "SELECT task_title FROM task WHERE kind != 2
             GROUP BY task_title ORDER BY max(start_time) DESC, task_title",
            [],
            |row| row.get(0),
        )
    }

    pub(crate) fn running_task(&self) -> Result<Option<Task>> {
        let sql =
            format!("SELECT {TASK_COLUMNS} FROM task WHERE end_time IS NULL");
        Ok(self.connection.query_row(&sql, [], read_task).optional()?)
    }

    /// The tasks linked to a to-do.
    pub(crate) fn tasks_for_todo(&self, todo_id: Uuid) -> Result<Vec<Task>> {
        let sql = format!("SELECT {TASK_COLUMNS} FROM task WHERE todo_id = ?1");
        self.list(&sql, [todo_id], read_task)
    }

    /// The tasks, other than `except`, that share time with `start` to `end`.
    /// A running task lasts until `now`.
    pub(crate) fn overlapping_tasks(
        &self,
        except: Option<Uuid>,
        start: Timestamp,
        end: Timestamp,
        now: Timestamp,
    ) -> Result<Vec<Task>> {
        let sql = format!(
            "SELECT {TASK_COLUMNS} FROM task WHERE task_id IS NOT ?1
             AND max(start_time, ?2) < min(coalesce(end_time, ?4), ?3)"
        );
        self.list(
            &sql,
            params![
                except,
                start.as_microsecond(),
                end.as_microsecond(),
                now.as_microsecond(),
            ],
            read_task,
        )
    }

    pub(crate) fn save_task(
        &self,
        task: &Task,
        updated_at: Timestamp,
    ) -> Result<()> {
        self.connection.execute(
            "INSERT INTO task (task_id, task_title, task_desc, start_time,
                 end_time, todo_id, kind, revision, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT (task_id) DO UPDATE SET
                 task_title = ?2, task_desc = ?3, start_time = ?4,
                 end_time = ?5, todo_id = ?6, kind = ?7, revision = ?8,
                 updated_at = ?9",
            params![
                task.task_id,
                task.task_title,
                task.task_desc,
                task.start_time.as_microsecond(),
                task.end_time.map(Timestamp::as_microsecond),
                task.todo_id,
                kind_to_sql(task.kind),
                task.revision,
                updated_at.as_microsecond(),
            ],
        )?;
        Ok(())
    }

    pub(crate) fn delete_task(&self, id: Uuid) -> Result<()> {
        self.connection
            .execute("DELETE FROM task WHERE task_id = ?1", [id])?;
        self.forget_notified(id)
    }

    pub(crate) fn was_notified(
        &self,
        kind: &str,
        subject: Uuid,
        key: &str,
    ) -> Result<bool> {
        Ok(self.connection.query_row(
            "SELECT EXISTS (SELECT 1 FROM notified
                 WHERE kind = ?1 AND subject = ?2 AND key = ?3)",
            params![kind, subject, key],
            |row| row.get(0),
        )?)
    }

    pub(crate) fn mark_notified(
        &self,
        kind: &str,
        subject: Uuid,
        key: &str,
    ) -> Result<()> {
        self.connection.execute(
            "INSERT OR IGNORE INTO notified (kind, subject, key)
             VALUES (?1, ?2, ?3)",
            params![kind, subject, key],
        )?;
        Ok(())
    }

    fn forget_notified(&self, subject: Uuid) -> Result<()> {
        self.connection
            .execute("DELETE FROM notified WHERE subject = ?1", [subject])?;
        Ok(())
    }

    pub(crate) fn heartbeat(&self) -> Result<Option<Timestamp>> {
        Ok(self.connection.query_row(
            "SELECT heartbeat FROM state",
            [],
            |row| optional_time(row, 0),
        )?)
    }

    pub(crate) fn set_heartbeat(&self, time: Timestamp) -> Result<()> {
        self.connection.execute(
            "UPDATE state SET heartbeat = ?1",
            [time.as_microsecond()],
        )?;
        Ok(())
    }

    pub(crate) fn suspended_task(&self) -> Result<Option<Uuid>> {
        Ok(self.connection.query_row(
            "SELECT suspended_task FROM state",
            [],
            |row| row.get(0),
        )?)
    }

    pub(crate) fn set_suspended_task(&self, id: Option<Uuid>) -> Result<()> {
        self.connection
            .execute("UPDATE state SET suspended_task = ?1", [id])?;
        Ok(())
    }

    pub(crate) fn setting(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .connection
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                [key],
                |row| row.get(0),
            )
            .optional()?)
    }

    /// Saves a setting, or removes it with `None`.
    pub(crate) fn set_setting(
        &self,
        key: &str,
        value: Option<&str>,
    ) -> Result<()> {
        match value {
            Some(value) => self.connection.execute(
                "INSERT INTO settings (key, value) VALUES (?1, ?2)
                 ON CONFLICT (key) DO UPDATE SET value = ?2",
                params![key, value],
            )?,
            None => self
                .connection
                .execute("DELETE FROM settings WHERE key = ?1", [key])?,
        };
        Ok(())
    }

    fn list<T>(
        &self,
        sql: &str,
        params: impl rusqlite::Params,
        read: fn(&Row<'_>) -> rusqlite::Result<T>,
    ) -> Result<Vec<T>> {
        let mut statement = self.connection.prepare(sql)?;
        let rows = statement.query_map(params, read)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

impl From<rusqlite::Error> for Error {
    fn from(error: rusqlite::Error) -> Self {
        Self::Storage(Box::new(error))
    }
}

fn read_todo(row: &Row<'_>) -> rusqlite::Result<Todo> {
    Ok(Todo {
        todo_id: row.get(0)?,
        todo_title: row.get(1)?,
        todo_desc: row.get(2)?,
        created_at: time(row, 3)?,
        due_date: optional_text(row, 4)?,
        priority: priority_from_sql(row, 5)?,
        deferred: row.get(6)?,
        completed_at: optional_time(row, 7)?,
        revision: row.get(8)?,
        due_time: optional_text(row, 9)?,
        kind: optional_text(row, 10)?
            .map_or(TodoKind::Manual, TodoKind::Repeating),
    })
}

fn read_task(row: &Row<'_>) -> rusqlite::Result<Task> {
    Ok(Task {
        task_id: row.get(0)?,
        task_title: row.get(1)?,
        task_desc: row.get(2)?,
        start_time: time(row, 3)?,
        end_time: optional_time(row, 4)?,
        todo_id: row.get(5)?,
        kind: kind_from_sql(row, 6)?,
        revision: row.get(7)?,
    })
}

fn time(row: &Row<'_>, column: usize) -> rusqlite::Result<Timestamp> {
    Timestamp::from_microsecond(row.get(column)?).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(
            column,
            Type::Integer,
            Box::new(error),
        )
    })
}

fn optional_time(
    row: &Row<'_>,
    column: usize,
) -> rusqlite::Result<Option<Timestamp>> {
    match row.get::<_, Option<i64>>(column)? {
        Some(_) => time(row, column).map(Some),
        None => Ok(None),
    }
}

/// Reads a value stored as text, such as a date.
fn optional_text<T>(row: &Row<'_>, column: usize) -> rusqlite::Result<Option<T>>
where
    T: FromStr,
    T::Err: std::error::Error + Send + Sync + 'static,
{
    row.get::<_, Option<String>>(column)?
        .map(|text| text.parse())
        .transpose()
        .map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(
                column,
                Type::Text,
                Box::new(error),
            )
        })
}

fn kind_to_sql(kind: TaskKind) -> i64 {
    match kind {
        TaskKind::Tracked => 0,
        TaskKind::Manual => 1,
        TaskKind::Away => 2,
    }
}

fn kind_from_sql(row: &Row<'_>, column: usize) -> rusqlite::Result<TaskKind> {
    match row.get(column)? {
        0 => Ok(TaskKind::Tracked),
        1 => Ok(TaskKind::Manual),
        2 => Ok(TaskKind::Away),
        other => Err(rusqlite::Error::IntegralValueOutOfRange(column, other)),
    }
}

fn priority_to_sql(priority: Priority) -> i64 {
    match priority {
        Priority::Now => 0,
        Priority::Next => 1,
        Priority::Later => 2,
    }
}

fn priority_from_sql(
    row: &Row<'_>,
    column: usize,
) -> rusqlite::Result<Priority> {
    match row.get(column)? {
        0 => Ok(Priority::Now),
        1 => Ok(Priority::Next),
        2 => Ok(Priority::Later),
        other => Err(rusqlite::Error::IntegralValueOutOfRange(column, other)),
    }
}
