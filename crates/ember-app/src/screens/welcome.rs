//! The first run: a few steps, with the choices at the end.

use ember_platform::LoginItem;
use gpui::{Context, Div, FontWeight, Stateful, Window, div, prelude::*, svg};

use crate::components::{
    Handler, Kind, body, button, heading, label, plain, ring, segmented, switch,
};
use crate::format;
use crate::input::{Changed, TextInput};
use crate::panel::Panel;
use crate::scale::px;
use crate::store::Store;
use crate::theme::{Theme, ThemeMode};

/// How many steps there are.
pub const STEPS: usize = 5;

/// The step the first run is on.
pub fn view(
    theme: Theme,
    step: usize,
    panel: &Panel,
    store: &Store,
    cx: &Context<Panel>,
) -> Div {
    div()
        .size_full()
        .flex()
        .flex_col()
        .px(px(40.))
        .pt(px(36.))
        .pb(px(37.))
        .child(top(theme, step, cx))
        .child(match step {
            0 => intro(theme),
            1 => shortcut(theme, panel, store, cx),
            2 => plain_words(theme, panel, store, cx),
            3 => make_it_yours(theme, store, cx),
            _ => all_set(theme, store),
        })
        .child(div().flex_1())
        .when(step == 0, |view| {
            // Above the buttons, so they sit where they do on every step.
            view.child(
                label(theme, "No account. Your data stays on this device.")
                    .pb(px(0.))
                    .flex()
                    .justify_center(),
            )
        })
        .child(footer(theme, step, cx))
}

/// The dots, and a way out.
fn top(theme: Theme, step: usize, cx: &Context<Panel>) -> Div {
    let dots = (0..STEPS).map(|at| {
        div()
            .h(px(6.))
            .w(px(if at == step { 22. } else { 6. }))
            .rounded_full()
            .bg(if at == step {
                theme.accent
            } else if at < step {
                theme.line
            } else {
                theme.soft
            })
    });
    div()
        .h(px(24.))
        .flex()
        .items_center()
        .justify_between()
        .child(div().flex().items_center().gap(px(6.)).children(dots))
        .when(step > 0, |bar| {
            bar.child(
                body(theme, "Skip setup")
                    .id("skip-setup")
                    .cursor_pointer()
                    .on_click(
                        cx.listener(|panel, _, _, cx| panel.finish_welcome(cx)),
                    ),
            )
        })
}

/// Back, when there is somewhere to go back to, and the way on.
fn footer(theme: Theme, step: usize, cx: &Context<Panel>) -> Div {
    let go = |to: isize| -> Handler {
        Box::new(cx.listener(move |panel, _, window, cx| {
            let at = panel.welcome.unwrap_or(0) as isize + to;
            panel.welcome = Some(at.clamp(0, STEPS as isize - 1) as usize);
            panel.try_plain_words(window, cx);
            cx.notify();
        }))
    };
    let last = step + 1 == STEPS;
    let on = if last {
        button(
            theme,
            "done",
            "Start tracking",
            Kind::Primary,
            Box::new(cx.listener(|panel, _, _, cx| panel.finish_welcome(cx))),
        )
    } else {
        let name = if step == 0 { "Get started" } else { "Next" };
        button(theme, "next", name, Kind::Primary, go(1))
    };
    div().flex().flex_col().gap(px(15.)).pt(px(18.)).child(
        div()
            .flex()
            .gap(px(8.))
            .when(step > 0, |row| {
                row.child(
                    button(theme, "back", "Back", Kind::Secondary, go(-1))
                        .h(px(40.)),
                )
            })
            .child(on.flex_1().h(px(40.))),
    )
}

/// A title, with a line under it.
fn heading_of(theme: Theme, name: &'static str, line: String) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(13.))
        .pt(px(34.))
        .pb(px(26.))
        .child(heading(24., name))
        .child(body(theme, line))
}

fn intro(theme: Theme) -> Div {
    let item = |name: &'static str, line: &'static str| {
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .py(px(18.))
            .border_t_1()
            .border_color(theme.line)
            .child(plain(name))
            .child(label(theme, line))
    };
    div()
        .flex()
        .flex_col()
        .child(
            div().pt(px(30.)).child(
                svg()
                    .path("ember-mark.svg")
                    .size(px(59.))
                    .text_color(theme.accent),
            ),
        )
        .child(heading_of(
            theme,
            "Welcome to Ember",
            "Track time and tasks from your tray.".to_owned(),
        ))
        .child(item(
            "See where your day went",
            "Hours by day, week and month, all in one place.",
        ))
        .child(item(
            "Pick up where you left off",
            "If Ember quits or your Mac sleeps, add the time or start again.",
        ))
        .child(item(
            "Fix any entry later",
            "Edit, add or delete tracked time whenever you need.",
        ))
}

