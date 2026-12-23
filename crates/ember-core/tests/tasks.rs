//! Tasks: editing around other tasks, and manual time.

mod common;

use common::{Fixture, at, interrupted, spans};
use ember_core::{Error, Priority, Task, TaskKind, TodoKind, Uuid};

/// A task A from 0 to 1 minutes, a gap from 1 to 11, and a running task B from
/// 11, with the clock at 12.
fn with_gap() -> (Fixture, Task) {
    let fixture = Fixture::new();
    let notifications = fixture.core.notifications();
    let a = fixture.core.create_task("A", None).unwrap();
    fixture.advance(1);
    fixture.core.heartbeat().unwrap();
    fixture.advance(10);
    fixture.core.heartbeat().unwrap();
    interrupted(&notifications).expect("task was cut short");
    fixture.core.create_task("B", None).unwrap();
    fixture.advance(1);
    let a = fixture.core.task(a.task_id).unwrap().unwrap();
    (fixture, a)
}

#[test]
fn extending_a_task_into_free_time_makes_it_manual() {
    let (fixture, mut a) = with_gap();
    a.end_time = Some(at(6));
    fixture.core.edit_task(&mut a).unwrap();
    assert_eq!(a.kind(), TaskKind::Manual);
}

#[test]
fn a_task_cannot_be_extended_over_another() {
    let (fixture, mut a) = with_gap();
    a.end_time = Some(at(12));
    assert!(matches!(
        fixture.core.edit_task(&mut a),
        Err(Error::OverlappingTimes)
    ));
}

#[test]
fn manual_time_can_be_linked_to_a_finished_todo() {
    let (fixture, _) = with_gap();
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
    assert_eq!(spans(&fixture.core, TaskKind::Manual), [(2, 4)]);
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
