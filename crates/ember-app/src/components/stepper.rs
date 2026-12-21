//! Buttons that move a value, or move through months and weeks.

use gpui::{FontWeight, IntoElement, div, prelude::*};

use super::Handler;
use crate::scale::px;
use crate::theme::Theme;

/// A small arrow that steps through days, weeks or months. A step that is not
/// allowed is dimmed and does nothing.
pub fn nav(
    theme: Theme,
    id: &'static str,
    symbol: &'static str,
    on_click: Option<Handler>,
) -> impl IntoElement {
    let arrow = div()
        .id(id)
        .px(px(5.))
        .text_color(if on_click.is_some() {
            theme.fg
        } else {
            theme.mute.opacity(0.4)
        })
        .child(symbol);
    match on_click {
        Some(handler) => arrow.cursor_pointer().on_click(handler),
        None => arrow,
    }
}

/// A name between two arrows, for moving through months or weeks. `ids` are
/// the ids of the back and the forward arrow.
pub fn pager(
    theme: Theme,
    name: String,
    ids: (&'static str, &'static str),
    back: Handler,
    forward: Option<Handler>,
) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .px(px(7.))
        .child(nav(theme, ids.0, "‹", Some(back)))
        .child(
            div()
                .text_size(px(14.))
                .font_weight(FontWeight::MEDIUM)
                .child(name),
        )
        .child(nav(theme, ids.1, "›", forward))
}

/// A value with a button on each side to move it.
pub fn stepper(
    theme: Theme,
    id: &'static str,
    value: String,
    less: Handler,
    more: Handler,
) -> impl IntoElement {
    let step = |index: usize, label: &'static str, handler: Handler| {
        div()
            .id((id, index))
            .size(px(28.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(7.))
            .bg(theme.soft)
            .cursor_pointer()
            .on_click(handler)
            .child(label)
    };
    div()
        .flex()
        .items_center()
        .gap(px(10.))
        .child(step(0, "−", less))
        .child(div().w(px(70.)).flex().justify_center().child(value))
        .child(step(1, "+", more))
}
