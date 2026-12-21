//! Headings and labels.

use gpui::{Div, FontWeight, IntoElement, div, prelude::*};

use crate::scale::px;
use crate::theme::{SERIF, Theme};

/// The small muted name above a field.
pub fn label(theme: Theme, text: &'static str) -> Div {
    div()
        .text_size(px(12.))
        .text_color(theme.mute)
        .pb(px(7.))
        .child(text)
}

/// A heading the app says, in the serif.
pub fn heading(size: f32, text: impl IntoElement) -> Div {
    div()
        .font_family(SERIF)
        .font_weight(FontWeight::BOLD)
        .text_size(px(size))
        .child(text)
}
