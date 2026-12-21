# Ember

Ember is a simple system-tray app that tracks the time you spend on tasks and doubles as a to-do list. It stays out of your way: press a hotkey from any app, type what you're working on, and you're tracking within seconds. It's small, has no bloat, and you can adjust it to how you work.

> **Status:** early development

## Features

### Start from anywhere

A global hotkey opens the launcher over whatever you are doing. Type a task name and press Enter, and the timer starts.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="./docs/images/screenshots/launcher-dark.png">
  <img src="./docs/images/screenshots/launcher-light.png" alt="The launcher" width="480">
</picture>

### Plain words

Add a date, a time or a repeat to what you type, such as `call mum tomorrow at 5pm` or `jog every day at 5pm`, and Ember adds a to-do instead of starting a timer. The first row shows what it understood before you press Enter. Text without any of them starts a task, as before.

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

Click the tray icon for the current task, its timer and today's to-dos. Upcoming to-dos are one arrow away, and repeating to-dos come back on their own.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="./docs/images/screenshots/today-dark.png">
  <img src="./docs/images/screenshots/today-light.png" alt="Home: the timer and today's to-dos" width="300">
</picture>

### No pressure

No overdue warnings, streaks or guilt. A missed to-do just moves to the next available slot.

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

### Local and private

No account, works offline, and your data stays on your device.

Ember runs on macOS and Windows.

## Architecture

For an in-depth look, see [`docs/design.md`](./docs/design.md). In short, the project has three parts: the UI, the core and the platform layer.

1. **App**: what users interact with. Built with GPUI, it provides the quick launcher, the command palette, the overview window and the tray, and it shows the core's notifications.
2. **Core**: the logic behind everything, such as storing data, handling user input, tracking time and stats. It is platform-agnostic.
3. **Platform**: everything OS-specific, such as global hotkeys, the tray and sleep/wake handling.

## Structure

```
.
├── docs/
├── crates/
│   ├── ember-app/
│   ├── ember-core/
│   └── ember-platform/
```

Design decisions are recorded as short ADRs in [`docs/adr/`](./docs/adr/).

## Building

Ember is built with nightly Rust, which `rust-toolchain.toml` selects. If you do not have it yet:

```
rustup toolchain install nightly --profile minimal
rustup component add rustfmt clippy --toolchain nightly
cargo build
```

See [`docs/adr/0007-nightly-rust.md`](./docs/adr/0007-nightly-rust.md) for why.

## License

Ember is open source under the [GPL-3.0](./LICENSE.md).
