# 12. No away time

Status: accepted. Replaces what [11](0011-closing-and-opening.md) says about sleep.

## Context

When the computer slept, or Ember stopped getting heartbeats, the core ended the running task, saved the gap as an `Away` task and started a new task with the same title. The panel then asked whether to keep the time, and keeping it added a manual task beside the away one.

That was the same question that closing and opening already asks, answered in a second way: a task was running, something stopped it, and time went by. Away time also had its own rules: it could not be edited, other tasks replaced it when they overlapped it, and it was left out of the statistics, the suggestions and the history. Nothing was continued without the user's say after a crash, but after sleep a timer was started for them.

## Decision

**There is no away time.** `TaskKind::Away` is gone. A task has two kinds, tracked and manual, and tasks never overlap, so a time overlap is always an error.

**Sleep and missed heartbeats cut a task short, as a crash does.** `Core::wake` and `Core::heartbeat` end the task where it was left, at the suspend time or the last heartbeat, and do not start another. `Core::interrupted()` hands the task over once, and is the new name for `recovered()`. It is checked after `open`, `heartbeat` and `wake`.

**A short sleep is not a break.** If the wake comes within 2 minutes of the suspend, the same timeout that forgives missed heartbeats, `wake` reopens the task and nothing is asked. The time asleep counts. Closing the lid for a moment does not stop the work.

**The user chooses what to do with the time.** The three choices of ADR 0011 apply to every cut-short task:

| Choice | What it does |
|---|---|
| Leave it | The task stays ended where it was. |
| Continue | `resume_task`: a new task with the same title and to-do, from now. |
| Count until now | `reopen_task`: the same task, running again with its original start. |

`Core::reopen_task` fails with `OverlappingTimes` if any task, running or not, shares time with the period since the task ended. So it only works while nothing came after.

## Alternatives considered

- **Keep away time, and add reopening.** Rejected. Two features would answer one question.

## Consequences

- The schema is now version 2. Opening a version 1 database deletes its away rows and raises the version. Nothing else changes.
- Tasks no longer start themselves. After a sleep of more than 2 minutes nothing runs until the user says so.
- Overlap rules are simpler: manual tasks and edits fail if they touch another task, and nothing is trimmed or split.
