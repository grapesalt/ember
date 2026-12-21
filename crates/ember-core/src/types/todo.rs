//! To-dos: things to be done, with a priority and an optional due date, which
//! can have a due time.
//!
//! This covers creating, reading, updating and deleting to-dos, starting a task
//! for one, and deferring missed ones to a later time.

use jiff::civil::{Date, Time};
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use uuid::Uuid;

use super::repeat::Repeat;
use crate::{Core, Error, Result, Task, clean_title, to_microseconds};

/// How long after its time a to-do counts as missed, how far each deferral step
/// goes, and how close two to-dos may be.
const SLOT: SignedDuration = SignedDuration::from_mins(30);

/// The part of each day in which a deferred to-do may be placed. If `end` is
/// before `start`, the day crosses midnight, as for a night shift.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActiveHours {
    /// When the day starts.
    pub start: Time,
    /// When the day ends. A to-do is not placed at or after this time.
    pub end: Time,
}

impl ActiveHours {
    /// Fails unless the day lasts at least one slot. Equal start and end last
    /// no time.
    pub(crate) fn check(self) -> Result<()> {
        let mut length = self.end.duration_since(self.start);
        if length.is_negative() {
            length += SignedDuration::from_hours(24);
        }
        if length < SLOT {
            return Err(Error::InvalidHours);
        }
        Ok(())
    }

    pub(crate) fn contains(self, time: Time) -> bool {
        if self.start < self.end {
            self.start <= time && time < self.end
        } else {
            self.start <= time || time < self.end
        }
    }
}

/// How soon a to-do should be done.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Priority {
    /// Do it now.
    Now,
    /// Do it next.
    Next,
    /// Do it later.
    #[default]
    Later,
}

/// Whether a to-do happens once or repeats.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TodoKind {
    /// Happens once.
    #[default]
    Manual,
    /// When finished, the next one is created.
    Repeating(Repeat),
}

/// Which to-dos deleting a repeating to-do removes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeleteScope {
    /// Only this one. The next one is created, as if this one were skipped.
    Occurrence,
    /// This one and every later one. No next one is created.
    Series,
}

/// Something to be done.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Todo {
    /// Unique ID.
    pub todo_id: Uuid,
    /// Short name.
    pub todo_title: String,
    /// Longer description, if there is one.
    pub todo_desc: Option<String>,
    /// When the to-do was created.
    pub created_at: Timestamp,
    /// The day it is due, in the user's local time.
    pub due_date: Option<Date>,
    /// The local clock time it is due on `due_date`, or `None` for any time that
    /// day.
    pub due_time: Option<Time>,
    /// How soon it should be done.
    pub priority: Priority,
    /// Whether it happens once or repeats. A repeating to-do needs a due date.
    pub kind: TodoKind,
    /// How far it has been deferred from the due date and time last chosen:
    /// 1000 for each week, 100 for each day and 1 for each half hour.
    pub deferred: u32,
    /// When it was finished, or `None` while it is unfinished.
    pub completed_at: Option<Timestamp>,
    /// Goes up every time the to-do is saved. Only the latest copy can be saved.
    pub revision: u32,
}

impl Core {
    /// Creates a to-do. A due time needs a due date, and so does a repeating
    /// to-do, which fails with [`Error::RepeatWithoutDate`] or
    /// [`Error::InvalidRepeat`] without one or with a bad rule.
    pub fn create_todo(
        &self,
        title: &str,
        desc: Option<&str>,
        due_date: Option<Date>,
        due_time: Option<Time>,
        priority: Priority,
        kind: TodoKind,
    ) -> Result<Todo> {
        let title = clean_title(title)?;
        check_due(due_date, due_time)?;
        check_kind(kind, due_date)?;
        let todo = Todo {
            todo_id: Uuid::now_v7(),
            todo_title: title,
            todo_desc: desc.map(str::to_owned),
            created_at: self.now()?,
            due_date,
            due_time,
            priority,
            kind,
            deferred: 0,
            completed_at: None,
            revision: 0,
        };
        self.db.save_todo(&todo, todo.created_at)?;
        Ok(todo)
    }

    /// The to-do with this ID, if it exists.
    pub fn todo(&self, id: Uuid) -> Result<Option<Todo>> {
        self.db.todo(id)
    }

    /// The to-dos finished from `from` up to `to`, earliest first.
    pub fn todos_completed_between(
        &self,
        from: Timestamp,
        to: Timestamp,
    ) -> Result<Vec<Todo>> {
        self.db.todos_completed_between(from, to)
    }

    /// All to-dos, including finished ones, oldest first.
    pub fn todos(&self) -> Result<Vec<Todo>> {
        self.db.todos()
    }