fn plain_words(
    theme: Theme,
    panel: &Panel,
    store: &Store,
    cx: &Context<Panel>,
) -> Div {
    let typed = panel
        .welcome_input
        .as_ref()
        .map(|input| input.read(cx).text().trim().to_owned())
        .unwrap_or_default();
    let example = |id: &'static str, text: &'static str| {
        plain(text)
            .id(id)
            .px(px(14.))
            .py(px(11.))
            .rounded(px(10.))
            .border_1()
            .border_color(theme.line)
            .cursor_pointer()
            .when(typed == text, |example| example.bg(theme.soft))
            .on_click(cx.listener(move |panel, _, _, cx| {
                if let Some(input) = &panel.welcome_input {
                    input.update(cx, |input, cx| input.set_text(text, cx));
                }
            }))
    };
    let parsed = store.parse(&typed);
    let understood = if typed.is_empty() {
        div().child(body(theme, "Type something above."))
    } else if parsed.is_todo() {
        let when = Store::parsed_due(&parsed).unwrap_or_default();
        div()
            .flex()
            .items_center()
            .gap(px(14.))
            .child(ring(theme, false, false))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        plain(parsed.title.clone())
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .font_weight(FontWeight::MEDIUM),
                    )
                    .child(
                        label(
                            theme,
                            Store::parsed_repeat(&parsed)
                                .unwrap_or_else(|| "Once".to_owned()),
                        )
                        .pb(px(0.)),
                    ),
            )
            .child(
                label(theme, when)
                    .pb(px(0.))
                    .flex_none()
                    .whitespace_nowrap(),
            )
    } else {
        div().flex().items_center().gap(px(14.)).child(
            plain(format!("Start “{typed}”"))
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .font_weight(FontWeight::MEDIUM),
        )
    };
    div()
        .flex()
        .flex_col()
        .child(heading_of(
            theme,
            "Plan in plain words",
            "Type when something should happen and Ember schedules it. No pickers, no forms. Try it out here."
                .to_owned(),
        ))
        .child(
            div()
                .px(px(14.))
                .py(px(12.))
                .rounded(px(10.))
                .border_1()
                .border_color(theme.line)
                .children(panel.welcome_input.clone()),
        )
        .child(label(
                theme,
                if typed.is_empty() {
                    "Ember understood"
                } else if parsed.is_todo() {
                    "Ember will start a to-do"
                } else {
                    "Ember will start a task"
                },
            )
            .pt(px(14.)))
        .child(
            div()
                .px(px(14.))
                .py(px(14.))
                .rounded(px(10.))
                .bg(theme.soft)
                .child(understood),
        )
        .child(label(theme, "Examples").pt(px(18.)))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(example("try-jog", "jog every day at 5pm"))
                .child(example(
                    "try-review",
                    "review pull requests tomorrow 10am",
                ))
                ,
        )
}

impl Panel {
    /// Makes the box the plain words step is tried in, the first time it is
    /// needed.
    pub fn try_plain_words(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.welcome != Some(2) || self.welcome_input.is_some() {
            return;
        }
        let theme = self.theme(window, cx);
        let input = cx.new(|cx| TextInput::new(cx, theme, 13., "Type a to-do"));
        input
            .update(cx, |input, cx| input.set_text("jog every day at 5pm", cx));
        cx.subscribe(&input, |_, _, _: &Changed, cx| cx.notify())
            .detach();
        self.welcome_input = Some(input);
    }
}

/// A setting, with what it does under its name and a control on the right.
fn setting(
    theme: Theme,
    name: &'static str,
    line: &'static str,
    control: impl IntoElement,
) -> Div {
    div()
        .py(px(16.))
        .border_b_1()
        .border_color(theme.line)
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(3.))
                .child(plain(name))
                .child(label(theme, line).pb(px(0.))),
        )
        .child(control)
}

