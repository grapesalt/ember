//! Opening and closing the panel and the launcher.

use std::rc::Rc;

use gpui::{
    App, Bounds, Context, Entity, FocusHandle, Global, Pixels, Point, Render,
    Window, WindowBounds, WindowKind, WindowOptions, point, prelude::*, px,
    size,
};

use ember_core::Uuid;
use ember_platform::Platform;

use crate::launcher::{self, Launcher};
use crate::panel::{self, Panel, Tab};
use crate::store::Store;

/// How close the panel may come to the left or right edge of the screen.
const EDGE: f32 = 12.;
/// The gap between the menu bar and the panel.
const GAP: f32 = 4.;

/// A window the user does not move: it opens, takes the keyboard, and goes
/// away when they click elsewhere.
trait Popup: Render + Sized {
    fn focus(&self) -> FocusHandle;
    /// Fits the window to the interface scale.
    fn resize(&self, window: &mut Window, cx: &App);
}

impl Popup for Panel {
    fn focus(&self) -> FocusHandle {
        self.focus.clone()
    }

    fn resize(&self, window: &mut Window, _: &App) {
        window.resize(size(px(panel::width()), px(panel::height())));
    }
}

impl Popup for Launcher {
    fn focus(&self) -> FocusHandle {
        self.focus.clone()
    }

    fn resize(&self, window: &mut Window, cx: &App) {
        Launcher::resize(self, window, cx);
    }
}

/// What the panel opens on, besides a tab.
enum Edit {
    Todo(Uuid),
    Task(Uuid),
}

/// The application's windows: what they need from the rest of it, and the
/// ways to open and close them. It is a global; `Windows::get` is a copy.
#[derive(Clone)]
pub struct Windows {
    store: Entity<Store>,
    /// Knows where the tray icon is.
    tray: Rc<dyn Platform>,
}

impl Global for Windows {}

impl Windows {
    pub fn new(store: Entity<Store>, tray: Rc<dyn Platform>) -> Self {
        Self { store, tray }
    }

    pub fn store(&self) -> Entity<Store> {
        self.store.clone()
    }

    /// Makes these the application's windows.
    pub fn install(self, cx: &mut App) {
        cx.set_global(self);
    }

    pub fn get(cx: &App) -> Self {
        cx.global::<Self>().clone()
    }

    /// Opens the panel under the tray icon, or closes it if it is open.
    pub fn toggle_panel(&self, cx: &mut App, tab: Tab) {
        let was_open = is_open::<Panel>(cx);
        Self::close_all(cx);
        if was_open {
            cx.hide();
        } else {
            self.open_panel(cx, tab, None);
        }
    }

    /// Opens the panel on a tab, even if it is open.
    pub fn show_panel(&self, cx: &mut App, tab: Tab) {
        Self::close_all(cx);
        self.open_panel(cx, tab, None);
    }

    /// Opens the panel on the form for a to-do.
    pub fn edit_todo(&self, cx: &mut App, id: Uuid) {
        Self::close_all(cx);
        self.open_panel(cx, Tab::Today, Some(Edit::Todo(id)));
    }

    /// Opens the panel on the form for a tracked task.
    pub fn edit_task(&self, cx: &mut App, id: Uuid) {
        Self::close_all(cx);
        self.open_panel(cx, Tab::Today, Some(Edit::Task(id)));
    }

    /// Opens the launcher in the upper middle of the screen, or closes it.
    pub fn toggle_launcher(&self, cx: &mut App) {
        // The shortcut does nothing until the first run is over, or it would
        // close the steps.
        if !self.store.read(cx).welcomed() {
            return;
        }
        let was_open = is_open::<Launcher>(cx);
        Self::close_all(cx);
        if was_open {
            cx.hide();
            return;
        }
        let x = (screen_width(cx) - launcher::width()) / 2.;
        self.open_launcher(cx, point(px(x), px(160.)));
    }

    /// Opens the launcher with its top left corner at `origin`.
    pub fn open_launcher(&self, cx: &mut App, origin: Point<Pixels>) {
        let store = self.store.clone();
        if !store.read(cx).welcomed() {
            return;
        }
        let height = launcher::opening_height(store.read(cx));
        let bounds =
            Bounds::new(origin, size(px(launcher::width()), px(height)));
        open(
            cx,
            bounds,
            move |window, cx| cx.new(|cx| Launcher::new(store, window, cx)),
            |_, _, _| {},
        );
    }

