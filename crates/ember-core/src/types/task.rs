//! Tasks: continuous periods of tracked time.
//!
//! Each task is one unbroken period, and at most one is running. Resuming work
//! creates a new task. This covers creating, resuming, stopping, reading,
//! editing, detaching and deleting tasks. A task can be linked to a to-do,
//! which then decides its name.

use jiff::Timestamp;
use uuid::Uuid;

use crate::{Core, Error, Result, clean_title, to_microseconds};

/// How a task's time came to be recorded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskKind {
    /// Timed while Ember was running.
    Tracked,
    /// Added, or given new times, by the user.
    Manual,
    /// The computer or Ember was not running, for example during sleep.
    Away,
}

/// One continuous period of work, or of time away from it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Task {
    /// Unique ID.
    pub task_id: Uuid,
    /// Short name.
    pub task_title: String,
    /// Longer description, if there is one.
    pub task_desc: Option<String>,
    /// When the period started.
    pub start_time: Timestamp,
    /// When it ended, or `None` while the task is running.
    pub end_time: Option<Timestamp>,
    /// The to-do the task is linked to, if any.
    pub todo_id: Option<Uuid>,
    /// Set only by the core. Read it with [`Task::kind`].
    pub(crate) kind: TaskKind,
    /// Goes up every time the task is saved. Only the latest copy can be saved.
    pub revision: u32,
}

impl Task {
    /// How the task's time came to be recorded. Only the core sets this.
    pub fn kind(&self) -> TaskKind {
        self.kind
    }
}

impl Core {
    /// Creates a task and starts it, stopping any running one.
    pub fn create_task(&self, title: &str, desc: Option<&str>) -> Result<Task> {
        let title = clean_title(title)?;
        self.db.transaction(|| {
            self.end_running_task()?;
            self.begin_task(title, desc.map(str::to_owned), None)
        })
    }

    /// Starts a new task with the same title, description and to-do as an
    /// earlier one, stopping any running task. If the given task is the one
    /// running, it is returned unchanged.
    pub fn resume_task(&self, id: Uuid) -> Result<Task> {
        self.db.transaction(|| {
            let task = self.require_task(id)?;
            if self.todo_is_done(&task)? {
                return Err(Error::TodoDone);
            }
            if task.end_time.is_none() {
                return Ok(task);
            }
            self.end_running_task()?;
            self.begin_task(task.task_title, task.task_desc, task.todo_id)
        })
    }

    /// Sets a finished task running again with its original start time, so the
    /// time since it ended counts toward it. Stops any other running task.
    ///
    /// Fails with [`Error::OverlappingTimes`] if anything but away time was
    /// recorded after the task ended, and with [`Error::TodoDone`] if its
    /// to-do is finished. A running task is returned unchanged.
    pub fn reopen_task(&self, id: Uuid) -> Result<Task> {
        self.db.transaction(|| {
            let mut task = self.require_task(id)?;
            if self.todo_is_done(&task)? {
                return Err(Error::TodoDone);
            }
            let Some(end) = task.end_time else {
                return Ok(task);
            };
            let now = self.now()?;
            self.end_running_task()?;
            self.trim_away_time(Some(id), end, now, now)?;
            task.end_time = None;
            self.save_revision(&mut task)?;
            self.db.set_heartbeat(now)?;
            self.db.set_suspended_task(None)?;
            Ok(task)
        })
    }

    /// Adds a finished task for time that was not tracked. A running task is
    /// not affected.
    ///
    /// The period must end after it starts and not lie in the future. It cannot
    /// overlap tracked or manual time. Away time that it covers is removed.
    pub fn add_manual_task(
        &self,
        title: &str,
        desc: Option<&str>,
        start_time: Timestamp,
        end_time: Timestamp,
    ) -> Result<Task> {
        let title = clean_title(title)?;
        let start = to_microseconds(start_time)?;
        let end = to_microseconds(end_time)?;
        self.db.transaction(|| {
            self.insert_manual(title, desc.map(str::to_owned), None, start, end)
        })
    }

    /// Adds a finished task for time that was not tracked, linked to a to-do,
    /// which gives it its title and description. The to-do may be finished, so
    /// that forgotten time can still be added. The times follow the rules of
    /// [`Core::add_manual_task`].
    pub fn add_manual_task_for_todo(
        &self,
        todo_id: Uuid,
        start_time: Timestamp,
        end_time: Timestamp,
    ) -> Result<Task> {
        let start = to_microseconds(start_time)?;
        let end = to_microseconds(end_time)?;
        self.db.transaction(|| {
            let todo = self.require_todo(todo_id)?;
            self.insert_manual(
                todo.todo_title,
                todo.todo_desc,
                Some(todo_id),
                start,
                end,
            )
        })
    }

