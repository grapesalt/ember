//! Repeating to-dos: the rules for when the next one appears.

use std::fmt;
use std::str::FromStr;

use jiff::Span;
use jiff::civil::Date;

use crate::{Error, Result};

/// How a repeating to-do recurs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Repeat {
    /// Every `every` days. Seven is weekly.
    Days {
        /// The number of days between occurrences. At least 1.
        every: u16,
    },
    /// Every `every` months, on day `day` of the month. Twelve is yearly. In a
    /// month without that day, it falls on the month's last day.
    Months {
        /// The number of months between occurrences. At least 1.
        every: u8,
        /// The day of the month, from 1 to 31.
        day: u8,
    },
}

impl Repeat {
    /// Fails unless every number is at least 1 and the day is a day of a month.
    pub(crate) fn check(self) -> Result<()> {
        match self {
            Self::Days { every: 1.. } => Ok(()),
            Self::Months {
                every: 1..,
                day: 1..=31,
            } => Ok(()),
            _ => Err(Error::InvalidRepeat),
        }
    }

    /// The first date the rule allows after both `anchor`, the date last chosen
    /// for the to-do, and `today`. It stays on the dates counted from `anchor`,
    /// so finishing late skips the dates that have passed, and finishing early
    /// does not bring the next one closer.
    pub(crate) fn next(self, anchor: Date, today: Date) -> Result<Date> {
        let floor = anchor.max(today);
        match self {
            Self::Days { every } => {
                let every = i64::from(every);
                let late = i64::from((floor - anchor).get_days());
                let steps = late / every + 1;
                anchor
                    .checked_add(Span::new().days(steps * every))
                    .map_err(|_| Error::DateOutOfRange)
            }
            Self::Months { every, day } => {
                let every = i64::from(every);
                let first = anchor.first_of_month();
                let between =
                    (i64::from(floor.year()) - i64::from(anchor.year())) * 12
                        + i64::from(floor.month())
                        - i64::from(anchor.month());
                let mut steps = (between / every).max(1);
                loop {
                    let month = first
                        .checked_add(Span::new().months(steps * every))
                        .map_err(|_| Error::DateOutOfRange)?;
                    let date = month
                        .with()
                        .day(
                            i8::try_from(day)
                                .unwrap_or(31)
                                .min(month.days_in_month()),
                        )
                        .build()
                        .map_err(|_| Error::DateOutOfRange)?;
                    if date > floor {
                        return Ok(date);
                    }
                    steps += 1;
                }
            }
        }
    }
}

/// The form stored in the database: `days:7` or `months:1:31`.
impl fmt::Display for Repeat {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Days { every } => write!(formatter, "days:{every}"),
            Self::Months { every, day } => {
                write!(formatter, "months:{every}:{day}")
            }
        }
    }
}

impl FromStr for Repeat {
    type Err = Error;

    fn from_str(text: &str) -> Result<Self> {
        let mut parts = text.split(':');
        let repeat = match (parts.next(), parts.next(), parts.next()) {
            (Some("days"), Some(every), None) => Self::Days {
                every: every.parse().map_err(|_| Error::InvalidRepeat)?,
            },
            (Some("months"), Some(every), Some(day)) => Self::Months {
                every: every.parse().map_err(|_| Error::InvalidRepeat)?,
                day: day.parse().map_err(|_| Error::InvalidRepeat)?,
            },
            _ => return Err(Error::InvalidRepeat),
        };
        if parts.next().is_some() {
            return Err(Error::InvalidRepeat);
        }
        repeat.check()?;
        Ok(repeat)
    }
}
