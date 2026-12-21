//! The macOS platform: the shared tray and hotkeys, plus what only macOS
//! needs, which is the main thread, the screen's scale, and sleep and wake.

use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use async_channel::Sender;
use block2::RcBlock;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_app_kit::{
    NSScreen, NSWorkspace, NSWorkspaceDidWakeNotification,
    NSWorkspaceWillSleepNotification,
};
use objc2_foundation::{NSNotification, NSObjectProtocol};

use crate::hotkey::Hotkeys;
use crate::tray::Tray;
use crate::{
    Event, Events, Hotkey, HotkeyError, HotkeyId, Icon, Platform, Rect,
    StartError,
};

/// The tray icon and hotkeys are one set for the whole process.
static STARTED: AtomicBool = AtomicBool::new(false);

/// The last scale factor read from the main screen, as the bits of an `f64`.
/// The tray's click callback may not run on the main thread, which is the only
/// place the screen can be asked, so it uses the last value.
static SCALE: AtomicU64 = AtomicU64::new(0x3FF0_0000_0000_0000);

/// Keeps the sleep and wake observers registered for as long as it lives.
struct Observers(
    #[allow(dead_code)] Vec<Retained<ProtocolObject<dyn NSObjectProtocol>>>,
);

/// What `start` returns on macOS.
pub struct MacPlatform {
    tray: Tray,
    hotkeys: Hotkeys,
    _power: Observers,
}

pub(crate) fn start(icon: Icon) -> Result<(MacPlatform, Events), StartError> {
    if MainThreadMarker::new().is_none() {
        return Err(StartError::NotMainThread);
    }
    if STARTED.swap(true, Ordering::SeqCst) {
        return Err(StartError::AlreadyStarted);
    }
    let started = set_up(&icon);
    if started.is_err() {
        STARTED.store(false, Ordering::SeqCst);
    }
    started
}

fn set_up(icon: &Icon) -> Result<(MacPlatform, Events), StartError> {
    let (sender, receiver) = async_channel::unbounded();
    // Reads the screen's scale now, on the main thread, for later callbacks.
    scale();
    let tray = Tray::new(icon, sender.clone(), scale)?;
    let hotkeys = Hotkeys::new(sender.clone())?;
    let power = observe_power(sender);
    Ok((
        MacPlatform {
            tray,
            hotkeys,
            _power: power,
        },
        receiver,
    ))
}

/// The number of physical pixels in a point on the main screen.
fn scale() -> f64 {
    if let Some(screen) = MainThreadMarker::new().and_then(NSScreen::mainScreen)
    {
        let scale = screen.backingScaleFactor();
        SCALE.store(scale.to_bits(), Ordering::Relaxed);
        return scale;
    }
    f64::from_bits(SCALE.load(Ordering::Relaxed))
}

/// Sends [`Event::WillSleep`] and [`Event::DidWake`] from the workspace
/// notifications.
fn observe_power(events: Sender<Event>) -> Observers {
    let center = NSWorkspace::sharedWorkspace().notificationCenter();
    let (will_sleep, did_wake) = unsafe {
        (
            NSWorkspaceWillSleepNotification,
            NSWorkspaceDidWakeNotification,
        )
    };
    let mut tokens = Vec::new();
    for (name, event) in
        [(will_sleep, Event::WillSleep), (did_wake, Event::DidWake)]
    {
        let events = events.clone();
        let block = RcBlock::new(move |_note: NonNull<NSNotification>| {
            let _ = events.try_send(event);
        });
        tokens.push(unsafe {
            center.addObserverForName_object_queue_usingBlock(
                Some(name),
                None,
                None,
                &block,
            )
        });
    }
    Observers(tokens)
}

impl Platform for MacPlatform {
    fn set_tray_title(&self, title: Option<&str>) {
        self.tray.set_title(title);
    }

    fn set_tray_icon(&self, icon: &Icon) {
        self.tray.set_icon(icon);
    }

    fn bind_hotkey(
        &self,
        id: HotkeyId,
        hotkey: &Hotkey,
    ) -> Result<(), HotkeyError> {
        self.hotkeys.bind(id, hotkey)
    }

    fn unbind_hotkey(&self, id: HotkeyId) {
        self.hotkeys.unbind(id);
    }

    fn tray_rect(&self) -> Option<Rect> {
        self.tray.rect(scale())
    }
}
