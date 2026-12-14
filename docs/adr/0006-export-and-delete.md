# 6. Exporting and deleting data

Status: accepted

## Context

The data is the user's. It stays on their device, and it can reveal a lot about how they spend their time, so they must be able to take it with them and to erase it. People who track time usually want to open it in a spreadsheet, for invoices, reports or just to look at it.

## Decision

**Export is CSV, in three files.** `Core::export()` returns the text of `tasks.csv`, `todos.csv` and `settings.csv`, and the application decides where to save them. The core does not touch the file system for this.

- **Tasks** have their ID, title, description, kind, start, end, duration in seconds and the ID of the linked to-do. Away time is included, marked by its kind.
- **To-dos** have their ID, title, description, priority, due date and time, repeat rule, creation time and finish time.
- **Settings** are the stored name and value of each setting that was changed, including the application's own values under their `app.` names.
- Times are in UTC, like `2026-01-01T09:00:00Z`. Due dates and times are the local ones the user chose. The link between tasks and to-dos is the to-do ID, so a spreadsheet can look it up.

**Delete removes everything.** `Core::delete_all_data()` empties every to-do, task and setting, and forgets the heartbeat, in one transaction, so the running task goes too. The core keeps working afterwards, as with a new database. The file stays, since the core has it open and locked.

**The file is rewritten afterwards.** Deleted rows would otherwise stay in unused parts of the file until they happen to be overwritten. Deleting runs `VACUUM` and then empties the write-ahead log into the file and cuts it to nothing. A test checks that deleted text is no longer found in the database file or its log. The application should ask the user to confirm first, since this cannot be undone.

## Alternatives considered

- **JSON.** Rejected. It keeps the structure better and would make an import easier, but the people who open an export want a spreadsheet, and JSON would need converting first.
- **One CSV file for everything.** Rejected. Tasks and to-dos have different columns, so one file would be mostly empty cells.
- **Writing the files from the core.** Rejected. Where to save them, and what to do if that fails, is the application's decision, and it keeps file access out of the core.
- **Deleting the database file.** Rejected. The core has it open and locked, and the application would have to restart.

## Consequences

- There is no import. If one is wanted later, the CSV files carry the IDs and are enough to build one on.
- An export reads every task and to-do into memory. That is fine for a rare action, even with years of history.
- Text that starts with `=`, `+`, `-` or `@` has an extra quote in the export, which an import would have to remove.
- Backups made by the user outside Ember, copies of the database file for instance, are not touched by deleting.
