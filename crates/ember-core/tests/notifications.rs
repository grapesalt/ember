//! Notifications: the long timer, due to-dos and deferred to-dos.

mod common;

use std::sync::mpsc::Receiver;

use common::Fixture;
use ember_core::{
    ActiveHours, Core, Date, Notification, Priority, Settings, Time, Todo,
    TodoKind,
};

const TODAY: Date = Date::constant(2026, 1, 1);

/// Lets `count` minutes pass with a heartbeat every minute.
fn work(fixture: &Fixture, count: u64) {
    for _ in 0..count {
        fixture.advance(1);
        fixture.core.heartbeat().unwrap();
    }
}

fn received(inbox: &Receiver<Notification>) -> Vec<Notification> {
    inbox.try_iter().collect()
}

fn remind_after(fixture: &Fixture, minutes: u64) {
    let settings = Settings {
        reminder_after: Some(std::time::Duration::from_secs(minutes * 60)),
        ..Settings::default()
    };
    fixture.core.update_settings(&settings).unwrap();
}

/// A to-do due today at `hour:minute`.
fn due_at(fixture: &Fixture, title: &str, hour: i8, minute: i8) -> Todo {
    fixture
        .core
        .create_todo(
            title,
            None,
            Some(TODAY),
            Some(Time::constant(hour, minute, 0, 0)),
            Priority::Later,
            TodoKind::Manual,
        )
        .unwrap()
}

#[test]
fn a_long_timer_is_announced_once() {
    let fixture = Fixture::new();
    remind_after(&fixture, 60);
    let inbox = fixture.core.notifications();
    let task = fixture.core.create_task("Write", None).unwrap();
    work(&fixture, 59);
    assert!(received(&inbox).is_empty());
    work(&fixture, 1);
    let sent = received(&inbox);
    assert!(
        matches!(&sent[..], [Notification::LongTimer { task: sent }] if sent.task_id == task.task_id)
    );
    work(&fixture, 120);
    assert!(received(&inbox).is_empty());
}

#[test]
fn nothing_is_lost_while_nobody_is_listening() {
    let fixture = Fixture::new();
    remind_after(&fixture, 10);
    fixture.core.create_task("Write", None).unwrap();
    work(&fixture, 20);
    let inbox = fixture.core.notifications();
    work(&fixture, 1);
    assert_eq!(received(&inbox).len(), 1);
}

#[test]
fn a_todo_is_announced_shortly_before_it_is_due_and_only_once() {
    let fixture = Fixture::new();
    let inbox = fixture.core.notifications();
    let todo = due_at(&fixture, "Call", 9, 30);
    // The default is 5 minutes before, so 09:25.
    work(&fixture, 24);
    assert!(received(&inbox).is_empty());
    work(&fixture, 1);
    let sent = received(&inbox);
    assert!(
        matches!(&sent[..], [Notification::TodoDue { todo: sent }] if sent.todo_id == todo.todo_id)
    );
    work(&fixture, 30);
    assert!(received(&inbox).is_empty());
}

#[test]
fn the_reminder_time_can_be_changed() {
    let fixture = Fixture::new();
    fixture
        .core
        .update_settings(&Settings {
            remind_before: Some(std::time::Duration::from_secs(20 * 60)),
            ..Settings::default()
        })
        .unwrap();
    let inbox = fixture.core.notifications();
    due_at(&fixture, "Call", 9, 30);
    work(&fixture, 9);
    assert!(received(&inbox).is_empty());
    work(&fixture, 1);
    assert_eq!(received(&inbox).len(), 1);
}

#[test]
fn a_todo_being_worked_on_is_not_announced() {
    let fixture = Fixture::new();
    let inbox = fixture.core.notifications();
    let todo = due_at(&fixture, "Call", 9, 30);
    fixture.core.start_associated_task(todo.todo_id).unwrap();
    work(&fixture, 40);
    assert!(received(&inbox).is_empty());
}

