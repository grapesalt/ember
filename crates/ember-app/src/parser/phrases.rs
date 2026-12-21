//! Recognizes repeats, times and dates in a list of tokens.
//!
//! Every function looks at one position and, if a phrase starts there, returns
//! the index of the first token after it along with what it means.

use ember_core::{Date, Time};
use jiff::ToSpan;
use jiff::civil::{DateTime, Weekday};

use super::lexer::{Tok, Token};

/// The tokens of a text, with ways to look at them without panicking.
pub(crate) struct Tokens<'a>(pub(crate) &'a [Token<'a>]);

impl Tokens<'_> {
    fn word(&self, i: usize) -> Option<String> {
        match self.0.get(i)?.tok {
            Tok::Word(w) => Some(w.to_ascii_lowercase()),
            _ => None,
        }
    }

    fn is(&self, i: usize, word: &str) -> bool {
        self.word(i).is_some_and(|w| w == word)
    }

    fn num(&self, i: usize) -> Option<u32> {
        match self.0.get(i)?.tok {
            Tok::Num(n) => Some(n),
            _ => None,
        }
    }

    fn is_tok(&self, i: usize, tok: Tok<'_>) -> bool {
        self.0.get(i).is_some_and(|t| t.tok == tok)
    }

    /// Whether token `i` is a number written with all of `digits` digits.
    fn digits(&self, i: usize, digits: usize) -> bool {
        self.0.get(i).is_some_and(|t| t.span.len() == digits)
    }
}

/// How often something repeats, before its first date is known.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Rule {
    Days(u16),
    /// Every so many months, on a day that is the first date's if it is `None`.
    Months(u8, Option<u8>),
}

/// A repeat, and the date it starts on if the words say so, as in "every
/// monday".
#[derive(Clone, Copy, Debug)]
pub(crate) struct Repeating {
    pub(crate) rule: Rule,
    pub(crate) start: Option<Date>,
}

fn weekday(name: &str) -> Option<Weekday> {
    Some(match name {
        "monday" => Weekday::Monday,
        "tuesday" => Weekday::Tuesday,
        "wednesday" => Weekday::Wednesday,
        "thursday" => Weekday::Thursday,
        "friday" => Weekday::Friday,
        "saturday" => Weekday::Saturday,
        "sunday" => Weekday::Sunday,
        _ => return None,
    })
}

fn month(name: &str) -> Option<i8> {
    Some(match name {
        "january" | "jan" => 1,
        "february" | "feb" => 2,
        "march" | "mar" => 3,
        "april" | "apr" => 4,
        "may" => 5,
        "june" | "jun" => 6,
        "july" | "jul" => 7,
        "august" | "aug" => 8,
        "september" | "sept" | "sep" => 9,
        "october" | "oct" => 10,
        "november" | "nov" => 11,
        "december" | "dec" => 12,
        _ => return None,
    })
}

/// A day of the month written like "15th", and the index after it.
fn ordinal(t: &Tokens, i: usize) -> Option<(i8, usize)> {
    let day = i8::try_from(t.num(i)?)
        .ok()
        .filter(|d| (1..=31).contains(d))?;
    t.word(i + 1)
        .filter(|w| matches!(w.as_str(), "st" | "nd" | "rd" | "th"))?;
    Some((day, i + 2))
}

/// The first date from `from` on that falls on `day` of a month.
fn next_day_of_month(from: Date, day: i8) -> Option<Date> {
    (0..=12).find_map(|k| {
        let first = from.first_of_month().checked_add(k.months()).ok()?;
        let date = first.with().day(day).build().ok()?;
        (date >= from).then_some(date)
    })
}

/// The first date from `from` on that falls on `day` of `month`.
fn next_month_day(from: Date, month: i8, day: i8) -> Option<Date> {
    (0..=8).find_map(|k| {
        let date = Date::new(from.year() + k, month, day).ok()?;
        (date >= from).then_some(date)
    })
}

/// The day after `from` that is a `day` of the week.
fn next_weekday(from: Date, day: Weekday) -> Option<Date> {
    from.nth_weekday(1, day).ok()
}

