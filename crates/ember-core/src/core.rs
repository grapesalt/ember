//! [`Core`] itself, and the application life cycle it handles.
//!
//! This covers opening the database, which only one `Core` can hold at a time,
//! and keeping tracked time accurate through sleep, crashes and restarts. The
//! application sends heartbeats while it runs, so a gap in them shows when work
//! on the running task stopped.

use std::ffi::OsString;
use std::fs::{File, TryLockError};
use std::path::Path;
use std::sync::mpsc::Sender;
use std::sync::{Mutex, PoisonError};

use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};

use crate::storage::Db;
use crate::{Clock, Error, Notification, Result, Task, to_microseconds};

/// A running task is cut short when no heartbeat arrives for longer than this.
const HEARTBEAT_TIMEOUT: SignedDuration = SignedDuration::from_mins(2);

/// Ember's core. All to-do and task operations go through it.
pub struct Core {
    pub(crate) db: Db,
    clock: Box<dyn Clock>,
    pub(crate) notifier: Mutex<Option<Sender<Notification>>>,
    /// The task that was cut short, until [`Core::interrupted`] hands it over.
    interrupted: Mutex<Option<Task>>,
    /// Held until the core is dropped. Declared last, so the database closes
    /// before the lock is released.
    _lock: Option<File>,
}

impl Core {
    /// Opens the database at `path`, creating it if needed.
    ///
    /// Only one `Core` can have a database open. It holds a lock on a file
    /// beside the database, named after it with `.lock` added, and opening the
    /// database again fails with [`Error::AlreadyOpen`].
    ///
    /// A task that was still running when the application last exited, because
    /// it crashed or was killed, is ended at the last heartbeat. It is not
    /// continued, and the time since is not recorded as away: the application
    /// was closed, not the person. A task suspended for sleep is treated the
    /// same. [`Core::interrupted`] returns it, so the user can decide what to do.
    pub fn open(
        path: impl AsRef<Path>,
        clock: impl Clock + 'static,
    ) -> Result<Self> {
        let path = path.as_ref();
        let lock = lock(path)?;
        let core = Self {
            db: Db::open(path)?,
            clock: Box::new(clock),
            notifier: Mutex::new(None),
            interrupted: Mutex::new(None),
            _lock: lock,
        };
        let interrupted = core.db.transaction(|| {
            if let Some(mut running) = core.db.running_task()? {
                let end = match core.db.heartbeat()? {
                    Some(last) => last,
                    None => core.now()?,
                };
                core.end_task_at(&mut running, end)?;
                core.db.set_suspended_task(None)?;
                return Ok(Some(running));
            }
            let Some(id) = core.db.suspended_task()? else {
                return Ok(None);
            };
            core.db.set_suspended_task(None)?;
            core.db.task(id)
        })?;
        *core
            .interrupted
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = interrupted;
        Ok(core)
    }

    /// Ends the running task, if there is one, because the application is
    /// closing, and returns it. Call this on every way out: quitting, logging
    /// out and shutting down.
    ///
    /// Nothing is running afterwards, so the next [`Core::open`] has nothing to
    /// recover. A task is only continued by the user starting it again, for
    /// instance with [`Core::resume_task`].
    pub fn close(&self) -> Result<Option<Task>> {
        self.stop_task()
    }

    /// The task that was cut short, as it was left: ended at the last heartbeat,
    /// or when the computer went to sleep. It is returned once.
    ///
    /// A task is cut short when the application did not close cleanly, when
    /// the computer slept, and when heartbeats stopped for longer than 2
    /// minutes. Nothing continues it. Whoever asks decides: leave it ended,
    /// start it again with [`Core::resume_task`], or keep its start and count
    /// the time since with [`Core::reopen_task`]. Check after
    /// [`Core::open`], [`Core::heartbeat`] and [`Core::wake`].
    pub fn interrupted(&self) -> Option<Task> {
        self.interrupted
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }

