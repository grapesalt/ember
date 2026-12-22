//! Ember: a tray application. Clicking the tray icon opens the panel, and the
//! launcher hotkey opens the launcher.

mod components;
mod format;
mod input;
mod launcher;
mod panel;
mod parser;
mod scale;
mod screens;
mod store;
mod theme;
mod windows;

use std::borrow::Cow;
use std::rc::Rc;

use ember_core::{Core, Error};
use ember_platform::{
    Event, HotkeyId, Icon, MenuItem, Platform, data_dir, start,
};
use gpui::{ActivationPolicy, App, AppContext, AssetSource, SharedString};
use gpui_platform::application;

use panel::Tab;
use store::{Store, SystemClock};
use windows::Windows;

gpui::actions!(app, [ZoomIn, ZoomOut, ZoomReset]);

/// Zoom in twice (`=` and `+` are one key), zoom out, and reset: Cmd on macOS,
/// and Ctrl everywhere else.
#[cfg(target_os = "macos")]
const ZOOM_KEYS: [&str; 4] = ["cmd-=", "cmd-+", "cmd--", "cmd-0"];
#[cfg(not(target_os = "macos"))]
const ZOOM_KEYS: [&str; 4] = ["ctrl-=", "ctrl-+", "ctrl--", "ctrl-0"];

/// Makes the interface bigger or smaller, or back to its size.
fn zoom(cx: &mut App, by: Option<f32>) {
    let store = Windows::get(cx).store();
    store.update(cx, |store, cx| {
        let scale = by.map_or(1., |by| scale::get() + by);
        store.set_scale(scale, cx)
    });
    // The window that got the key is busy until the handler ends.
    cx.defer(Windows::resize_all);
}

/// The pictures the interface draws itself.
struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        Ok(match path {
            "ember-mark.svg" => Some(Cow::Borrowed(
                include_bytes!("../../ember-platform/assets/ember-mark.svg")
                    .as_slice(),
            )),
            _ => None,
        })
    }

    fn list(&self, _: &str) -> gpui::Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}

fn main() {
    application().with_assets(Assets).run(|cx: &mut App| {
        theme::load_fonts(cx);
        launcher::bind_keys(cx);
        input::bind_keys(cx);
        panel::bind_keys(cx);
        cx.bind_keys([
            gpui::KeyBinding::new(ZOOM_KEYS[0], ZoomIn, None),
            gpui::KeyBinding::new(ZOOM_KEYS[1], ZoomIn, None),
            gpui::KeyBinding::new(ZOOM_KEYS[2], ZoomOut, None),
            gpui::KeyBinding::new(ZOOM_KEYS[3], ZoomReset, None),
        ]);
        cx.on_action(|_: &ZoomIn, cx| zoom(cx, Some(0.1)));
        cx.on_action(|_: &ZoomOut, cx| zoom(cx, Some(-0.1)));
        cx.on_action(|_: &ZoomReset, cx| zoom(cx, None));
        let Some(path) = data_dir().ok().map(|folder| folder.join("ember.db"))
        else {
            eprintln!("Ember cannot find a place for its data.");
            cx.quit();
            return;
        };
        if let Some(folder) = path.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        let core = match Core::open(&path, SystemClock) {
            Ok(core) => Rc::new(core),
            Err(Error::AlreadyOpen) => {
                eprintln!("Ember is already running.");
                cx.quit();
                return;
            }
            Err(error) => {
                eprintln!("Ember cannot open its data: {error}");
                cx.quit();
                return;
            }
        };
        if let Some(saved) = core
            .app_setting("scale")
            .ok()
            .flatten()
            .and_then(|text| text.parse().ok())
        {
            scale::set(saved);
        }
        run(cx, core);
    });
}

/// The tray application: no Dock icon, and the platform's events open the
/// windows.
fn run(cx: &mut App, core: Rc<Core>) {
    cx.set_activation_policy(ActivationPolicy::Accessory);
    // The tray and the hotkeys must be made on the main thread, inside the
    // run loop.
    let (platform, events) = match start(Icon::app()) {
        Ok(started) => started,
        Err(error) => {
            eprintln!("Ember cannot start: {error}");
            cx.quit();
            return;
        }
    };
    for id in HotkeyId::ALL {
        let saved = core.app_setting(id.setting_name()).ok().flatten();
        let Some(text) = saved.or(id.default_hotkey().map(str::to_owned))
        else {
            continue;
        };
        let bound = text.parse().map_err(|error| format!("{error}")).and_then(
            |hotkey| {
                platform
                    .bind_hotkey(id, &hotkey)
                    .map_err(|error| format!("{error}"))
            },
        );
        if let Err(error) = bound {
            eprintln!("Cannot bind {text}: {error}");
        }
    }

    let tray: Rc<dyn Platform> = Rc::new(platform);
    let store = cx.new(|_| Store::new(core, tray.clone()));
    Windows::new(store.clone(), tray).install(cx);
    // Every way out ends up here: the tray's Quit, Cmd+Q, logging out and
    // shutting down.
    let closing = store.clone();
    cx.on_app_quit(move |cx| {
        closing.update(cx, |store, cx| store.close(cx));
        async {}
    })
    .detach();
    let responding = store.clone();
    cx.on_system_notification_response(move |response, cx| {
        store::respond(&responding, response, cx)
    });

    // Tells the core the application is alive, and keeps the clock moving.
    let ticking = store.clone();
    cx.spawn(async move |cx| {
        loop {
            let wait = ticking.update(cx, |store, cx| store.tick(cx));
            cx.background_executor().timer(wait).await;
        }
    })
    .detach();

    cx.spawn(async move |cx| {
        while let Ok(event) = events.recv().await {
            match event {
                Event::Hotkey(HotkeyId::Launcher) => {
                    cx.update(|cx| Windows::get(cx).toggle_launcher(cx));
                }
                Event::Hotkey(HotkeyId::Stop) => {
                    store.update(cx, |store, cx| store.stop(cx));
                }
                Event::Hotkey(_) => {}
                Event::TrayClicked { .. } => {
                    cx.update(|cx| {
                        Windows::get(cx).toggle_panel(cx, Tab::Today)
                    });
                }
                Event::TrayMenu(MenuItem::Open) => {
                    cx.update(|cx| Windows::get(cx).show_panel(cx, Tab::Today));
                }
                Event::TrayMenu(MenuItem::Settings) => {
                    cx.update(|cx| {
                        Windows::get(cx).show_panel(cx, Tab::Settings)
                    });
                }
                Event::TrayMenu(MenuItem::Quit) => {
                    cx.update(|cx| cx.quit());
                }
                Event::WillSleep => {
                    store.update(cx, |store, cx| store.will_sleep(cx));
                }
                Event::DidWake => {
                    store.update(cx, |store, cx| store.did_wake(cx));
                }
            }
        }
    })
    .detach();
}
