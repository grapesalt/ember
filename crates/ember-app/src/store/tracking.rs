use std::time::Duration;

use ember_core::{Suggestion, Task, TaskKind, Timestamp, Uuid};
use gpui::Context;

use super::*;

pub(super) const HEARTBEAT: Duration = Duration::from_secs(30);
/// Missed to-dos are moved this often.
pub(super) const DEFER_EVERY: Duration = Duration::from_secs(10 * 60);
/// Time away shorter than this is not worth asking about.
pub(super) const AWAY_MIN: i64 = 60;

/// Time the computer was away, which the user can count toward the task.
#[derive(Clone)]
pub struct Away {
    pub title: String,
    pub from: Timestamp,
    pub to: Timestamp,
    pub todo_id: Option<Uuid>,
}

impl Store {
    /// Seconds the running task has run, if one is.
    pub fn elapsed(&self) -> Option<i64> {
        self.running
            .as_ref()
            .map(|task| self.now.duration_since(task.start_time).as_secs())
    }

    // The application's life.

    /// Called now and then. Tells the core the application is alive, moves
    /// missed to-dos, and returns how long to wait before the next call.
    pub fn tick(&mut self, cx: &mut Context<Self>) -> Duration {
        self.now = Timestamp::now();
        let now = self.now;
        let since = move |then: Timestamp| {
            Duration::try_from(now.duration_since(then)).unwrap_or_default()
        };
        let mut reload = false;
        if since(self.last_beat) >= HEARTBEAT {
            self.last_beat = self.now;
            if matches!(log(self.core.heartbeat()), Some(Some(_))) {
                self.note_away();
            }
            reload = true;
        }
        if self.move_missed && since(self.last_defer) >= DEFER_EVERY {
            self.last_defer = self.now;
            log(self.core.defer());
            reload = true;
        }
        if reload {
            self.refresh();
        }
        self.show_alerts(cx);
        self.sync_tray();
        cx.notify();
        // Waiting is cut short when the panel opens, so the clock never
        // freezes for a while and then jumps.
        Duration::from_secs(1)
    }

    pub fn will_sleep(&mut self, cx: &mut Context<Self>) {
        if self.pause_when_asleep {
            log(self.core.stop_task());
        } else {
            log(self.core.suspend());
        }
        self.changed(cx);
    }

    pub fn did_wake(&mut self, cx: &mut Context<Self>) {
        if !self.pause_when_asleep
            && matches!(log(self.core.wake()), Some(Some(_)))
        {
            self.note_away();
        }
        if self.move_missed {
            log(self.core.defer());
        }
        self.last_beat = Timestamp::now();
        self.changed(cx);
    }

    /// Remembers the time just spent away, to ask what to do with it.
    pub(super) fn note_away(&mut self) {
        if self.pause_when_asleep {
            return;
        }
        let away = log(self.core.tasks())
            .unwrap_or_default()
            .into_iter()
            .find(|task| task.kind() == TaskKind::Away);
        if let Some(Task {
            task_title,
            start_time,
            end_time: Some(end),
            todo_id,
            ..
        }) = away
            && end.duration_since(start_time).as_secs() >= AWAY_MIN
        {
            self.away = Some(Away {
                title: task_title,
                from: start_time,
                to: end,
                todo_id,
            });
        }
    }

    /// Counts the time away toward the task it interrupted.
    pub fn keep_away(&mut self, cx: &mut Context<Self>) {
        if let Some(away) = self.away.take() {
            let kept = match away.todo_id {
                Some(id) => {
                    self.core.add_manual_task_for_todo(id, away.from, away.to)
                }
                None => self.core.add_manual_task(
                    &away.title,
                    None,
                    away.from,
                    away.to,
                ),
            };
            log(kept);
        }
        self.changed(cx);
    }

    pub fn discard_away(&mut self, cx: &mut Context<Self>) {
        self.away = None;
        cx.notify();
    }

    /// Ends what is running because Ember is closing. The next start finds
    /// nothing to recover.
    pub fn close(&mut self, cx: &mut Context<Self>) {
        self.commit_delete(cx);
        log(self.core.close());
    }

