use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use ember_core::{
    Date, DeleteScope, Error, Priority, Repeat, Time, Timestamp, Todo,
    TodoKind, Uuid,
};
use gpui::Context;

use super::*;

/// How long a deleted to-do can be brought back.
pub(super) const UNDO_FOR: Duration = Duration::from_secs(6);

/// A to-do that is deleted unless the user brings it back in time.
#[derive(Clone)]
pub struct PendingDelete {
    pub id: Uuid,
    pub title: String,
    pub scope: DeleteScope,
    /// Which delete it is, so an old timer cannot commit a newer one.
    token: u64,
}

/// How long a message stays.
const NOTICE_FOR: Duration = Duration::from_secs(4);

/// A message for the user, such as why something did not happen.
#[derive(Clone)]
pub struct Notice {
    pub message: String,
    /// Which message it is, so an old timer cannot clear a newer one.
    token: u64,
}

/// Counts the messages.
static NOTICES: AtomicU64 = AtomicU64::new(0);

/// Counts the deletes, to tell one from the next.
static DELETES: AtomicU64 = AtomicU64::new(0);

/// What the edit form holds for a to-do.
pub struct TodoEdit<'a> {
    pub title: &'a str,
    pub date: Option<Date>,
    pub when: Option<Time>,
    /// Which of Never, Daily, Weekly and Monthly.
    pub repeat: usize,
    /// Which of Now, Next and Later.
    pub priority: usize,
}

/// The priorities, in the order the edit form lists them.
pub const PRIORITIES: [Priority; 3] =
    [Priority::Now, Priority::Next, Priority::Later];

impl Store {
    // To-dos.

    pub(super) fn todo(&self, id: Uuid) -> Option<&Todo> {
        self.todos.iter().find(|todo| todo.todo_id == id)
    }

    /// Finishes a to-do, or reopens it if it is finished.
    pub fn toggle_todo(&mut self, id: Uuid, cx: &mut Context<Self>) {
        if let Some(mut todo) = self.todo(id).cloned() {
            todo.completed_at = match todo.completed_at {
                Some(_) => None,
                None => Some(Timestamp::now()),
            };
            match self.core.update_todo(&mut todo) {
                Err(Error::RepeatDone) => {
                    self.say("Can't reopen it, the next one has changed", cx)
                }
                result => {
                    self.attempt(result, cx);
                }
            }
        }
        self.changed(cx);
    }

