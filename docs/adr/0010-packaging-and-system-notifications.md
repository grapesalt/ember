# 10. Packaging and system notifications

Status: accepted

## Context

[ADR 4](0004-notifications.md) decides when a notification is due, in the core, and leaves showing it to the application. On macOS, showing one through the system needs the program to run from an application bundle (`Ember.app`) with an identifier. Run with `cargo run`, the system does not accept notifications at all. A bundle is also what a person installs, and a tray app should not show a Dock icon.

GPUI has system notifications of its own, so no extra crate is needed to show them.

## Decision

**`cargo-packager` builds the bundle.** Its settings are in `[package.metadata.packager]` in `crates/ember-app/Cargo.toml`, so there is no script to keep up to date. `cargo packager --release` builds the release binary first (`before-packaging-command`) and writes `target/packager/Ember.app` and a disk image, `Ember_<version>_<architecture>.dmg`.

- The identifier is `dev.ember.app`, and the name is `Ember`. The version is the crate's, which is the workspace's.
- `background-app = true` sets `LSUIElement`, so the app has no Dock icon, as in `ActivationPolicy::Accessory`.
- The icon is `crates/ember-app/assets/Ember.icns`.
- The bundle is signed with the identity `-`, an ad-hoc signature. This needs no Apple account and is enough for the system to treat the bundle as one app. Notarization is skipped, as no Apple credentials are set.

**The app is shipped as a disk image.** `formats = ["app", "dmg"]`: the `.dmg` is what is attached to a release, as the person who installs it drags Ember to Applications, which is what Mac users expect. `cargo-packager` builds it with `hdiutil` and an AppleScript that lays out the Finder window, so it needs a normal desktop session and no extra tools.

- The background is `assets/dmg/background.tiff`, made from a 660×400 image and a 1320×800 one with `tiffutil -cathidpicheck`, so it is sharp on Retina screens. The two PNGs are kept next to it. Its path, like the others in the settings, is relative to the crate folder.
- The window is 660×428: the height includes the 28 px title bar. Ember and the Applications shortcut sit on either side of the arrow in the image, at (165, 200) and (495, 200).
- The volume icon is the app's icon, and the image holds the same ad-hoc-signed bundle.

**The store shows what the core sends.** `Store` takes the receiver from `Core::notifications()` when it is made. Each tick, `show_alerts` empties it and calls GPUI's `show_system_notification`. With the Notifications switch in Settings off, what arrives is dropped. The core has counted it as sent, so it does not come back when the switch is turned on.

**The tag says what a notification is about.** It is `task-<id>`, `todo-<id>`, `stopped-<id>`, or `deferred-<id>` for one moved to-do, and `deferred` for several. The same task or to-do uses the same tag, so a new notification replaces the old one.

| Notification | Buttons | Clicking it |
|---|---|---|
| Long timer | Stop | Opens the panel on Home |
| To-do due | Done, Push back | Opens the to-do's edit form |
| Stopped task | Add the time, Start again | Opens the panel on Home |
| To-dos deferred | none | One to-do: its edit form. Several: the panel on Home |

- A button acts only if it is still true. Stop stops the task only if it is still running, and Done and Push back act only on a to-do that is not finished. An old notification cannot stop a newer task or reopen a finished to-do.
- Push back is the same action as in the panel: an hour later, or a day later for a to-do without a time.

**Notifications that are no longer true are taken away.** The store keeps the tag of each notification it has shown and what it was about: a running task, or a to-do not finished and due at the date and time it was announced. It checks on every change and every tick, and calls `dismiss_system_notification` for those that are no longer true. A task that stopped, a to-do that was finished or deleted, or one moved to another time all count. The notification for several moved to-dos stays until the user dismisses it.

**Starting at login is the system's setting.** `ember-platform` has `login_item`, `set_login_item` and `open_login_settings`. On macOS they use `SMAppService.mainApp`, which lists Ember in System Settings → General → Login Items, with no helper app and no file of ours. The application does not keep its own flag. The user can change it in the system's settings, so the store reads the answer again whenever it reloads, and the Settings switch shows it. If the system answers "needs approval", the store opens the Login Items list and says so. If the system refuses, for instance when Ember does not run from an installed bundle, its own message and error code are shown.

## Alternatives considered

- **A crate such as `notify-rust`.** Rejected. GPUI already shows notifications, with buttons and responses, and the macOS ones need the same bundle in any case.
- **Our own popup window.** Rejected. It would not appear in Notification Center, would ignore Focus modes, and would need its own placement and timing.
- **A LaunchAgent file in `~/Library/LaunchAgents`.** Rejected for starting at login. It works without a bundle, but it holds a fixed path to the program and is the older way. `SMAppService` is the supported one.
- **A zip of the bundle.** Rejected for releases. It works, but gives no drag-to-Applications window, and a zip made by the wrong tool can lose the signature.
- **A build script, or a shell script.** Rejected, as `cargo-packager` does the whole job from the crate's metadata and also covers Windows installers later.
- **`cargo-bundle`.** Not chosen. `cargo-packager` is configured the same way, from the crate's metadata, and also signs, notarizes and builds installers for other systems.

## Consequences

- Notifications work only from the bundle. `cargo run` writes "system notifications disabled" to the log and shows nothing. Testing them means running `cargo packager --release` and opening the bundle.
- The first notification triggers the system's permission prompt. How it is shown (None, Banners, Alerts) is chosen by the user in System Settings, and Ember cannot change it. With "None" it only goes into Notification Center, with no banner and no buttons.
- The ad-hoc signature is accepted on the machine that made it. Another Mac will show a Gatekeeper warning until the bundle is signed with a Developer ID and notarized, which needs an Apple Developer account.
- macOS keeps icons by identifier, so a changed icon may not show in Settings until the icon cache is refreshed.
- The disk image window is Finder's, so its size cannot be locked: the user can still resize it. The size and the positions are only the starting layout.
- On macOS 26 the Applications shortcut has been seen drawn as an empty dashed outline, not as a folder. It is still a working link, and it is a known report on that system. It has not been fixed.
- The image is for the architecture it was built on (`aarch64`). Another architecture needs another build.
- Starting at login only works from the installed bundle, and should be tried from `/Applications`: a bundle opened straight from the disk image may be registered at the wrong place.
- Windows needs its own format and identity, set in the same packager settings. `set_app_identity` in GPUI is meant for that.
- Missed notifications are not repeated. If the application crashes after receiving one from the core and before showing it, it is lost, as [ADR 4](0004-notifications.md) accepts.
