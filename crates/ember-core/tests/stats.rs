//! Statistics and range reads: time per day, the calendar, and paging.

mod common;

use std::time::Duration;

use common::{Fixture, at};
use ember_core::{Date, Priority, TimeZone, Timestamp, TodoKind};

const JAN_1: Date = Date::constant(2026, 1, 1);
const JAN_2: Date = Date::constant(2026, 1, 2);
const JAN_3: Date = Date::constant(2026, 1, 3);

fn hours(count: u64) -> Duration {
    Duration::from_secs(count * 3600)
}

fn minutes(count: u64) -> Duration {
    Duration::from_secs(count * 60)
}

/// Lets `count` minutes pass with a heartbeat every minute.
fn work(fixture: &Fixture, count: u64) {
    for _ in 0..count {
        fixture.advance(1);
        fixture.core.heartbeat().unwrap();
    }
}

fn tracked(fixture: &Fixture, from: Date, to: Date) -> Vec<Duration> {
    fixture
        .core
        .tracked_per_day(from, to)
        .unwrap()
        .into_iter()
        .map(|day| day.tracked)
        .collect()
}

#[test]
fn time_is_split_between_the_days_a_task_crosses() {
    let fixture = Fixture::new();
    fixture.advance(3 * 24 * 60);
    // 23:00 on Jan 1 to 01:00 on Jan 2, in UTC.
    fixture
        .core
        .add_manual_task("Night", None, at(14 * 60), at(16 * 60))
        .unwrap();
    assert_eq!(
        tracked(&fixture, JAN_1, JAN_3),
        [hours(1), hours(1), Duration::ZERO]
    );
}

#[test]
fn days_follow_the_local_time_zone() {
    let zone = TimeZone::fixed(jiff::tz::offset(-5));
    let fixture = Fixture::in_zone(zone);
    fixture.advance(2 * 24 * 60);
    // 04:00 to 06:00 UTC on Jan 2 is 23:00 to 01:00 in the zone.
    fixture
        .core
        .add_manual_task("Night", None, at(19 * 60), at(21 * 60))
        .unwrap();
    assert_eq!(tracked(&fixture, JAN_1, JAN_2), [hours(1), hours(1)]);
}

#[test]
fn a_gap_is_not_counted_and_a_running_task_counts_until_now() {
    let fixture = Fixture::new();
    fixture.core.create_task("Write", None).unwrap();
    work(&fixture, 10);
    // The computer sleeps for 50 minutes. The first heartbeat after it finds
    // the gap and ends the task at the last heartbeat.
    fixture.advance(50);
    work(&fixture, 1);
    assert_eq!(tracked(&fixture, JAN_1, JAN_1), [minutes(10)]);
    fixture.core.create_task("Read", None).unwrap();
    work(&fixture, 4);
    assert_eq!(tracked(&fixture, JAN_1, JAN_1), [minutes(10 + 4)]);
}

#[test]
fn the_calendar_counts_finished_todos_and_tasks_for_each_day() {
    let fixture = Fixture::new();
    fixture.advance(24 * 60);
    fixture
        .core
        .add_manual_task("Read", None, at(60), at(90))
        .unwrap();
    let mut todo = fixture
        .core
        .create_todo(
            "Call",
            None,
            None,
            None,
            Priority::Later,
            TodoKind::Manual,
        )
        .unwrap();
    todo.completed_at = Some(at(24 * 60));
    fixture.core.update_todo(&mut todo).unwrap();

    let days = fixture.core.calendar(JAN_1, JAN_3).unwrap();
    let counts: Vec<_> = days
        .iter()
        .map(|day| (day.todos_done, day.tasks_ended))
        .collect();
    assert_eq!(counts, [(0, 1), (1, 0), (0, 0)]);
    assert!(fixture.core.calendar(JAN_3, JAN_1).unwrap().is_empty());
}

fn midnight(day: Date) -> Timestamp {
    jiff::tz::TimeZone::UTC
        .to_timestamp(day.to_datetime(jiff::civil::Time::midnight()))
        .unwrap()
}

#[test]
fn range_reads_return_what_overlaps_and_include_the_running_task() {
    let fixture = Fixture::new();
    fixture.advance(2 * 24 * 60);
    fixture
        .core
        .add_manual_task("Jan 1", None, at(60), at(90))
        .unwrap();
    fixture
        .core
        .add_manual_task("Jan 2", None, at(25 * 60), at(26 * 60))
        .unwrap();
    fixture.core.create_task("Now", None).unwrap();
    work(&fixture, 10);

    let titles = |from, to| -> Vec<String> {
        fixture
            .core
            .tasks_between(from, to)
            .unwrap()
            .into_iter()
            .map(|task| task.task_title)
            .collect()
    };
    assert_eq!(titles(midnight(JAN_2), midnight(JAN_3)), ["Jan 2"]);
    assert_eq!(titles(midnight(JAN_1), midnight(JAN_3)), ["Jan 2", "Jan 1"]);
    assert_eq!(titles(at(2 * 24 * 60), at(3 * 24 * 60)), ["Now"]);

    let mut todo = fixture
        .core
        .create_todo(
            "Done",
            None,
            None,
            None,
            Priority::Later,
            TodoKind::Manual,
        )
        .unwrap();
    todo.completed_at = Some(at(25 * 60));
    fixture.core.update_todo(&mut todo).unwrap();
    let done = fixture
        .core
        .todos_completed_between(midnight(JAN_2), midnight(JAN_3))
        .unwrap();
    assert_eq!(done.len(), 1);
    assert!(
        fixture
            .core
            .todos_completed_between(midnight(JAN_1), midnight(JAN_2))
            .unwrap()
            .is_empty()
    );
}

#[test]
fn history_can_be_read_a_page_at_a_time() {
    let fixture = Fixture::new();
    fixture.advance(24 * 60);
    for n in 0..5 {
        fixture
            .core
            .add_manual_task(
                &format!("Task {n}"),
                None,
                at(n * 60),
                at(n * 60 + 30),
            )
            .unwrap();
    }
    let mut seen = Vec::new();
    let mut after = None;
    loop {
        let page = fixture.core.tasks_page(after.as_ref(), 2).unwrap();
        seen.extend(page.iter().map(|task| task.task_title.clone()));
        if page.len() < 2 {
            break;
        }
        after = page.last().cloned();
    }
    assert_eq!(seen, ["Task 4", "Task 3", "Task 2", "Task 1", "Task 0"]);
}
