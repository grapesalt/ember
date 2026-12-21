use ember_core::{Date, Task, Time, Uuid};
use gpui::Context;

use crate::format;

use super::*;

impl Store {
    pub fn find_task(&self, id: Uuid) -> Option<Task> {
        log(self.core.task(id)).flatten()
    }

    /// A task's day, start and end on the local clock. A running task has no
    /// end.
    pub fn task_times(&self, task: &Task) -> (Date, Time, Option<Time>) {
        let start = self.zone.to_datetime(task.start_time);
        let end = task.end_time.map(|end| self.zone.to_datetime(end).time());
        (start.date(), start.time(), end)
    }

    /// The instants of a start and an end given as times of day, like an
    /// alarm: an end before the start is the next day.
    pub(super) fn span(
        &self,
        date: Date,
        start: Time,
        end: Time,
    ) -> std::result::Result<(Timestamp, Timestamp), String> {
        if end == start {
            return Err("The end must differ from the start.".to_owned());
        }
        let end_date = if end < start {
            date.tomorrow().map_err(|_| "That day does not exist.")?
        } else {
            date
        };
        let at = |date: Date, time: Time| {
            self.zone
                .to_timestamp(date.to_datetime(time))
                .map_err(|_| "That time does not exist.".to_owned())
        };
        Ok((at(date, start)?, at(end_date, end)?))
    }

    /// A task as a line to pick, such as `Dec 16 · 09:24–10:42`.
    pub fn task_line(&self, task: &Task) -> String {
        let (date, start, end) = self.task_times(task);
        let day = date.strftime("%b %-d");
        match end {
            Some(end) => {
                let next = if end < start { " +1" } else { "" };
                format!(
                    "{day} · {}–{}{next}",
                    format::time(start),
                    format::time(end)
                )
            }
            None => format!("{day} · {} –", format::time(start)),
        }
    }

    /// Saves an edited task. The failure, in words, is for the form to show.
    pub fn save_task(
        &mut self,
        id: Uuid,
        title: &str,
        date: Option<Date>,
        start: Option<Time>,
        end: Option<Time>,
        cx: &mut Context<Self>,
    ) -> std::result::Result<(), String> {
        let mut task = self.find_task(id).ok_or("This task is gone.")?;
        let (Some(date), Some(start)) = (date, start) else {
            return Err("A task needs a day and a start.".to_owned());
        };
        if task.end_time.is_some() {
            let end = end.ok_or("A finished task needs an end.")?;
            let (from, to) = self.span(date, start, end)?;
            task.start_time = from;
            task.end_time = Some(to);
        } else {
            task.start_time =
                self.zone
                    .to_timestamp(date.to_datetime(start))
                    .map_err(|_| "That time does not exist.".to_owned())?;
        }
        if task.todo_id.is_none() {
            if title.is_empty() {
                return Err("A task needs a name.".to_owned());
            }
            task.task_title = title.to_owned();
        }
        self.core
            .edit_task(&mut task)
            .map_err(|error| error.to_string())?;
        self.changed(cx);
        Ok(())
    }
}