    /// Closes a window the user is done with, and hands the focus back to the
    /// application that had it. A window that closes to make room for
    /// another one does not do this, and neither does one closed by a click
    /// elsewhere, which has moved the focus already.
    pub fn dismiss(window: &mut Window, cx: &mut App) {
        window.remove_window();
        cx.hide();
    }

    /// Closes the panel and the launcher, if they are open.
    pub fn close_all(cx: &mut App) {
        close::<Panel>(cx);
        close::<Launcher>(cx);
    }

    /// Resizes the open windows to the current scale.
    pub fn resize_all(cx: &mut App) {
        resize::<Panel>(cx);
        resize::<Launcher>(cx);
    }

    fn open_panel(&self, cx: &mut App, tab: Tab, edit: Option<Edit>) {
        let store = self.store.clone();
        let screen = screen_width(cx);
        let widest = screen - EDGE - panel::width();
        // Centred under the tray icon, but never past the ends of the
        // screen. With no icon to go by, at the right end, where the tray is.
        let icon = self.tray.tray_rect();
        let x = icon.map_or(widest, |icon| {
            (icon.x + icon.width / 2. - panel::width() / 2.).clamp(EDGE, widest)
        });
        let y = icon.map_or(32., |icon| icon.y + icon.height) + GAP;
        open_panel_at(cx, point(px(x), px(y)), edit, move |cx| {
            Panel::on(store, tab, cx)
        });
    }
}

fn open_panel_at(
    cx: &mut App,
    origin: Point<Pixels>,
    edit: Option<Edit>,
    build: impl FnOnce(&mut Context<Panel>) -> Panel + 'static,
) {
    let bounds =
        Bounds::new(origin, size(px(panel::width()), px(panel::height())));
    open(
        cx,
        bounds,
        move |_, cx| cx.new(build),
        move |view, window, cx| match edit {
            Some(Edit::Todo(id)) => {
                view.update(cx, |panel, cx| panel.edit_todo(id, window, cx))
            }
            Some(Edit::Task(id)) => {
                view.update(cx, |panel, cx| panel.edit_task(id, window, cx))
            }
            None => {}
        },
    );
}

/// Opens a popup. `build` makes its view, and `then` runs once it has the
/// keyboard.
fn open<V: Popup + 'static>(
    cx: &mut App,
    bounds: Bounds<Pixels>,
    build: impl FnOnce(&mut Window, &mut App) -> Entity<V> + 'static,
    then: impl FnOnce(&Entity<V>, &mut Window, &mut App) + 'static,
) {
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: None,
        kind: WindowKind::PopUp,
        is_resizable: false,
        is_movable: false,
        is_minimizable: false,
        ..Default::default()
    };
    cx.open_window(options, move |window, cx| {
        let view = build(window, cx);
        close_when_clicked_away(&view, window, cx);
        let focus = view.read(cx).focus();
        window.focus(&focus, cx);
        then(&view, window, cx);
        view
    })
    .detach_and_log_err(cx);
    cx.activate(true);
}

/// Closes the window once it has been active and then stops being, which is
/// the user clicking elsewhere.
fn close_when_clicked_away<V: 'static>(
    view: &Entity<V>,
    window: &mut Window,
    cx: &mut App,
) {
    view.update(cx, |_, cx: &mut Context<V>| {
        // A window is told it is inactive while it is still being activated,
        // so it only counts once it has been active.
        let mut was_active = false;
        cx.observe_window_activation(window, move |_, window, _| {
            if window.is_window_active() {
                was_active = true;
            } else if was_active {
                window.remove_window();
            }
        })
        .detach();
    });
}

fn is_open<V: 'static>(cx: &App) -> bool {
    cx.windows()
        .iter()
        .any(|window| window.downcast::<V>().is_some())
}

fn close<V: Popup + 'static>(cx: &mut App) {
    for window in cx.windows() {
        if let Some(window) = window.downcast::<V>() {
            let _ = window.update(cx, |_, window, _| window.remove_window());
        }
    }
}

fn resize<V: Popup + 'static>(cx: &mut App) {
    for window in cx.windows() {
        if let Some(window) = window.downcast::<V>() {
            let _ = window.update(cx, |view, window, cx| {
                view.resize(window, cx);
            });
        }
    }
}

fn screen_width(cx: &App) -> f32 {
    cx.primary_display()
        .map(|display| f32::from(display.bounds().size.width))
        .unwrap_or(1440.)
}
