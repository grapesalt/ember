# Introduction and Goals

This section introduces the task and outlines the objectives pursued by Ember.

## Requirements Overview

### What is Ember?

Ember is a cross-platform, no-account system-tray productivity app that tracks the time spent on tasks and doubles as a to-do list. It is built for people who find conventional tools overwhelming or hard to stick with.

- **Start and stop from anywhere.** Press a hotkey in any app to open a quick launcher, type a task name and press Enter to start tracking. Type `/` for commands such as stopping the timer. Ember sends a single gentle reminder if you forget to stop.
- **No pestering.** A task you miss simply moves to the next available slot, with no overdue warnings, streaks or guilt.
- **Natural language.** Ember understands everyday phrasing, such as "jog every day at 5pm", when you add a task.
- **Stats at a glance.** See where your time went and which tasks you completed.

### Essential Features

- One global hotkey by default opens the quick launcher. Optional hotkeys, with no default, open the launcher with the commands showing, or stop the timer without opening a window
- Quick launcher: type a task name to start it, with autocomplete of previous task names
- Command palette: type `/` in the launcher (or use the optional command palette hotkey) for commands such as stop, push back, mark done, stats and settings
- Live running timer in the tray
- Add to-dos in natural language, including times and repeating tasks
- Simple priority levels (Now / Next / Later)
- Missed tasks move to the next available day or slot, with no overdue warnings or streaks
- Push a task back (an hour or a day) in one click
- A single gentle reminder if a timer runs unusually long
- Stats: a heatmap of tracked hours per day and a calendar view of completed tasks
- Configurable hotkeys and reminder timing, with defaults that need no setup
- No account needed; works offline, with data kept on the device by default

## Quality Goals

The following table describes the key quality objectives of Ember. The order of the goals gives you a rough idea of their importance.

| Priority | Quality goal            | Scenario                                                                                                                                              |
| -------- | ----------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1        | **Simplicity**          | A new user can start tracking a task within 10 seconds of first launch, with no sign-up and no required setup.                                        |
| 2        | **Low friction**        | From any app, pressing the launcher hotkey, typing a task name and pressing Enter starts a timer. The launcher appears without noticeable delay.      |
| 3        | **Low pressure**        | Ember never shows overdue counters, streaks or repeated warnings. A long-running timer triggers at most one reminder.                                 |
| 4        | **Reliability of data** | A crash, restart or sleep never loses the running entry, and time while the computer is asleep is not counted.                                        |
| 5        | **Modifiability**       | Users can change hotkeys, reminder timing and other behavior from settings. Every setting has a default, so nothing needs to be changed to use Ember. |

## Stakeholders

| Role                   | Expectations                                                                                                    |
| ---------------------- | --------------------------------------------------------------------------------------------------------------- |
| Developer / maintainer | Add new features without rewriting unrelated parts; readable code; failures are easy to diagnose                |
| End users              | Start in seconds, no setup or account, no guilt or nagging, stats that are easy to read, reliable tracked time. |
| Power users            | Configurable hotkeys and behavior, and sensible defaults they can change.                                       |
| Contributors           | Clear architecture documentation, a build that works on macOS and Windows.                                      |

# Architecture Constraints

At the beginning of the project various constraints had to be respected within the design of Ember. They still affect the solution. This section represents these restrictions and explains, where necessary, their motivations.

## Technical Constraints

| Constraint                                                                                                         | Background and / or motivation                                                                    |
| ------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------- |
| Ember is written entirely in Rust                                                                                  | Performant and uses fewer resources, which matters for an app that runs in the background all day |
| The user interface is built with GPUI                                                                              | Native, GPU-accelerated rendering from Rust, with no web view or separate UI runtime to ship      |
| Ember must run on macOS and Windows                                                                                | Users work on different systems, and the app must behave the same on each                         |
| Ember lives in the system tray and has no required main window                                                     | Keeps it out of the way. The overview window opens only when the user asks for it                 |
| Core actions (start, stop, add a task) must be available through global hotkeys from any app                       | Removes the need to switch windows, which is what keeps friction low                              |
| No account is needed, and Ember must work fully offline                                                            | Removes sign-up friction and keeps the app usable anywhere                                        |
| All data is stored locally, in a single embedded database on the user's device                                     | No server to run or pay for, and data stays private by default                                    |
| Natural-language task input is handled by a rule-based parser, with no large language models or other heavy models | Keeps the app small and fast, works offline, and behaves predictably                              |
| Ember must run on a typical consumer computer, CPU-only                                                            | The app runs all day, so it can't require special hardware or noticeable resources                |

## Organizational Constraints

