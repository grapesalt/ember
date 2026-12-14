//! Settings: values the user can change, kept in the database.
//!
//! The core has settings of its own, which are checked and have defaults, and
//! it keeps text for the application under names the application chooses.
//! Only values that differ from their default are stored, so a new setting
//! needs no change to existing databases.

use std::time::Duration;

use super::todo::ActiveHours;
use crate::{Core, Error, Result};

const ACTIVE_HOURS: &str = "active_hours";
const REMINDER_AFTER: &str = "reminder_after";
const REMIND_BEFORE: &str = "remind_before";
const NOTIFY_DEFERRED: &str = "notify_deferred";
/// Added to the name of every setting kept for the application, so that it
/// cannot replace one of the core's.
const APP_PREFIX: &str = "app.";

const DEFAULT_REMINDER: Duration = Duration::from_secs(4 * 60 * 60);
const DEFAULT_REMIND_BEFORE: Duration = Duration::from_secs(5 * 60);
const MIN_REMINDER: Duration = Duration::from_secs(60);

/// The settings that change what the core does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    /// The part of each day in which a deferred to-do may be placed, or `None`
    /// for no limit. This is the default.
    pub active_hours: Option<ActiveHours>,
    /// How long a task may run before the single reminder, at least a minute,
    /// or `None` for no reminder. The default is 4 hours.
    pub reminder_after: Option<Duration>,
    /// How long before a to-do's due time to remind the user of it, at least a
    /// minute, or `None` for no reminder. The default is 5 minutes.
    pub remind_before: Option<Duration>,
    /// Whether to notify when to-dos have been moved to a later time. On by
    /// default.
    pub notify_deferred: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            active_hours: None,
            reminder_after: Some(DEFAULT_REMINDER),
            remind_before: Some(DEFAULT_REMIND_BEFORE),
            notify_deferred: true,
        }
    }
}

impl Core {
    /// The current settings. A setting that was never changed, or whose stored
    /// value cannot be read, has its default.
    pub fn settings(&self) -> Result<Settings> {
        let defaults = Settings::default();
        Ok(Settings {
            active_hours: self
                .db
                .setting(ACTIVE_HOURS)?
                .as_deref()
                .and_then(parse_hours),
            reminder_after: self
                .db
                .setting(REMINDER_AFTER)?
                .as_deref()
                .and_then(parse_delay)
                .unwrap_or(defaults.reminder_after),
            remind_before: self
                .db
                .setting(REMIND_BEFORE)?
                .as_deref()
                .and_then(parse_delay)
                .unwrap_or(defaults.remind_before),
            notify_deferred: self.db.setting(NOTIFY_DEFERRED)?.as_deref()
                != Some("off"),
        })
    }

    /// Saves the settings.
    ///
    /// Fails with [`Error::InvalidHours`] if the active hours are shorter than
    /// 30 minutes, and with [`Error::InvalidReminder`] if the reminder delay is
    /// shorter than a minute. Nothing is saved then.
    pub fn update_settings(&self, settings: &Settings) -> Result<()> {
        if let Some(hours) = settings.active_hours {
            hours.check()?;
        }
        for delay in [settings.reminder_after, settings.remind_before] {
            if delay.is_some_and(|delay| delay < MIN_REMINDER) {
                return Err(Error::InvalidReminder);
            }
        }
        self.db.transaction(|| {
            let hours = settings
                .active_hours
                .map(|hours| format!("{}-{}", hours.start, hours.end));
            self.db.set_setting(ACTIVE_HOURS, hours.as_deref())?;
            self.db.set_setting(
                REMINDER_AFTER,
                delay_text(settings.reminder_after, DEFAULT_REMINDER)
                    .as_deref(),
            )?;
            self.db.set_setting(
                REMIND_BEFORE,
                delay_text(settings.remind_before, DEFAULT_REMIND_BEFORE)
                    .as_deref(),
            )?;
            self.db.set_setting(
                NOTIFY_DEFERRED,
                (!settings.notify_deferred).then_some("off"),
            )
        })
    }

    /// A value the application keeps under `name`, if there is one. The core
    /// does not read it.
    pub fn app_setting(&self, name: &str) -> Result<Option<String>> {
        self.db.setting(&format!("{APP_PREFIX}{name}"))
    }

    /// Keeps `value` for the application under `name`, or removes it with
    /// `None`.
    pub fn set_app_setting(
        &self,
        name: &str,
        value: Option<&str>,
    ) -> Result<()> {
        self.db.set_setting(&format!("{APP_PREFIX}{name}"), value)
    }
}

/// Reads `09:00:00-17:00:00`, if it is a valid period.
fn parse_hours(text: &str) -> Option<ActiveHours> {
    let (start, end) = text.split_once('-')?;
    let hours = ActiveHours {
        start: start.parse().ok()?,
        end: end.parse().ok()?,
    };
    hours.check().ok()?;
    Some(hours)
}

/// The stored text for a delay, or `None` when it is the default and nothing
/// needs storing.
fn delay_text(delay: Option<Duration>, default: Duration) -> Option<String> {
    match delay {
        Some(delay) if delay == default => None,
        Some(delay) => Some(delay.as_secs().to_string()),
        None => Some("off".to_owned()),
    }
}

/// Reads a number of seconds, or `off`. The outer `None` means the text is not
/// a valid setting.
fn parse_delay(text: &str) -> Option<Option<Duration>> {
    if text == "off" {
        return Some(None);
    }
    let delay = Duration::from_secs(text.parse().ok()?);
    (delay >= MIN_REMINDER).then_some(Some(delay))
}
