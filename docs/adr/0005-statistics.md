# 5. Statistics and reading history

Status: accepted

## Context

The overview window shows a heatmap of tracked hours per day and a calendar of what was finished. After years of use there are tens of thousands of tasks. Reading all of them to draw one year or one month would be slow and wasteful, and the only reads there were `tasks()` and `todos()`, which return everything.

## Decision

**Read only the period needed.** The database has indexes on `task(start_time)`, `task(end_time)` and `todo(completed_at)`, so a read of a period touches only the rows in it.

- `Core::tasks_between(from, to)` returns the tasks that share time with a period, including a running task and away time.
- `Core::todos_completed_between(from, to)` returns the to-dos finished in a period.
- `Core::tasks_page(after, limit)` returns the history a screen at a time, latest first. The last task of one page is passed to get the next. The position is the start time and the ID, so tasks that start at the same instant are never skipped.

**Statistics are counts per day, and the items are read on demand.**

- `Core::tracked_per_day(from, to)` gives the time worked on each day, for the heatmap. Tracked and manual time count, away time does not, and a running task counts until now. A task that crosses midnight is split between the days.
- `Core::calendar(from, to)` gives, for each day, how many to-dos were marked done and how many tasks ended. Both are counted, since a person looks at the calendar for what they got done. The UI reads a day's items with the range reads above when it is opened.
- Both return one entry for every day in the range, with zeros, so the interface can draw a grid without filling gaps.

## Consequences

- Reading a year of a five-year history of 36,500 tasks takes about 1.5 ms, a month of the calendar about 0.1 ms and the first page of the history about 0.04 ms, on an optimized build. Reading all tasks takes about 20 ms, so it is no longer used for the screens.
- A task that continues after sleep is a new task, so "tasks that ended" counts each continuation separately. It is a count of recorded tasks, not of pieces of work.
- A range that starts long before a task but ends inside it is found through the end-time index, so a task of any length is still found.