    /// Saves the title, description, due date and time, priority, kind and
    /// completion time of `todo`, replacing the stored values. `created_at` and
    /// `deferred` cannot be set. Changing the due date or time resets `deferred`
    /// to zero, and counts a repeating to-do from the new date.
    ///
    /// On success, `todo` is updated to match what was stored, including its new
    /// revision. On failure, it is left as it was.
    ///
    /// Fails with [`Error::OutdatedTodo`] unless `todo` has the stored
    /// revision, so that newer changes are not overwritten.
    ///
    /// A new title or description is copied to every linked task. Completing a
    /// to-do also stops its running task.
    ///
    /// Setting the kind makes a to-do repeat, or stops it. Completing a
    /// repeating to-do creates the next one, which is returned. It copies the
    /// title, description, priority and rule, and is due on the first date the
    /// rule allows after both the date last chosen and today, at the time last
    /// chosen.
    ///
    /// Fails with [`Error::RepeatWithoutDate`] or [`Error::InvalidRepeat`] for a
    /// repeating to-do without a due date or with a bad rule. A finished to-do
    /// cannot change kind ([`Error::TodoDone`]).
    ///
    /// A finished repeating to-do can be reopened while the one created after
    /// it is untouched: unfinished, without tasks, and still due on the date
    /// and time the rule gave it. Reopening deletes that one. Otherwise the
    /// series has moved on, and it fails with [`Error::RepeatDone`].
    pub fn update_todo(&self, todo: &mut Todo) -> Result<Option<Todo>> {
        let (updated, spawned) = self.db.transaction(|| {
            let stored = self.require_todo(todo.todo_id)?;
            if todo.revision != stored.revision {
                return Err(Error::OutdatedTodo);
            }
            check_due(todo.due_date, todo.due_time)?;
            check_kind(todo.kind, todo.due_date)?;
            if stored.completed_at.is_some() {
                if todo.kind != stored.kind {
                    return Err(Error::TodoDone);
                }
                if todo.completed_at.is_none()
                    && stored.kind != TodoKind::Manual
                {
                    self.discard_next(&stored)?;
                }
            }
            let rescheduled = (todo.due_date, todo.due_time)
                != (stored.due_date, stored.due_time);
            let finishing =
                stored.completed_at.is_none() && todo.completed_at.is_some();
            let stored_title = stored.todo_title.clone();
            let stored_desc = stored.todo_desc.clone();
            let updated = Todo {
                todo_title: clean_title(&todo.todo_title)?,
                todo_desc: todo.todo_desc.clone(),
                due_date: todo.due_date,
                due_time: todo.due_time,
                deferred: if rescheduled { 0 } else { stored.deferred },
                priority: todo.priority,
                kind: todo.kind,
                completed_at: todo
                    .completed_at
                    .map(to_microseconds)
                    .transpose()?,
                revision: stored.revision.saturating_add(1),
                ..stored
            };
            self.db.save_todo(&updated, self.now()?)?;
            if rescheduled {
                self.db.set_chosen_due(
                    updated.todo_id,
                    updated.due_date,
                    updated.due_time,
                )?;
            }
            if (&updated.todo_title, &updated.todo_desc)
                != (&stored_title, &stored_desc)
            {
                for mut task in self.db.tasks_for_todo(updated.todo_id)? {
                    task.task_title.clone_from(&updated.todo_title);
                    task.task_desc.clone_from(&updated.todo_desc);
                    self.save_revision(&mut task)?;
                }
            }
            if updated.completed_at.is_some()
                && self
                    .db
                    .running_task()?
                    .is_some_and(|task| task.todo_id == Some(updated.todo_id))
            {
                self.end_running_task()?;
            }
            let spawned = if finishing {
                self.spawn_next(&updated)?
            } else {
                None
            };
            Ok((updated, spawned))
        })?;
        *todo = updated;
        Ok(spawned)
    }

    /// Deletes a to-do. Its tasks are kept, without the link.
    ///
    /// For an unfinished repeating to-do, [`DeleteScope::Occurrence`] first
    /// creates the next one, as [`update_todo`](Self::update_todo) does when it
    /// is completed, and returns it. [`DeleteScope::Series`] creates nothing, and
    /// so ends the repeat. Finished to-dos never create a next one.
    pub fn delete_todo(
        &self,
        id: Uuid,
        scope: DeleteScope,
    ) -> Result<Option<Todo>> {
        self.db.transaction(|| {
            let todo = self.require_todo(id)?;
            let spawned = match scope {
                DeleteScope::Occurrence if todo.completed_at.is_none() => {
                    self.spawn_next(&todo)?
                }
                _ => None,
            };
            self.db.delete_todo(id, self.now()?)?;
            Ok(spawned)
        })
    }

