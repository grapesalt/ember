//! Reads what a person types for a to-do, such as "call mum tomorrow at 5pm",
//! into a title, a due date and time, and a repeat.
//!
//! It is a small set of rules, not a model. It never fails: what it does not
//! recognize stays in the title.

mod lexer;
mod phrases;

#[cfg(test)]
#[path = "../../tests/parser/mod.rs"]
mod tests;

use std::ops::Range;

use ember_core::{Date, Repeat, Time};
use jiff::ToSpan;
use jiff::civil::DateTime;

use self::phrases::{Rule, Tokens};

/// What was found in a text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Parsed {
    /// What is left of the text once the dates, times and repeats are taken
    /// out.
    pub title: String,
    /// The day it is due.
    pub date: Option<Date>,
    /// The time it is due on that day.
    pub time: Option<Time>,
    /// How it repeats. Always comes with a date.
    pub repeat: Option<Repeat>,
}

impl Parsed {
    /// Whether anything was recognized. Text with a date, a time or a repeat is
    /// a to-do, and any other text is the name of a task.
    #[must_use]
    pub fn is_todo(&self) -> bool {
        self.date.is_some()
    }
}

/// Reads `text`, with `now` as the local date and time that "today" and "5pm"
/// are counted from.
///
/// The first date, the first time and the first repeat are used. Anything of the
/// same kind after them stays in the title. A time with no date is the next
/// time it comes round, and a repeat with no date starts on its first day.
#[must_use]
pub fn parse(text: &str, now: DateTime) -> Parsed {
    let tokens = lexer::lex(text);
    let t = Tokens(&tokens);
    let today = now.date();
    let (mut date, mut time, mut repeating) = (None, None, None);
    let mut cuts: Vec<Range<usize>> = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        let end = if repeating.is_none()
            && let Some((end, found)) = phrases::repeat(&t, i, today)
        {
            repeating = Some(found);
            end
        } else if time.is_none()
            && let Some((end, found)) = phrases::time(&t, i, now.time())
        {
            time = Some(found);
            end
        } else if date.is_none()
            && let Some((end, found)) = phrases::date(&t, i, now)
        {
            date = Some(found);
            end
        } else {
            i += 1;
            continue;
        };
        cuts.push(tokens[i].span.start..tokens[end - 1].span.end);
        i = end;
    }

    let title = title(text, &cuts);
    if title.is_empty() {
        return plain(text);
    }
    let date = date
        .or(repeating.and_then(|r| r.start))
        .or_else(|| fallback(now, time, repeating.is_some()));
    let Some(date) = date else {
        return plain(text);
    };
    let repeat = repeating.map(|r| match r.rule {
        Rule::Days(every) => Repeat::Days { every },
        Rule::Months(every, day) => Repeat::Months {
            every,
            day: day.unwrap_or_else(|| date.day().unsigned_abs()),
        },
    });
    Parsed {
        title,
        date: Some(date),
        time,
        repeat,
    }
}

/// Text with nothing recognized in it.
fn plain(text: &str) -> Parsed {
    Parsed {
        title: text.trim().to_owned(),
        date: None,
        time: None,
        repeat: None,
    }
}

/// The date for a time or a repeat that came without one: today, or tomorrow
/// when the time has passed.
fn fallback(now: DateTime, time: Option<Time>, repeats: bool) -> Option<Date> {
    if time.is_none() && !repeats {
        return None;
    }
    let today = now.date();
    match time {
        Some(time) if time <= now.time() => today.checked_add(1.day()).ok(),
        _ => Some(today),
    }
}

/// The text between the `cuts`, joined with single spaces.
fn title(text: &str, cuts: &[Range<usize>]) -> String {
    let mut parts = Vec::new();
    let mut from = 0;
    for cut in cuts {
        parts.push(&text[from..cut.start]);
        from = cut.end;
    }
    parts.push(&text[from..]);
    let joined = parts
        .iter()
        .map(|part| part.trim())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    joined
        .trim_matches(|c: char| {
            matches!(c, ',' | ';' | ':' | '-') || c.is_whitespace()
        })
        .to_owned()
}
