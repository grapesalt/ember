//! Notifications: what the core tells the application to show.
//!
//! The application calls [`Core::notifications`] once and shows what arrives.
//! The core checks for what is due on every heartbeat, so the application has
//! nothing to poll or schedule. A notification is sent once, and the core
//! remembers that, so a restart does not repeat it.

use std::sync::PoisonError;
use std::sync::mpsc::{self, Receiver};

use jiff::SignedDuration;
use jiff::Timestamp;
use jiff::tz::TimeZone;
use uuid::Uuid;

use crate::types::instant;
use crate::{Core, Result, Task, Todo};

/// Something the user should be told.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Notification {
    /// A task has been running longer than the reminder delay in the settings.
    LongTimer {
        /// The running task.
        task: Task,
    },
    /// A to-do's due time is close.
    TodoDue {
        /// The to-do.
        todo: Todo,
    },
    /// To-dos were moved to a later time because they were missed, all in one
    /// notification.
    TodosDeferred {
        /// The to-dos, at their new times.
        todos: Vec<Todo>,
    },
    /// A task was cut short: the application did not close cleanly, the
    /// computer slept, or heartbeats stopped. It stays ended where it was left.
    /// The user can start it again with [`Core::resume_task`], or keep its
    /// start and count the time since with [`Core::reopen_task`].
    Interrupted {
        /// The task, as it was left.
        task: Task,
    },
}

/// A notification that is due, and the records that stop it being sent again.
struct Pending {
    notification: Notification,
    /// The kind, the task or to-do, and what made it due.
    marks: Vec<(&'static str, Uuid, String)>,
}

impl Core {
    /// Starts sending notifications, and returns where they arrive. Calling it
    /// again replaces the earlier receiver, which gets nothing more.
    ///
    /// Notifications are sent from [`Core::heartbeat`]. Without a receiver,
    /// none are sent, and none are lost: they are sent once there is one.
    ///
    /// They are sent in these cases, each at most once, and only within the
    /// active hours in the settings, if there are any:
    ///
    /// - A running task has lasted longer than `reminder_after`.
    /// - An unfinished to-do's due time is less than `remind_before` away, and
    ///   no task for it is running. To-dos without a due time are not
    ///   announced, and one that is missed is covered by the deferral. This is
    ///   once for each due date and time the user chose.
    /// - To-dos were moved by [`Core::defer`]. This is once for each due date
    ///   and time the user chose, all together, and needs `notify_deferred`.
    ///
    /// Changing a to-do's due date or time makes it eligible again.
    ///
    /// A task that was cut short is announced as soon as it happens, at any
    /// hour, or when there is a receiver if it happened before. It is announced
    /// once, and is not remembered across restarts.
    pub fn notifications(&self) -> Receiver<Notification> {
        let (sender, receiver) = mpsc::channel();
        *self.notifier.lock().unwrap_or_else(PoisonError::into_inner) =
            Some(sender);
        self.announce_interrupted();
        receiver
    }

    /// Announces the task that was cut short, if there is one and someone is
    /// listening.
    pub(crate) fn announce_interrupted(&self) {
        let Some(sender) = self
            .notifier
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
        else {
            return;
        };
        let task = self
            .interrupted
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(task) = task {
            // A receiver that is gone has not seen it, and nothing is kept.
            let _ = sender.send(Notification::Interrupted { task });
        }
    }

    /// Sends the notifications that are due.
    pub(crate) fn send_notifications(&self) -> Result<()> {
        let Some(sender) = self
            .notifier
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
        else {
            return Ok(());
        };
        self.db.transaction(|| {
            let now = self.now()?;
            let zone = self.time_zone();
            let settings = self.settings()?;
            if let Some(hours) = settings.active_hours
                && !hours.contains(zone.to_datetime(now).time())
            {
                return Ok(());
            }
            let mut pending = Vec::new();
            if let Some(delay) = settings.reminder_after {
                pending.extend(self.long_timer(delay)?);
            }
            if let Some(before) = settings.remind_before {
                pending.extend(self.due_todos(now, &zone, before)?);
            }
            if settings.notify_deferred {
                pending.extend(self.deferred_todos()?);
            }
            for Pending {
                notification,
                marks,
            } in pending
            {
                // A receiver that is gone has not seen it, so it is not
                // recorded as sent.
                if sender.send(notification).is_err() {
                    break;
                }
                for (kind, subject, key) in marks {
                    self.db.mark_notified(kind, subject, &key)?;
                }
            }
            Ok(())
        })
    }

    fn long_timer(
        &self,
        delay: std::time::Duration,
    ) -> Result<Option<Pending>> {
        let Some(task) = self.db.running_task()? else {
            return Ok(None);
        };
        let ran = self.active_until()?.duration_since(task.start_time);
        let delay =
            SignedDuration::try_from(delay).unwrap_or(SignedDuration::MAX);
        if ran < delay || self.db.was_notified("timer", task.task_id, "")? {
            return Ok(None);
        }
        Ok(Some(Pending {
            marks: vec![("timer", task.task_id, String::new())],
            notification: Notification::LongTimer { task },
        }))
    }

    fn due_todos(
        &self,
        now: Timestamp,
        zone: &TimeZone,
        before: std::time::Duration,
    ) -> Result<Vec<Pending>> {
        let before =
            SignedDuration::try_from(before).unwrap_or(SignedDuration::MAX);
        let busy = self.busy_todos()?;
        let mut pending = Vec::new();
        for todo in self.db.scheduled_todos()? {
            let (Some(date), Some(time)) = (todo.due_date, todo.due_time)
            else {
                continue;
            };
            let until = instant(date, time, zone)?.duration_since(now);
            if until.is_negative()
                || until > before
                || busy.contains(&todo.todo_id)
            {
                continue;
            }
            let key = self.chosen_key(&todo)?;
            if self.db.was_notified("due", todo.todo_id, &key)? {
                continue;
            }
            pending.push(Pending {
                marks: vec![("due", todo.todo_id, key)],
                notification: Notification::TodoDue { todo },
            });
        }
        Ok(pending)
    }

    fn deferred_todos(&self) -> Result<Option<Pending>> {
        let mut todos = Vec::new();
        let mut marks = Vec::new();
        for todo in self.db.scheduled_todos()? {
            if todo.deferred == 0 {
                continue;
            }
            let key = self.chosen_key(&todo)?;
            if !self.db.was_notified("deferred", todo.todo_id, &key)? {
                marks.push(("deferred", todo.todo_id, key));
                todos.push(todo);
            }
        }
        Ok((!todos.is_empty()).then_some(Pending {
            notification: Notification::TodosDeferred { todos },
            marks,
        }))
    }

    /// The due date and time the user chose for a to-do, as text. Deferral does
    /// not change it, and the user changing the due date does.
    fn chosen_key(&self, todo: &Todo) -> Result<String> {
        let (date, time) = self.db.chosen_due(todo.todo_id)?;
        Ok(format!(
            "{} {}",
            date.map(|date| date.to_string()).unwrap_or_default(),
            time.map(|time| time.to_string()).unwrap_or_default()
        ))
    }
}