    /// Creates the to-do that follows a repeating one, or nothing if `todo` does
    /// not repeat.
    fn spawn_next(&self, todo: &Todo) -> Result<Option<Todo>> {
        let TodoKind::Repeating(repeat) = todo.kind else {
            return Ok(None);
        };
        let (anchor, time) = match self.db.chosen_due(todo.todo_id)? {
            (Some(date), time) => (date, time),
            _ => (
                todo.due_date.ok_or(Error::RepeatWithoutDate)?,
                todo.due_time,
            ),
        };
        let now = self.now()?;
        let today = self.time_zone().to_datetime(now).date();
        let next = Todo {
            todo_id: Uuid::now_v7(),
            created_at: now,
            due_date: Some(repeat.next(anchor, today)?),
            due_time: time,
            deferred: 0,
            completed_at: None,
            revision: 0,
            ..todo.clone()
        };
        self.db.save_todo(&next, now)?;
        self.db.set_next(todo.todo_id, Some(next.todo_id))?;
        Ok(Some(next))
    }

    /// Deletes the to-do created when `finished`, a repeating one, was
    /// completed, so that it can be reopened. Fails with
    /// [`Error::RepeatDone`] unless that one is untouched.
    fn discard_next(&self, finished: &Todo) -> Result<()> {
        let TodoKind::Repeating(repeat) = finished.kind else {
            return Ok(());
        };
        let next = self
            .db
            .next_of(finished.todo_id)?
            .and_then(|id| self.db.todo(id).transpose())
            .transpose()?
            .filter(|next| next.completed_at.is_none())
            .ok_or(Error::RepeatDone)?;
        if !self.db.tasks_for_todo(next.todo_id)?.is_empty() {
            return Err(Error::RepeatDone);
        }
        // The date the rule gave it when `finished` was completed.
        let (Some(anchor), time) = self.db.chosen_due(finished.todo_id)? else {
            return Err(Error::RepeatDone);
        };
        let completed = finished.completed_at.ok_or(Error::RepeatDone)?;
        let day = self.time_zone().to_datetime(completed).date();
        let expected = repeat.next(anchor, day)?;
        if self.db.chosen_due(next.todo_id)? != (Some(expected), time) {
            return Err(Error::RepeatDone);
        }
        self.db.delete_todo(next.todo_id, self.now()?)?;
        self.db.set_next(finished.todo_id, None)
    }

    /// Starts a new task for a to-do, with its title and description, stopping
    /// any other running task. If a task for the to-do is already running, it is
    /// returned unchanged.
    pub fn start_associated_task(&self, todo_id: Uuid) -> Result<Task> {
        self.db.transaction(|| {
            let todo = self.require_todo(todo_id)?;
            if todo.completed_at.is_some() {
                return Err(Error::TodoDone);
            }
            match self.db.running_task()? {
                Some(task) if task.todo_id == Some(todo_id) => Ok(task),
                _ => {
                    self.end_running_task()?;
                    self.begin_task(
                        todo.todo_title,
                        todo.todo_desc,
                        Some(todo_id),
                    )
                }
            }
        })
    }

