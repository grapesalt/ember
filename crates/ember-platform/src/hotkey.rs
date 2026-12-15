use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::str::FromStr;
use std::sync::{Arc, Mutex};

use async_channel::Sender;
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};

use crate::{Event, HotkeyId, StartError};

/// A key combination: at least one modifier and one key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hotkey {
    mods: Modifiers,
    key: Code,
}

/// Why a hotkey cannot be used.
#[derive(Clone, Debug, thiserror::Error, PartialEq, Eq)]
pub enum HotkeyError {
    /// The text is not a hotkey.
    #[error("{0:?} is not a hotkey.")]
    Invalid(String),
    /// A hotkey without a modifier would take that key from every other
    /// application.
    #[error("A hotkey needs a modifier such as Ctrl, Alt, Shift or Cmd.")]
    NoModifier,
    /// Another hotkey, in Ember or in another application, already has it, or
    /// the system does not allow it.
    #[error("The hotkey is already in use.")]
    InUse,
}

impl Hotkey {
    pub(crate) fn raw(&self) -> HotKey {
        HotKey::new(Some(self.mods), self.key)
    }
}

impl FromStr for Hotkey {
    type Err = HotkeyError;

    /// Reads `Ctrl+Alt+Space` or `CommandOrControl+Shift+K`: modifiers first,
    /// then one key, separated by `+`, in any case.
    fn from_str(text: &str) -> Result<Self, HotkeyError> {
        let parsed: HotKey = text
            .trim()
            .parse()
            .map_err(|_| HotkeyError::Invalid(text.to_owned()))?;
        let mods = parsed.mods
            & (Modifiers::CONTROL
                | Modifiers::ALT
                | Modifiers::SHIFT
                | Modifiers::META);
        if mods.is_empty() {
            return Err(HotkeyError::NoModifier);
        }
        Ok(Self {
            mods,
            key: parsed.key,
        })
    }
}

impl fmt::Display for Hotkey {
    /// The text form, which reads back as the same hotkey.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (modifier, name) in [
            (Modifiers::CONTROL, "Ctrl"),
            (Modifiers::ALT, "Alt"),
            (Modifiers::SHIFT, "Shift"),
            (Modifiers::META, "Cmd"),
        ] {
            if self.mods.contains(modifier) {
                write!(formatter, "{name}+")?;
            }
        }
        let key = self.key.to_string();
        let short = key
            .strip_prefix("Key")
            .or_else(|| key.strip_prefix("Digit"))
            .filter(|rest| rest.chars().count() == 1)
            .unwrap_or(&key);
        write!(formatter, "{short}")
    }
}

/// The hotkeys registered with the system, and which of ours each one is.
pub(crate) struct Hotkeys {
    manager: GlobalHotKeyManager,
    bound: RefCell<HashMap<HotkeyId, HotKey>>,
    /// Which of ours a pressed key combination belongs to. Shared with the
    /// hotkey callback, which may run on another thread.
    ids: Arc<Mutex<HashMap<u32, HotkeyId>>>,
}

impl Hotkeys {
    /// Starts listening. A press is sent as [`Event::Hotkey`].
    pub(crate) fn new(events: Sender<Event>) -> Result<Self, StartError> {
        let manager = GlobalHotKeyManager::new()
            .map_err(|error| StartError::Os(error.to_string()))?;
        let ids: Arc<Mutex<HashMap<u32, HotkeyId>>> = Arc::default();
        let known = ids.clone();
        GlobalHotKeyEvent::set_event_handler(Some(
            move |event: GlobalHotKeyEvent| {
                if event.state != HotKeyState::Pressed {
                    return;
                }
                let id = known
                    .lock()
                    .ok()
                    .and_then(|known| known.get(&event.id).copied());
                if let Some(id) = id {
                    let _ = events.try_send(Event::Hotkey(id));
                }
            },
        ));
        Ok(Self {
            manager,
            bound: RefCell::default(),
            ids,
        })
    }

    pub(crate) fn bind(
        &self,
        id: HotkeyId,
        hotkey: &Hotkey,
    ) -> Result<(), HotkeyError> {
        let raw = hotkey.raw();
        let mut bound = self.bound.borrow_mut();
        if bound.get(&id).is_some_and(|old| old.id() == raw.id()) {
            return Ok(());
        }
        // The new one first, so that a refusal leaves the old binding alone.
        self.manager.register(raw).map_err(|_| HotkeyError::InUse)?;
        let mut ids = self.ids.lock().map_err(|_| HotkeyError::InUse)?;
        if let Some(old) = bound.insert(id, raw) {
            let _ = self.manager.unregister(old);
            ids.remove(&old.id());
        }
        ids.insert(raw.id(), id);
        Ok(())
    }

    pub(crate) fn unbind(&self, id: HotkeyId) {
        if let Some(old) = self.bound.borrow_mut().remove(&id) {
            let _ = self.manager.unregister(old);
            if let Ok(mut ids) = self.ids.lock() {
                ids.remove(&old.id());
            }
        }
    }
}
