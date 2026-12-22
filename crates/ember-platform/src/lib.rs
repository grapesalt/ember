//! Everything Ember needs from the operating system: global hotkeys, the tray
//! icon, sleep and wake events, starting at login, and the data folder.
//!
//! The application calls [`start`] once, on the main thread, after its event
//! loop is running. It gets a [`Platform`] to give orders to, and a channel of
//! [`Event`]s to react to. The native callbacks only queue a message, so
//! nothing here polls, and nothing calls back into the application.
//!
//! This crate draws no windows and does not depend on the core or the user
//! interface.
#![warn(unreachable_pub)]

mod hotkey;
mod icon;
mod login;
#[cfg(target_os = "macos")]
mod macos;
mod tray;

use std::io;
use std::path::PathBuf;

pub use hotkey::{Hotkey, HotkeyError};
pub use icon::Icon;
pub use login::{
    LoginError, LoginItem, login_item, open_login_settings, set_login_item,
};

/// What the operating system tells the application.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// A registered hotkey was pressed.
    Hotkey(HotkeyId),
    /// The tray icon was clicked with the left button. `icon` is where it is, so
    /// a window can be placed under it.
    TrayClicked {
        /// The tray icon on screen.
        icon: Rect,
    },
    /// An item of the tray icon's right-click menu was chosen.
    TrayMenu(MenuItem),
    /// The computer is about to sleep.
    WillSleep,
    /// The computer has woken.
    DidWake,
}

/// The hotkeys Ember has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HotkeyId {
    /// Opens the launcher.
    Launcher,
    /// Opens the launcher with the commands showing. It has no default, since
    /// typing `/` in the launcher shows the commands too.
    Palette,
    /// Stops the timer without opening a window.
    Stop,
}

impl HotkeyId {
    /// Every hotkey.
    pub const ALL: [Self; 3] = [Self::Launcher, Self::Palette, Self::Stop];

    /// What the hotkey is bound to unless the user chose otherwise. Only the
    /// launcher has one.
    /// Super is Command on macOS and the Windows key on Windows.
    pub fn default_hotkey(self) -> Option<&'static str> {
        match self {
            Self::Launcher => Some("Super+Alt+Enter"),
            Self::Palette => None,
            Self::Stop => None,
        }
    }

    /// The name to keep the hotkey under in the application's settings.
    pub fn setting_name(self) -> &'static str {
        match self {
            Self::Launcher => "launcher_hotkey",
            Self::Palette => "palette_hotkey",
            Self::Stop => "stop_hotkey",
        }
    }
}

/// An item of the tray icon's right-click menu. Left click is for revealing the
/// application, so the menu is only for right click.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuItem {
    /// Reveal the application.
    Open,
    /// Open the settings.
    Settings,
    /// Quit.
    Quit,
}

/// A rectangle on the main display, in points, with the origin at the top left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    /// Distance from the left edge of the screen.
    pub x: f32,
    /// Distance from the top edge of the screen.
    pub y: f32,
    /// Width.
    pub width: f32,
    /// Height.
    pub height: f32,
}

impl Rect {
    /// Converts a rectangle in physical pixels to points. A point is `scale`
    /// pixels wide, which is 2 on a Retina display.
    pub fn from_physical(
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        scale: f64,
    ) -> Self {
        let scale = if scale > 0. { scale } else { 1. };
        Self {
            x: (x / scale) as f32,
            y: (y / scale) as f32,
            width: (width / scale) as f32,
            height: (height / scale) as f32,
        }
    }
}

/// Why the platform could not start.
#[derive(Debug, thiserror::Error)]
pub enum StartError {
    /// The tray icon and the hotkeys can only be set up on the main thread.
    #[error("The platform must be started on the main thread.")]
    NotMainThread,
    /// There is one tray icon and one set of hotkeys for the process.
    #[error("The platform has already been started.")]
    AlreadyStarted,
    /// This operating system is not supported yet.
    #[error("This operating system is not supported.")]
    Unsupported,
    /// The operating system refused.
    #[error("The operating system failed: {0}")]
    Os(String),
}

/// The channel the operating system's events arrive on.
pub type Events = async_channel::Receiver<Event>;

/// What the application can ask of the operating system.
pub trait Platform {
    /// Puts text next to the tray icon, in the menu bar on macOS. Where there is
    /// no room for text, it becomes the tooltip. `None` removes it.
    fn set_tray_title(&self, title: Option<&str>);

    /// Changes the tray icon. The application's own icon is shown while nothing
    /// is being tracked, and [`Icon::recording`] while a task is.
    fn set_tray_icon(&self, icon: &Icon);

    /// Registers `hotkey` for `id`, replacing what `id` was bound to. If it
    /// fails, `id` keeps its old binding.
    fn bind_hotkey(
        &self,
        id: HotkeyId,
        hotkey: &Hotkey,
    ) -> Result<(), HotkeyError>;

    /// Removes the binding of `id`, if it has one.
    fn unbind_hotkey(&self, id: HotkeyId);

    /// Where the tray icon is on screen right now, so that a window can be
    /// placed under it without waiting for a click. `None` if it has no place.
    fn tray_rect(&self) -> Option<Rect>;
}

/// The platform of this operating system.
#[cfg(target_os = "macos")]
pub type System = macos::MacPlatform;

/// The platform of this operating system.
#[cfg(not(target_os = "macos"))]
pub type System = Unsupported;

/// Stands in on systems that are not supported yet. It can never be created.
#[cfg(not(target_os = "macos"))]
pub struct Unsupported(std::convert::Infallible);

#[cfg(not(target_os = "macos"))]
impl Platform for Unsupported {
    fn set_tray_title(&self, _: Option<&str>) {
        match self.0 {}
    }

    fn set_tray_icon(&self, _: &Icon) {
        match self.0 {}
    }

    fn bind_hotkey(&self, _: HotkeyId, _: &Hotkey) -> Result<(), HotkeyError> {
        match self.0 {}
    }

    fn unbind_hotkey(&self, _: HotkeyId) {
        match self.0 {}
    }

    fn tray_rect(&self) -> Option<Rect> {
        match self.0 {}
    }
}

/// Sets up the tray icon, the hotkey registry and the sleep and wake observers.
/// `icon` is what the tray shows to begin with, the application's own icon.
///
/// Call it once, on the main thread, after the event loop has started. It binds
/// no hotkey; the application binds the ones the user has chosen, so that one
/// failing does not stop it from starting.
#[cfg(target_os = "macos")]
pub fn start(icon: Icon) -> Result<(System, Events), StartError> {
    macos::start(icon)
}

/// Sets up the tray icon, the hotkey registry and the sleep and wake observers.
#[cfg(not(target_os = "macos"))]
pub fn start(_icon: Icon) -> Result<(System, Events), StartError> {
    Err(StartError::Unsupported)
}

/// The folder for Ember's data, created if it is missing. It is the user's
/// data folder for the system, with `Ember` inside.
pub fn data_dir() -> io::Result<PathBuf> {
    let dir = dirs::data_dir()
        .ok_or_else(|| {
            io::Error::new(io::ErrorKind::NotFound, "no data folder")
        })?
        .join("Ember");
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}
