//! Tasks: editing around away time, and manual time.

mod common;

use common::{Fixture, at, spans};
use ember_core::{Error, Priority, Task, TaskKind, TodoKind, Uuid};

/// A task A from 0 to 1 minutes, away time from 1 to 11, and a running task B
/// from 11, with the clock at 12.
fn with_away() -> (Fixture, Task) {
    let fixture = Fixture::new();
    let a = fixture.core.create_task("A", None).unwrap();
    fixture.advance(1);
    fixture.core.heartbeat().unwrap();
    fixture.advance(10);
    fixture.core.heartbeat().unwrap().expect("task continues");
    fixture.advance(1);
    let a = fixture.core.task(a.task_id).unwrap().unwrap();
    (fixture, a)
}

#[test]
fn extending_a_task_replaces_away_time() {
    let (fixture, mut a) = with_away();
    a.end_time = Some(at(6));
    fixture.core.edit_task(&mut a).unwrap();
    assert_eq!(a.kind(), TaskKind::Manual);
    assert_eq!(spans(&fixture.core, TaskKind::Away), [(6, 11)]);
}

#[test]
fn covering_all_away_time_removes_it() {
    let (fixture, mut a) = with_away();
    a.end_time = Some(at(11));
    fixture.core.edit_task(&mut a).unwrap();
    assert!(spans(&fixture.core, TaskKind::Away).is_empty());
}

#[test]
fn moving_a_task_into_away_time_splits_it() {
    let (fixture, _) = with_away();
    let mut m = fixture
        .core
        .add_manual_task("M", None, at(2), at(3))
        .unwrap();
    assert_eq!(spans(&fixture.core, TaskKind::Away), [(1, 2), (3, 11)]);
    m.start_time = at(5);
    m.end_time = Some(at(6));
    fixture.core.edit_task(&mut m).unwrap();
    assert_eq!(
        spans(&fixture.core, TaskKind::Away),
        [(1, 2), (3, 5), (6, 11)]
    );
}

#[test]
fn a_failed_edit_leaves_away_time_alone() {
    let (fixture, mut a) = with_away();
    a.end_time = Some(at(12));
    assert!(matches!(
        fixture.core.edit_task(&mut a),
        Err(Error::OverlappingTimes)
    ));
    assert_eq!(spans(&fixture.core, TaskKind::Away), [(1, 11)]);
}

#[test]
fn away_time_cannot_be_edited() {
    let (fixture, _) = with_away();
    let mut away = fixture
        .core
        .tasks()
        .unwrap()
        .into_iter()
        .find(|task| task.kind() == TaskKind::Away)
        .unwrap();
    away.end_time = Some(at(5));
    assert!(matches!(
        fixture.core.edit_task(&mut away),
        Err(Error::AwayTask)
    ));
    away.end_time = Some(at(11));
    away.task_title = "Renamed".into();
    assert!(matches!(
        fixture.core.edit_task(&mut away),
        Err(Error::AwayTask)
    ));
}

#[test]
fn manual_time_can_be_linked_to_a_finished_todo() {
    let (fixture, _) = with_away();
    let mut todo = fixture
        .core
        .create_todo(
            "Write",
            Some("notes"),
            None,
            None,
            Priority::Later,
            TodoKind::Manual,
        )
        .unwrap();
    todo.completed_at = Some(at(12));
    fixture.core.update_todo(&mut todo).unwrap();
    let task = fixture
        .core
        .add_manual_task_for_todo(todo.todo_id, at(2), at(4))
        .unwrap();
    assert_eq!(task.todo_id, Some(todo.todo_id));
    assert_eq!(task.task_title, "Write");
    assert_eq!(task.task_desc.as_deref(), Some("notes"));
    assert_eq!(task.kind(), TaskKind::Manual);
    assert_eq!(spans(&fixture.core, TaskKind::Away), [(1, 2), (4, 11)]);
}

#[test]
fn manual_time_for_a_missing_todo_fails() {
    let fixture = Fixture::new();
    fixture.advance(10);
    let id = Uuid::now_v7();
    assert!(matches!(
        fixture.core.add_manual_task_for_todo(id, at(1), at(2)),
        Err(Error::TodoNotFound(missing)) if missing == id
    ));
}