/// "daily", "every 3 days", "every other week", "every monday", "every 15th".
pub(crate) fn repeat(
    t: &Tokens,
    i: usize,
    today: Date,
) -> Option<(usize, Repeating)> {
    let plain = |rule| Repeating { rule, start: None };
    match t.word(i)?.as_str() {
        "daily" => Some((i + 1, plain(Rule::Days(1)))),
        "weekly" => Some((i + 1, plain(Rule::Days(7)))),
        "monthly" => Some((i + 1, plain(Rule::Months(1, None)))),
        "yearly" | "annually" => Some((i + 1, plain(Rule::Months(12, None)))),
        "every" => every(t, i + 1, today),
        _ => None,
    }
}

fn every(t: &Tokens, j: usize, today: Date) -> Option<(usize, Repeating)> {
    if let Some((day, end)) = ordinal(t, j) {
        let rule = Rule::Months(1, u8::try_from(day).ok());
        let start = next_day_of_month(today, day);
        return Some((end, Repeating { rule, start }));
    }
    if let Some(day) = t.word(j).as_deref().and_then(weekday) {
        let start = next_weekday(today, day);
        let rule = Rule::Days(7);
        return Some((j + 1, Repeating { rule, start }));
    }
    let (count, k) = if t.is(j, "other") {
        (2, j + 1)
    } else if let Some(n) = t.num(j) {
        (n, j + 1)
    } else {
        (1, j)
    };
    let rule = match t.word(k)?.as_str() {
        "day" | "days" => Rule::Days(u16::try_from(count).ok()?),
        "week" | "weeks" => {
            Rule::Days(u16::try_from(count.checked_mul(7)?).ok()?)
        }
        "month" | "months" => Rule::Months(u8::try_from(count).ok()?, None),
        "year" | "years" => {
            Rule::Months(u8::try_from(count.checked_mul(12)?).ok()?, None)
        }
        _ => return None,
    };
    Some((k + 1, Repeating { rule, start: None }))
}

/// "5pm", "5:30 pm", "17:00", "at noon", "midnight", and "at 5", which is
/// whichever of 5am and 5pm comes next after `now`. A bare number without "at"
/// is not a time, because "call 5 people" is not.
pub(crate) fn time(t: &Tokens, i: usize, now: Time) -> Option<(usize, Time)> {
    let start = if t.is(i, "at") { i + 1 } else { i };
    match t.word(start).as_deref() {
        Some("noon") => return Some((start + 1, Time::constant(12, 0, 0, 0))),
        Some("midnight") => {
            return Some((start + 1, Time::constant(0, 0, 0, 0)));
        }
        _ => {}
    }
    let hour = t.num(start)?;
    let mut end = start + 1;
    let mut minute = 0;
    let colon = t.is_tok(end, Tok::Colon);
    if colon {
        minute = t.num(end + 1).filter(|_| t.digits(end + 1, 2))?;
        end += 2;
    }
    let meridiem = t.word(end).filter(|w| w == "am" || w == "pm");
    if meridiem.is_some() {
        end += 1;
    }
    let hour = match meridiem.as_deref() {
        Some(m) if (1..=12).contains(&hour) => {
            hour % 12 + u32::from(m == "pm") * 12
        }
        Some(_) => return None,
        None if colon && hour <= 23 => hour,
        None if start > i && (1..=12).contains(&hour) => {
            let morning =
                Time::new(i8::try_from(hour % 12).ok()?, 0, 0, 0).ok()?;
            let evening =
                Time::new(i8::try_from(hour % 12 + 12).ok()?, 0, 0, 0).ok()?;
            let day = |time: Time| {
                i32::from(time.hour()) * 3600
                    + i32::from(time.minute()) * 60
                    + i32::from(time.second())
            };
            let wait = |time: Time| match (day(time) - day(now))
                .rem_euclid(24 * 3600)
            {
                0 => 24 * 3600,
                seconds => seconds,
            };
            let time = if wait(morning) < wait(evening) {
                morning
            } else {
                evening
            };
            return Some((end, time));
        }
        None if start > i && (13..=23).contains(&hour) => hour,
        None => return None,
    };
    let time =
        Time::new(i8::try_from(hour).ok()?, i8::try_from(minute).ok()?, 0, 0)
            .ok()?;
    Some((end, time))
}

