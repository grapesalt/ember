//! Messages that float over the screen.

use gpui::{Div, FontWeight, div, prelude::*};

use super::controls::Handler;
use crate::scale::px;
use crate::theme::Theme;

/// Says what was deleted and offers to bring it back.
pub fn undo(theme: Theme, message: String, on_undo: Handler) -> Div {
    // Over the screen, not in the layout, so nothing moves when it shows.
    div()
        .absolute()
        .bottom_0()
        .left_0()
        .right_0()
        .p(px(14.))
        .child(
            div()
                // Whatever is under the bar must not also be clicked.
                .occlude()
                .flex()
                .items_center()
                .justify_between()
                .px(px(18.))
                .py(px(12.))
                .rounded(px(8.))
                .bg(theme.bg)
                .border_1()
                .border_color(theme.line)
                .text_size(px(13.))
                .child(div().child(message))
                .child(
                    div()
                        .id("undo")
                        .cursor_pointer()
                        .font_weight(FontWeight::MEDIUM)
                        .child("Undo")
                        .on_click(on_undo),
                ),
        )
}

/// Says something that needs no answer.
pub fn notice(theme: Theme, message: String) -> Div {
    div()
        .absolute()
        .bottom_0()
        .left_0()
        .right_0()
        .p(px(14.))
        .child(
            div()
                .occlude()
                .px(px(18.))
                .py(px(12.))
                .rounded(px(8.))
                .bg(theme.bg)
                .border_1()
                .border_color(theme.line)
                .text_size(px(13.))
                .child(message),
        )
}
