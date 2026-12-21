use std::collections::HashMap;

use ember_core::{
    CalendarDay, Date, TaskKind, Time, Timestamp, TrackedDay, Uuid,
};
use gpui::Context;
use jiff::Span;

use super::*;

/// A tracked task on one day, for the list under the calendar.
pub struct DayRow {
    pub id: Uuid,
    pub title: String,
    pub start: Time,
    pub end: Time,
    /// Seconds of it that fall on the day.
    pub seconds: i64,
}

/// Tasks with the same name on one day, or in one week.
pub struct Group {
    pub title: String,
    pub seconds: i64,
    /// The sessions, earliest first.
    pub rows: Vec<DayRow>,
}

/// A month of work, for the trends.
pub struct Trend {
    /// Seconds tracked in the month, and in the month before.
    pub tracked: i64,
    pub before: i64,
    /// Tasks that ended.
    pub tasks: u32,
    pub active_days: u32,
    /// Seconds tracked on each day of the month.
    pub days: Vec<i64>,
}

impl Store {
    /// How long each task title has been worked on this week, by lowercase
    /// title, in seconds.
    pub fn week_totals(&self) -> HashMap<String, i64> {
        let mut totals = HashMap::new();
        let today = self.today();
        let back = i64::from(today.weekday().to_monday_zero_offset());
        let Some(monday) = today.checked_sub(Span::new().days(back)).ok()
        else {
            return totals;
        };
        let Some((from, _)) = self.day_bounds(monday) else {
            return totals;
        };
        for task in
            log(self.core.tasks_between(from, self.now)).unwrap_or_default()
        {
            if task.kind() == TaskKind::Away {
                continue;
            }
            let end = task.end_time.unwrap_or(self.now);
            *totals.entry(task.task_title.to_lowercase()).or_insert(0) +=
                end.duration_since(task.start_time.max(from)).as_secs();
        }
        totals
    }

    // Stats.

    /// Whether anything was ever tracked.
    pub fn has_tracked(&self) -> bool {
        !self.recent_tasks("", 1).is_empty()
    }

    pub fn tracked_days(&self, from: Date, to: Date) -> Vec<TrackedDay> {
        log(self.core.tracked_per_day(from, to)).unwrap_or_default()
    }

    pub fn calendar_days(&self, from: Date, to: Date) -> Vec<CalendarDay> {
        log(self.core.calendar(from, to)).unwrap_or_default()
    }

    /// The tasks tracked between two instants, earliest first, without away
    /// time and cut to those instants.
    pub(super) fn sessions(
        &self,
        from: Timestamp,
        to: Timestamp,
    ) -> Vec<DayRow> {
        let mut rows: Vec<(Timestamp, DayRow)> =
            log(self.core.tasks_between(from, to))
                .unwrap_or_default()
                .into_iter()
                .filter(|task| task.kind() != TaskKind::Away)
                .map(|task| {
                    let end = task.end_time.unwrap_or(self.now).min(to);
                    let start = task.start_time.max(from);
                    (
                        start,
                        DayRow {
                            id: task.task_id,
                            title: task.task_title,
                            start: self.zone.to_datetime(start).time(),
                            end: self.zone.to_datetime(end).time(),
                            seconds: end.duration_since(start).as_secs().max(0),
                        },
                    )
                })
                .collect();
        rows.sort_by_key(|(start, _)| *start);
        rows.into_iter().map(|(_, row)| row).collect()
    }

    /// Sessions with the same name, ignoring case, in the order each name
    /// first appears.
    pub(super) fn grouped(rows: Vec<DayRow>) -> Vec<Group> {
        let mut groups: Vec<Group> = Vec::new();
        for row in rows {
            let key = row.title.to_lowercase();
            match groups.iter_mut().find(|g| g.title.to_lowercase() == key) {
                Some(group) => {
                    group.seconds += row.seconds;
                    group.rows.push(row);
                }
                None => groups.push(Group {
                    title: row.title.clone(),
                    seconds: row.seconds,
                    rows: vec![row],
                }),
            }
        }
        groups
    }

    /// The tasks tracked on a day, grouped by name.
    pub fn day_groups(&self, day: Date) -> Vec<Group> {
        let Some((from, to)) = self.day_bounds(day) else {
            return Vec::new();
        };
        Self::grouped(self.sessions(from, to))
    }

    /// The tasks of the week that starts on `monday`, grouped by name, the
    /// most worked on first.
    pub fn week_groups(&self, monday: Date) -> Vec<Group> {
        let sunday = monday.checked_add(Span::new().days(6)).unwrap_or(monday);
        let (Some((from, _)), Some((_, to))) =
            (self.day_bounds(monday), self.day_bounds(sunday))
        else {
            return Vec::new();
        };
        let mut groups = Self::grouped(self.sessions(from, to));
        groups.sort_by_key(|group| std::cmp::Reverse(group.seconds));
        groups
    }

    /// What was worked in the month that starts on `first`.
    pub fn trend(&self, first: Date) -> Trend {
        let mut trend = Trend {
            tracked: 0,
            before: 0,
            tasks: 0,
            active_days: 0,
            days: Vec::new(),
        };
        let last = first.last_of_month();
        for day in self.tracked_days(first, last) {
            let seconds = day.tracked.as_secs() as i64;
            trend.days.push(seconds);
            trend.tracked += seconds;
            trend.active_days += u32::from(seconds > 0);
        }
        trend.tasks = self
            .calendar_days(first, last)
            .iter()
            .map(|day| day.tasks_ended)
            .sum();
        if let Ok(before) = first.checked_sub(Span::new().months(1)) {
            trend.before = self
                .tracked_days(before, before.last_of_month())
                .iter()
                .map(|day| day.tracked.as_secs() as i64)
                .sum();
        }
        trend
    }

    /// Deletes tracked tasks.
    pub fn delete_tasks(&mut self, ids: &[Uuid], cx: &mut Context<Self>) {
        for id in ids {
            self.attempt(self.core.delete_task(*id), cx);
        }
        self.changed(cx);
    }

    /// Adds time that was not tracked. The failure, in words, is for the form
    /// to show.
    pub fn add_time(
        &mut self,
        title: &str,
        date: Option<Date>,
        start: Option<Time>,
        end: Option<Time>,
        cx: &mut Context<Self>,
    ) -> std::result::Result<(), String> {
        let (Some(date), Some(start), Some(end)) = (date, start, end) else {
            return Err("Time needs a day, a start and an end.".to_owned());
        };
        if title.is_empty() {
            return Err("A task needs a name.".to_owned());
        }
        let (from, to) = self.span(date, start, end)?;
        self.core
            .add_manual_task(title, None, from, to)
            .map_err(|error| error.to_string())?;
        self.changed(cx);
        Ok(())
    }
}
