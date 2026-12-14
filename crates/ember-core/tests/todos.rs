//! To-dos: validation, saving, linked tasks and deferral.

mod common;

use common::{Fixture, at};
use ember_core::{
    ActiveHours, Date, Error, Priority, Settings, Time, Todo, TodoKind,
};

const TODAY: Date = Date::constant(2026, 1, 1);

fn timed(fixture: &Fixture, title: &str, hour: i8, minute: i8) -> Todo {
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

fn due_time(fixture: &Fixture, todo: &Todo) -> Time {
    fixture
        .core
        .todo(todo.todo_id)
        .unwrap()
        .unwrap()
        .due_time
        .unwrap()
}

#[test]
fn a_due_time_needs_a_due_date() {
    let fixture = Fixture::new();
    let result = fixture.core.create_todo(
        "Call",
        None,
        None,
        Some(Time::constant(9, 0, 0, 0)),
        Priority::Now,
        TodoKind::Manual,
    );
    assert!(matches!(result, Err(Error::TimeWithoutDate)));
}

#[test]
fn a_stale_copy_cannot_be_saved() {
    let fixture = Fixture::new();
    let mut first = fixture
        .core
        .create_todo(
            "Read",
            None,
            None,
            None,
            Priority::Later,
            TodoKind::Manual,
        )
        .unwrap();
    let mut stale = first.clone();
    first.priority = Priority::Now;
    fixture.core.update_todo(&mut first).unwrap();
    assert_eq!(first.revision, 1);
    stale.priority = Priority::Next;
    assert!(matches!(
        fixture.core.update_todo(&mut stale),
        Err(Error::OutdatedTodo)
    ));
}

#[test]
fn renaming_a_todo_renames_its_tasks() {
    let fixture = Fixture::new();
    let mut todo = fixture
        .core
        .create_todo(
            "Read",
            None,
            None,
            None,
            Priority::Later,
            TodoKind::Manual,
        )
        .unwrap();
    let task = fixture.core.start_associated_task(todo.todo_id).unwrap();
    todo.todo_title = "Read a book".into();
    fixture.core.update_todo(&mut todo).unwrap();
    let task = fixture.core.task(task.task_id).unwrap().unwrap();
    assert_eq!(task.task_title, "Read a book");
}

#[test]
fn finishing_a_todo_stops_its_task() {
    let fixture = Fixture::new();
    let mut todo = fixture
        .core
        .create_todo(
            "Read",
            None,
            None,
            None,
            Priority::Later,
            TodoKind::Manual,
        )
        .unwrap();
    fixture.core.start_associated_task(todo.todo_id).unwrap();
    fixture.advance(5);
    todo.completed_at = Some(at(5));
    fixture.core.update_todo(&mut todo).unwrap();
    assert!(fixture.core.running_task().unwrap().is_none());
    assert!(matches!(
        fixture.core.start_associated_task(todo.todo_id),
        Err(Error::TodoDone)
    ));
}

#[test]
fn a_missed_todo_without_a_time_moves_to_today() {
    let fixture = Fixture::new();
    let todo = fixture
        .core
        .create_todo(
            "Water plants",
            None,
            Some(Date::constant(2025, 12, 31)),
            None,
            Priority::Later,
            TodoKind::Manual,
        )
        .unwrap();
    let moved = fixture.core.defer().unwrap();
    assert_eq!(moved.len(), 1);
    assert_eq!(moved[0].todo_id, todo.todo_id);
    assert_eq!(moved[0].due_date, Some(TODAY));
    assert_eq!(moved[0].deferred, 100);
}

#[test]
fn a_missed_todo_moves_to_the_next_half_hour() {
    let fixture = Fixture::new();
    let todo = timed(&fixture, "Call", 9, 0);
    fixture.advance(15);
    assert!(fixture.core.defer().unwrap().is_empty());
    fixture.advance(30);
    assert_eq!(fixture.core.defer().unwrap().len(), 1);
    assert_eq!(due_time(&fixture, &todo), Time::constant(10, 0, 0, 0));
}

#[test]
fn a_missed_todo_keeps_clear_of_another() {
    let fixture = Fixture::new();
    let missed = timed(&fixture, "Call", 9, 0);
    let other = timed(&fixture, "Meet", 10, 0);
    fixture.advance(45);
    fixture.core.defer().unwrap();
    assert_eq!(due_time(&fixture, &missed), Time::constant(10, 30, 0, 0));
    assert_eq!(due_time(&fixture, &other), Time::constant(10, 0, 0, 0));
    let missed = fixture.core.todo(missed.todo_id).unwrap().unwrap();
    assert_eq!(missed.deferred, 3);
}

#[test]
fn a_todo_being_worked_on_does_not_move() {
    let fixture = Fixture::new();
    let todo = timed(&fixture, "Call", 9, 0);
    fixture.core.start_associated_task(todo.todo_id).unwrap();
    fixture.advance(45);
    assert!(fixture.core.defer().unwrap().is_empty());
    assert_eq!(due_time(&fixture, &todo), Time::constant(9, 0, 0, 0));
}

const DAY: ActiveHours = ActiveHours {
    start: Time::constant(8, 0, 0, 0),
    end: Time::constant(22, 0, 0, 0),
};

/// Limits deferral to `hours`.
fn set_hours(fixture: &Fixture, hours: ActiveHours) {
    let settings = Settings {
        active_hours: Some(hours),
        ..Settings::default()
    };
    fixture.core.update_settings(&settings).unwrap();
}

fn due(fixture: &Fixture, todo: &Todo) -> (Date, Time) {
    let todo = fixture.core.todo(todo.todo_id).unwrap().unwrap();
    (todo.due_date.unwrap(), todo.due_time.unwrap())
}

#[test]
fn a_todo_missed_overnight_waits_for_the_morning() {
    let fixture = Fixture::new();
    let todo = timed(&fixture, "Run", 17, 0);
    // 03:10 the next day.
    fixture.advance(18 * 60 + 10);
    set_hours(&fixture, DAY);
    fixture.core.defer().unwrap();
    assert_eq!(
        due(&fixture, &todo),
        (Date::constant(2026, 1, 2), Time::constant(8, 0, 0, 0))
    );
}

#[test]
fn a_todo_missed_late_in_the_evening_waits_for_the_morning() {
    let fixture = Fixture::new();
    let todo = timed(&fixture, "Run", 21, 0);
    // 22:10, so the next step, 22:30, is outside the day.
    fixture.advance(13 * 60 + 10);
    set_hours(&fixture, DAY);
    fixture.core.defer().unwrap();
    assert_eq!(
        due(&fixture, &todo),
        (Date::constant(2026, 1, 2), Time::constant(8, 0, 0, 0))
    );
}

#[test]
fn a_todo_moves_to_the_start_of_a_day_that_has_not_begun() {
    let fixture = Fixture::new();
    let todo = timed(&fixture, "Run", 7, 0);
    let hours = ActiveHours {
        start: Time::constant(10, 0, 0, 0),
        end: Time::constant(22, 0, 0, 0),
    };
    set_hours(&fixture, hours);
    fixture.core.defer().unwrap();
    assert_eq!(due(&fixture, &todo), (TODAY, Time::constant(10, 0, 0, 0)));
}

const NIGHT: ActiveHours = ActiveHours {
    start: Time::constant(22, 0, 0, 0),
    end: Time::constant(6, 0, 0, 0),
};

#[test]
fn a_night_shift_todo_missed_by_day_waits_for_the_evening() {
    let fixture = Fixture::new();
    let todo = timed(&fixture, "Run", 8, 0);
    set_hours(&fixture, NIGHT);
    fixture.core.defer().unwrap();
    assert_eq!(due(&fixture, &todo), (TODAY, Time::constant(22, 0, 0, 0)));
}

#[test]
fn a_night_shift_todo_missed_after_midnight_moves_on_a_step() {
    let fixture = Fixture::new();
    let todo = timed(&fixture, "Run", 22, 0);
    // 01:10 the next day, inside the night.
    fixture.advance(16 * 60 + 10);
    set_hours(&fixture, NIGHT);
    fixture.core.defer().unwrap();
    assert_eq!(
        due(&fixture, &todo),
        (Date::constant(2026, 1, 2), Time::constant(1, 30, 0, 0))
    );
}
