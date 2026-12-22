//! Settings: the few things worth changing.

use std::time::Duration;

use ember_platform::LoginItem;
use gpui::{Context, IntoElement, div, prelude::*};

use crate::components::{
    Handler, Kind, button, heading, segmented, stepper, switch,
};
use crate::format;
use crate::panel::Panel;
use crate::scale::px;
use crate::store::Store;
use crate::theme::{Theme, ThemeMode};

pub fn view(
    theme: Theme,
    panel: &Panel,
    store: &Store,
    cx: &Context<Panel>,
) -> impl IntoElement {
    let row = || {
        div()
            .flex_none()
            .min_h(px(62.))
            .flex()
            .items_center()
            .justify_between()
            .border_b_1()
            .border_color(theme.line)
            .text_size(px(13.))
    };
    // A switch for a setting the store keeps.
    let setting = |name: &'static str, on: bool| {
        switch(
            theme,
            name,
            on,
            Box::new(cx.listener(move |panel, _, _, cx| {
                panel
                    .store
                    .update(cx, |store, cx| store.set_flag(name, !on, cx));
            })),
        )
    };
    div()
        .id("settings")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .px(px(36.))
        .pt(px(8.))
        .child(
            row().child("Launcher shortcut").child(
                div()
                    .id("shortcut")
                    .px(px(13.))
                    .py(px(7.))
                    .rounded(px(7.))
                    .border_1()
                    .border_color(if panel.recording {
                        theme.accent
                    } else {
                        theme.line
                    })
                    .bg(theme.soft)
                    .text_size(px(12.))
                    .cursor_pointer()
                    .on_click(cx.listener(|panel, _, window, cx| {
                        panel.recording = true;
                        panel.hotkey_error = None;
                        window.focus(&panel.focus, cx);
                        cx.notify();
                    }))
                    .child(if panel.recording {
                        "Press the new shortcut".to_owned()
                    } else {
                        format::shortcut(&store.launcher_key)
                    }),
            ),
        )
        .children(panel.hotkey_error.clone().map(|error| {
            div()
                .py(px(8.))
                .text_size(px(12.))
                .text_color(theme.accent)
                .child(error)
        }))
        .child(row().child("Interface size").child(stepper(
            theme,
            "scale",
            format!("{}%", (crate::scale::get() * 100.).round()),
            size_handler(cx, -0.1),
            size_handler(cx, 0.1),
        )))
        .child(
            row().child("Theme").child(segmented(
                theme,
                "theme",
                &["System", "Light", "Dark"],
                ThemeMode::ALL
                    .iter()
                    .position(|mode| *mode == store.theme)
                    .unwrap_or(0),
                |index| {
                    Box::new(cx.listener(move |panel, _, _, cx| {
                        panel.store.update(cx, |store, cx| {
                            store.set_theme(ThemeMode::ALL[index], cx)
                        });
                    }))
                },
            )),
        )
        .child(
            row()
                .child("Move missed tasks")
                .child(setting("move_missed", store.move_missed)),
        )
        .child(
            row()
                .child("Notifications")
                .child(setting("notifications", store.notifications)),
        )
        .child(
            row()
                .child("Resume the last task")
                .child(setting("resume_last", store.resume_last)),
        )
        .child(
            row()
                .child("Pause when asleep")
                .child(setting("pause_when_asleep", store.pause_when_asleep)),
        )
        .child(row().child("Open at login").child(switch(
            theme,
            "open-at-login",
            store.open_at_login == LoginItem::On,
            Box::new(cx.listener(|panel, _, _, cx| {
                panel.store.update(cx, |store, cx| {
                    let on = store.open_at_login != LoginItem::On;
                    store.set_open_at_login(on, cx)
                });
            })),
        )))
        .child(section(theme, "Reminders"))
        .child(row().child("Remind after a task runs").child(stepper(
            theme,
            "after",
            minutes_text(store.settings.reminder_after),
            Box::new(cx.listener(|panel, _, _, cx| {
                panel
                    .store
                    .update(cx, |store, cx| store.step_reminder_after(-30, cx));
            })),
            Box::new(cx.listener(|panel, _, _, cx| {
                panel
                    .store
                    .update(cx, |store, cx| store.step_reminder_after(30, cx));
            })),
        )))
        .child(row().child("Remind before a to-do").child(stepper(
            theme,
            "before",
            minutes_text(store.settings.remind_before),
            Box::new(cx.listener(|panel, _, _, cx| {
                panel
                    .store
                    .update(cx, |store, cx| store.step_remind_before(-5, cx));
            })),
            Box::new(cx.listener(|panel, _, _, cx| {
                panel
                    .store
                    .update(cx, |store, cx| store.step_remind_before(5, cx));
            })),
        )))
        .child(row().child("Tell me when to-dos move").child(switch(
            theme,
            "notify-deferred",
            store.settings.notify_deferred,
            Box::new(cx.listener(|panel, _, _, cx| {
                panel.store.update(cx, |store, cx| {
                    let on = !store.settings.notify_deferred;
                    store.set_notify_deferred(on, cx)
                });
            })),
        )))
        .child(section(theme, "Active hours"))
        .child(row().child("Limit moved to-dos to").child(switch(
            theme,
            "limit-hours",
            store.settings.active_hours.is_some(),
            Box::new(cx.listener(|panel, _, _, cx| {
                panel.store.update(cx, |store, cx| {
                    let on = store.settings.active_hours.is_none();
                    store.limit_hours(on, cx)
                });
            })),
        )))
        .children(store.settings.active_hours.map(|hours| {
            div()
                .flex_none()
                .child(row().child("Day starts").child(stepper(
                    theme,
                    "start",
                    format::time(hours.start),
                    hours_handler(cx, true, -30),
                    hours_handler(cx, true, 30),
                )))
                .child(row().child("Day ends").child(stepper(
                    theme,
                    "end",
                    format::time(hours.end),
                    hours_handler(cx, false, -30),
                    hours_handler(cx, false, 30),
                )))
        }))
        .children(store.settings_error.clone().map(|error| {
            div()
                .flex_none()
                .py(px(8.))
                .text_size(px(12.))
                .text_color(theme.accent)
                .child(error)
        }))
        .child(row().child("Export your data").child(button(
            theme,
            "export",
            "Export",
            Kind::Secondary,
            Box::new(cx.listener(|panel, _, _, cx| {
                panel.store.update(cx, |store, cx| store.export(cx));
            })),
        )))
        .child(row().child("Delete all data").child(button(
            theme,
            "delete-all",
            "Delete…",
            Kind::Quiet,
            Box::new(cx.listener(|panel, _, _, cx| {
                panel.confirm_delete = true;
                cx.notify();
            })),
        )))
        .children(store.note.clone().map(|note| {
            div()
                .pt(px(10.))
                .text_size(px(11.))
                .text_color(theme.mute)
                .child(note)
        }))
        .child(
            div()
                .py(px(22.))
                .flex()
                .justify_center()
                .text_size(px(12.))
                .text_color(theme.mute)
                .child("No account. Your data stays on this device."),
        )
}

/// How long a reminder delay is, or that it is off.
fn minutes_text(delay: Option<Duration>) -> String {
    delay.map_or("Off".to_owned(), |delay| {
        format::duration(delay.as_secs() as i64)
    })
}

/// Makes the interface bigger or smaller when clicked.
fn size_handler(cx: &Context<Panel>, by: f32) -> Handler {
    Box::new(cx.listener(move |panel, _, _, cx| {
        panel.store.update(cx, |store, cx| {
            store.set_scale(crate::scale::get() + by, cx)
        });
        cx.defer(crate::windows::Windows::resize_all);
    }))
}

/// Moves the active hours when clicked.
fn hours_handler(cx: &Context<Panel>, start: bool, minutes: i64) -> Handler {
    Box::new(cx.listener(move |panel, _, _, cx| {
        panel
            .store
            .update(cx, |store, cx| store.shift_hours(start, minutes, cx));
    }))
}

/// The small muted name above a group of settings.
fn section(theme: Theme, name: &'static str) -> impl IntoElement {
    div()
        .flex_none()
        .pt(px(22.))
        .pb(px(2.))
        .text_color(theme.mute)
        .child(heading(13., name))
}
