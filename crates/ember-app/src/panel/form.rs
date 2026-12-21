//! The form that edits a to-do or a tracked task.

use ember_core::{Date, Time, Uuid};
use gpui::{AppContext as _, Context, Entity, Window};

use super::Panel;
use crate::components::Dial;
use crate::format;
use crate::input::TextInput;
use crate::store::{Store, TodoEdit};

/// A form that replaces the screen of the selected tab.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Editing {
    Task,
    Time,
}

/// Which of a task's two times the clock is setting.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Start,
    End,
}

/// The to-do or the tracked task being edited.
pub struct Form {
    pub id: Uuid,
    /// Whether it is a tracked task, not a to-do.
    pub task: bool,
    /// A task from a to-do, which keeps the to-do's name.
    pub linked: bool,
    /// Time being added, not a task being edited.
    pub new: bool,
    /// A task that has not ended, which has no end to set.
    pub running: bool,
    pub field: Field,
    /// A task's end, and what it was when the form opened.
    pub end: Option<Time>,
    pub original_end: Option<Time>,
    /// Which of Now, Next and Later.
    pub priority: usize,
    pub title: Entity<TextInput>,
    pub date: Option<Date>,
    pub when: Option<Time>,
    /// Which part of the clock is showing, when it is open.
    pub clock: Option<Dial>,
    /// The time when the form opened, for Cancel on the clock.
    pub original: Option<Time>,
    /// The first day of the month the calendar shows, when it is open.
    pub calendar: Option<Date>,
    /// Which of Never, Daily, Weekly and Monthly it repeats.
    pub repeat: usize,
    pub due: String,
    pub error: Option<String>,
}

impl Form {
    /// The time the clock is setting.
    pub fn slot(&self) -> Option<Time> {
        match self.field {
            Field::Start => self.when,
            Field::End => self.end,
        }
    }

    pub fn set_slot(&mut self, time: Option<Time>) {
        match self.field {
            Field::Start => self.when = time,
            Field::End => self.end = time,
        }
    }

    /// The time the clock was setting when the form opened.
    pub fn original_slot(&self) -> Option<Time> {
        match self.field {
            Field::Start => self.original,
            Field::End => self.original_end,
        }
    }
}

impl Panel {
    /// Opens the form for a to-do.
    pub fn edit_todo(
        &mut self,
        id: Uuid,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let theme = self.theme(window, cx);
        let store = self.store.read(cx);
        let Some(todo) = store.find_todo(id) else {
            return;
        };
        let due = store.due_text(id);
        let repeat = Store::repeat_index(todo.kind);
        let title = cx.new(|cx| TextInput::new(cx, theme, 13., "Task"));
        title.update(cx, |input, cx| input.set_text(&todo.todo_title, cx));
        self.form = Some(Form {
            id,
            task: false,
            linked: false,
            new: false,
            running: false,
            field: Field::Start,
            end: None,
            original_end: None,
            priority: Store::priority_index(todo.priority),
            title,
            date: todo.due_date,
            when: todo.due_time,
            clock: None,
            original: todo.due_time,
            calendar: None,
            repeat,
            due,
            error: None,
        });
        self.editing = Some(Editing::Task);
        cx.notify();
    }

    /// Opens the form for a tracked task.
    pub fn edit_task(
        &mut self,
        id: Uuid,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let theme = self.theme(window, cx);
        let store = self.store.read(cx);
        let Some(task) = store.find_task(id) else {
            return;
        };
        let (date, start, end) = store.task_times(&task);
        let due = format::date(date);
        let title = cx.new(|cx| TextInput::new(cx, theme, 13., "Task"));
        title.update(cx, |input, cx| input.set_text(&task.task_title, cx));
        self.form = Some(Form {
            id,
            task: true,
            linked: task.todo_id.is_some(),
            new: false,
            running: task.end_time.is_none(),
            field: Field::Start,
            end,
            original_end: end,
            priority: 2,
            title,
            date: Some(date),
            when: Some(start),
            clock: None,
            original: Some(start),
            calendar: None,
            repeat: 0,
            due,
            error: None,
        });
        self.editing = Some(Editing::Time);
        cx.notify();
    }

    /// Opens the form for time that was not tracked, on the chosen day.
    pub fn add_time(&mut self, window: &Window, cx: &mut Context<Self>) {
        let theme = self.theme(window, cx);
        let store = self.store.read(cx);
        let day = self.day;
        let (start, end) = if day == store.today() {
            let now = store.clock_now();
            let end = Time::new(now.hour(), now.minute(), 0, 0)
                .unwrap_or(Time::midnight());
            let start = if end.hour() == 0 {
                Time::midnight()
            } else {
                end.wrapping_sub(jiff::SignedDuration::from_hours(1))
            };
            (start, end)
        } else {
            (
                Time::new(9, 0, 0, 0).unwrap_or(Time::midnight()),
                Time::new(10, 0, 0, 0).unwrap_or(Time::midnight()),
            )
        };
        let title = cx.new(|cx| TextInput::new(cx, theme, 13., "Task"));
        self.form = Some(Form {
            id: Uuid::nil(),
            task: true,
            linked: false,
            new: true,
            running: false,
            field: Field::Start,
            end: Some(end),
            original_end: Some(end),
            priority: 2,
            title,
            date: Some(day),
            when: Some(start),
            clock: None,
            original: Some(start),
            calendar: None,
            repeat: 0,
            due: format::date(day),
            error: None,
        });
        self.editing = Some(Editing::Time);
        cx.notify();
    }

    pub fn close_form(&mut self, cx: &mut Context<Self>) {
        self.form = None;
        self.editing = None;
        cx.notify();
    }

    /// Saves the form, or shows what is wrong with it.
    pub fn save_form(&mut self, cx: &mut Context<Self>) {
        let Some(form) = self.form.as_ref() else {
            return;
        };
        let title = form.title.read(cx).text().trim().to_owned();
        let (date, when, end) = (form.date, form.when, form.end);
        let (id, repeat, priority) = (form.id, form.repeat, form.priority);
        let (task, new) = (form.task, form.new);
        let result = self.store.update(cx, |store, cx| {
            if new {
                store.add_time(&title, date, when, end, cx)
            } else if task {
                store.save_task(id, &title, date, when, end, cx)
            } else {
                store.save_edit(
                    id,
                    TodoEdit {
                        title: &title,
                        date,
                        when,
                        repeat,
                        priority,
                    },
                    cx,
                )
            }
        });
        match result {
            Ok(()) => self.close_form(cx),
            Err(error) => {
                if let Some(form) = self.form.as_mut() {
                    form.error = Some(error);
                }
                cx.notify();
            }
        }
    }
}