#[test]
fn missed_and_untimed_todos_are_not_announced_as_due() {
    let fixture = Fixture::new();
    let inbox = fixture.core.notifications();
    due_at(&fixture, "Call", 9, 30);
    fixture
        .core
        .create_todo(
            "Tidy",
            None,
            Some(TODAY),
            None,
            Priority::Later,
            TodoKind::Manual,
        )
        .unwrap();
    // The computer is off until the half hour after 09:30 has gone.
    fixture.advance(90);
    work(&fixture, 1);
    assert!(received(&inbox).is_empty());
}

#[test]
fn moved_todos_are_announced_together_and_only_once() {
    let fixture = Fixture::new();
    let inbox = fixture.core.notifications();
    due_at(&fixture, "Run", 9, 5);
    due_at(&fixture, "Walk", 9, 10);
    work(&fixture, 50);
    received(&inbox);
    assert_eq!(fixture.core.defer().unwrap().len(), 2);
    work(&fixture, 1);
    let sent = received(&inbox);
    let [Notification::TodosDeferred { todos }] = &sent[..] else {
        panic!("expected one notification, got {sent:?}");
    };
    let mut titles: Vec<_> =
        todos.iter().map(|todo| &todo.todo_title).collect();
    titles.sort();
    assert_eq!(titles, ["Run", "Walk"]);
    // They are not announced again, nor as due at their new times.
    work(&fixture, 90);
    fixture.core.defer().unwrap();
    work(&fixture, 1);
    assert!(received(&inbox).is_empty());
}

#[test]
fn changing_the_due_time_makes_a_todo_eligible_again() {
    let fixture = Fixture::new();
    let inbox = fixture.core.notifications();
    let mut todo = due_at(&fixture, "Call", 9, 30);
    work(&fixture, 25);
    assert_eq!(received(&inbox).len(), 1);
    todo.due_time = Some(Time::constant(10, 0, 0, 0));
    fixture.core.update_todo(&mut todo).unwrap();
    work(&fixture, 30);
    assert_eq!(received(&inbox).len(), 1);
}

#[test]
fn switched_off_notifications_are_not_sent() {
    let fixture = Fixture::new();
    fixture
        .core
        .update_settings(&Settings {
            reminder_after: None,
            remind_before: None,
            notify_deferred: false,
            ..Settings::default()
        })
        .unwrap();
    let inbox = fixture.core.notifications();
    fixture.core.create_task("Write", None).unwrap();
    due_at(&fixture, "Call", 9, 30);
    work(&fixture, 24 * 60);
    fixture.core.defer().unwrap();
    work(&fixture, 1);
    assert!(received(&inbox).is_empty());
}

#[test]
fn notifications_wait_for_the_active_hours() {
    let fixture = Fixture::new();
    fixture
        .core
        .update_settings(&Settings {
            active_hours: Some(ActiveHours {
                start: Time::constant(22, 0, 0, 0),
                end: Time::constant(6, 0, 0, 0),
            }),
            reminder_after: Some(std::time::Duration::from_secs(600)),
            ..Settings::default()
        })
        .unwrap();
    let inbox = fixture.core.notifications();
    fixture.core.create_task("Write", None).unwrap();
    // It is 21:59 after 12 hours and 59 minutes.
    work(&fixture, 12 * 60 + 59);
    assert!(received(&inbox).is_empty());
    work(&fixture, 1);
    assert_eq!(received(&inbox).len(), 1);
}

#[test]
fn a_notification_is_not_repeated_after_a_restart() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("ember.db");
    let clock = common::TestClock::new();
    let beat = |core: &Core, minutes: u32| {
        for _ in 0..minutes {
            clock.advance(1);
            core.heartbeat().unwrap();
        }
    };

    let core = Core::open(&path, clock.clone()).unwrap();
    let inbox = core.notifications();
    core.create_todo(
        "Call",
        None,
        Some(TODAY),
        Some(Time::constant(9, 30, 0, 0)),
        Priority::Later,
        TodoKind::Manual,
    )
    .unwrap();
    beat(&core, 25);
    assert_eq!(received(&inbox).len(), 1);
    drop(core);

    let core = Core::open(&path, clock.clone()).unwrap();
    let inbox = core.notifications();
    beat(&core, 4);
    assert!(received(&inbox).is_empty());
}
