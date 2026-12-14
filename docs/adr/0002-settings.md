# 2. Settings

Status: accepted

## Context

Some settings change what the core does: the active hours that limit where a missed to-do may be moved, and how long a task runs before the single reminder. Others only matter to the application, such as hotkeys. All of them are user data, which must be easy to export and delete, and new settings will be added over time.

After the first release, a change to the database schema needs a migration. Settings should not force one each time.

## Decision

**Settings are stored in one key-value table**, `settings (key, value)`, in the core's database. Values are text. Only a value that differs from its default is stored, and a missing key means the default. Adding a setting adds no column and needs no migration.

**The core's own settings have a typed, checked API.** `Core::settings()` returns a `Settings` struct and `Core::update_settings()` saves one.

| Setting          | Default                            | Stored as           |
| ---------------- | ---------------------------------- | ------------------- |
| `active_hours`   | None, so no limit                  | `09:00:00-17:00:00` |
| `reminder_after` | 4 hours, or `None` for no reminder | Seconds, or `off`   |

- `update_settings` refuses active hours shorter than 30 minutes and a reminder delay shorter than a minute, and saves nothing then.
- A stored value that cannot be read falls back to its default, so a damaged row never stops the application from opening.
- Keys that this version does not know are left alone.

**The application's values are plain text.** `Core::app_setting(name)` and `Core::set_app_setting(name, value)` keep a value under a name the application chooses, such as the hotkeys. The core adds the prefix `app.`, so the application cannot replace one of the core's settings, and never reads the value. The application checks the values, and a missing one means it uses its own default. This keeps platform details, such as hotkey formats and per-platform defaults, out of the core.

**`defer` reads the active hours from settings** instead of taking them as an argument.

## Alternatives considered

- **A typed row, with one column per setting.** Rejected. Every new setting would be a migration after release.
- **Settings only in the application.** Rejected for the core's own settings. The application would have to pass them to `defer` and the reminder on every call. It would also store user data in a second place, so export and delete would have to cover both. The application's own values are kept in the core's database for the same reason.
- **Storing hotkeys as typed settings in the core.** Rejected. It would put hotkey formats and platform defaults in a platform-independent crate.

## Consequences

- Adding a core setting means a new field, a key and a default. Existing databases need no change.
- Renaming a key or changing what its value means still needs a migration.
- The database cannot check setting values, because they are text. The core validates its own, and the application validates its own.
