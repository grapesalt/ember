//! The tray icon and its right-click menu.

use std::sync::Arc;

use async_channel::Sender;
use tray_icon::menu::{
    Menu, MenuEvent, MenuItem as NativeItem, PredefinedMenuItem,
};
use tray_icon::{
    MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
};

use crate::{Event, Icon, MenuItem, Rect, StartError};

pub(crate) struct Tray(TrayIcon);

fn os(error: impl std::fmt::Display) -> StartError {
    StartError::Os(error.to_string())
}

/// Our icon in the form the tray crate wants.
fn image(icon: &Icon) -> Result<tray_icon::Icon, StartError> {
    tray_icon::Icon::from_rgba(icon.rgba.clone(), Icon::SIZE, Icon::SIZE)
        .map_err(os)
}

impl Tray {
    /// Where the icon is, in points. `scale` is the number of physical pixels
    /// in a point. It must run on the main thread.
    pub(crate) fn rect(&self, scale: f64) -> Option<Rect> {
        let rect = self.0.rect()?;
        Some(Rect::from_physical(
            rect.position.x,
            rect.position.y,
            f64::from(rect.size.width),
            f64::from(rect.size.height),
            scale,
        ))
    }

    /// Shows the tray icon. A left click is sent as [`Event::TrayClicked`],
    /// with the icon's position in points, which `scale` converts from the
    /// physical pixels the tray reports. It may run on any thread.
    pub(crate) fn new(
        icon: &Icon,
        events: Sender<Event>,
        scale: fn() -> f64,
    ) -> Result<Self, StartError> {
        let open = NativeItem::new("Open Ember", true, None);
        let settings = NativeItem::new("Settings...", true, None);
        let quit = NativeItem::new("Quit Ember", true, None);
        let menu = Menu::new();
        menu.append_items(&[
            &open,
            &settings,
            &PredefinedMenuItem::separator(),
            &quit,
        ])
        .map_err(os)?;
        let chosen = [
            (open.id().clone(), MenuItem::Open),
            (settings.id().clone(), MenuItem::Settings),
            (quit.id().clone(), MenuItem::Quit),
        ];

        let builder = TrayIconBuilder::new();
        #[cfg(target_os = "macos")]
        let builder = if icon.template {
            builder.with_icon_templated(image(icon)?)
        } else {
            builder.with_icon(image(icon)?)
        };
        #[cfg(not(target_os = "macos"))]
        let builder = builder.with_icon(image(icon)?);
        let tray = builder
            .with_tooltip("Ember")
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .build()
            .map_err(os)?;

        let sender = events.clone();
        TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                rect,
                ..
            } = event
            {
                let icon = Rect::from_physical(
                    rect.position.x,
                    rect.position.y,
                    f64::from(rect.size.width),
                    f64::from(rect.size.height),
                    scale(),
                );
                let _ = sender.try_send(Event::TrayClicked { icon });
            }
        }));
        MenuEvent::set_event_handler(Some(Arc::new(
            move |event: MenuEvent| {
                if let Some((_, item)) =
                    chosen.iter().find(|(id, _)| *id == event.id)
                {
                    let _ = events.try_send(Event::TrayMenu(*item));
                }
            },
        )));
        Ok(Self(tray))
    }

    pub(crate) fn set_title(&self, title: Option<&str>) {
        self.0.set_title(title);
    }

    pub(crate) fn set_icon(&self, icon: &Icon) {
        // An icon is made by this crate, so this only fails if the system
        // does, and then the old icon stays.
        let Ok(image) = image(icon) else { return };
        #[cfg(target_os = "macos")]
        let _ = if icon.template {
            self.0.set_icon_templated(Some(image))
        } else {
            self.0.set_icon(Some(image))
        };
        #[cfg(not(target_os = "macos"))]
        let _ = self.0.set_icon(Some(image));
    }
}
