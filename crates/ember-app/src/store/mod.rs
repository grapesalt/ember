//! What the interface shows, and everything that changes it.
//!
//! The store owns the core. Every action goes through it: it calls the core,
//! reloads what the screens show, and tells them to draw again.

mod alerts;
mod data;
mod history;
mod lists;
mod platform;
mod settings;
mod tasks;
mod todos;
mod tracking;

pub use alerts::respond;
pub use lists::ListRow;
pub use platform::SystemClock;
pub use todos::{Notice, PendingDelete, TodoEdit};
pub use tracking::Away;

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::mpsc::Receiver;

use ember_core::{
    Core, Date, Notification, Result, Settings, Task, TaskKind, Time, TimeZone,
    Timestamp, Todo,
};
use ember_platform::{HotkeyId, Icon, LoginItem, Platform, login_item};
use gpui::Context;

use crate::format;
use crate::theme::ThemeMode;

pub struct Store {
    core: Rc<Core>,
    tray: Rc<dyn Platform>,
    zone: TimeZone,
    pub now: Timestamp,
    pub running: Option<Task>,
    /// The task that ran last, for resuming.
    pub last: Option<Task>,
    todos: Vec<Todo>,
    today_tasks: Vec<Task>,
    pub away: Option<Away>,
    /// A task that was cut short because Ember did not close cleanly, waiting
    /// for the user to say what to do about it.
    pub recovered: Option<Task>,
    pub pending_delete: Option<PendingDelete>,
    /// A message shown for a few seconds.
    pub notice: Option<Notice>,
    pub pause_when_asleep: bool,
    pub move_missed: bool,
    pub notifications: bool,
    /// Whether the system starts Ember at login. The system keeps the answer,
    /// so it is read again whenever the store reloads.
    pub open_at_login: LoginItem,
    /// Whether the play button resumes the last task, or starts a new one.
    pub resume_last: bool,
    /// The core's own settings.
    pub settings: Settings,
    /// Why the last change to them was refused.
    pub settings_error: Option<String>,
    pub theme: ThemeMode,
    /// The launcher's hotkey, as text.
    pub launcher_key: String,
    /// What happened to the last export, for Settings to say.
    pub note: Option<String>,
    /// What the core says is due, to show as system notifications.
    alerts: Receiver<Notification>,
    /// The notifications on screen, by tag, and what they are about.
    shown: HashMap<String, alerts::Watch>,
    last_beat: Timestamp,
    last_defer: Timestamp,
    /// What the tray shows while a task runs: its title.
    tray_shown: Option<String>,
}

/// Writes a failure down. The screens have nowhere to show most of them.
fn log<T>(result: Result<T>) -> Option<T> {
    result.map_err(|error| eprintln!("Ember: {error}")).ok()
}

impl Store {
    /// Like [`log`], and also tells the user what went wrong, for something
    /// they asked for.
    fn attempt<T>(
        &mut self,
        result: Result<T>,
        cx: &mut Context<Self>,
    ) -> Option<T> {
        match result {
            Ok(value) => Some(value),
            Err(error) => {
                eprintln!("Ember: {error}");
                self.say(&error.to_string(), cx);
                None
            }
        }
    }

    pub fn new(core: Rc<Core>, tray: Rc<dyn Platform>) -> Self {
        let now = Timestamp::now();
        let flag = |name: &str, default: bool| {
            core.app_setting(name)
                .ok()
                .flatten()
                .map_or(default, |value| value == "true")
        };
        let mut store = Self {
            zone: TimeZone::system(),
            now,
            running: None,
            last: None,
            todos: Vec::new(),
            today_tasks: Vec::new(),
            away: None,
            recovered: None,
            pending_delete: None,
            notice: None,
            pause_when_asleep: flag("pause_when_asleep", true),
            move_missed: flag("move_missed", true),
            notifications: flag("notifications", true),
            open_at_login: login_item(),
            resume_last: flag("resume_last", false),
            settings: core.settings().unwrap_or_default(),
            settings_error: None,
            theme: core
                .app_setting("theme")
                .ok()
                .flatten()
                .map_or(ThemeMode::System, |name| ThemeMode::from_name(&name)),
            launcher_key: core
                .app_setting(HotkeyId::Launcher.setting_name())
                .ok()
                .flatten()
                .or(HotkeyId::Launcher.default_hotkey().map(str::to_owned))
                .unwrap_or_default(),
            note: None,
            alerts: core.notifications(),
            shown: HashMap::new(),
            last_beat: now,
            last_defer: now,
            tray_shown: None,
            core,
            tray,
        };
        store.recovered = store.core.recovered();
        if store.move_missed {
            log(store.core.defer());
        }
        store.refresh();
        store.sync_tray();
        store
    }

    /// Reads what the screens show from the core.
    fn refresh(&mut self) {
        self.now = Timestamp::now();
        self.open_at_login = login_item();
        self.running = log(self.core.running_task()).flatten();
        self.last = log(self.core.tasks()).and_then(|tasks| {
            tasks.into_iter().find(|task| {
                task.kind() != TaskKind::Away && task.end_time.is_some()
            })
        });
        self.todos = log(self.core.todos()).unwrap_or_default();
        let today = self.today();
        if let Some((from, to)) = self.day_bounds(today) {
            self.today_tasks =
                log(self.core.tasks_between(from, to)).unwrap_or_default();
        }
    }

    pub fn today(&self) -> Date {
        self.date_of(self.now)
    }

    /// The time of day it is now.
    pub fn clock_now(&self) -> Time {
        self.zone.to_datetime(self.now).time()
    }

    fn date_of(&self, instant: Timestamp) -> Date {
        self.zone.to_datetime(instant).date()
    }

    /// The instants a local day starts and ends.
    fn day_bounds(&self, day: Date) -> Option<(Timestamp, Timestamp)> {
        let at = |day: Date| {
            self.zone
                .to_timestamp(day.to_datetime(Time::midnight()))
                .ok()
        };
        Some((at(day)?, at(day.tomorrow().ok()?)?))
    }

    /// Updates what the tray shows: the orange dot and the time while a task
    /// runs, and the application's own icon otherwise.
    fn sync_tray(&mut self) {
        let shown = self.running.as_ref().map(|task| {
            format::duration(self.now.duration_since(task.start_time).as_secs())
        });
        if shown == self.tray_shown {
            return;
        }
        match (&self.tray_shown, &shown) {
            (None, Some(_)) => self.tray.set_tray_icon(&Icon::recording()),
            (Some(_), None) => self.tray.set_tray_icon(&Icon::app()),
            _ => {}
        }
        self.tray.set_tray_title(shown.as_deref());
        self.tray_shown = shown;
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        self.refresh();
        self.dismiss_stale(cx);
        self.sync_tray();
        cx.notify();
    }
}
