//! A to-do in a list, the same on every screen that lists them.

use gpui::{App, MouseDownEvent, Stateful, Window, div, prelude::*};

use super::controls::Handler;
use super::marks::{priority_dot, ring};
use crate::scale::px;
use crate::theme::Theme;

/// What a right click on a row runs.
pub type RightClick = Box<dyn Fn(&MouseDownEvent, &mut Window, &mut App)>;

/// What a row shows, and what its clicks do.
pub struct TodoRow {
    /// Names the list, so that ids do not repeat between lists.
    pub list: &'static str,
    pub index: usize,
    pub title: String,
    /// A muted line under the title.
    pub note: Option<String>,
    /// At the right, after the priority dot.
    pub right: String,
    pub priority: ember_core::Priority,
    /// Strikes the title, and has no priority dot.
    pub done: bool,
    /// Draws the ring and the right text in the accent.
    pub due: bool,
    /// A click on the row.
    pub on_click: Handler,
    /// A click on the ring, if it does something other than the row.
    pub on_ring: Option<Handler>,
    /// A right click.
    pub on_menu: RightClick,
}

pub fn todo_row(theme: Theme, row: TodoRow) -> Stateful<gpui::Div> {
    let TodoRow {
        list,
        index,
        title,
        note,
        right,
        priority,
        done,
        due,
        on_click,
        on_ring,
        on_menu,
    } = row;
    let mark = ring(theme, done, due);
    let body = div()
        .id((list, index))
        .flex_1()
        .flex()
        .items_center()
        .justify_between()
        .cursor_pointer()
        .child(
            div()
                .flex()
                .flex_col()
                .child(
                    div()
                        .text_size(px(13.))
                        .when(done, |title| {
                            title.text_color(theme.mute).line_through()
                        })
                        .child(title),
                )
                .children(note.map(|note| {
                    div().text_size(px(11.)).text_color(theme.mute).child(note)
                })),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(9.))
                .text_size(px(12.))
                .text_color(if due { theme.accent } else { theme.mute })
                .when(!done, |right| right.child(priority_dot(theme, priority)))
                .child(right),
        );
    let row = div()
        .id(("row", index))
        .flex_none()
        .min_h(px(50.))
        .flex()
        .items_center()
        .gap(px(13.))
        .on_mouse_down(gpui::MouseButton::Right, on_menu);
    // The ring has its own click, or it is part of the row.
    match on_ring {
        Some(on_ring) => row
            .child(
                div()
                    .id(("ring", index))
                    .cursor_pointer()
                    .on_click(on_ring)
                    .child(mark),
            )
            .child(body.on_click(on_click)),
        None => row
            .cursor_pointer()
            .on_click(on_click)
            .child(mark)
            .child(body),
    }
}
