# 8. Platform layer

Status: accepted

## Context

Ember needs a few things from the operating system: a tray icon with a menu, global hotkeys, a notice when the computer sleeps or wakes, and a folder for its data. These differ between macOS and Windows, and the core must not know about them (see the design document). Only macOS is built for now.

A spike showed that GPUI can host all of this, as long as the tray and the hotkeys are created on the main thread inside its run callback. It also showed that the native callbacks must only queue a message, and that polling for events is not needed: idle CPU use is 0%.

## Decision

**The platform code is its own crate, `ember-platform`.** It does not depend on the core or on GPUI. It draws no windows. The clock, the notifications and the windows stay with the application.

**The application gets a `Platform` to give orders to and a channel of `Event`s to react to.** `start` is called once, on the main thread. Native callbacks only send a message on the channel, and nothing calls back into the application. The events are a hotkey press, a tray click (with where the icon is, so a window can open under it), a tray menu choice, and sleep and wake.

**Existing crates do the work that is the same on every system.** `tray-icon` for the tray, `global-hotkey` for hotkeys, and `dirs` for the data folder. Only sleep and wake, and the screen's scale, are written per system, in `macos.rs`. A system that is not supported yet returns `StartError::Unsupported`, so the workspace still builds there.

**Hotkeys are text.** Text such as `Alt+Cmd+Enter` is parsed and checked once, needs at least one modifier, and is stored as a setting. A refused binding keeps the old one. Only the launcher has a default. The palette and stop hotkeys are optional.

**The tray has two looks.** An orange dot while a task is being tracked, shown with the timer as its title. Otherwise Ember's mark, as a template icon, so macOS draws it in the colour of its own menu bar icons. A left click reveals the application, and only a right click shows the menu: Open, Settings and Quit.

**The icons are drawn from SVG.** The mark is `assets/ember-mark.svg`, drawn at start by `resvg`, so a new version of the file needs no code change.

## Alternatives considered

- **A GPUI-only solution.** Rejected. GPUI has no tray icon or global hotkeys of its own, and the crates above already work on every system.
- **Polling for events.** Rejected. It costs idle CPU, and the spike showed that queued callbacks are enough.

## Consequences

- The application is tested without the platform crate's real behaviour, since the tray and hotkeys need a real Mac and a user session. It can be added back when the application has logic worth testing that way.
- Windows needs its own power events and screen scale, and a white mark, because it has no template icons. The tray and hotkey code is shared.
- Not yet known: real sleep and wake, several displays, and Windows, where combinations with the Windows key may be reserved.
- Notifications from an unbundled program did not show on macOS, so they may need a signed `.app` bundle. This is the application's problem, not this crate's.
