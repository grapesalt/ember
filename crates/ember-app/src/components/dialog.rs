//! Questions that cover the window.

use gpui::{Div, div, prelude::*};

use super::controls::{Handler, Kind, button};
use super::text::heading;
use crate::scale::px;
use crate::theme::Theme;

/// One answer to a question, besides cancelling.
pub struct Answer {
    pub id: &'static str,
    pub label: &'static str,
    pub kind: Kind,
    pub on_click: Handler,
}

/// A question with a Cancel and the answers. `cancel` closes it.
pub fn confirm(
    theme: Theme,
    title: &'static str,
    message: &'static str,
    cancel: Handler,
    answers: Vec<Answer>,
) -> Div {
    dialog(
        theme,
        title,
        message,
        div()
            .flex()
            .gap(px(10.))
            .child(button(theme, "cancel", "Cancel", Kind::Secondary, cancel))
            .children(answers.into_iter().map(|answer| {
                button(
                    theme,
                    answer.id,
                    answer.label,
                    answer.kind,
                    answer.on_click,
                )
            })),
    )
}

/// A question over the whole window, which is dimmed behind it. `buttons`
/// are the answers. Nothing behind it can be clicked.
fn dialog(
    theme: Theme,
    title: &'static str,
    message: &'static str,
    buttons: impl IntoElement,
) -> Div {
    div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .occlude()
        .flex()
        .items_center()
        .justify_center()
        .bg(gpui::black().opacity(0.5))
        .child(
            div()
                .w(px(360.))
                .flex()
                .flex_col()
                .gap(px(8.))
                .p(px(24.))
                .rounded(px(14.))
                .border_1()
                .border_color(theme.line)
                .bg(theme.bg)
                .text_color(theme.fg)
                .child(heading(17., title))
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(theme.mute)
                        .child(message),
                )
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap(px(10.))
                        .pt(px(14.))
                        .child(buttons),
                ),
        )
}
