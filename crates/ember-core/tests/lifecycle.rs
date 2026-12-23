//! Opening the database, crashes, sleep and wake.

mod common;

use common::{Fixture, TestClock, at, interrupted, spans};
use ember_core::{Core, Error, TaskKind};
use rusqlite::Connection;

#[test]
fn a_heartbeat_within_the_timeout_changes_nothing() {
    let fixture = Fixture::new();
    let notifications = fixture.core.notifications();
    let task = fixture.core.create_task("A", None).unwrap();
    fixture.advance(1);
    fixture.core.heartbeat().unwrap();
    assert!(interrupted(&notifications).is_none());
    let running = fixture.core.running_task().unwrap().unwrap();
    assert_eq!(running.task_id, task.task_id);
}

#[test]
fn a_crash_ends_the_task_at_the_last_heartbeat_and_does_not_continue_it() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("ember.db");
    let clock = TestClock::new();
    let core = Core::open(&path, clock.clone()).unwrap();
    core.create_task("A", None).unwrap();
    clock.advance(1);
    core.heartbeat().unwrap();
    clock.advance(30);
    drop(core);

    let core = Core::open(&path, clock.clone()).unwrap();
    let notifications = core.notifications();
    assert!(core.running_task().unwrap().is_none());
    let task = interrupted(&notifications).expect("the task is announced");
    assert_eq!(task.task_title, "A");
    assert_eq!(task.end_time, Some(at(1)));
    assert_eq!(spans(&core, TaskKind::Tracked), [(0, 1)]);
}

#[test]
fn an_interrupted_task_is_announced_once() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("ember.db");
    let clock = TestClock::new();
    let core = Core::open(&path, clock.clone()).unwrap();
    core.create_task("A", None).unwrap();
    drop(core);

    let core = Core::open(&path, clock.clone()).unwrap();
    let notifications = core.notifications();
    assert!(interrupted(&notifications).is_some());
    let again = core.notifications();
    assert!(interrupted(&again).is_none());
}

#[test]
fn closing_ends_the_task_so_nothing_is_interrupted() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("ember.db");
    let clock = TestClock::new();
    let core = Core::open(&path, clock.clone()).unwrap();
    core.create_task("A", None).unwrap();
    for _ in 0..5 {
        clock.advance(1);
        core.heartbeat().unwrap();
    }
    let closed = core.close().unwrap().expect("a task was running");
    assert_eq!(closed.end_time, Some(at(5)));
    drop(core);

    clock.advance(600);
    let core = Core::open(&path, clock.clone()).unwrap();
    let notifications = core.notifications();
    assert!(core.running_task().unwrap().is_none());
    assert!(interrupted(&notifications).is_none());
    assert_eq!(spans(&core, TaskKind::Tracked), [(0, 5)]);
}

#[test]
fn closing_without_a_task_does_nothing() {
    let fixture = Fixture::new();
    assert!(fixture.core.close().unwrap().is_none());
}

#[test]
fn a_task_suspended_for_sleep_is_interrupted_not_continued() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("ember.db");
    let clock = TestClock::new();
    let core = Core::open(&path, clock.clone()).unwrap();
    core.create_task("A", None).unwrap();
    for _ in 0..5 {
        clock.advance(1);
        core.heartbeat().unwrap();
    }
    core.suspend().unwrap();
    drop(core);

    clock.advance(60);
    let core = Core::open(&path, clock.clone()).unwrap();
    let notifications = core.notifications();
    assert!(core.running_task().unwrap().is_none());
    assert_eq!(interrupted(&notifications).unwrap().end_time, Some(at(5)));
}

#[test]
fn sleep_ends_the_task_and_does_not_continue_it() {
    let fixture = Fixture::new();
    let notifications = fixture.core.notifications();
    fixture.core.create_task("A", None).unwrap();
    for _ in 0..5 {
        fixture.advance(1);
        fixture.core.heartbeat().unwrap();
    }
    fixture.core.suspend().unwrap().expect("a task was running");
    assert!(fixture.core.running_task().unwrap().is_none());
    fixture.advance(60);
    fixture.core.wake().unwrap();
    assert!(fixture.core.running_task().unwrap().is_none());
    let left = interrupted(&notifications).expect("the task is announced");
    assert_eq!(left.end_time, Some(at(5)));
    assert_eq!(spans(&fixture.core, TaskKind::Tracked), [(0, 5)]);
}

