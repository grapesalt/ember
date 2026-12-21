//! Times and durations as the screens write them.

use ember_core::{Date, Time, TimeZone, Timestamp};

/// A running time, as in `00:42:31`.
pub fn clock(seconds: i64) -> String {
    let seconds = seconds.max(0);
    format!(
        "{:02}:{:02}:{:02}",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60
    )
}

/// A length of time, as in `1h 18m` or `45m`.
pub fn duration(seconds: i64) -> String {
    let minutes = seconds.max(0) / 60;
    match (minutes / 60, minutes % 60) {
        (0, minutes) => format!("{minutes}m"),
        (hours, 0) => format!("{hours}h"),
        (hours, minutes) => format!("{hours}h {minutes}m"),
    }
}

/// A time of day on the 24-hour clock, as in `16:00`.
pub fn time(time: Time) -> String {
    format!("{:02}:{:02}", time.hour(), time.minute())
}

/// The time of day of an instant, in the user's zone.
pub fn time_of(instant: Timestamp, zone: &TimeZone) -> String {
    time(zone.to_datetime(instant).time())
}

/// A date as the edit form writes it: `Sat, Dec 19`.
pub fn date(date: Date) -> String {
    date.strftime("%a, %b %-d").to_string()
}

/// A hotkey as the keyboard shows it: `Alt+Cmd+Enter` is `⌥⌘ Enter`.
pub fn shortcut(text: &str) -> String {
    let parts: Vec<String> =
        text.split('+').map(|part| part.to_lowercase()).collect();
    let has =
        |names: &[&str]| parts.iter().any(|part| names.contains(&&**part));
    let mut marks = String::new();
    for (names, mark) in [
        (&["ctrl", "control"][..], '⌃'),
        (&["alt", "option"][..], '⌥'),
        (&["shift"][..], '⇧'),
        (&["cmd", "super", "meta", "command"][..], '⌘'),
    ] {
        if has(names) {
            marks.push(mark);
        }
    }
    let key = text.rsplit('+').next().unwrap_or_default();
    format!("{marks} {key}")
}
