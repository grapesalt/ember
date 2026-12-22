//! Starting the application when the user logs in.
//!
//! The system keeps the answer, not the application: the user can also change
//! it in the system's settings, so the application asks each time it needs to
//! know.

/// Whether the application starts at login.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoginItem {
    /// It does not.
    Off,
    /// It does.
    On,
    /// It is registered, but the user has to allow it in the system's settings.
    NeedsApproval,
    /// This cannot be changed: the system does not support it.
    Unavailable,
}

/// Why starting at login could not be changed.
#[derive(Debug, thiserror::Error)]
pub enum LoginError {
    /// This system cannot do it, see [`LoginItem::Unavailable`].
    #[error("Starting at login is not supported here.")]
    Unavailable,
    /// The operating system refused.
    #[error("The operating system failed: {0}")]
    Os(String),
}

/// Whether the application starts at login.
pub fn login_item() -> LoginItem {
    imp::status()
}

/// Turns starting at login on or off. Afterwards, [`login_item`] may say
/// [`LoginItem::NeedsApproval`].
pub fn set_login_item(on: bool) -> Result<(), LoginError> {
    imp::set(on)
}

/// Opens the system's list of login items, where the user can allow Ember.
pub fn open_login_settings() {
    imp::open_settings();
}

#[cfg(target_os = "macos")]
mod imp {
    use objc2_service_management::{SMAppService, SMAppServiceStatus};

    use super::{LoginError, LoginItem};

    pub(super) fn status() -> LoginItem {
        // SAFETY: these calls have no preconditions.
        let status = unsafe { SMAppService::mainAppService().status() };
        match status {
            SMAppServiceStatus::Enabled => LoginItem::On,
            SMAppServiceStatus::NotRegistered => LoginItem::Off,
            SMAppServiceStatus::RequiresApproval => LoginItem::NeedsApproval,
            // Not found. It is not known to be registered, so it can be asked to.
            _ => LoginItem::Off,
        }
    }

    pub(super) fn set(on: bool) -> Result<(), LoginError> {
        // SAFETY: as above.
        let service = unsafe { SMAppService::mainAppService() };
        let result = unsafe {
            if on {
                service.registerAndReturnError()
            } else {
                service.unregisterAndReturnError()
            }
        };
        result.map_err(|error| {
            LoginError::Os(format!(
                "{} (code {})",
                error.localizedDescription(),
                error.code()
            ))
        })
    }

    pub(super) fn open_settings() {
        // SAFETY: as above.
        unsafe { SMAppService::openSystemSettingsLoginItems() };
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    use super::{LoginError, LoginItem};

    pub(super) fn status() -> LoginItem {
        LoginItem::Unavailable
    }

    pub(super) fn set(_: bool) -> Result<(), LoginError> {
        Err(LoginError::Unavailable)
    }

    pub(super) fn open_settings() {}
}