    /// Moves every missed to-do forward, and returns the ones that moved.
    ///
    /// A to-do without a due time is missed once its due date has ended, and
    /// moves to the current day.
    ///
    /// A to-do with a due time is missed 30 minutes after it. It moves in
    /// 30-minute steps from that time to the first step that is not in the past
    /// and not within 30 minutes of another unfinished to-do with a due time.
    /// The one that has waited longest picks first, then the higher priority.
    ///
    /// A to-do whose task is running, or paused for sleep, does not move.
    ///
    /// With active hours set in [`Settings`](crate::Settings), a to-do with a due time is only
    /// moved to a time within them. A step outside them skips to the start of
    /// the next period, today's if it has not started yet, and otherwise
    /// tomorrow's.
    pub fn defer(&self) -> Result<Vec<Todo>> {
        self.db.transaction(|| {
            let hours = self.settings()?.active_hours;
            let now = self.now()?;
            let zone = self.time_zone();
            let today = zone.to_datetime(now).date();
            let mut moved = Vec::new();
            let mut missed = Vec::new();
            let mut taken = Vec::new();
            let busy = self.busy_todos()?;
            for mut todo in self.db.scheduled_todos()? {
                let Some(date) = todo.due_date else {
                    continue;
                };
                let free_to_move = !busy.contains(&todo.todo_id);
                let Some(time) = todo.due_time else {
                    if date < today && free_to_move {
                        todo.due_date = Some(today);
                        moved.push(todo);
                    }
                    continue;
                };
                let due = instant(date, time, &zone)?;
                if now.duration_since(due) < SLOT {
                    taken.push(due);
                } else if free_to_move {
                    missed.push((todo, due));
                }
            }

            for (mut todo, due) in missed {
                let mut next = first_step_from(due, now)?;
                loop {
                    let local = zone.to_datetime(next);
                    if let Some(hours) =
                        hours.filter(|hours| !hours.contains(local.time()))
                    {
                        let day = if local.time() < hours.start {
                            local.date()
                        } else {
                            local
                                .date()
                                .tomorrow()
                                .map_err(|_| Error::DateOutOfRange)?
                        };
                        next = instant(day, hours.start, &zone)?.max(next);
                        continue;
                    }
                    // When clocks go back, a local time happens twice but is
                    // read as the first, so the second cannot be stored.
                    let storable =
                        instant(local.date(), local.time(), &zone)? == next;
                    let free = taken.iter().all(|&other: &Timestamp| {
                        next.duration_since(other).abs() >= SLOT
                    });
                    if storable && free {
                        todo.due_date = Some(local.date());
                        todo.due_time = Some(local.time());
                        break;
                    }
                    next = next
                        .checked_add(SLOT)
                        .map_err(|_| Error::DateOutOfRange)?;
                }
                taken.push(next);
                moved.push(todo);
            }

            for todo in &mut moved {
                let (chosen_date, chosen_time) =
                    self.db.chosen_due(todo.todo_id)?;
                if let (Some(date), Some(chosen_date)) =
                    (todo.due_date, chosen_date)
                {
                    todo.deferred = deferral_score(
                        (chosen_date, chosen_time),
                        (date, todo.due_time),
                    )?;
                }
                todo.revision = todo.revision.saturating_add(1);
                self.db.save_todo(todo, now)?;
            }
            Ok(moved)
        })
    }

    /// The to-dos whose task is running or will continue after sleep.
    pub(crate) fn busy_todos(&self) -> Result<Vec<Uuid>> {
        let running = self.db.running_task()?;
        let suspended = match self.db.suspended_task()? {
            Some(id) => self.db.task(id)?,
            None => None,
        };
        Ok([running, suspended]
            .into_iter()
            .flatten()
            .filter_map(|task| task.todo_id)
            .collect())
    }

    pub(crate) fn require_todo(&self, id: Uuid) -> Result<Todo> {
        self.db.todo(id)?.ok_or(Error::TodoNotFound(id))
    }
}

/// A repeating to-do needs a valid rule and a due date to count from.
fn check_kind(kind: TodoKind, due_date: Option<Date>) -> Result<()> {
    if let TodoKind::Repeating(repeat) = kind {
        repeat.check()?;
        if due_date.is_none() {
            return Err(Error::RepeatWithoutDate);
        }
    }
    Ok(())
}

fn check_due(date: Option<Date>, time: Option<Time>) -> Result<()> {
    match (date, time) {
        (None, Some(_)) => Err(Error::TimeWithoutDate),
        _ => Ok(()),
    }
}

/// The instant of a local date and time. A time skipped when clocks go forward
/// is read as the same amount of time later.
pub(crate) fn instant(
    date: Date,
    time: Time,
    zone: &TimeZone,
) -> Result<Timestamp> {
    zone.to_timestamp(date.to_datetime(time))
        .map_err(|_| Error::DateOutOfRange)
}

/// Scores the distance from the `chosen` due date and time to the current one:
/// 1000 for each week, 100 for each day left over and 1 for each half hour left
/// over.
fn deferral_score(
    chosen: (Date, Option<Time>),
    due: (Date, Option<Time>),
) -> Result<u32> {
    const DAY: i64 = 24 * 60 * 60;
    const WEEK: i64 = 7 * DAY;
    // Compared as UTC, so that daylight saving does not change a day's length.
    let at = |(date, time): (Date, Option<Time>)| {
        instant(date, time.unwrap_or(Time::midnight()), &TimeZone::UTC)
    };
    let moved = at(due)?.duration_since(at(chosen)?).as_secs().max(0);
    let score = moved / WEEK * 1000
        + moved % WEEK / DAY * 100
        + moved % DAY / SLOT.as_secs();
    Ok(u32::try_from(score).unwrap_or(u32::MAX))
}

/// The first whole step after `due` that is not before `now`.
fn first_step_from(due: Timestamp, now: Timestamp) -> Result<Timestamp> {
    let step = SLOT.as_micros();
    let steps = (now.duration_since(due).as_micros() + step - 1) / step;
    i64::try_from(i128::from(due.as_microsecond()) + steps * step)
        .ok()
        .and_then(|time| Timestamp::from_microsecond(time).ok())
        .ok_or(Error::DateOutOfRange)
}
