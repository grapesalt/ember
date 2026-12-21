//! Repeating to-dos: rules, the next one on completion, and deleting.

mod common;

use common::{Fixture, at};
use ember_core::{
    Clock, Date, DeleteScope, Error, Priority, Repeat, Time, Todo, TodoKind,
};

/// The test clock starts on this day.
const TODAY: Date = Date::constant(2026, 1, 1);

fn days(every: u16) -> TodoKind {
    TodoKind::Repeating(Repeat::Days { every })
}

fn months(every: u8, day: u8) -> TodoKind {
    TodoKind::Repeating(Repeat::Months { every, day })
}

/// A repeating to-do, due on `date`.
fn repeating(fixture: &Fixture, date: Date, kind: TodoKind) -> Todo {
    fixture
        .core
        .create_todo(
            "Water plants",
            Some("Ferns"),
            Some(date),
            None,
            Priority::Next,
            kind,
        )
        .unwrap()
}

/// Completes `todo` and returns the one created after it.
fn complete(fixture: &Fixture, todo: &mut Todo) -> Todo {
    todo.completed_at = Some(fixture.clock.now());
    fixture
        .core
        .update_todo(todo)
        .unwrap()
        .expect("a next to-do")
}

#[test]
fn a_one_time_to_do_can_be_edited_into_a_repeating_one() {
    let fixture = Fixture::new();
    let mut todo = fixture
        .core
        .create_todo(
            "Pay rent",
            None,
            Some(TODAY),
            None,
            Priority::Later,
            TodoKind::Manual,
        )
        .unwrap();
    todo.kind = months(1, 1);
    assert!(fixture.core.update_todo(&mut todo).unwrap().is_none());
    let stored = fixture.core.todo(todo.todo_id).unwrap().unwrap();
    assert_eq!(stored.kind, months(1, 1));
}

#[test]
fn a_repeating_to_do_can_be_created_and_needs_a_date_and_a_good_rule() {
    let fixture = Fixture::new();
    let create = |date, kind| {
        fixture.core.create_todo(
            "Pay rent",
            None,
            date,
            None,
            Priority::Later,
            kind,
        )
    };
    assert_eq!(create(Some(TODAY), days(7)).unwrap().kind, days(7));
    assert!(matches!(
        create(None, days(7)),
        Err(Error::RepeatWithoutDate)
    ));
    assert!(matches!(
        create(Some(TODAY), months(1, 32)),
        Err(Error::InvalidRepeat)
    ));
    assert_eq!(fixture.core.todos().unwrap().len(), 1);
}

#[test]
fn a_repeating_to_do_needs_a_due_date() {
    let fixture = Fixture::new();
    let mut todo = fixture
        .core
        .create_todo(
            "Pay rent",
            None,
            None,
            None,
            Priority::Later,
            TodoKind::Manual,
        )
        .unwrap();
    todo.kind = months(1, 1);
    assert!(matches!(
        fixture.core.update_todo(&mut todo),
        Err(Error::RepeatWithoutDate)
    ));
}

#[test]
fn a_bad_rule_is_refused() {
    let fixture = Fixture::new();
    for kind in [days(0), months(0, 1), months(1, 0), months(1, 32)] {
        let mut todo = fixture
            .core
            .create_todo(
                "Pay rent",
                None,
                Some(TODAY),
                None,
                Priority::Later,
                TodoKind::Manual,
            )
            .unwrap();
        todo.kind = kind;
        assert!(matches!(
            fixture.core.update_todo(&mut todo),
            Err(Error::InvalidRepeat)
        ));
    }
}

#[test]
fn rules_survive_storage() {
    let fixture = Fixture::new();
    let todo = repeating(&fixture, TODAY, months(2, 31));
    let stored = fixture.core.todo(todo.todo_id).unwrap().unwrap();
    assert_eq!(stored.kind, months(2, 31));
}

#[test]
fn finishing_creates_the_next_one() {
    let fixture = Fixture::new();
    let mut todo = repeating(&fixture, TODAY, days(7));
    todo.priority = Priority::Now;
    fixture.core.update_todo(&mut todo).unwrap();
    let next = complete(&fixture, &mut todo);
    assert_ne!(next.todo_id, todo.todo_id);
    assert_eq!(next.todo_title, "Water plants");
    assert_eq!(next.todo_desc.as_deref(), Some("Ferns"));
    assert_eq!(next.priority, Priority::Now);
    assert_eq!(next.kind, days(7));
    assert_eq!(next.due_date, Some(Date::constant(2026, 1, 8)));
    assert_eq!(next.completed_at, None);
    assert_eq!(fixture.core.todo(next.todo_id).unwrap(), Some(next));
}