    /// Leaves the task cut short as it is, ended where Ember last heard from it.
    pub fn leave_recovered(&mut self, cx: &mut Context<Self>) {
        self.recovered = None;
        cx.notify();
    }

    /// Starts the task cut short again, from now. The time Ember was closed
    /// is not counted.
    pub fn continue_recovered(&mut self, cx: &mut Context<Self>) {
        if let Some(task) = self.recovered.take() {
            self.attempt(self.core.resume_task(task.task_id), cx);
        }
        self.changed(cx);
    }

    /// Keeps the task cut short running with its original start, so the time
    /// Ember was closed counts toward it.
    pub fn count_recovered(&mut self, cx: &mut Context<Self>) {
        if let Some(task) = self.recovered.take() {
            self.attempt(self.core.reopen_task(task.task_id), cx);
        }
        self.changed(cx);
    }

    // Tasks.

    /// Starts a task with the typed title.
    pub fn start_text(&mut self, title: &str, cx: &mut Context<Self>) {
        self.attempt(self.core.create_task(title, None), cx);
        self.changed(cx);
    }

    /// Starts what a suggestion stands for, linked to its to-do if it has one.
    pub fn start_suggestion(
        &mut self,
        suggestion: &Suggestion,
        cx: &mut Context<Self>,
    ) {
        match suggestion.todo_id {
            Some(id) => self
                .attempt(self.core.start_associated_task(id), cx)
                .map(drop),
            None => self
                .attempt(self.core.create_task(&suggestion.title, None), cx)
                .map(drop),
        };
        self.changed(cx);
    }

    pub fn start_todo(&mut self, id: Uuid, cx: &mut Context<Self>) {
        self.attempt(self.core.start_associated_task(id), cx);
        self.changed(cx);
    }

    /// Starts the task that ran last again.
    pub fn resume(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.last.as_ref().map(|task| task.task_id) {
            self.attempt(self.core.resume_task(id), cx);
        }
        self.changed(cx);
    }

    /// The play button: resumes the last task, or starts an untitled one to be
    /// named later.
    pub fn play(&mut self, cx: &mut Context<Self>) {
        if self.resume_last {
            self.resume(cx);
        } else {
            self.attempt(self.core.create_task("Untitled", None), cx);
            self.changed(cx);
        }
    }

    pub fn stop(&mut self, cx: &mut Context<Self>) {
        self.attempt(self.core.stop_task(), cx);
        self.changed(cx);
    }

    /// Suggestions for what has been typed.
    pub fn suggest(&self, query: &str, limit: usize) -> Vec<Suggestion> {
        log(self.core.suggest(query, limit)).unwrap_or_default()
    }

    /// Gives the running task a new name. A task from a to-do is renamed by
    /// renaming the to-do, which renames its tasks too.
    pub fn rename_running(&mut self, title: &str, cx: &mut Context<Self>) {
        let title = title.trim();
        if let Some(task) = self.running.clone()
            && !title.is_empty()
            && title != task.task_title
        {
            match task.todo_id.and_then(|id| self.todo(id).cloned()) {
                Some(mut todo) => {
                    todo.todo_title = title.to_owned();
                    self.attempt(self.core.update_todo(&mut todo), cx);
                }
                None => {
                    let mut task = task;
                    task.task_title = title.to_owned();
                    self.attempt(self.core.edit_task(&mut task), cx);
                }
            }
        }
        self.changed(cx);
    }

    // Tracked tasks.

    /// The latest tasks whose title has the words typed in it, newest first.
    pub fn recent_tasks(&self, query: &str, limit: usize) -> Vec<Task> {
        let query = query.trim().to_lowercase();
        log(self.core.tasks_page(None, 200))
            .unwrap_or_default()
            .into_iter()
            .filter(|task| task.kind() != TaskKind::Away)
            .filter(|task| task.task_title.to_lowercase().contains(&query))
            .take(limit)
            .collect()
    }
}