#[test]
fn a_short_sleep_does_not_interrupt_the_task() {
    let fixture = Fixture::new();
    let notifications = fixture.core.notifications();
    let task = fixture.core.create_task("A", None).unwrap();
    fixture.advance(1);
    fixture.core.heartbeat().unwrap();
    fixture.core.suspend().unwrap();
    fixture.advance(2);
    fixture.core.wake().unwrap();
    let running = fixture.core.running_task().unwrap().expect("still running");
    assert_eq!(running.task_id, task.task_id);
    assert_eq!(running.start_time, task.start_time);
    assert!(interrupted(&notifications).is_none());
}

#[test]
fn missed_heartbeats_end_the_task_at_the_last_one() {
    let fixture = Fixture::new();
    let notifications = fixture.core.notifications();
    fixture.core.create_task("A", None).unwrap();
    fixture.advance(1);
    fixture.core.heartbeat().unwrap();
    fixture.advance(50);
    fixture.core.heartbeat().unwrap();
    assert!(fixture.core.running_task().unwrap().is_none());
    let left = interrupted(&notifications).expect("the task is announced");
    assert_eq!(left.end_time, Some(at(1)));
}

#[test]
fn stopping_before_wake_cancels_the_continuation() {
    let fixture = Fixture::new();
    let notifications = fixture.core.notifications();
    fixture.core.create_task("A", None).unwrap();
    fixture.advance(5);
    fixture.core.suspend().unwrap();
    fixture.core.stop_task().unwrap();
    fixture.advance(60);
    fixture.core.wake().unwrap();
    assert!(fixture.core.running_task().unwrap().is_none());
    assert!(interrupted(&notifications).is_none());
}

#[test]
fn only_one_core_can_open_a_database() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("ember.db");
    let _first = Core::open(&path, TestClock::new()).unwrap();
    assert!(matches!(
        Core::open(&path, TestClock::new()),
        Err(Error::AlreadyOpen)
    ));
}

#[test]
fn a_version_1_database_loses_its_away_time() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("ember.db");
    let clock = TestClock::new();
    let core = Core::open(&path, clock.clone()).unwrap();
    core.create_task("Kept", None).unwrap();
    clock.advance(1);
    core.stop_task().unwrap();
    core.create_task("Away", None).unwrap();
    clock.advance(1);
    core.stop_task().unwrap();
    drop(core);
    let connection = Connection::open(&path).unwrap();
    connection
        .execute("UPDATE task SET kind = 2 WHERE task_title = 'Away'", [])
        .unwrap();
    connection.pragma_update(None, "user_version", 1).unwrap();
    drop(connection);

    let core = Core::open(&path, clock).unwrap();
    let titles: Vec<_> = core
        .tasks()
        .unwrap()
        .into_iter()
        .map(|task| task.task_title)
        .collect();
    assert_eq!(titles, ["Kept"]);
}

#[test]
fn a_newer_database_is_refused() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("ember.db");
    Connection::open(&path)
        .unwrap()
        .pragma_update(None, "user_version", 99)
        .unwrap();
    assert!(matches!(
        Core::open(&path, TestClock::new()),
        Err(Error::UnsupportedDatabase(99))
    ));
}

#[test]
fn an_interrupted_task_can_be_reopened_with_its_start() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("ember.db");
    let clock = TestClock::new();
    let core = Core::open(&path, clock.clone()).unwrap();
    let started = core.create_task("A", None).unwrap();
    clock.advance(1);
    core.heartbeat().unwrap();
    clock.advance(10);
    drop(core);

    let core = Core::open(&path, clock.clone()).unwrap();
    let notifications = core.notifications();
    let left = interrupted(&notifications).unwrap();
    let reopened = core.reopen_task(left.task_id).unwrap();
    assert_eq!(reopened.task_id, started.task_id);
    assert_eq!(reopened.start_time, started.start_time);
    assert_eq!(reopened.end_time, None);
    assert_eq!(
        core.running_task().unwrap().unwrap().task_id,
        started.task_id
    );
}