#[test]
fn the_next_one_keeps_the_time_chosen_not_the_deferred_one() {
    let fixture = Fixture::new();
    let mut todo = fixture
        .core
        .create_todo(
            "Stretch",
            None,
            Some(TODAY),
            Some(Time::constant(9, 0, 0, 0)),
            Priority::Later,
            TodoKind::Manual,
        )
        .unwrap();
    todo.kind = days(1);
    fixture.core.update_todo(&mut todo).unwrap();
    fixture.advance(120);
    fixture.core.defer().unwrap();
    let mut todo = fixture.core.todo(todo.todo_id).unwrap().unwrap();
    assert_ne!(todo.due_time, Some(Time::constant(9, 0, 0, 0)));
    let next = complete(&fixture, &mut todo);
    assert_eq!(next.due_date, Some(Date::constant(2026, 1, 2)));
    assert_eq!(next.due_time, Some(Time::constant(9, 0, 0, 0)));
}

#[test]
fn finishing_late_skips_the_dates_that_passed() {
    let fixture = Fixture::new();
    // Due a week and a half ago, every 7 days: the next date on the cycle that
    // is still ahead is 2026-01-04, then 2026-01-11.
    let mut todo = repeating(&fixture, Date::constant(2025, 12, 21), days(7));
    let next = complete(&fixture, &mut todo);
    assert_eq!(next.due_date, Some(Date::constant(2026, 1, 4)));
}

#[test]
fn finishing_early_does_not_bring_the_next_one_closer() {
    let fixture = Fixture::new();
    let mut todo = repeating(&fixture, Date::constant(2026, 1, 20), days(7));
    let next = complete(&fixture, &mut todo);
    assert_eq!(next.due_date, Some(Date::constant(2026, 1, 27)));
}

#[test]
fn a_month_end_day_recovers_after_a_short_month() {
    let fixture = Fixture::new();
    let mut todo =
        repeating(&fixture, Date::constant(2026, 1, 31), months(1, 31));
    let mut february = complete(&fixture, &mut todo);
    assert_eq!(february.due_date, Some(Date::constant(2026, 2, 28)));
    let march = complete(&fixture, &mut february);
    assert_eq!(march.due_date, Some(Date::constant(2026, 3, 31)));
}

#[test]
fn yearly_on_a_leap_day_falls_back_and_returns() {
    let fixture = Fixture::new();
    let mut todo =
        repeating(&fixture, Date::constant(2024, 2, 29), months(12, 29));
    let mut next = complete(&fixture, &mut todo);
    assert_eq!(next.due_date, Some(Date::constant(2026, 2, 28)));
    // Counted from 2026, so the leap day returns in 2028.
    let mut after = complete(&fixture, &mut next);
    assert_eq!(after.due_date, Some(Date::constant(2027, 2, 28)));
    let third = complete(&fixture, &mut after);
    assert_eq!(third.due_date, Some(Date::constant(2028, 2, 29)));
}

#[test]
fn moving_the_due_date_counts_from_the_new_one() {
    let fixture = Fixture::new();
    let mut todo = repeating(&fixture, TODAY, days(7));
    todo.due_date = Some(Date::constant(2026, 3, 1));
    fixture.core.update_todo(&mut todo).unwrap();
    let next = complete(&fixture, &mut todo);
    assert_eq!(next.due_date, Some(Date::constant(2026, 3, 8)));
}

#[test]
fn editing_back_to_one_time_stops_the_repeat() {
    let fixture = Fixture::new();
    let mut todo = repeating(&fixture, TODAY, days(1));
    todo.kind = TodoKind::Manual;
    fixture.core.update_todo(&mut todo).unwrap();
    todo.completed_at = Some(at(0));
    assert!(fixture.core.update_todo(&mut todo).unwrap().is_none());
    assert_eq!(fixture.core.todos().unwrap().len(), 1);
}

#[test]
fn a_finished_to_do_cannot_change_kind() {
    let fixture = Fixture::new();
    let mut todo = repeating(&fixture, TODAY, days(1));
    complete(&fixture, &mut todo);

    todo.kind = TodoKind::Manual;
    assert!(matches!(
        fixture.core.update_todo(&mut todo),
        Err(Error::TodoDone)
    ));
}

