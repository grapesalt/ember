//! Opening the database, crashes, sleep and wake.

mod common;

use common::{Fixture, TestClock, at, spans};
use ember_core::{Core, Error, TaskKind};
use rusqlite::Connection;

#[test]
fn a_heartbeat_within_the_timeout_changes_nothing() {
    let fixture = Fixture::new();
    let task = fixture.core.create_task("A", None).unwrap();
    fixture.advance(1);
    assert!(fixture.core.heartbeat().unwrap().is_none());
    let running = fixture.core.running_task().unwrap().unwrap();
    assert_eq!(running.task_id, task.task_id);
}

#[test]
fn a_crash_ends_the_task_at_the_last_heartbeat() {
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
    let running = core.running_task().unwrap().expect("work continues");
    assert_eq!(running.start_time, at(31));
    assert_eq!(spans(&core, TaskKind::Tracked), [(0, 1)]);
    assert_eq!(spans(&core, TaskKind::Away), [(1, 31)]);
}

#[test]
fn sleep_is_saved_as_away_time() {
    let fixture = Fixture::new();
    fixture.core.create_task("A", None).unwrap();
    for _ in 0..5 {
        fixture.advance(1);
        fixture.core.heartbeat().unwrap();
    }
    fixture.core.suspend().unwrap().expect("a task was running");
    assert!(fixture.core.running_task().unwrap().is_none());
    fixture.advance(60);
    let resumed = fixture.core.wake().unwrap().expect("task continues");
    assert_eq!(resumed.start_time, at(65));
    assert_eq!(spans(&fixture.core, TaskKind::Tracked), [(0, 5)]);
    assert_eq!(spans(&fixture.core, TaskKind::Away), [(5, 65)]);
}

#[test]
fn stopping_before_wake_cancels_the_continuation() {
    let fixture = Fixture::new();
    fixture.core.create_task("A", None).unwrap();
    fixture.advance(5);
    fixture.core.suspend().unwrap();
    fixture.core.stop_task().unwrap();
    fixture.advance(60);
    assert!(fixture.core.wake().unwrap().is_none());
    assert!(fixture.core.running_task().unwrap().is_none());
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
