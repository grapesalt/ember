# Ember

Ember is a simple system-tray app that tracks the time you spend on tasks and doubles as a to-do list. It stays out of your way: press a hotkey from any app, type what you're working on, and you're tracking within seconds. It's small, has no bloat, and you can adjust it to how you work.

> **Status:** early development

## Features

- **Start from anywhere.** A global hotkey opens a quick launcher. Type a task name and press Enter to start the timer.
- **Command palette.** Type `/` in the launcher for commands such as stop, push back, mark done, stats and settings.
- **Natural language.** Write things like "jog every day at 5pm" and Ember understands.
- **No pressure.** No overdue warnings, streaks or guilt. A missed task just moves to the next available slot.
- **Stats at a glance.** A heatmap of tracked hours and a calendar of completed tasks.
- **Local and private.** No account, works offline, and your data stays on your device.

Ember runs on macOS and Windows.

## Architecture

For an in-depth look, see [`docs/design.md`](./docs/design.md). In short, the project has three parts: the UI, the core and the platform layer.

1. **UI**: what users interact with. Built with GPUI, it provides the quick launcher, the command palette, the overview window and the tray, and it shows the core's notifications.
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