fn make_it_yours(theme: Theme, store: &Store, cx: &Context<Panel>) -> Div {
    let notifications = store.notifications;
    let login = store.open_at_login == LoginItem::On;
    let asleep = store.pause_when_asleep;
    let flag = |id: &'static str, name: &'static str, on: bool| {
        switch(
            theme,
            id,
            on,
            Box::new(cx.listener(move |panel, _, _, cx| {
                panel
                    .store
                    .update(cx, |store, cx| store.set_flag(name, !on, cx));
            })),
        )
    };
    div()
        .flex()
        .flex_col()
        .child(heading_of(
            theme,
            "Make it yours",
            "Pick how Ember looks and behaves. Everything stays on this device."
                .to_owned(),
        ))
        .child(
            div()
                .py(px(14.))
                .border_b_1()
                .border_color(theme.line)
                .flex()
                .items_center()
                .justify_between()
                .child(plain("Theme"))
                .child(segmented(
                    theme,
                    "welcome-theme",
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
        .child(setting(
            theme,
            "Notifications",
            "Reminders when a task is due",
            flag("welcome-notifications", "notifications", notifications),
        ))
        .child(setting(
            theme,
            "Open at login",
            "Ember is ready when you start work",
            switch(
                theme,
                "welcome-open-at-login",
                login,
                Box::new(cx.listener(move |panel, _, _, cx| {
                    panel.store.update(cx, |store, cx| {
                        store.set_open_at_login(!login, cx)
                    });
                })),
            ),
        ))
        .child(setting(
            theme,
            "Pause when asleep",
            "No time tracked while the computer sleeps",
            flag("welcome-pause", "pause_when_asleep", asleep),
        ))
        .child(
            label(theme, "You can change all of this later in Settings.")
                .pt(px(16.)),
        )
}

fn all_set(theme: Theme, store: &Store) -> Div {
    let on = |on: bool| if on { "On" } else { "Off" };
    let line = |name: &'static str, value: String| {
        div()
            .py(px(15.))
            .border_b_1()
            .border_color(theme.line)
            .flex()
            .items_center()
            .gap(px(14.))
            .child(div().text_color(theme.accent).child("✓"))
            .child(plain(name).flex_1())
            .child(body(theme, value))
    };
    div()
        .flex()
        .flex_col()
        .child(heading_of(
            theme,
            "You are all set",
            "Ember keeps running quietly. Click it whenever you want to see your day."
                .to_owned(),
        ))
        .child(
            div()
                .px(px(18.))
                .rounded(px(14.))
                .bg(theme.soft)
                .child(line(
                    "Launcher shortcut",
                    format::shortcut(&store.launcher_key),
                ))
                .child(line(
                    "Theme",
                    match store.theme {
                        ThemeMode::System => "System",
                        ThemeMode::Light => "Light",
                        ThemeMode::Dark => "Dark",
                    }
                    .to_owned(),
                ))
                .child(line("Notifications", on(store.notifications).to_owned()))
                .child(line(
                    "Open at login",
                    on(store.open_at_login == LoginItem::On).to_owned(),
                )),
        )
}

/// The shortcut as a key cap, which records a new one when it is clicked.
fn key(
    theme: Theme,
    panel: &Panel,
    store: &Store,
    cx: &Context<Panel>,
) -> Stateful<Div> {
    let text = if panel.recording {
        "Press the new shortcut".to_owned()
    } else {
        format::shortcut(&store.launcher_key)
    };
    plain(text)
        .id("welcome-shortcut")
        .px(px(14.))
        .py(px(9.))
        .rounded(px(9.))
        .bg(theme.bg)
        .border_1()
        .border_color(if panel.recording {
            theme.accent
        } else {
            theme.line
        })
        .cursor_pointer()
        .on_click(cx.listener(|panel, _, window: &mut Window, cx| {
            panel.recording = true;
            panel.hotkey_error = None;
            window.focus(&panel.focus, cx);
            cx.notify();
        }))
}

fn shortcut(
    theme: Theme,
    panel: &Panel,
    store: &Store,
    cx: &Context<Panel>,
) -> Div {
    div()
        .flex()
        .flex_col()
        .child(heading_of(
            theme,
            "Open it from anywhere",
            format!(
                "Press {} from any app and a launcher like this opens. Type a task and press Enter, and the timer starts. Click the shortcut to change it.",
                format::shortcut(&store.launcher_key)
            ),
        ))
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(22.))
                .child(mock_launcher(theme))
                .child(key(theme, panel, store, cx)),
        )
        .children(panel.hotkey_error.clone().map(|error| {
            label(theme, "").child(error).text_color(theme.accent).pt(px(12.))
        }))
}

/// The launcher, as a picture of it, with the real one's sizes.
fn mock_launcher(theme: Theme) -> Div {
    div()
        .w_full()
        .rounded(px(15.))
        .shadow_md()
        .bg(theme.bg)
        .border_1()
        .border_color(theme.line)
        .overflow_hidden()
        .child(
            div()
                .px(px(28.))
                .py(px(31.))
                .flex()
                .items_center()
                .child(plain("Write design doc"))
                .child(div().ml(px(2.)).w(px(2.)).h(px(16.)).bg(theme.accent)),
        )
        .child(
            div()
                .py(px(6.))
                .border_t_1()
                .border_color(theme.line)
                .child(
                    div()
                        .h(px(46.))
                        .mx(px(13.))
                        .px(px(15.))
                        .flex()
                        .items_center()
                        .justify_between()
                        .rounded(px(7.))
                        .bg(theme.soft)
                        .font_weight(FontWeight::MEDIUM)
                        .child(plain("Start “Write design doc”"))
                        .child(body(theme, "↵")),
                ),
        )
        .child(
            div()
                .flex()
                .justify_between()
                .px(px(28.))
                .py(px(15.))
                .border_t_1()
                .border_color(theme.line)
                .child(label(theme, "Type / for commands").pb(px(0.)))
                .child(label(theme, "esc to close").pb(px(0.))),
        )
}