#[test]
fn reopening_a_repeat_removes_the_untouched_next_one() {
    let fixture = Fixture::new();
    let mut todo = repeating(&fixture, TODAY, days(1));
    let next = complete(&fixture, &mut todo);

    todo.completed_at = None;
    assert!(fixture.core.update_todo(&mut todo).unwrap().is_none());
    assert_eq!(todo.completed_at, None);
    assert!(fixture.core.todo(next.todo_id).unwrap().is_none());
    assert_eq!(fixture.core.todos().unwrap().len(), 1);

    // Finishing it again creates a next one again.
    let again = complete(&fixture, &mut todo);
    assert_eq!(again.due_date, next.due_date);
}

#[test]
fn a_repeat_cannot_be_reopened_once_the_next_one_changed() {
    let reopen = |change: &dyn Fn(&Fixture, &mut Todo)| {
        let fixture = Fixture::new();
        let mut todo = repeating(&fixture, TODAY, days(1));
        let mut next = complete(&fixture, &mut todo);
        change(&fixture, &mut next);
        todo.completed_at = None;
        let result = fixture.core.update_todo(&mut todo);
        assert!(matches!(result, Err(Error::RepeatDone)));
        let stored = fixture.core.todo(todo.todo_id).unwrap().unwrap();
        assert!(stored.completed_at.is_some());
    };
    // Rescheduled.
    reopen(&|fixture, next| {
        next.due_date = Some(Date::constant(2026, 1, 5));
        fixture.core.update_todo(next).unwrap();
    });
    // Finished.
    reopen(&|fixture, next| {
        next.completed_at = Some(fixture.clock.now());
        fixture.core.update_todo(next).unwrap();
    });
    // Worked on.
    reopen(&|fixture, next| {
        fixture.core.start_associated_task(next.todo_id).unwrap();
    });
}

#[test]
fn a_new_title_on_the_next_one_does_not_stop_a_reopen() {
    let fixture = Fixture::new();
    let mut todo = repeating(&fixture, TODAY, days(1));
    let mut next = complete(&fixture, &mut todo);
    next.todo_title = "Water the ferns".to_owned();
    fixture.core.update_todo(&mut next).unwrap();

    todo.completed_at = None;
    fixture.core.update_todo(&mut todo).unwrap();
    assert!(fixture.core.todo(next.todo_id).unwrap().is_none());
}

#[test]
fn a_repeat_whose_next_one_was_deleted_cannot_be_reopened() {
    let fixture = Fixture::new();
    let mut todo = repeating(&fixture, TODAY, days(1));
    let next = complete(&fixture, &mut todo);
    fixture
        .core
        .delete_todo(next.todo_id, DeleteScope::Series)
        .unwrap();

    todo.completed_at = None;
    assert!(matches!(
        fixture.core.update_todo(&mut todo),
        Err(Error::RepeatDone)
    ));
}

#[test]
fn deleting_one_occurrence_creates_the_next() {
    let fixture = Fixture::new();
    let todo = repeating(&fixture, TODAY, days(1));
    let next = fixture
        .core
        .delete_todo(todo.todo_id, DeleteScope::Occurrence)
        .unwrap()
        .expect("a next to-do");
    assert_eq!(next.due_date, Some(Date::constant(2026, 1, 2)));
    assert!(fixture.core.todo(todo.todo_id).unwrap().is_none());
    assert!(fixture.core.todo(next.todo_id).unwrap().is_some());
}

#[test]
fn deleting_the_series_creates_nothing() {
    let fixture = Fixture::new();
    let todo = repeating(&fixture, TODAY, days(1));
    let next = fixture
        .core
        .delete_todo(todo.todo_id, DeleteScope::Series)
        .unwrap();
    assert!(next.is_none());
    assert!(fixture.core.todos().unwrap().is_empty());
}

#[test]
fn deleting_a_one_time_or_finished_to_do_creates_nothing() {
    let fixture = Fixture::new();
    let once = fixture
        .core
        .create_todo(
            "Call",
            None,
            Some(TODAY),
            None,
            Priority::Later,
            TodoKind::Manual,
        )
        .unwrap();
    assert!(
        fixture
            .core
            .delete_todo(once.todo_id, DeleteScope::Occurrence)
            .unwrap()
            .is_none()
    );

    let mut done = repeating(&fixture, TODAY, days(1));
    complete(&fixture, &mut done);
    assert!(
        fixture
            .core
            .delete_todo(done.todo_id, DeleteScope::Occurrence)
            .unwrap()
            .is_none()
    );
    // Only the one created by finishing is left.
    assert_eq!(fixture.core.todos().unwrap().len(), 1);
}