| Constraint                                                                                       | Background and / or motivation                                                                                                     |
| ------------------------------------------------------------------------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------- |
| Team                                                                                             | Aditya Chaturvedi                                                                                                                  |
| Version control                                                                                  | Git, hosted on GitHub                                                                                                              |
| Test tools                                                                                       | `cargo test`                                                                                                                       |
| Ember is released under the GPL (GPL-3.0)                                                        | The source is open                                                                                                                 |
| Dependencies must have a license compatible with the GPL                                         | Avoids licensing conflicts. Permissive licenses (MIT, Apache 2.0) are fine, and anything with incompatible terms must not be added |
| Small scope for a solo project                                                                   | The feature set stays small, and features that add complexity without helping the core flow are deferred                           |
| User data must be easy to export and delete                                                      | It's the user's data, it stays on their device, and it may include personal information about how they spend their time            |

## Conventions

| Convention                                                                                 | Background and / or motivation                                                                     |
| ------------------------------------------------------------------------------------------ | -------------------------------------------------------------------------------------------------- |
| Rust is formatted with `rustfmt` and linted with `clippy`, with warnings treated as errors | Consistent style enforced by tooling                                                               |
| Commit messages follow Conventional Commits                                                | Readable history, and the commit types drive version bumps and changelogs                          |
| Each commit does one thing, with no unrelated changes bundled together                     | Easy to review, revert, and bisect                                                                 |
| Releases follow Semantic Versioning                                                        | Users can tell what kind of change a release contains, and data migrations can be tied to versions |
| Database schema changes are made only through versioned migrations, never by hand          | Reproducible schema, and user data is safely upgraded between versions                             |
| Records use unique IDs (UUIDs), and timestamps are stored in UTC with a last-modified time | Keeps a future sync feature possible without redesigning storage                                   |
| Modules interact through defined interfaces                                                | Keeps parts swappable, especially the platform-specific code (tray, hotkeys, sleep and wake)       |
| Platform-specific code is isolated in a platform layer                                     | Differences between macOS and Windows stay in one place                                            |
| Secrets (signing keys, notarization credentials) never go in the repo                      | Required for signed releases on macOS and Windows, and matters even more when the source is public |
| Everything should be thoroughly documented. Major decisions are recorded as short ADRs     | Readable by both humans and AI assistants                                                          |

# Context and Scope

## Business Context

![Business context of Ember](images/business_context.png)

Ember is a self-contained desktop app. It has no accounts, servers or external services, so its only neighbors are the user, the operating system, and the user's own local storage.

| Neighbor         | Input to Ember                                                                                   | Output from Ember                                                                                                  |
| ---------------- | ------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------ |
| User             | Task names typed into the launcher, hotkey presses, commands, settings, edits to tracked entries | Running timer in the tray, a single gentle reminder for long timers, completion feedback, stats and calendar views |
| Operating system | Global hotkey events, sleep and wake events, current time                                        | Tray icon and title, notifications, windows                                                                        |
| Local storage    | Previously saved tasks, time entries and settings                                                | New and updated records                                                                                            |

Ember makes no network connections by default.

## Technical Context

![Technical context of Ember](images/technical_context.png)

All interfaces are local. Platform-specific differences between macOS and Windows are kept in a platform layer inside Ember.

| Neighbor              | Channel / interface                                  | Notes                                                                                                                          |
| --------------------- | ---------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------ |
| Global hotkeys        | OS hotkey registration, through a hotkey library     | Behavior differs per OS                                                                                                        |
| Tray icon and menu    | OS tray / menu-bar API, through a tray library       | Dynamic title text is supported on macOS. Windows shows only the icon and tooltip, so the running timer appears in the tooltip |
| Notifications         | OS notification service                              | Needs the app to be properly packaged and signed to behave reliably                                                            |
| Sleep, wake and clock | OS power and time events                             | Used so time while the computer sleeps is not counted                                                                          |
| Storage               | Embedded database file in the user's app-data folder | Single local file, no separate process                                                                                         |
| Windows and rendering | GPUI on the platform's graphics stack                | Launcher, overview window and any popover                                                                                      |

### Mapping Input/Output to Channels

| Input / output                                                       | Channel                  |
| -------------------------------------------------------------------- | ------------------------ |
| Start the launcher, open the command palette, stop the timer (input) | Global hotkey API        |
| Task names and commands (input)                                      | Launcher window (GPUI)   |
| Sleep, wake and clock changes (input)                                | OS power and time events |
| Running timer display (output)                                       | Tray / menu-bar API      |
| Long-timer reminder (output)                                         | Notification service     |
| Stats, calendar and settings (output)                                | Overview window (GPUI)   |
| Tasks, time entries and settings (input and output)                  | Embedded database file   |
