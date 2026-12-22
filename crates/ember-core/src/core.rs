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
    /// The task that was running when the application last exited without
    /// [`Core::close`], until [`Core::recovered`] hands it over.
    recovered: Mutex<Option<Task>>,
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
    /// same. [`Core::recovered`] returns it, so the user can decide what to do.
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
            recovered: Mutex::new(None),
            _lock: lock,
        };
        let recovered = core.db.transaction(|| {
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
            .recovered
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = recovered;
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

    /// The task that was cut short because the application did not close
    /// cleanly, as it was left: ended at the last heartbeat. It is returned
    /// once, by the first call after [`Core::open`].
    pub fn recovered(&self) -> Option<Task> {
        self.recovered
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }

    /// Records that the application is alive.
    ///
    /// If heartbeats were missed, the running task is ended at the last one, the
    /// time since is saved as an away task, and the new task that continues the
    /// work is returned.
    ///
    /// It also sends the notifications that have become due, to whoever called
    /// [`Core::notifications`].
    pub fn heartbeat(&self) -> Result<Option<Task>> {
        let resumed = self.db.transaction(|| self.beat())?;
        self.send_notifications()?;
        Ok(resumed)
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

    /// Continues after sleep, and returns the new task if one was started.
    ///
    /// Time asleep is saved as an away task. Without [`Core::suspend`], sleep is
    /// only detected when more than 2 minutes have passed since the last
    /// heartbeat, and the away task starts at that heartbeat.
    pub fn wake(&self) -> Result<Option<Task>> {
        self.db.transaction(|| match self.resume_suspended()? {
            Some(task) => Ok(Some(task)),
            None => self.beat(),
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

    fn beat(&self) -> Result<Option<Task>> {
        let now = self.now()?;
        let resumed = match (self.missed_since(now)?, self.db.running_task()?) {
            (Some(last), Some(running)) => Some(self.interrupt(running, last)?),
            _ => None,
        };
        self.db.set_heartbeat(now)?;
        Ok(resumed)
    }

    /// Ends the running task at `end`, and continues it in a new task.
    fn interrupt(&self, mut running: Task, end: Timestamp) -> Result<Task> {
        self.end_task_at(&mut running, end)?;
        self.continue_after_away(running)
    }

    /// Continues the suspended task, unless it was deleted or its to-do is done.
    fn resume_suspended(&self) -> Result<Option<Task>> {
        let Some(id) = self.db.suspended_task()? else {
            return Ok(None);
        };
        self.db.set_suspended_task(None)?;
        match self.db.task(id)? {
            Some(task) if !self.todo_is_done(&task)? => {
                self.continue_after_away(task).map(Some)
            }
            _ => Ok(None),
        }
    }

    /// Records the time since `task` ended as away, then starts a new task that
    /// continues it.
    fn continue_after_away(&self, task: Task) -> Result<Task> {
        self.record_away(&task)?;
        self.begin_task(task.task_title, task.task_desc, task.todo_id)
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
