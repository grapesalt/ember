//! The first run.

use gpui::{Context, IntoElement, div, prelude::*, svg};

use crate::components::{Kind, button, heading};
use crate::panel::Panel;
use crate::scale::px;
use crate::theme::Theme;

pub fn view(theme: Theme, cx: &Context<Panel>) -> impl IntoElement {
    let step = |title: &'static str, body: &'static str| {
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .py(px(18.))
            .border_t_1()
            .border_color(theme.line)
            .child(div().text_size(px(14.)).child(title))
            .child(div().text_size(px(13.)).text_color(theme.mute).child(body))
    };
    div()
        .size_full()
        .flex()
        .flex_col()
        .px(px(40.))
        .pt(px(44.))
        .pb(px(37.))
        .child(
            svg()
                .path("ember-mark.svg")
                .size(px(59.))
                .text_color(theme.accent),
        )
        .child(div().pt(px(29.)).child(heading(28., "Welcome to Ember")))
        .child(
            div()
                .pt(px(13.))
                .pb(px(26.))
                .text_size(px(14.))
                .text_color(theme.mute)
                .child("Track time and tasks from your tray."),
        )
        .child(step(
            "Press ⌥⌘ Enter from any app",
            "The launcher opens right where you are.",
        ))
        .child(step("Type a task, press Enter", "The timer starts."))
        .child(div().flex_1())
        .child(
            button(
                theme,
                "get-started",
                "Get started",
                Kind::Primary,
                Box::new(cx.listener(|panel, _, _, cx| {
                    panel.welcome = false;
                    panel.store.update(cx, |store, _| store.finish_welcome());
                    cx.notify();
                })),
            )
            .w_full()
            .h(px(40.)),
        )
        .child(
            div()
                .pt(px(15.))
                .flex()
                .justify_center()
                .text_size(px(12.))
                .text_color(theme.mute)
                .child("No account. Your data stays on this device."),
        )
}
