//! Buttons and the other things that are pressed.

use gpui::{
    App, ClickEvent, Div, FontWeight, Stateful, Window, div, prelude::*,
};

use crate::scale::px;
use crate::theme::Theme;

/// What a click runs. A `Context::listener` fits it.
pub type Handler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The one main action.
    Primary,
    Secondary,
    /// No fill, like Delete.
    Quiet,
    /// The main action when it cannot be undone.
    Danger,
}

pub fn button(
    theme: Theme,
    id: &'static str,
    label: &'static str,
    kind: Kind,
    on_click: Handler,
) -> Stateful<Div> {
    let button = div()
        .id(id)
        .h(px(37.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(9.))
        .text_size(px(12.))
        .cursor_pointer()
        .on_click(on_click);
    match kind {
        Kind::Primary => button
            .px(px(22.))
            .bg(theme.accent)
            .text_color(theme.on_accent)
            .font_weight(FontWeight::MEDIUM),
        Kind::Secondary => {
            button.px(px(22.)).bg(theme.soft).text_color(theme.fg)
        }
        Kind::Quiet => button.text_color(theme.mute),
        Kind::Danger => button
            .px(px(22.))
            .bg(theme.danger)
            .text_color(theme.on_accent)
            .font_weight(FontWeight::MEDIUM),
    }
    .child(label)
}

/// A track of options, one selected. `on_select` makes the handler for the
/// option at an index.
pub fn segmented(
    theme: Theme,
    id: &'static str,
    options: &[&'static str],
    selected: usize,
    on_select: impl Fn(usize) -> Handler,
) -> Div {
    div()
        .flex()
        .p(px(3.))
        .rounded(px(9.))
        .bg(theme.soft)
        .children(options.iter().enumerate().map(|(index, name)| {
            let on = index == selected;
            div()
                .id((id, index))
                .flex_1()
                .h(px(31.))
                .px(px(13.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(7.))
                .text_size(px(12.))
                .cursor_pointer()
                .when(on, |segment| segment.bg(theme.bg).text_color(theme.fg))
                .when(!on, |segment| segment.text_color(theme.mute))
                .on_click(on_select(index))
                .child(*name)
        }))
}

pub fn switch(
    theme: Theme,
    id: &'static str,
    on: bool,
    on_click: Handler,
) -> Stateful<Div> {
    div()
        .id(id)
        .w(px(40.))
        .h(px(24.))
        .p(px(3.))
        .flex()
        .items_center()
        .rounded_full()
        .cursor_pointer()
        .bg(if on { theme.accent } else { theme.mute })
        .when(on, |track| track.justify_end())
        .on_click(on_click)
        .child(div().size(px(18.)).rounded_full().bg(theme.on_accent))
}
