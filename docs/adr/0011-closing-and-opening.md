# 11. Closing and opening

Status: accepted

## Context

A task can be running when Ember stops. Often the user chose that, by quitting from the tray menu or with Cmd+Q, or by logging out or shutting down. Sometimes it was not their choice: a crash, a force quit, or a power cut.

Until now the core did not tell these apart. The next `Core::open` found the running task, ended it at the last heartbeat, saved the time since as away time and started a new task with the same title. So someone who quit Ember and opened it the next morning found the same task running again, and the application was never told, so it could not ask. Continuing is right for sleep, where the person is coming back to what they were doing. It is wrong for a closed application, which is a decision, or an accident the user should hear about.

## Decision

**A clean close ends the running task.** `Core::close()` ends the running task now, or at the last heartbeat if heartbeats were missed, and returns it. It also cancels a continuation after sleep. The application calls it on every way out: the tray's Quit, Cmd+Q, logging out and shutting down. They all reach the quit handler GPUI gives with `on_app_quit`. After a clean close nothing is running, so the next `Core::open` has nothing to do. Starting the task again is the user's choice, with "Resume the last task" or the launcher.

**An unclean exit is recovered, not continued.** If `Core::open` finds a running task, the last exit was not clean. It ends the task at the last heartbeat, and does not start a new one. A task suspended for sleep when the application stopped is treated the same way. The time since is not saved as away time, since it was Ember that was closed, not the person.

**The application is told, once.** `Core::recovered()` returns that task, as it was left, the first time it is called after `open`, and `None` after that. The panel then shows a card in place of the timer: "Ember was closed. ‘X’ was running, and ended at 14:32. Continue it?", with three choices:

| Choice | What it does |
|---|---|
| Leave it | Keeps the task as it was. The default, as the first button. |
| Continue | Starts a new task with the same title and to-do, from now. |
| Count until now | Keeps the task running with its original start, so the closed time counts toward it. |

Away time after sleep is unchanged: it is still continued, and still asks what to do with the time.

## Alternatives considered

- **Keep continuing after a crash, and ask about the away time.** Rejected. It starts a timer the user did not start, and it is the problem we had.
- **A setting for continuing after a clean quit, like "Pause when asleep".** Rejected for now. Quitting is deliberate, and resuming the last task takes one click. A setting can be added later without changing the core.
- **A marker in the database for "closed cleanly".** Rejected. A running task already shows that it was not closed cleanly, so a marker would be a second thing that can disagree with it.
- **Doing it all in the application.** Rejected. The core decides what happens to the running task and to the time, and the rule must hold for any application using it.

## Consequences

- A crash loses nothing: the task and its time up to the last heartbeat are kept, and the user decides about the rest. The time is at most the heartbeat interval short, 30 seconds.
- The prompt is shown in the panel, so nothing is shown if the panel is not opened. The timer is replaced by the card until the user answers.
- `Core::open` no longer continues anything. The `suspend` and `wake` pair still does, for sleep.
- The quit handler has a limited time to finish. It only ends a task, which is quick.