    /// The task with this ID, if it exists.
    pub fn task(&self, id: Uuid) -> Result<Option<Task>> {
        self.db.task(id)
    }

    /// All tasks, latest start first.
    pub fn tasks(&self) -> Result<Vec<Task>> {
        self.db.tasks()
    }

    /// The tasks that share time with `from` to `to`, latest start first. A
    /// running task counts until now. Away time is included.
    pub fn tasks_between(
        &self,
        from: Timestamp,
        to: Timestamp,
    ) -> Result<Vec<Task>> {
        self.db.transaction(|| {
            let mut tasks = Vec::new();
            if let Some(running) = self.db.running_task()?
                && running.start_time < to
                && self.active_until()? > from
            {
                tasks.push(running);
            }
            tasks.extend(self.db.tasks_between(from, to)?);
            Ok(tasks)
        })
    }

    /// Up to `limit` tasks, latest start first, for showing the history a
    /// screen at a time. Pass the last task of the previous page as `after` to
    /// get the next one, and nothing for the first. A short page is the last.
    pub fn tasks_page(
        &self,
        after: Option<&Task>,
        limit: usize,
    ) -> Result<Vec<Task>> {
        self.db.tasks_page(
            after.map(|task| (task.start_time, task.task_id)),
            limit,
        )
    }

    /// The task being tracked, if there is one.
    pub fn running_task(&self) -> Result<Option<Task>> {
        self.db.running_task()
    }

    /// Stops the running task and returns it. A suspended task will no longer
    /// continue on wake.
    pub fn stop_task(&self) -> Result<Option<Task>> {
        self.db.transaction(|| {
            self.db.set_suspended_task(None)?;
            self.end_running_task()
        })
    }

    /// Saves the title, description, start time and end time of `task`. Its
    /// link to a to-do cannot be changed, and its kind cannot be set. Changing
    /// the times of a tracked task makes it manual.
    ///
    /// On success, `task` is updated to match what was stored, including its new
    /// revision. On failure, it is left as it was.
    ///
    /// Fails with [`Error::OutdatedTask`] unless `task` has the stored
    /// revision, with [`Error::AwayTask`] if it changes away time, and with
    /// [`Error::LinkedTask`] if it renames a task linked to a to-do.
    ///
    /// Setting an end time stops a running task, whose start time cannot be
    /// changed. A stopped task cannot be set running again; use
    /// [`Core::resume_task`]. Changed times cannot lie in the future or overlap
    /// another task, except away time, which they replace.
    pub fn edit_task(&self, task: &mut Task) -> Result<()> {
        *task = self.db.transaction(|| {
            let stored = self.require_task(task.task_id)?;
            if task.revision != stored.revision {
                return Err(Error::OutdatedTask);
            }
            let title = clean_title(&task.task_title)?;
            let mut edited = Task {
                task_title: title,
                task_desc: task.task_desc.clone(),
                start_time: to_microseconds(task.start_time)?,
                end_time: task.end_time.map(to_microseconds).transpose()?,
                ..stored.clone()
            };
            if stored.kind == TaskKind::Away && edited != stored {
                return Err(Error::AwayTask);
            }
            if stored.todo_id.is_some()
                && (edited.task_title != stored.task_title
                    || edited.task_desc != stored.task_desc)
            {
                return Err(Error::LinkedTask);
            }
            // Unchanged times are not checked, so old data never blocks a
            // rename.
            if (edited.start_time, edited.end_time)
                != (stored.start_time, stored.end_time)
            {
                if stored.end_time.is_none()
                    && edited.start_time != stored.start_time
                {
                    return Err(Error::RunningStart);
                }
                self.claim_times(&stored, &edited)?;
                if edited.kind == TaskKind::Tracked {
                    edited.kind = TaskKind::Manual;
                }
            }
            self.save_revision(&mut edited)?;
            Ok(edited)
        })?;
        Ok(())
    }

    /// Removes a task's link to its to-do, so that it can be renamed on its own
    /// and later changes to the to-do leave it alone. A task without a link is
    /// returned unchanged.
    pub fn detach_task(&self, id: Uuid) -> Result<Task> {
        self.db.transaction(|| {
            let mut task = self.require_task(id)?;
            if task.todo_id.take().is_some() {
                self.save_revision(&mut task)?;
            }
            Ok(task)
        })
    }

    /// Deletes a task and its tracked time.
    pub fn delete_task(&self, id: Uuid) -> Result<()> {
        self.db.transaction(|| {
            self.require_task(id)?;
            self.db.delete_task(id)
        })
    }

