//! Shared helpers: a clock that tests move by hand, and a core that uses it.

#![allow(dead_code)]

use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use ember_core::{Clock, Core, TaskKind, TimeZone, Timestamp};
use jiff::SignedDuration;

/// A clock that starts at [`start`], in UTC unless given a zone, and only moves
/// when told.
#[derive(Clone)]
pub struct TestClock {
    micros: Arc<AtomicI64>,
    zone: TimeZone,
}

impl TestClock {
    pub fn new() -> Self {
        Self::in_zone(TimeZone::UTC)
    }

    pub fn in_zone(zone: TimeZone) -> Self {
        Self {
            micros: Arc::new(AtomicI64::new(start().as_microsecond())),
            zone,
        }
    }

    pub fn advance(&self, minutes: i64) {
        self.micros
            .fetch_add(minutes * 60 * 1_000_000, Ordering::SeqCst);
    }
}

impl Clock for TestClock {
    fn now(&self) -> Timestamp {
        Timestamp::from_microsecond(self.micros.load(Ordering::SeqCst))
            .expect("test time is in range")
    }

    fn time_zone(&self) -> TimeZone {
        self.zone.clone()
    }
}

/// A core in memory, with the clock it uses.
pub struct Fixture {
    pub core: Core,
    pub clock: TestClock,
}

impl Fixture {
    pub fn new() -> Self {
        Self::with_clock(TestClock::new())
    }

    pub fn in_zone(zone: TimeZone) -> Self {
        Self::with_clock(TestClock::in_zone(zone))
    }

    fn with_clock(clock: TestClock) -> Self {
        let core = Core::open(":memory:", clock.clone())
            .expect("an in-memory database opens");
        Self { core, clock }
    }

    pub fn advance(&self, minutes: i64) {
        self.clock.advance(minutes);
    }
}

/// The time every clock starts at: 2026-01-01 09:00 UTC.
pub fn start() -> Timestamp {
    "2026-01-01T09:00:00Z".parse().expect("valid timestamp")
}

/// The instant `minutes` after [`start`].
pub fn at(minutes: i64) -> Timestamp {
    start()
        .checked_add(SignedDuration::from_mins(minutes))
        .expect("test time is in range")
}

/// The start and end of every finished task of a kind, in minutes after
/// [`start`], earliest first.
pub fn spans(core: &Core, kind: TaskKind) -> Vec<(i64, i64)> {
    let minutes =
        |time: Timestamp| (time.as_second() - start().as_second()) / 60;
    let mut spans: Vec<_> = core
        .tasks()
        .expect("tasks can be read")
        .into_iter()
        .filter(|task| task.kind() == kind)
        .filter_map(|task| {
            Some((minutes(task.start_time), minutes(task.end_time?)))
        })
        .collect();
    spans.sort_unstable();
    spans
}

/// The task of the first "cut short" notification that has arrived, if any.
pub fn interrupted(
    notifications: &std::sync::mpsc::Receiver<ember_core::Notification>,
) -> Option<ember_core::Task> {
    notifications
        .try_iter()
        .find_map(|notification| match notification {
            ember_core::Notification::Interrupted { task } => Some(task),
            _ => None,
        })
}
