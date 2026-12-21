# 1. Repeating to-dos

Status: accepted

## Context

Some to-dos are recurring in nature, such as watering plants every week or paying rent on the first of the month. Ember promises no pressure: no overdue counters, no streaks, no piles of missed items. A repeat feature must not break that.

## Decision

**A to-do has a kind.** `TodoKind` is either `Manual` (happens once) or `Repeating(Repeat)`. `Repeat` is one of:

- `Days { every }`: every N days. Seven is weekly.
- `Months { every, day }`: every N months on a day of the month. Twelve is yearly. A month without that day uses its last day.

There are no weekday sets, so there are only these two rules to maintain. A repeating to-do needs a due date, which the database also checks.

**The next to-do is created when the current one is finished, in the same transaction.** `update_todo` returns the new to-do. Nothing runs in the background.

**The next to-do is due on the next date of the repeat schedule that is still ahead.** The schedule starts from the due date the user chose. Take a to-do that repeats every 7 days and is due on Monday, Jan 5. Its schedule is Jan 5, Jan 12, Jan 19 and so on.

- **Deferral does not change the schedule.** If Ember moved the to-do to Thursday because it was missed, the schedule is still Mondays.
- **Finishing late skips missed dates.** Finishing on Jan 8 creates the next one for Jan 12. Finishing on Jan 20 creates it for Jan 26. Missed dates are never created, so nothing piles up.
- **Finishing early does not move the schedule.** Finishing on Jan 3 creates the next one for Jan 12, not Jan 10.
- **The time of day is kept.** If the user chose 9:00 and Ember deferred the to-do to 11:30, the next one is due at 9:00.
- **Moving the due date restarts the schedule.** If the user changes Jan 5 to Jan 7, the schedule becomes Jan 7, Jan 14 and so on.

In short, the next date is the first one on the schedule that is later than both the chosen due date and today.

**Deleting asks for a scope.** `delete_todo(id, DeleteScope)`: `Occurrence` creates the next to-do first, which skips one, and `Series` only deletes, which ends the repeat. Finished and one-time to-dos never create a next one.

**A finished repeating to-do can be reopened while its successor is untouched.** Finishing it records the successor in a nullable `next_id` column. Reopening deletes the successor, so there is still one unfinished to-do in the series. The successor counts as untouched while it is unfinished, has no tasks, and is still due on the date and time the rule gave it. A new title or priority does not matter. Otherwise reopening fails with `RepeatDone`, because the series has moved on. A finished to-do still cannot change kind.

**Storage is one nullable `repeat` text column**, such as `days:7` or `months:1:31`.

## Alternatives considered

- **Separate weekly, monthly and yearly rules, with weekday sets.** Rejected as more variants for little gain. "Every N days" and "every N months" cover them, apart from "every Monday and Thursday".
- **A calendar crate such as `rrule`.** Rejected. It would add `chrono` and `chrono-tz` next to `jiff` to replace about 30 lines of date arithmetic, and its fixed-series model differs from creating the next to-do on completion.

## Consequences

- There is always exactly one unfinished to-do per repeating series. A series that is not finished does not produce more to-dos.
- Skipping a day takes a deletion, or finishing the to-do.
- The text form is stored in the database, so changing it after release needs a schema migration.