/// "tomorrow", "friday", "in 3 days", "on the 15th", "jan 5", "5 march",
/// "2026-01-05".
pub(crate) fn date(
    t: &Tokens,
    i: usize,
    now: DateTime,
) -> Option<(usize, Date)> {
    let today = now.date();
    let start = if t.is(i, "on") || t.is(i, "by") {
        i + 1
    } else {
        i
    };
    if let Some(found) = iso(t, start) {
        return Some(found);
    }
    if let Some(found) = named_day(t, start, today) {
        return Some(found);
    }
    if t.is(i, "in") {
        return relative(t, i + 1, today);
    }
    month_name(t, start, today).or_else(|| day_of_month(t, start, today))
}

fn iso(t: &Tokens, i: usize) -> Option<(usize, Date)> {
    if !(t.digits(i, 4)
        && t.is_tok(i + 1, Tok::Dash)
        && t.is_tok(i + 3, Tok::Dash))
    {
        return None;
    }
    let date = Date::new(
        i16::try_from(t.num(i)?).ok()?,
        i8::try_from(t.num(i + 2)?).ok()?,
        i8::try_from(t.num(i + 4)?).ok()?,
    )
    .ok()?;
    Some((i + 5, date))
}

fn named_day(t: &Tokens, i: usize, today: Date) -> Option<(usize, Date)> {
    if t.is(i, "next") {
        let span = match t.word(i + 1)?.as_str() {
            "week" => Some(1.week()),
            "month" => Some(1.month()),
            "year" => Some(1.year()),
            _ => None,
        };
        if let Some(span) = span {
            return Some((i + 2, today.checked_add(span).ok()?));
        }
    }
    let at = if t.is(i, "next") || t.is(i, "this") {
        i + 1
    } else {
        i
    };
    let word = t.word(at)?;
    if at == i {
        match word.as_str() {
            "today" | "tonight" => return Some((at + 1, today)),
            "tomorrow" => {
                return Some((at + 1, today.checked_add(1.day()).ok()?));
            }
            _ => {}
        }
    }
    Some((at + 1, next_weekday(today, weekday(&word)?)?))
}

fn relative(t: &Tokens, i: usize, today: Date) -> Option<(usize, Date)> {
    let count = if t.is(i, "a") || t.is(i, "an") {
        1
    } else {
        i64::from(t.num(i)?)
    };
    let span = match t.word(i + 1)?.as_str() {
        "day" | "days" => count.days(),
        "week" | "weeks" => count.weeks(),
        "month" | "months" => count.months(),
        "year" | "years" => count.years(),
        _ => return None,
    };
    Some((i + 2, today.checked_add(span).ok()?))
}

/// "jan 5", "january 5th", "5 jan", "5th of january".
fn month_name(t: &Tokens, i: usize, today: Date) -> Option<(usize, Date)> {
    let suffix = |at: usize| {
        t.word(at)
            .is_some_and(|w| matches!(w.as_str(), "st" | "nd" | "rd" | "th"))
    };
    let day_of = |at: usize| {
        i8::try_from(t.num(at)?)
            .ok()
            .filter(|d| (1..=31).contains(d))
    };
    if let Some(month) = t.word(i).as_deref().and_then(month)
        && let Some(day) = day_of(i + 1)
        && !t.is_tok(i + 2, Tok::Colon)
    {
        let end = i + 2 + usize::from(suffix(i + 2));
        return Some((end, next_month_day(today, month, day)?));
    }
    let day = day_of(i)?;
    let mut at = i + 1 + usize::from(suffix(i + 1));
    if t.is(at, "of") {
        at += 1;
    }
    let month = t.word(at).as_deref().and_then(month)?;
    Some((at + 1, next_month_day(today, month, day)?))
}

/// "the 15th", "15th".
fn day_of_month(t: &Tokens, i: usize, today: Date) -> Option<(usize, Date)> {
    let at = if t.is(i, "the") { i + 1 } else { i };
    let (day, end) = ordinal(t, at)?;
    Some((end, next_day_of_month(today, day)?))
}