    /// Shows a short message over the panel for a few seconds.
    pub fn say(&mut self, message: &str, cx: &mut Context<Self>) {
        let token = NOTICES.fetch_add(1, Ordering::Relaxed);
        self.notice = Some(Notice {
            message: message.to_owned(),
            token,
        });
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(NOTICE_FOR).await;
            let _ = this.update(cx, |store, cx| {
                if store.notice.as_ref().is_some_and(|n| n.token == token) {
                    store.notice = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Adds a to-do for today.
    pub fn add_todo(&mut self, title: &str, cx: &mut Context<Self>) {
        self.attempt(
            self.core.create_todo(
                title,
                None,
                Some(self.today()),
                None,
                Priority::default(),
                TodoKind::Manual,
            ),
            cx,
        );
        self.changed(cx);
    }

    /// What typed text means: a to-do with a date, time or repeat, or else the
    /// name of a task.
    pub fn parse(&self, text: &str) -> crate::parser::Parsed {
        let now = self.zone.to_datetime(self.now);
        crate::parser::parse(text, now)
    }

    /// Adds the to-do that typed text stands for.
    pub fn add_parsed(
        &mut self,
        parsed: &crate::parser::Parsed,
        cx: &mut Context<Self>,
    ) {
        let kind = parsed.repeat.map_or(TodoKind::Manual, TodoKind::Repeating);
        self.attempt(
            self.core.create_todo(
                &parsed.title,
                None,
                parsed.date,
                parsed.time,
                Priority::default(),
                kind,
            ),
            cx,
        );
        self.changed(cx);
    }

    /// When a parsed to-do is due, as in `Wed, Dec 23 17:00`.
    pub fn parsed_due(parsed: &crate::parser::Parsed) -> Option<String> {
        let date = parsed.date?;
        let mut when = crate::format::date(date);
        if let Some(time) = parsed.time {
            when = format!("{when} {}", crate::format::time(time));
        }
        Some(when)
    }

    /// How a parsed to-do repeats, as in `Repeats daily`.
    pub fn parsed_repeat(parsed: &crate::parser::Parsed) -> Option<String> {
        let kind = parsed.repeat.map_or(TodoKind::Manual, TodoKind::Repeating);
        super::lists::repeats(kind)
    }

    /// When a parsed to-do is due and how it repeats, as in `Wed, Dec 23 17:00
    /// · Repeats daily`.
    pub fn describe(parsed: &crate::parser::Parsed) -> String {
        let parts: Vec<String> =
            [Self::parsed_due(parsed), Self::parsed_repeat(parsed)]
                .into_iter()
                .flatten()
                .collect();
        parts.join(" · ")
    }

    /// Saves an edited to-do. The failure, in words, is for the form to show.
    pub fn save_todo(
        &mut self,
        mut todo: Todo,
        cx: &mut Context<Self>,
    ) -> std::result::Result<(), String> {
        self.core
            .update_todo(&mut todo)
            .map_err(|error| error.to_string())?;
        self.changed(cx);
        Ok(())
    }

    /// Saves what the edit form holds.
    pub fn save_edit(
        &mut self,
        id: Uuid,
        edit: TodoEdit,
        cx: &mut Context<Self>,
    ) -> std::result::Result<(), String> {
        let TodoEdit {
            title,
            date,
            when,
            repeat,
            priority,
        } = edit;
        let mut todo = self.todo(id).cloned().ok_or("This task is gone.")?;
        let today = self.today();
        if title.is_empty() {
            return Err("A task needs a name.".to_owned());
        }
        todo.todo_title = title.to_owned();
        todo.due_time = when;
        todo.priority = PRIORITIES.get(priority).copied().unwrap_or_default();
        todo.due_date = date;
        // A time or a repeat needs a day to be on.
        if todo.due_date.is_none() && (todo.due_time.is_some() || repeat != 0) {
            todo.due_date = Some(today);
        }
        let day = todo.due_date.unwrap_or(today);
        // A repeat the form cannot show, such as every 3 days, stays as it is
        // unless the user picks another.
        if repeat != Self::repeat_index(todo.kind) {
            todo.kind = match repeat {
                1 => TodoKind::Repeating(Repeat::Days { every: 1 }),
                2 => TodoKind::Repeating(Repeat::Days { every: 7 }),
                3 => TodoKind::Repeating(Repeat::Months {
                    every: 1,
                    day: day.day().unsigned_abs(),
                }),
                _ => TodoKind::Manual,
            };
        }
        self.save_todo(todo, cx)
    }

    /// The next priority round, wrapping from the last to the first.
    pub fn cycle_priority(&mut self, id: Uuid, cx: &mut Context<Self>) {
        if let Some(mut todo) = self.todo(id).cloned() {
            let at = PRIORITIES
                .iter()
                .position(|priority| *priority == todo.priority)
                .unwrap_or(0);
            todo.priority = PRIORITIES[(at + 1) % PRIORITIES.len()];
            self.attempt(self.core.update_todo(&mut todo), cx);
        }
        self.changed(cx);
    }

    pub fn priority_index(priority: Priority) -> usize {
        PRIORITIES.iter().position(|p| *p == priority).unwrap_or(2)
    }

    /// Moves a to-do an hour later, or a day if it has no time. A to-do that is
    /// already late moves from now.
    pub fn push_back(&mut self, id: Uuid, cx: &mut Context<Self>) {
        if let Some(mut todo) = self.todo(id).cloned() {
            let (date, time) = self.pushed_back(&todo);
            todo.due_date = Some(date);
            todo.due_time = time;
            self.attempt(self.core.update_todo(&mut todo), cx);
        }
        self.changed(cx);
    }

    pub fn push_back_running(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.running.as_ref().and_then(|task| task.todo_id) {
            self.push_back(id, cx);
        }
    }

    pub(super) fn pushed_back(&self, todo: &Todo) -> (Date, Option<Time>) {
        let today = self.today();
        let day_after = |date: Date| date.tomorrow().unwrap_or(date);
        match (todo.due_date, todo.due_time) {
            (Some(date), Some(time)) => {
                let due = self.zone.to_timestamp(date.to_datetime(time));
                let from = due.map_or(self.now, |due| due.max(self.now));
                match from.checked_add(Duration::from_secs(3600)) {
                    Ok(later) => {
                        let local = self.zone.to_datetime(later);
                        (local.date(), Some(local.time()))
                    }
                    Err(_) => (day_after(date), Some(time)),
                }
            }
            (Some(date), None) => (day_after(date.max(today)), None),
            (None, _) => (day_after(today), None),
        }
    }

    /// Whether deleting the to-do needs a choice between this one and the
    /// whole series: it repeats and is not finished.
    pub fn asks_scope(&self, id: Uuid) -> bool {
        self.todo(id).is_some_and(|todo| {
            todo.completed_at.is_none()
                && matches!(todo.kind, TodoKind::Repeating(_))
        })
    }

    /// Deletes a to-do in a few seconds, unless it is brought back.
    pub fn delete_todo(
        &mut self,
        id: Uuid,
        scope: DeleteScope,
        cx: &mut Context<Self>,
    ) {
        self.commit_delete(cx);
        let Some(todo) = self.todo(id) else { return };
        let token = DELETES.fetch_add(1, Ordering::Relaxed);
        self.pending_delete = Some(PendingDelete {
            id,
            title: todo.todo_title.clone(),
            scope,
            token,
        });
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(UNDO_FOR).await;
            let _ = this.update(cx, |store, cx| {
                if store
                    .pending_delete
                    .as_ref()
                    .is_some_and(|p| p.token == token)
                {
                    store.commit_delete(cx);
                }
            });
        })
        .detach();
        cx.notify();
    }

    pub fn undo_delete(&mut self, cx: &mut Context<Self>) {
        self.pending_delete = None;
        cx.notify();
    }

    /// Deletes the pending to-do now.
    pub fn commit_delete(&mut self, cx: &mut Context<Self>) {
        if let Some(pending) = self.pending_delete.take() {
            match self.core.delete_todo(pending.id, pending.scope) {
                // Already gone, which is what was asked for.
                Ok(_) | Err(Error::TodoNotFound(_)) => {}
                result => {
                    self.attempt(result, cx);
                }
            }
            self.changed(cx);
        }
    }

    // What the screens list.

    pub(super) fn hidden(&self, todo: &Todo) -> bool {
        self.pending_delete
            .as_ref()
            .is_some_and(|pending| pending.id == todo.todo_id)
    }

    pub fn find_todo(&self, id: Uuid) -> Option<Todo> {
        self.todo(id).cloned()
    }
}
