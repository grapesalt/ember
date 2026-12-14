//! Statistics: how time was spent, and what was finished, day by day.
//!
//! Days are the user's local days, in the clock's current time zone.

use std::time::Duration;

use jiff::SignedDuration;
use jiff::Timestamp;
use jiff::civil::{Date, Time};
use jiff::tz::TimeZone;

use crate::types::instant;
use crate::{Core, Error, Result};

/// The time worked on one day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrackedDay {
    /// The day.
    pub date: Date,
    /// How long tasks ran that day, which is zero if none did.
    pub tracked: Duration,
}

/// What was finished on one day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CalendarDay {
    /// The day.
    pub date: Date,
    /// How many to-dos were marked done.
    pub todos_done: u32,
    /// How many tasks ended.
    pub tasks_ended: u32,
}

impl Core {
    /// How long was worked on each day from `from` to `to`, both included, one
    /// entry for every day. Tracked and manual time count, and away time does
    /// not. A running task counts until now, and a task that crosses midnight
    /// is split between the days. Empty if `to` is before `from`.
    pub fn tracked_per_day(
        &self,
        from: Date,
        to: Date,
    ) -> Result<Vec<TrackedDay>> {
        let zone = self.time_zone();
        let (start, end) = bounds(from, to, &zone)?;
        let mut totals = days(from, to)?
            .into_iter()
            .map(|date| (date, SignedDuration::ZERO))
            .collect::<Vec<_>>();
        let mut spans = self.db.worked_spans(start, end)?;
        if let Some(running) = self.db.running_task()? {
            spans.push((running.start_time, self.active_until()?));
        }
        for (span_start, span_end) in spans {
            let mut cursor = span_start.max(start);
            let span_end = span_end.min(end);
            while cursor < span_end {
                let day = zone.to_datetime(cursor).date();
                let next_day =
                    day.tomorrow().map_err(|_| Error::DateOutOfRange)?;
                // Where days are not 24 hours, or midnight does not exist, the
                // next day still starts after `cursor`.
                let part_end = instant(next_day, Time::midnight(), &zone)?
                    .max(
                        cursor
                            .checked_add(SignedDuration::from_secs(1))
                            .map_err(|_| Error::DateOutOfRange)?,
                    )
                    .min(span_end);
                if let Some((_, total)) =
                    index(from, day).and_then(|i| totals.get_mut(i))
                {
                    *total += part_end.duration_since(cursor);
                }
                cursor = part_end;
            }
        }
        Ok(totals
            .into_iter()
            .map(|(date, total)| TrackedDay {
                date,
                tracked: Duration::try_from(total).unwrap_or_default(),
            })
            .collect())
    }

    /// What was finished on each day from `from` to `to`, both included, one
    /// entry for every day: the to-dos marked done, and the tasks that ended,
    /// not counting away time or a running task. Empty if `to` is before
    /// `from`.
    ///
    /// For the items themselves, read the day with
    /// [`Core::todos_completed_between`] and [`Core::tasks_between`].
    pub fn calendar(&self, from: Date, to: Date) -> Result<Vec<CalendarDay>> {
        let zone = self.time_zone();
        let (start, end) = bounds(from, to, &zone)?;
        let mut calendar = days(from, to)?
            .into_iter()
            .map(|date| CalendarDay {
                date,
                todos_done: 0,
                tasks_ended: 0,
            })
            .collect::<Vec<_>>();
        for time in self.db.completion_times(start, end)? {
            let date = zone.to_datetime(time).date();
            if let Some(day) =
                index(from, date).and_then(|i| calendar.get_mut(i))
            {
                day.todos_done += 1;
            }
        }
        for time in self.db.finish_times(start, end)? {
            let date = zone.to_datetime(time).date();
            if let Some(day) =
                index(from, date).and_then(|i| calendar.get_mut(i))
            {
                day.tasks_ended += 1;
            }
        }
        Ok(calendar)
    }
}

/// The instants that `from` starts at and the day after `to` starts at.
fn bounds(
    from: Date,
    to: Date,
    zone: &TimeZone,
) -> Result<(Timestamp, Timestamp)> {
    let after = to.tomorrow().map_err(|_| Error::DateOutOfRange)?;
    Ok((
        instant(from, Time::midnight(), zone)?,
        instant(after, Time::midnight(), zone)?,
    ))
}

/// How many days `date` is after `from`.
fn index(from: Date, date: Date) -> Option<usize> {
    usize::try_from((date - from).get_days()).ok()
}

/// Every date from `from` to `to`, both included.
fn days(from: Date, to: Date) -> Result<Vec<Date>> {
    let mut dates = Vec::new();
    let mut date = from;
    while date <= to {
        dates.push(date);
        date = date.tomorrow().map_err(|_| Error::DateOutOfRange)?;
    }
    Ok(dates)
}