    /// Records that the application is alive.
    ///
    /// If heartbeats were missed, the running task is ended at the last one and
    /// handed over by [`Core::interrupted`].
    ///
    /// It also sends the notifications that have become due, to whoever called
    /// [`Core::notifications`].
    pub fn heartbeat(&self) -> Result<()> {
        self.db.transaction(|| self.beat())?;
        self.send_notifications()
    }

    /// Stops the running task before the computer sleeps, and returns it.
    pub fn suspend(&self) -> Result<Option<Task>> {
        self.db.transaction(|| {
            let stopped = self.end_running_task()?;
            if let Some(task) = &stopped {
                self.db.set_suspended_task(Some(task.task_id))?;
            }
            Ok(stopped)
        })
    }

    /// Ends the sleep.
    ///
    /// A sleep of up to 2 minutes is not a break: the suspended task runs
    /// again, the same task, and the time asleep counts. After a longer sleep
    /// the task stays ended where it was, and [`Core::interrupted`] hands it
    /// over. Without [`Core::suspend`], sleep is only detected when more than 2
    /// minutes have passed since the last heartbeat, and the task ends at that
    /// heartbeat.
    pub fn wake(&self) -> Result<()> {
        self.db.transaction(|| {
            let Some(task) = self.suspended()? else {
                return self.beat();
            };
            let short = task.end_time.is_some_and(|end| {
                self.now().is_ok_and(|now| {
                    now.duration_since(end) <= HEARTBEAT_TIMEOUT
                })
            });
            if !short {
                return self.hand_over(task);
            }
            match self.reopen(task.clone()) {
                Ok(_) => Ok(()),
                Err(Error::TodoDone | Error::OverlappingTimes) => {
                    self.hand_over(task)
                }
                Err(error) => Err(error),
            }
        })
    }

    /// The current time, at the precision that is stored.
    pub(crate) fn now(&self) -> Result<Timestamp> {
        to_microseconds(self.clock.now())
    }

    pub(crate) fn time_zone(&self) -> TimeZone {
        self.clock.time_zone()
    }

    /// When a running task stopped being worked on: now, or the last heartbeat
    /// if heartbeats were missed since.
    pub(crate) fn active_until(&self) -> Result<Timestamp> {
        let now = self.now()?;
        Ok(self.missed_since(now)?.unwrap_or(now))
    }

    /// The last heartbeat, if heartbeats have been missed since.
    fn missed_since(&self, now: Timestamp) -> Result<Option<Timestamp>> {
        Ok(self
            .db
            .heartbeat()?
            .filter(|&last| now.duration_since(last) > HEARTBEAT_TIMEOUT))
    }

    fn beat(&self) -> Result<()> {
        let now = self.now()?;
        if let (Some(last), Some(mut running)) =
            (self.missed_since(now)?, self.db.running_task()?)
        {
            self.end_task_at(&mut running, last)?;
            self.hand_over(running)?;
        }
        self.db.set_heartbeat(now)
    }

    /// The task suspended for sleep, unless it was deleted since.
    fn suspended(&self) -> Result<Option<Task>> {
        let Some(id) = self.db.suspended_task()? else {
            return Ok(None);
        };
        self.db.set_suspended_task(None)?;
        self.db.task(id)
    }

    /// Keeps a task that was cut short for [`Core::interrupted`].
    fn hand_over(&self, task: Task) -> Result<()> {
        *self
            .interrupted
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(task);
        Ok(())
    }
}

/// Locks the database at `path` for this core. A database in memory needs none.
fn lock(path: &Path) -> Result<Option<File>> {
    if path == Path::new(":memory:") {
        return Ok(None);
    }
    let mut name = OsString::from(path);
    name.push(".lock");
    let file = File::options()
        .write(true)
        .create(true)
        .truncate(false)
        .open(name)
        .map_err(Error::Lock)?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(TryLockError::WouldBlock) => Err(Error::AlreadyOpen),
        Err(TryLockError::Error(error)) => Err(Error::Lock(error)),
    }
}
