use super::{Parsed, parse};
use ember_core::{Date, Repeat, Time};
use jiff::civil::{DateTime, date, time};

/// Tuesday 22 December 2026, 10:00.
fn now() -> DateTime {
    date(2026, 12, 22).at(10, 0, 0, 0)
}

fn found(text: &str) -> Parsed {
    parse(text, now())
}

fn due(text: &str) -> (String, Option<Date>, Option<Time>) {
    let p = found(text);
    (p.title, p.date, p.time)
}

#[test]
fn plain_text_is_a_task() {
    for text in ["write report", "  call 5 people  ", "buy milk, eggs"] {
        let p = found(text);
        assert_eq!(p.title, text.trim());
        assert!(!p.is_todo());
        assert_eq!((p.date, p.time, p.repeat), (None, None, None));
    }
}

#[test]
fn only_a_date_phrase_is_not_a_title() {
    let p = found("tomorrow");
    assert_eq!(p.title, "tomorrow");
    assert!(!p.is_todo());
}

#[test]
fn days() {
    let day = |d| Some(date(2026, 12, 22).checked_add(d).unwrap());
    assert_eq!(due("call mum today").1, day(jiff::Span::new()));
    assert_eq!(due("call mum tomorrow").1, day(jiff::Span::new().days(1)));
    assert_eq!(due("call mum in 3 days").1, day(jiff::Span::new().days(3)));
    assert_eq!(
        due("call mum in 2 weeks").1,
        day(jiff::Span::new().weeks(2))
    );
    assert_eq!(due("call mum in 1 month").1, Some(date(2027, 1, 22)),);
    assert_eq!(due("call mum next week").1, Some(date(2026, 12, 29)));
    assert_eq!(due("call mum next week").0, "call mum");
    assert_eq!(due("call mum next month").1, Some(date(2027, 1, 22)));
    assert_eq!(due("call mum next year").1, Some(date(2027, 12, 22)));
    assert_eq!(due("call mum in a week").1, Some(date(2026, 12, 29)));
    assert_eq!(due("call mum friday").1, Some(date(2026, 12, 25)));
    assert_eq!(due("call mum next friday").1, Some(date(2026, 12, 25)));
    // Today is a Tuesday, so the next Tuesday is a week away.
    assert_eq!(due("call mum on tuesday").1, Some(date(2026, 12, 29)));
    assert_eq!(due("call mum by friday").0, "call mum");
}

#[test]
fn calendar_dates() {
    assert_eq!(due("pay rent on the 15th").1, Some(date(2027, 1, 15)));
    assert_eq!(due("pay rent 22nd").1, Some(date(2026, 12, 22)));
    assert_eq!(due("party jan 5").1, Some(date(2027, 1, 5)));
    assert_eq!(due("party january 5th").1, Some(date(2027, 1, 5)));
    assert_eq!(due("party 5 jan").1, Some(date(2027, 1, 5)));
    assert_eq!(due("party 5th of january").1, Some(date(2027, 1, 5)));
    assert_eq!(due("party dec 25").1, Some(date(2026, 12, 25)));
    assert_eq!(due("party 2026-12-30").1, Some(date(2026, 12, 30)));
    assert_eq!(due("party 2026-02-30").1, None);
    assert_eq!(due("party feb 29").1, Some(date(2028, 2, 29)));
    assert_eq!(due("party feb 29").0, "party");
}

#[test]
fn times() {
    let at = |h, m| Some(time(h, m, 0, 0));
    assert_eq!(due("call mum at 5pm").2, at(17, 0));
    assert_eq!(due("call mum 5:30pm").2, at(17, 30));
    assert_eq!(due("call mum at 5:30 pm").2, at(17, 30));
    assert_eq!(due("call mum 17:45").2, at(17, 45));
    assert_eq!(due("call mum at 9am").2, at(9, 0));
    assert_eq!(due("call mum at 12am").2, at(0, 0));
    assert_eq!(due("call mum at 12pm").2, at(12, 0));
    assert_eq!(due("call mum at noon").2, at(12, 0));
    assert_eq!(due("call mum at midnight").2, at(0, 0));
    assert_eq!(due("call mum at 25:00").2, None);
    assert_eq!(due("call mum at 13pm").2, None);
    assert_eq!(due("call mum 5").2, None);
    assert_eq!(due("call 5 people").2, None);
    assert_eq!(due("call mum at 15").2, at(15, 0));
}

#[test]
fn a_time_alone_is_the_next_time_it_comes() {
    assert_eq!(
        due("call mum at 5pm"),
        (
            "call mum".into(),
            Some(date(2026, 12, 22)),
            Some(time(17, 0, 0, 0))
        ),
    );
    assert_eq!(
        due("call mum at 9am"),
        (
            "call mum".into(),
            Some(date(2026, 12, 23)),
            Some(time(9, 0, 0, 0))
        ),
    );
    // The time is now.
    assert_eq!(due("call mum at 10:00").1, Some(date(2026, 12, 23)));
}

