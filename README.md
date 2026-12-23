# Ember

Ember is a small system-tray app that tracks the time you spend on tasks and doubles as a to-do list. Press a hotkey from any app, type what you're working on, and you're tracking within seconds. It has no account, works offline and keeps your data on your device.

> **Status:** beta, macOS only for now. Windows is planned. Get the latest build from the [releases page](../../releases).

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="./docs/images/screenshots/launcher-dark.png">
  <img src="./docs/images/screenshots/launcher-light.png" alt="The launcher" width="480">
</picture>

## Why Ember

Ember's target audience was me. I never stuck with a productivity app for long. Clicking through a few things to start a task was too much friction, and even when I did start one, I'd forget to stop it. I wanted something that:

- needs no account and no internet
- doesn't pester me with constant notifications or turn my day into a game
- stays out of the way, as a tray app and not a full-blown window

Spotlight felt like the right design, so Ember has a launcher you open with a hotkey, next to a simple tray app. It's meant to be dead simple and intuitive.

## Features

### Start from anywhere

A global hotkey opens the launcher over whatever you are doing. Type a task name and press Enter, and the timer starts. Tab completes it from your past tasks.

### Plain words

Add a date, a time or a repeat to what you type, such as `call mum tomorrow at 5pm` or `jog every day at 5pm`, and Ember adds a to-do. The first row shows what it understood before you press Enter. Text without any of them starts a task.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="./docs/images/screenshots/launcher-todo-dark.png">
  <img src="./docs/images/screenshots/launcher-todo-light.png" alt="The launcher adding a repeating to-do" width="480">
</picture>

### Commands

Type `/` in the launcher for commands: stop the timer, push a task back, add or complete a to-do, edit a tracked time, export your data, or jump to stats and settings.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="./docs/images/screenshots/commands-dark.png">
  <img src="./docs/images/screenshots/commands-light.png" alt="The command palette" width="480">
</picture>

### Your day in the tray

Click the tray icon for the current task, its timer and today's to-dos. Upcoming to-dos are one arrow away, and repeating to-dos come back on their own. There are no overdue warnings, streaks or guilt: a missed to-do just moves to the next available slot.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="./docs/images/screenshots/today-dark.png">
  <img src="./docs/images/screenshots/today-light.png" alt="Home: the timer and today's to-dos" width="300">
</picture>

### Stats at a glance

A calendar shows how much you tracked each day, with the tasks of any day below it. Trends show the month, your busiest hours and a heatmap of the last 18 weeks.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="./docs/images/screenshots/history-dark.png">
  <img src="./docs/images/screenshots/history-light.png" alt="Stats: a month calendar and the tasks of a day" width="300">
</picture>
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="./docs/images/screenshots/trends-dark.png">
  <img src="./docs/images/screenshots/trends-light.png" alt="Stats: monthly trends and a heatmap of the last 18 weeks" width="300">
</picture>

### Notifications

Ember uses the system's own notifications for to-do reminders and a reminder when a timer has run a long time. If your Mac sleeps or Ember quits while a task is running, the task ends at the last moment Ember was awake. A notification then lets you add the time you were gone to that task, or start it again from now.

### Local and private

Your data never leaves your device. You can export it as a zip at any time or choose to wipe everything with a simple click.

## Install

1. Download the `.dmg` from the [releases page](../../releases). It is built for Apple silicon.
2. Open it and drag Ember to Applications.
3. Ember isn't notarized yet, so the first time, right-click it, choose **Open**, and confirm.

Ember lives in the menu bar. The default hotkey is `Cmd+Option+Enter`, and you can change it in settings.

## Architecture

For an in-depth look, see [`docs/design.md`](./docs/design.md). In short, the project has three parts: the UI, the core and the platform layer.

1. **App**: what users interact with. Built with GPUI, it provides the quick launcher, the command palette, the overview window and the tray, and it shows the core's notifications.
2. **Core**: the logic behind everything, such as storing data, handling user input, tracking time and stats. It is platform-agnostic.
3. **Platform**: everything OS-specific, such as global hotkeys, the tray and sleep/wake handling.

Design decisions are recorded as short ADRs in [`docs/adr/`](./docs/adr/), and the screens are described in [`docs/ui.md`](./docs/ui.md).

## Building

Ember is built with [nightly Rust](./docs/adr/0007-nightly-rust.md), which `rust-toolchain.toml` selects. If you do not have it yet:

```
rustup toolchain install nightly --profile minimal
rustup component add rustfmt clippy --toolchain nightly
cargo build
```

To make the app bundle and dmg, install [`cargo-packager`](https://github.com/crabnebula-dev/cargo-packager).

```
cargo install cargo-packager --locked
cargo packager --release
```

## License

Ember is open source under the [GPL-3.0](./LICENSE.md).
