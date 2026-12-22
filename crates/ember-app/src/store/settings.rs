use std::time::Duration;

use ember_core::{ActiveHours, Settings, Time};
use ember_platform::{
    Hotkey, HotkeyError, HotkeyId, LoginItem, login_item, open_login_settings,
    set_login_item,
};
use gpui::Context;

use crate::theme::ThemeMode;

use super::*;

/// A delay moved by some minutes, between `least` and `most`. Below `least` it
/// is off, which is `None`.
pub(super) fn stepped(
    delay: Option<Duration>,
    minutes: i64,
    least: i64,
    most: i64,
) -> Option<Duration> {
    let now = delay.map_or(0, |delay| (delay.as_secs() / 60) as i64);
    let next = if now == 0 {
        // Less of nothing is still nothing.
        if minutes < 0 {
            return None;
        }
        least.max(minutes)
    } else {
        now + minutes
    };
    (next >= least).then(|| Duration::from_secs(next.min(most) as u64 * 60))
}

impl Store {
    /// Whether the first-run screen has been seen.
    pub fn welcomed(&self) -> bool {
        self.core.app_setting("welcomed").ok().flatten().is_some()
    }

    /// Remembers that the first-run screen has been seen.
    pub fn finish_welcome(&mut self) {
        log(self.core.set_app_setting("welcomed", Some("true")));
    }

    /// Writes a setting down, and applies it.
    pub fn set_flag(&mut self, name: &str, on: bool, cx: &mut Context<Self>) {
        self.attempt(
            self.core
                .set_app_setting(name, Some(if on { "true" } else { "false" })),
            cx,
        );
        match name {
            "pause_when_asleep" => self.pause_when_asleep = on,
            "move_missed" => self.move_missed = on,
            "notifications" => self.notifications = on,
            "resume_last" => self.resume_last = on,
            _ => {}
        }
        cx.notify();
    }

    /// Turns starting at login on or off. The system may want the user to allow
    /// it first, and then it opens the list where they can.
    pub fn set_open_at_login(&mut self, on: bool, cx: &mut Context<Self>) {
        match set_login_item(on) {
            Ok(()) if on && login_item() == LoginItem::NeedsApproval => {
                self.say("Allow Ember in Login Items to finish", cx);
                open_login_settings();
            }
            Ok(()) => {}
            Err(error) => {
                eprintln!("Ember: {error}");
                self.say(&error.to_string(), cx);
            }
        }
        self.open_at_login = login_item();
        cx.notify();
    }

    pub(super) fn save_settings(
        &mut self,
        settings: Settings,
        cx: &mut Context<Self>,
    ) {
        match self.core.update_settings(&settings) {
            Ok(()) => {
                self.settings = settings;
                self.settings_error = None;
            }
            Err(error) => self.settings_error = Some(error.to_string()),
        }
        cx.notify();
    }

    /// Limits where deferred to-dos go to a part of the day, or lifts it.
    pub fn limit_hours(&mut self, on: bool, cx: &mut Context<Self>) {
        let at = |hour| Time::new(hour, 0, 0, 0).unwrap_or(Time::midnight());
        let hours = on.then_some(ActiveHours {
            start: at(9),
            end: at(17),
        });
        self.save_settings(
            Settings {
                active_hours: hours,
                ..self.settings
            },
            cx,
        );
    }

    /// Moves the start or the end of the active hours by some minutes.
    pub fn shift_hours(
        &mut self,
        start: bool,
        minutes: i64,
        cx: &mut Context<Self>,
    ) {
        let Some(mut hours) = self.settings.active_hours else {
            return;
        };
        let by = jiff::SignedDuration::from_mins(minutes);
        if start {
            hours.start = hours.start.wrapping_add(by);
        } else {
            hours.end = hours.end.wrapping_add(by);
        }
        self.save_settings(
            Settings {
                active_hours: Some(hours),
                ..self.settings
            },
            cx,
        );
    }

    /// Moves how long a task runs before the reminder by some minutes. Below
    /// 30 minutes it is off, and from off it starts at 30 minutes.
    pub fn step_reminder_after(
        &mut self,
        minutes: i64,
        cx: &mut Context<Self>,
    ) {
        let after = stepped(self.settings.reminder_after, minutes, 30, 12 * 60);
        self.save_settings(
            Settings {
                reminder_after: after,
                ..self.settings
            },
            cx,
        );
    }

    /// Moves how long before a to-do is due to remind, in the same way, from
    /// 5 minutes.
    pub fn step_remind_before(&mut self, minutes: i64, cx: &mut Context<Self>) {
        let before = stepped(self.settings.remind_before, minutes, 5, 2 * 60);
        self.save_settings(
            Settings {
                remind_before: before,
                ..self.settings
            },
            cx,
        );
    }

    pub fn set_notify_deferred(&mut self, on: bool, cx: &mut Context<Self>) {
        self.save_settings(
            Settings {
                notify_deferred: on,
                ..self.settings
            },
            cx,
        );
    }

    /// Sets the size of the interface, to the nearest 5%. Opened windows are
    /// resized by the caller afterwards.
    pub fn set_scale(&mut self, scale: f32, cx: &mut Context<Self>) {
        crate::scale::set((scale * 20.).round() / 20.);
        let now = crate::scale::get();
        let text = ((now - 1.).abs() > f32::EPSILON).then(|| now.to_string());
        self.attempt(self.core.set_app_setting("scale", text.as_deref()), cx);
        cx.notify();
    }

    pub fn set_theme(&mut self, mode: ThemeMode, cx: &mut Context<Self>) {
        self.attempt(self.core.set_app_setting("theme", Some(mode.name())), cx);
        self.theme = mode;
        cx.notify();
    }

    /// Changes the launcher's hotkey. The failure, in words, is for Settings
    /// to show.
    pub fn set_hotkey(
        &mut self,
        text: &str,
        cx: &mut Context<Self>,
    ) -> std::result::Result<(), String> {
        let hotkey: Hotkey = text
            .parse()
            .map_err(|error: HotkeyError| error.to_string())?;
        self.tray
            .bind_hotkey(HotkeyId::Launcher, &hotkey)
            .map_err(|error| error.to_string())?;
        let text = hotkey.to_string();
        self.attempt(
            self.core.set_app_setting(
                HotkeyId::Launcher.setting_name(),
                Some(&text),
            ),
            cx,
        );
        self.launcher_key = text;
        cx.notify();
        Ok(())
    }
}
