//! Settings: defaults, saving, the application's own values and the reminder.

mod common;

use std::time::Duration;

use common::Fixture;
use ember_core::{ActiveHours, Core, Error, Settings, Time};
use rusqlite::Connection;

const NIGHT: ActiveHours = ActiveHours {
    start: Time::constant(22, 0, 0, 0),
    end: Time::constant(6, 0, 0, 0),
};

fn minutes(count: u64) -> Option<Duration> {
    Some(Duration::from_secs(count * 60))
}

#[test]
fn a_new_database_has_the_defaults() {
    let settings = Fixture::new().core.settings().unwrap();
    assert_eq!(settings, Settings::default());
    assert_eq!(settings.active_hours, None);
    assert_eq!(settings.reminder_after, minutes(4 * 60));
}

#[test]
fn settings_are_kept_and_can_return_to_their_defaults() {
    let fixture = Fixture::new();
    let changed = Settings {
        active_hours: Some(NIGHT),
        reminder_after: None,
        remind_before: None,
        notify_deferred: false,
    };
    fixture.core.update_settings(&changed).unwrap();
    assert_eq!(fixture.core.settings().unwrap(), changed);

    fixture.core.update_settings(&Settings::default()).unwrap();
    assert_eq!(fixture.core.settings().unwrap(), Settings::default());
}

#[test]
fn settings_survive_reopening() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("ember.db");
    let changed = Settings {
        active_hours: Some(NIGHT),
        reminder_after: minutes(90),
        remind_before: minutes(15),
        notify_deferred: false,
    };
    {
        let core = Core::open(&path, common::TestClock::new()).unwrap();
        core.update_settings(&changed).unwrap();
        core.set_app_setting("launcher_hotkey", Some("Cmd+Space"))
            .unwrap();
    }
    let core = Core::open(&path, common::TestClock::new()).unwrap();
    assert_eq!(core.settings().unwrap(), changed);
    assert_eq!(
        core.app_setting("launcher_hotkey").unwrap().as_deref(),
        Some("Cmd+Space")
    );
}

#[test]
fn invalid_settings_are_refused_and_nothing_is_saved() {
    let fixture = Fixture::new();
    let short_day = Settings {
        active_hours: Some(ActiveHours {
            start: Time::constant(8, 0, 0, 0),
            end: Time::constant(8, 20, 0, 0),
        }),
        reminder_after: minutes(10),
        ..Settings::default()
    };
    assert!(matches!(
        fixture.core.update_settings(&short_day),
        Err(Error::InvalidHours)
    ));
    let quick_reminder = Settings {
        active_hours: Some(NIGHT),
        reminder_after: Some(Duration::from_secs(30)),
        ..Settings::default()
    };
    assert!(matches!(
        fixture.core.update_settings(&quick_reminder),
        Err(Error::InvalidReminder)
    ));
    let quick_warning = Settings {
        remind_before: Some(Duration::from_secs(30)),
        ..Settings::default()
    };
    assert!(matches!(
        fixture.core.update_settings(&quick_warning),
        Err(Error::InvalidReminder)
    ));
    assert_eq!(fixture.core.settings().unwrap(), Settings::default());
}

#[test]
fn an_unreadable_stored_value_falls_back_to_the_default() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("ember.db");
    drop(Core::open(&path, common::TestClock::new()).unwrap());
    let connection = Connection::open(&path).unwrap();
    for (key, value) in [("active_hours", "soon"), ("reminder_after", "-5")] {
        connection
            .execute(
                "INSERT INTO settings (key, value) VALUES (?1, ?2)",
                [key, value],
            )
            .unwrap();
    }
    drop(connection);
    let core = Core::open(&path, common::TestClock::new()).unwrap();
    assert_eq!(core.settings().unwrap(), Settings::default());
}

#[test]
fn application_values_are_kept_apart_from_the_core_settings() {
    let fixture = Fixture::new();
    assert_eq!(fixture.core.app_setting("active_hours").unwrap(), None);
    fixture
        .core
        .set_app_setting("active_hours", Some("anything"))
        .unwrap();
    assert_eq!(fixture.core.settings().unwrap(), Settings::default());
    fixture.core.set_app_setting("active_hours", None).unwrap();
    assert_eq!(fixture.core.app_setting("active_hours").unwrap(), None);
}
