//! The user's data: exporting all of it, and deleting all of it.

use csv::Writer;
use jiff::Timestamp;
use uuid::Uuid;

use crate::{Core, Error, Priority, Result, TaskKind, TodoKind};

/// Everything Ember has stored, as spreadsheet files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Export {
    /// The contents of `tasks.csv`: one row for every task, away time
    /// included.
    pub tasks: String,
    /// The contents of `todos.csv`: one row for every to-do.
    pub todos: String,
    /// The contents of `settings.csv`: one row for every setting that was
    /// changed, including the values kept for the application.
    pub settings: String,
}

impl Core {
    /// Everything stored, as three CSV files for the application to save.
    ///
    /// Times are in UTC, like `2026-01-01T09:00:00Z`. Due dates and due times
    /// are the local ones the user chose. Settings are listed as they are
    /// stored, and only those that were changed. A running task has no end or
    /// duration.
    ///
    /// Spreadsheets run text that starts with `=`, `+`, `-` or `@` as a
    /// formula, so a title or description that does is exported with a single
    /// quote in front.
    pub fn export(&self) -> Result<Export> {
        self.db.transaction(|| {
            let mut tasks = Writer::from_writer(Vec::new());
            tasks.write_record([
                "id",
                "title",
                "description",
                "kind",
                "start",
                "end",
                "duration_seconds",
                "todo_id",
            ])?;
            for task in self.db.tasks()? {
                let kind = match task.kind() {
                    TaskKind::Tracked => "tracked",
                    TaskKind::Manual => "manual",
                    TaskKind::Away => "away",
                };
                tasks.write_record([
                    task.task_id.to_string(),
                    safe(&task.task_title),
                    task.task_desc.as_deref().map(safe).unwrap_or_default(),
                    kind.to_owned(),
                    task.start_time.to_string(),
                    task.end_time
                        .map(|end| end.to_string())
                        .unwrap_or_default(),
                    task.end_time
                        .map(|end| {
                            end.duration_since(task.start_time)
                                .as_secs()
                                .to_string()
                        })
                        .unwrap_or_default(),
                    task.todo_id
                        .map(|id: Uuid| id.to_string())
                        .unwrap_or_default(),
                ])?;
            }

            let mut todos = Writer::from_writer(Vec::new());
            todos.write_record([
                "id",
                "title",
                "description",
                "priority",
                "due_date",
                "due_time",
                "repeat",
                "created",
                "finished",
            ])?;
            for todo in self.db.todos()? {
                let priority = match todo.priority {
                    Priority::Now => "now",
                    Priority::Next => "next",
                    Priority::Later => "later",
                };
                todos.write_record([
                    todo.todo_id.to_string(),
                    safe(&todo.todo_title),
                    todo.todo_desc.as_deref().map(safe).unwrap_or_default(),
                    priority.to_owned(),
                    todo.due_date
                        .map(|date| date.to_string())
                        .unwrap_or_default(),
                    todo.due_time
                        .map(|time| time.to_string())
                        .unwrap_or_default(),
                    match todo.kind {
                        TodoKind::Manual => String::new(),
                        TodoKind::Repeating(repeat) => repeat.to_string(),
                    },
                    todo.created_at.to_string(),
                    todo.completed_at
                        .map(|time: Timestamp| time.to_string())
                        .unwrap_or_default(),
                ])?;
            }

            let mut settings = Writer::from_writer(Vec::new());
            settings.write_record(["name", "value"])?;
            for (name, value) in self.db.all_settings()? {
                settings.write_record([name, safe(&value)])?;
            }

            Ok(Export {
                tasks: finish(tasks)?,
                todos: finish(todos)?,
                settings: finish(settings)?,
            })
        })
    }

    /// Deletes everything: every to-do, task and setting. This cannot be undone.
    /// The running task goes with the rest. The core can be used afterwards, as
    /// if the database were new.
    ///
    /// The file is rewritten afterwards, so that the deleted data is not left in
    /// unused parts of it. The application should ask the user to confirm first.
    pub fn delete_all_data(&self) -> Result<()> {
        self.db.transaction(|| self.db.clear())?;
        self.db.compact()
    }
}

/// Text that a spreadsheet cannot mistake for a formula.
fn safe(text: &str) -> String {
    if text.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{text}")
    } else {
        text.to_owned()
    }
}

fn finish(writer: Writer<Vec<u8>>) -> Result<String> {
    let bytes = writer
        .into_inner()
        .map_err(|error| Error::Storage(Box::new(error.into_error())))?;
    String::from_utf8(bytes).map_err(|error| Error::Storage(Box::new(error)))
}

impl From<csv::Error> for Error {
    fn from(error: csv::Error) -> Self {
        Self::Storage(Box::new(error))
    }
}
