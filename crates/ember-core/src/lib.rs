//! The platform-independent core of Ember: to-dos, tracked tasks and storage.
//!
//! The application opens a [`Core`] with a database path and a [`Clock`], does
//! everything through it, and reports its life cycle to it:
//!
//! | When | Call |
//! | --- | --- |
//! | At launch | [`Core::open`] |
//! | At launch, to receive notifications | [`Core::notifications`] |
//! | At least once a minute | [`Core::heartbeat`] |
//! | Before the computer sleeps | [`Core::suspend`] |
//! | After it wakes | [`Core::wake`] |
//! | At launch, on wake and periodically | [`Core::defer`] |

#![warn(unreachable_pub)]

mod autocompletion;
mod core;
mod data;
mod notification;
mod stats;
mod storage;
mod types;

pub use self::core::Core;
pub use autocompletion::{Match, Matcher, Suggestion};
pub use data::Export;
pub use jiff::Timestamp;
pub use jiff::civil::{Date, Time};
pub use jiff::tz::TimeZone;
pub use notification::Notification;
pub use stats::{CalendarDay, TrackedDay};
pub use types::{
    ActiveHours, DeleteScope, Priority, Repeat, Settings, Task, TaskKind, Todo,
    TodoKind,
};
pub use uuid::Uuid;

/// The source of the current time, provided by the application.
pub trait Clock: Send {
    /// The current instant.
    fn now(&self) -> Timestamp;

    /// The user's current time zone, in which due dates and times are meant.
    fn time_zone(&self) -> TimeZone;
}

/// The result of a core operation.
pub type Result<T> = std::result::Result<T, Error>;

/// Why a core operation failed.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// A title is empty or only whitespace.
    #[error("The title is empty.")]
    EmptyTitle,
    /// The to-do no longer exists.
    #[error("There is no to-do with ID: {0}.")]
    TodoNotFound(Uuid),
    /// The task no longer exists.
    #[error("There is no task with ID: {0}.")]
    TaskNotFound(Uuid),
    /// Active hours are shorter than 30 minutes.
    #[error("The active hours must last at least 30 minutes.")]
    InvalidHours,
    /// The reminder delay is shorter than a minute.
    #[error("The reminder delay must be at least one minute.")]
    InvalidReminder,
    /// A to-do was given a due time but no due date.
    #[error("A due time needs a due date.")]
    TimeWithoutDate,
    /// A repeating to-do needs a due date, to count from.
    #[error("A repeating to-do needs a due date.")]
    RepeatWithoutDate,
    /// A repeat rule has a zero interval or a day outside 1 to 31.
    #[error("The repeat rule is invalid.")]
    InvalidRepeat,
    /// A finished repeating to-do cannot be reopened once the next one has
    /// been changed, finished or worked on.
    #[error(
        "The next one of this repeating to-do has changed, so it cannot be reopened."
    )]
    RepeatDone,
    /// A task cannot be started or resumed for a finished to-do, and its kind
    /// cannot be changed.
    #[error("The to-do is already done.")]
    TodoDone,
    /// A task would end before it starts or lie in the future, or a stopped task
    /// would run again.
    #[error("The task times are invalid.")]
    InvalidTimes,
    /// The start time of a running task cannot be edited.
    #[error("The start time of a running task cannot be changed.")]
    RunningStart,
    /// Two tasks would cover the same time.
    #[error("The task times overlap.")]
    OverlappingTimes,
    /// Away time cannot be edited. It can be deleted, or replaced by adding a
    /// manual task over it.
    #[error("Away time cannot be edited. Add a manual task over it instead.")]
    AwayTask,
    /// A task linked to a to-do cannot be renamed on its own.
    #[error("This task is linked to a to-do. Detach it first.")]
    LinkedTask,
    /// The task was saved again after this copy of it was read.
    #[error("The task has changed since it was read.")]
    OutdatedTask,
    /// The to-do was saved again after this copy of it was read.
    #[error("The to-do has changed since it was read.")]
    OutdatedTodo,
    /// Another [`Core`], possibly in another process, has the database open.
    #[error("The database is already open.")]
    AlreadyOpen,
    /// The lock file beside the database could not be used.
    #[error("The database could not be locked.")]
    Lock(#[source] std::io::Error),
    /// A date is outside the supported range.
    #[error("The date is out of range.")]
    DateOutOfRange,
    /// The database was written with a schema this build does not know.
    #[error("Unsupported database schema version: {0}.")]
    UnsupportedDatabase(i64),
    /// The database failed.
    #[error("Storage failed.")]
    Storage(#[source] Box<dyn std::error::Error + Send + Sync>),
}

fn to_microseconds(time: Timestamp) -> Result<Timestamp> {
    Timestamp::from_microsecond(time.as_microsecond())
        .map_err(|_| Error::DateOutOfRange)
}

fn clean_title(title: &str) -> Result<String> {
    match title.trim() {
        "" => Err(Error::EmptyTitle),
        title => Ok(title.to_owned()),
    }
}
