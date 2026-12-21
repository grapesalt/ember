//! The small round marks in front of a row.

use gpui::{Div, div, prelude::*};

use crate::scale::px;
use crate::theme::Theme;

/// The ring in front of a to-do. Filled when it is done.
pub fn ring(theme: Theme, done: bool, due: bool) -> Div {
    let ring = div()
        .size(px(17.))
        .flex_none()
        .rounded_full()
        .border_1()
        .border_color(if due { theme.accent } else { theme.mute });
    if done { ring.bg(theme.mute) } else { ring }
}

/// The orange circle with a tick, for a completed task in the stats.
pub fn tick(theme: Theme) -> Div {
    div()
        .size(px(17.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(theme.accent)
        .text_color(theme.on_accent)
        .text_size(px(9.))
        .child("✓")
}

/// A dot for a to-do that is to be done now or next, and nothing for later.
pub fn priority_dot(theme: Theme, priority: ember_core::Priority) -> Div {
    let dot = div().size(px(7.)).flex_none().rounded_full();
    match priority {
        ember_core::Priority::Now => dot.bg(theme.accent),
        ember_core::Priority::Next => dot.bg(theme.bar_secondary),
        ember_core::Priority::Later => dot.invisible(),
    }
}
