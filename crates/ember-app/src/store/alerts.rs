//! System notifications: what the core says is due, shown by the system.

use ember_core::{Date, Notification, Time, Uuid};
use gpui::{
    App, Context, Entity, SystemNotification, SystemNotificationAction,
    SystemNotificationResponse,
};

use super::Store;
use crate::format;
use crate::panel::Tab;
use crate::windows::Windows;

/// What a shown notification is about. When it stops being true, the
/// notification is taken away.
pub(super) enum Watch {
    /// A task that is running.
    Task(Uuid),
    /// An unfinished to-do, as long as it is due when it was announced.
    Todo(Uuid, Option<Date>, Option<Time>),
    /// A task that was cut short, as long as nothing is running. Once
    /// something is, it cannot be reopened.
    Stopped,
}

fn action(id: &'static str, label: &'static str) -> SystemNotificationAction {
    SystemNotificationAction {
        id: id.into(),
        label: label.into(),
    }
}

/// Does what the user chose on a notification: a button, or the notification
/// itself. The tag says what it was about, as made in `system_notification`.
pub fn respond(
    store: &Entity<Store>,
    response: SystemNotificationResponse,
    cx: &mut App,
) {
    let tag = response.tag.as_ref();
    let id_after = |prefix: &str| {
        tag.strip_prefix(prefix)
            .and_then(|id| Uuid::parse_str(id).ok())
    };
    let action = response.action_id.as_deref();
    if let Some(id) = id_after("task-") {
        match action {
            Some("stop") => store.update(cx, |store, cx| {
                // The task may have been stopped, and another one started.
                if store.running.as_ref().is_some_and(|t| t.task_id == id) {
                    store.stop(cx);
                }
            }),
            _ => Windows::get(cx).show_panel(cx, Tab::Today),
        }
    } else if let Some(id) = id_after("todo-") {
        match action {
            Some("done") => store.update(cx, |store, cx| {
                if store.todo(id).is_some_and(|t| t.completed_at.is_none()) {
                    store.toggle_todo(id, cx);
                }
            }),
            Some("push") => store.update(cx, |store, cx| {
                if store.todo(id).is_some_and(|t| t.completed_at.is_none()) {
                    store.push_back(id, cx);
                }
            }),
            _ => Windows::get(cx).edit_todo(cx, id),
        }
    } else if let Some(id) = id_after("stopped-") {
        match action {
            Some("count") => {
                store.update(cx, |store, cx| store.count_interrupted(id, cx))
            }
            Some("continue") => {
                store.update(cx, |store, cx| store.continue_interrupted(id, cx))
            }
            _ => Windows::get(cx).show_panel(cx, Tab::Today),
        }
    } else if let Some(id) = id_after("deferred-") {
        Windows::get(cx).edit_todo(cx, id);
    } else {
        Windows::get(cx).show_panel(cx, Tab::Today);
    }
}

impl Store {
    /// Shows what the core has sent since the last call. With notifications
    /// off, they are dropped: the core has already counted them as sent.
    pub(super) fn show_alerts(&mut self, cx: &mut Context<Self>) {
        while let Ok(alert) = self.alerts.try_recv() {
            if self.notifications {
                let (notification, watch) = self.system_notification(alert);
                if let Some(watch) = watch {
                    self.shown.insert(notification.tag.to_string(), watch);
                }
                cx.show_system_notification(notification);
            }
        }
        self.dismiss_stale(cx);
    }

    /// Takes away the notifications about a task that has stopped, or a to-do
    /// that is finished, deleted or due at another time.
    pub(super) fn dismiss_stale(&mut self, cx: &mut Context<Self>) {
        let stale: Vec<String> = self
            .shown
            .iter()
            .filter(|(_, watch)| match watch {
                Watch::Task(id) => {
                    self.running.as_ref().is_none_or(|task| task.task_id != *id)
                }
                Watch::Stopped => self.running.is_some(),
                Watch::Todo(id, date, time) => {
                    !self.todo(*id).is_some_and(|todo| {
                        todo.completed_at.is_none()
                            && todo.due_date == *date
                            && todo.due_time == *time
                    })
                }
            })
            .map(|(tag, _)| tag.clone())
            .collect();
        for tag in stale {
            self.shown.remove(&tag);
            cx.dismiss_system_notification(&tag).detach();
        }
    }

    fn system_notification(
        &self,
        alert: Notification,
    ) -> (SystemNotification, Option<Watch>) {
        let (tag, title, body, actions, watch) = match alert {
            Notification::LongTimer { task } => {
                let seconds =
                    self.now.duration_since(task.start_time).as_secs();
                (
                    format!("task-{}", task.task_id),
                    format!("Still on “{}”?", task.task_title),
                    format!("Running for {}", format::duration(seconds)),
                    vec![action("stop", "Stop")],
                    Some(Watch::Task(task.task_id)),
                )
            }
            Notification::TodoDue { todo } => (
                format!("todo-{}", todo.todo_id),
                todo.todo_title,
                todo.due_time.map_or_else(
                    || "Due today".to_owned(),
                    |time| format!("Due at {}", format::time(time)),
                ),
                vec![action("done", "Done"), action("push", "Push back")],
                Some(Watch::Todo(todo.todo_id, todo.due_date, todo.due_time)),
            ),
            Notification::Interrupted { task } => {
                let (title, body) = format::stopped(&task, self.now);
                (
                    format!("stopped-{}", task.task_id),
                    title,
                    body,
                    vec![
                        action("count", "Add the time"),
                        action("continue", "Start again"),
                    ],
                    Some(Watch::Stopped),
                )
            }
            Notification::TodosDeferred { todos } => {
                let titles: Vec<_> =
                    todos.iter().map(|todo| todo.todo_title.as_str()).collect();
                let (tag, watch) = match todos.as_slice() {
                    [todo] => (
                        format!("deferred-{}", todo.todo_id),
                        Some(Watch::Todo(
                            todo.todo_id,
                            todo.due_date,
                            todo.due_time,
                        )),
                    ),
                    _ => ("deferred".to_owned(), None),
                };
                (
                    tag,
                    match todos.len() {
                        1 => "1 to-do moved to later".to_owned(),
                        count => format!("{count} to-dos moved to later"),
                    },
                    titles.join(", "),
                    Vec::new(),
                    watch,
                )
            }
        };
        let notification = SystemNotification {
            tag: tag.into(),
            title: title.into(),
            body: body.into(),
            actions,
        };
        (notification, watch)
    }
}