#[test]
fn a_bare_hour_is_whichever_comes_next() {
    let at = |text: &str, now: DateTime| {
        let p = parse(text, now);
        (p.date, p.time)
    };
    let morning = date(2026, 12, 22).at(10, 0, 0, 0);
    let night = date(2026, 12, 22).at(22, 0, 0, 0);
    // 17:00 is seven hours from 10:00, and 05:00 is nineteen.
    assert_eq!(
        at("call mum at 5", morning),
        (Some(date(2026, 12, 22)), Some(time(17, 0, 0, 0))),
    );
    // 05:00 is seven hours from 22:00, and 17:00 is nineteen.
    assert_eq!(
        at("call mum at 5", night),
        (Some(date(2026, 12, 23)), Some(time(5, 0, 0, 0))),
    );
    assert_eq!(at("call mum at 12", morning).1, Some(time(12, 0, 0, 0)));
    assert_eq!(at("call mum at 12", night).1, Some(time(0, 0, 0, 0)));
    assert_eq!(at("call mum at 0", morning).1, None);
}

#[test]
fn a_date_and_a_time() {
    assert_eq!(
        due("dentist friday at 3:30pm"),
        (
            "dentist".into(),
            Some(date(2026, 12, 25)),
            Some(time(15, 30, 0, 0))
        ),
    );
    assert_eq!(
        due("at 8am on jan 5 dentist"),
        (
            "dentist".into(),
            Some(date(2027, 1, 5)),
            Some(time(8, 0, 0, 0))
        ),
    );
}

#[test]
fn repeats() {
    let p = found("jog every day at 5pm");
    assert_eq!(p.title, "jog");
    assert_eq!(p.repeat, Some(Repeat::Days { every: 1 }));
    assert_eq!(p.date, Some(date(2026, 12, 22)));
    assert_eq!(p.time, Some(time(17, 0, 0, 0)));
    assert!(p.is_todo());

    let every = |text| found(text).repeat;
    assert_eq!(every("jog daily"), Some(Repeat::Days { every: 1 }));
    assert_eq!(every("jog every 3 days"), Some(Repeat::Days { every: 3 }));
    assert_eq!(
        every("jog every other day"),
        Some(Repeat::Days { every: 2 })
    );
    assert_eq!(every("jog weekly"), Some(Repeat::Days { every: 7 }));
    assert_eq!(every("jog every 2 weeks"), Some(Repeat::Days { every: 14 }));
    assert_eq!(
        every("rent every month"),
        Some(Repeat::Months { every: 1, day: 22 }),
    );
    assert_eq!(
        every("rent every 3 months"),
        Some(Repeat::Months { every: 3, day: 22 }),
    );
    assert_eq!(
        every("tax yearly"),
        Some(Repeat::Months { every: 12, day: 22 }),
    );
    assert_eq!(every("jog every 99999 days"), None);
}

#[test]
fn repeats_that_name_a_day() {
    let p = found("gym every monday");
    assert_eq!(p.title, "gym");
    assert_eq!(p.repeat, Some(Repeat::Days { every: 7 }));
    assert_eq!(p.date, Some(date(2026, 12, 28)));

    let p = found("rent every 15th");
    assert_eq!(p.repeat, Some(Repeat::Months { every: 1, day: 15 }));
    assert_eq!(p.date, Some(date(2027, 1, 15)));

    let p = found("rent every month on the 3rd");
    assert_eq!(p.repeat, Some(Repeat::Months { every: 1, day: 3 }));
    assert_eq!(p.date, Some(date(2027, 1, 3)));
}

#[test]
fn a_repeat_after_a_time_has_passed_starts_tomorrow() {
    let p = found("jog every day at 9am");
    assert_eq!(p.date, Some(date(2026, 12, 23)));
}

#[test]
fn the_first_of_each_kind_is_used() {
    let p = found("move meeting from friday to monday");
    assert_eq!(p.date, Some(date(2026, 12, 25)));
    assert_eq!(p.title, "move meeting from to monday");
}

#[test]
fn the_rest_of_the_title_is_kept_in_order() {
    assert_eq!(
        due("call mum tomorrow about taxes").0,
        "call mum about taxes"
    );
    assert_eq!(due("call mum, tomorrow").0, "call mum");
    assert_eq!(due("Tomorrow: call mum").0, "call mum");
}

#[test]
fn words_that_only_look_like_phrases_stay() {
    for text in ["march on washington", "read may be", "buy 2 sat nav"] {
        assert!(!found(text).is_todo(), "{text}");
    }
}

#[test]
fn case_does_not_matter() {
    assert_eq!(due("Call Mum TOMORROW AT 5PM").0, "Call Mum");
}