    /// Saves a new running task. No other task may be running.
    pub(crate) fn begin_task(
        &self,
        title: String,
        desc: Option<String>,
        todo_id: Option<Uuid>,
    ) -> Result<Task> {
        let now = self.now()?;
        let task = Task {
            task_id: Uuid::now_v7(),
            task_title: title,
            task_desc: desc,
            start_time: now,
            end_time: None,
            todo_id,
            kind: TaskKind::Tracked,
            revision: 0,
        };
        self.db.save_task(&task, now)?;
        self.db.set_heartbeat(now)?;
        self.db.set_suspended_task(None)?;
        Ok(task)
    }

    /// Saves the time from the end of `task` until now as an away task, if any
    /// time has passed.
    pub(crate) fn record_away(&self, task: &Task) -> Result<()> {
        let now = self.now()?;
        let Some(left) = task.end_time.filter(|&left| left < now) else {
            return Ok(());
        };
        let away = Task {
            task_id: Uuid::now_v7(),
            start_time: left,
            end_time: Some(now),
            kind: TaskKind::Away,
            revision: 0,
            ..task.clone()
        };
        self.db.save_task(&away, now)
    }

    /// Stops the running task, if there is one, and returns it.
    pub(crate) fn end_running_task(&self) -> Result<Option<Task>> {
        let Some(mut task) = self.db.running_task()? else {
            return Ok(None);
        };
        self.end_task_at(&mut task, self.active_until()?)?;
        Ok(Some(task))
    }

    /// Ends a running task at `end`, kept between its start and now.
    pub(crate) fn end_task_at(
        &self,
        task: &mut Task,
        end: Timestamp,
    ) -> Result<()> {
        task.end_time = Some(end.min(self.now()?).max(task.start_time));
        self.save_revision(task)
    }

    /// Saves a changed task as its next revision.
    pub(crate) fn save_revision(&self, task: &mut Task) -> Result<()> {
        task.revision = task.revision.saturating_add(1);
        self.db.save_task(task, self.now()?)
    }

    /// Whether the task is linked to a finished to-do.
    pub(crate) fn todo_is_done(&self, task: &Task) -> Result<bool> {
        let Some(id) = task.todo_id else {
            return Ok(false);
        };
        Ok(self
            .db
            .todo(id)?
            .is_some_and(|todo| todo.completed_at.is_some()))
    }

    /// Saves a finished manual task, replacing the away time it covers. Must
    /// run inside a transaction.
    fn insert_manual(
        &self,
        title: String,
        desc: Option<String>,
        todo_id: Option<Uuid>,
        start: Timestamp,
        end: Timestamp,
    ) -> Result<Task> {
        let now = self.now()?;
        if end <= start || end > now {
            return Err(Error::InvalidTimes);
        }
        self.trim_away_time(None, start, end, now)?;
        let task = Task {
            task_id: Uuid::now_v7(),
            task_title: title,
            task_desc: desc,
            start_time: start,
            end_time: Some(end),
            todo_id,
            kind: TaskKind::Manual,
            revision: 0,
        };
        self.db.save_task(&task, now)?;
        Ok(task)
    }

    /// Removes the away time between `start` and `end`, shortening, splitting or
    /// deleting away tasks. Fails if any other kind of task, apart from
    /// `except`, is in the way.
    fn trim_away_time(
        &self,
        except: Option<Uuid>,
        start: Timestamp,
        end: Timestamp,
        now: Timestamp,
    ) -> Result<()> {
        for mut task in self.db.overlapping_tasks(except, start, end, now)? {
            if task.kind != TaskKind::Away {
                return Err(Error::OverlappingTimes);
            }
            // An away task has always ended.
            let task_end = task.end_time.unwrap_or(now);
            if task.start_time < start {
                if task_end > end {
                    let rest = Task {
                        task_id: Uuid::now_v7(),
                        start_time: end,
                        revision: 0,
                        ..task.clone()
                    };
                    self.db.save_task(&rest, now)?;
                }
                task.end_time = Some(start);
                self.save_revision(&mut task)?;
            } else if task_end > end {
                task.start_time = end;
                self.save_revision(&mut task)?;
            } else {
                self.db.delete_task(task.task_id)?;
            }
        }
        Ok(())
    }

    /// Checks the times that an edit changed, and takes over the away time they
    /// cover.
    fn claim_times(&self, stored: &Task, edited: &Task) -> Result<()> {
        let now = self.now()?;
        let start = edited.start_time;
        let end = match edited.end_time {
            Some(end) if end < start || end > now => {
                return Err(Error::InvalidTimes);
            }
            Some(end) => end,
            // Only a task that is already running may stay open.
            None if stored.end_time.is_some() => {
                return Err(Error::InvalidTimes);
            }
            None => now,
        };
        if start > now {
            return Err(Error::InvalidTimes);
        }
        self.trim_away_time(Some(edited.task_id), start, end, now)
    }

    fn require_task(&self, id: Uuid) -> Result<Task> {
        self.db.task(id)?.ok_or(Error::TaskNotFound(id))
    }
}
