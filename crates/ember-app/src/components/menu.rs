//! The menu that a right click opens.

use std::rc::Rc;

use gpui::{
    App, Div, MouseDownEvent, Pixels, Point, Stateful, Window, div, prelude::*,
};

use super::controls::Handler;
use crate::scale::px;
use crate::theme::Theme;

/// One choice of a menu.
pub struct Choice {
    pub label: &'static str,
    /// Whether it deletes something, which is drawn in red.
    pub danger: bool,
    pub on_click: Handler,
}

/// A menu with its top left corner at `at`, which is where the right click
/// was. The caller draws it over a layer that closes it when clicked.
pub fn menu(
    theme: Theme,
    at: Point<Pixels>,
    choices: Vec<Choice>,
) -> Stateful<Div> {
    div()
        .id("context-menu")
        .absolute()
        .left(at.x)
        .top(at.y)
        .w(px(MENU_WIDTH))
        .flex()
        .flex_col()
        .p(px(5.))
        .rounded(px(10.))
        .border_1()
        .border_color(theme.line)
        .bg(theme.bg)
        .shadow_md()
        // So that clicking a choice does not also close the menu first.
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
            cx.stop_propagation()
        })
        .text_size(px(13.))
        .children(choices.into_iter().enumerate().map(|(index, choice)| {
            div()
                .id(("choice", index))
                .px(px(12.))
                .h(px(34.))
                .flex()
                .items_center()
                .rounded(px(6.))
                .cursor_pointer()
                .text_color(if choice.danger {
                    theme.danger
                } else {
                    theme.fg
                })
                .hover(|item| item.bg(theme.soft))
                .on_click(choice.on_click)
                .child(choice.label)
        }))
}

/// The width of a menu in points, and the height of one choice with its
/// spacing, for keeping a menu inside the window.
pub const MENU_WIDTH: f32 = 180.;
pub const CHOICE_HEIGHT: f32 = 34.;

/// What closes a menu: a click anywhere outside it.
pub type CloseMenu = Rc<dyn Fn(&MouseDownEvent, &mut Window, &mut App)>;

/// A menu over a layer that covers the window and closes it when clicked.
pub fn menu_layer(
    theme: Theme,
    at: Point<Pixels>,
    choices: Vec<Choice>,
    close: CloseMenu,
) -> Div {
    let (left, right) = (close.clone(), close);
    div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .occlude()
        .on_mouse_down(gpui::MouseButton::Left, move |event, window, cx| {
            left(event, window, cx)
        })
        .on_mouse_down(gpui::MouseButton::Right, move |event, window, cx| {
            right(event, window, cx)
        })
        .child(menu(theme, at, choices))
}
