use ember_core::{Date, Priority, Repeat, TaskKind, Todo, TodoKind, Uuid};
use jiff::Span;

use crate::format;

use super::*;

/// Where a priority sorts: the most urgent first.
pub(super) fn priority_rank(priority: Priority) -> u8 {
    match priority {
        Priority::Now => 0,
        Priority::Next => 1,
        Priority::Later => 2,
    }
}

/// A row of a list of to-dos.
pub struct ListRow {
    pub id: Uuid,
    pub title: String,
    /// A line under the title, such as "repeats".
    pub note: Option<String>,
    /// What the right side says: a time, or when it is due.
    pub right: String,
    pub priority: Priority,
    pub done: bool,
    /// Whether it is time for it, or past, and it is not done or running.
    pub due: bool,
}

pub(super) fn repeat_word(kind: TodoKind) -> Option<&'static str> {
    match kind {
        TodoKind::Manual => None,
        TodoKind::Repeating(Repeat::Days { every: 1 }) => Some("daily"),
        TodoKind::Repeating(Repeat::Days { every: 7 }) => Some("weekly"),
        TodoKind::Repeating(Repeat::Months { every: 1, .. }) => Some("monthly"),
        TodoKind::Repeating(_) => Some("repeats"),
    }
}

pub(super) fn repeats(kind: TodoKind) -> Option<String> {
    match kind {
        TodoKind::Manual => None,
        TodoKind::Repeating(Repeat::Days { every }) => Some(match every {
            1 => "Repeats daily".to_owned(),
            7 => "Repeats weekly".to_owned(),
            every => format!("Repeats every {every} days"),
        }),
        TodoKind::Repeating(Repeat::Months { every, .. }) => {
            Some(match every {
                1 => "Repeats monthly".to_owned(),
                every => format!("Repeats every {every} months"),
            })
        }
    }
}

impl Store {
    /// Today's to-dos: those finished today first, then the unfinished ones
    /// due today or earlier.
    pub fn today_rows(&self) -> Vec<ListRow> {
        let today = self.today();
        let running = self.running.as_ref().and_then(|task| task.todo_id);
        let clock = self.clock_now();
        let mut todos: Vec<&Todo> = self
            .todos
            .iter()
            .filter(|todo| !self.hidden(todo))
            .filter(|todo| match todo.completed_at {
                Some(at) => self.date_of(at) == today,
                None => todo.due_date.is_some_and(|date| date <= today),
            })
            .collect();
        todos.sort_by_key(|todo| {
            (
                todo.completed_at.is_none(),
                todo.completed_at,
                priority_rank(todo.priority),
                todo.due_time.is_none(),
                todo.due_time,
            )
        });
        todos
            .into_iter()
            .map(|todo| {
                let right = if todo.completed_at.is_some() {
                    self.tracked_today(todo.todo_id)
                } else if running == Some(todo.todo_id) {
                    "Now".to_owned()
                } else {
                    let time = todo.due_time.map(format::time);
                    let repeat = repeat_word(todo.kind);
                    match (time, repeat) {
                        (Some(time), Some(word)) => format!("{time} · {word}"),
                        (Some(time), None) => time,
                        (None, Some(word)) => word.to_owned(),
                        (None, None) => String::new(),
                    }
                };
                ListRow {
                    note: None,
                    id: todo.todo_id,
                    title: todo.todo_title.clone(),
                    done: todo.completed_at.is_some(),
                    priority: todo.priority,
                    due: todo.completed_at.is_none()
                        && running != Some(todo.todo_id)
                        && match (todo.due_date, todo.due_time) {
                            (Some(date), _) if date < today => true,
                            (Some(_), Some(time)) => time <= clock,
                            _ => false,
                        },
                    right,
                }
            })
            .collect()
    }

    /// How long a to-do was worked on today, as text.
    pub(super) fn tracked_today(&self, id: Uuid) -> String {
        let seconds: i64 = self
            .today_tasks
            .iter()
            .filter(|task| task.todo_id == Some(id))
            .filter(|task| task.kind() != TaskKind::Away)
            .map(|task| {
                task.end_time
                    .unwrap_or(self.now)
                    .duration_since(task.start_time)
                    .as_secs()
            })
            .sum();
        if seconds >= 60 {
            format::duration(seconds)
        } else {
            "Done".to_owned()
        }
    }

    /// The unfinished to-dos after today, in groups that are not empty. To-dos
    /// without a day are the last group.
    pub fn upcoming(&self) -> Vec<(&'static str, Vec<ListRow>)> {
        let today = self.today();
        let tomorrow = today.tomorrow().unwrap_or(today);
        let ahead = 6 - i64::from(today.weekday().to_monday_zero_offset());
        let end_of_week =
            today.checked_add(Span::new().days(ahead)).unwrap_or(today);
        let end_of_next = end_of_week
            .checked_add(Span::new().days(7))
            .unwrap_or(end_of_week);
        let mut todos: Vec<&Todo> = self
            .todos
            .iter()
            .filter(|todo| todo.completed_at.is_none() && !self.hidden(todo))
            .filter(|todo| todo.due_date.is_none_or(|date| date > today))
            .collect();
        todos.sort_by_key(|todo| (todo.due_date, todo.due_time));
        let row = |todo: &Todo, when: String| ListRow {
            id: todo.todo_id,
            title: todo.todo_title.clone(),
            note: repeats(todo.kind),
            right: when,
            priority: todo.priority,
            done: false,
            due: false,
        };
        let mut groups = vec![
            ("Tomorrow", Vec::new()),
            ("This week", Vec::new()),
            ("Next week", Vec::new()),
            ("Later", Vec::new()),
        ];
        for todo in todos {
            let time = todo.due_time.map(format::time);
            // The weekday, and the time if there is one.
            let weekday = |date: Date| {
                let day = date.strftime("%a").to_string();
                match &time {
                    Some(time) => format!("{day} {time}"),
                    None => day,
                }
            };
            match todo.due_date {
                Some(date) if date == tomorrow => {
                    groups[0].1.push(row(todo, time.unwrap_or_default()));
                }
                Some(date) if date <= end_of_week => {
                    groups[1].1.push(row(todo, weekday(date)));
                }
                Some(date) if date <= end_of_next => {
                    groups[2].1.push(row(todo, weekday(date)));
                }
                Some(date) => {
                    groups[3]
                        .1
                        .push(row(todo, date.strftime("%b %-d").to_string()));
                }
                None => groups[3].1.push(row(todo, String::new())),
            }
        }
        groups.retain(|(_, rows)| !rows.is_empty());
        groups
    }

    /// The day an upcoming to-do is due, for the edit form's heading.
    pub fn due_text(&self, id: Uuid) -> String {
        let today = self.today();
        match self.todo(id).and_then(|todo| todo.due_date) {
            None => "No date".to_owned(),
            Some(date) if date == today => "Today".to_owned(),
            Some(date) if Some(date) == today.tomorrow().ok() => {
                "Tomorrow".to_owned()
            }
            Some(date) => date.strftime("%a, %b %-d").to_string(),
        }
    }

    /// Which of Never, Daily, Weekly and Monthly a to-do repeats.
    pub fn repeat_index(kind: TodoKind) -> usize {
        match kind {
            TodoKind::Manual => 0,
            TodoKind::Repeating(Repeat::Days { every: 7 }) => 2,
            TodoKind::Repeating(Repeat::Days { .. }) => 1,
            TodoKind::Repeating(Repeat::Months { .. }) => 3,
        }
    }
}
