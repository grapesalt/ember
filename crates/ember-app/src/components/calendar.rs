//! A month of days to pick one from.

use ember_core::Date;
use gpui::{IntoElement, div, prelude::*};
use jiff::Span;

use super::{Handler, Kind, button};
use crate::scale::px;
use crate::theme::Theme;

/// What the calendar shows, and what its clicks do.
pub struct Calendar<'a> {
    /// The first day of the month shown.
    pub first: Date,
    pub chosen: Option<Date>,
    pub today: Date,
    /// Days that cannot be picked.
    pub unavailable: &'a dyn Fn(Date) -> bool,
    /// Whether "No date" is offered.
    pub clearable: bool,
    /// Moves the month shown by some months.
    pub month: &'a dyn Fn(i64) -> Handler,
    /// Picks a day, or no day.
    pub pick: &'a dyn Fn(Option<Date>) -> Handler,
}

pub fn calendar(theme: Theme, calendar: Calendar) -> impl IntoElement + use<> {
    let Calendar {
        first,
        chosen,
        today,
        unavailable,
        clearable,
        month,
        pick,
    } = calendar;
    let lead =
        usize::try_from(first.weekday().to_monday_zero_offset()).unwrap_or(0);
    let days = usize::try_from(first.days_in_month()).unwrap_or(31);
    let cell = |id: usize| {
        div()
            .id(("day", id))
            .size(px(30.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(8.))
            .text_size(px(12.))
    };
    let arrow = |id: &'static str, text: &'static str, handler: Handler| {
        div()
            .id(id)
            .size(px(30.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(7.))
            .bg(theme.soft)
            .cursor_pointer()
            .on_click(handler)
            .child(text)
    };
    let weeks = (lead + days).div_ceil(7);
    div()
        .id("calendar")
        .occlude()
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
            cx.stop_propagation()
        })
        .w(px(7. * 30. + 16.))
        .p(px(8.))
        .flex()
        .flex_col()
        .gap(px(4.))
        .rounded(px(10.))
        .border_1()
        .border_color(theme.line)
        .bg(theme.bg)
        .text_color(theme.fg)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(arrow("previous-month", "‹", month(-1)))
                .child(
                    div()
                        .text_size(px(13.))
                        .child(first.strftime("%B %Y").to_string()),
                )
                .child(arrow("next-month", "›", month(1))),
        )
        .child(
            div().flex().children(
                ["M", "T", "W", "T", "F", "S", "S"]
                    .map(|name| cell(100).text_color(theme.mute).child(name)),
            ),
        )
        .children((0..weeks).map(|week| {
            div().flex().children(
                (0..7)
                    .map(move |column| {
                        let slot: usize = week * 7 + column;
                        (slot, slot.checked_sub(lead).filter(|day| *day < days))
                    })
                    .map(|(slot, day)| {
                        let Some(day) = day else {
                            return cell(slot).into_any_element();
                        };
                        let date = first
                            .checked_add(Span::new().days(day as i64))
                            .unwrap_or(first);
                        let selected = chosen == Some(date);
                        let passed = unavailable(date) && !selected;
                        cell(slot)
                            .when(passed, |cell| {
                                cell.text_color(theme.mute).opacity(0.4)
                            })
                            .when(!passed, |cell| {
                                cell.cursor_pointer()
                                    .when(selected, |cell| {
                                        cell.bg(theme.accent)
                                            .text_color(gpui::white())
                                    })
                                    .when(!selected && date == today, |cell| {
                                        cell.border_1()
                                            .border_color(theme.accent)
                                    })
                                    .when(!selected, |cell| {
                                        cell.hover(|cell| cell.bg(theme.soft))
                                    })
                                    .on_click(pick(Some(date)))
                            })
                            .child((day + 1).to_string())
                            .into_any_element()
                    }),
            )
        }))
        .child(
            div()
                .flex()
                .justify_between()
                .child(if clearable {
                    button(theme, "no-date", "No date", Kind::Quiet, pick(None))
                        .h(px(28.))
                        .into_any_element()
                } else {
                    div().into_any_element()
                })
                .child(
                    button(
                        theme,
                        "today",
                        "Today",
                        Kind::Secondary,
                        pick(Some(today)),
                    )
                    .h(px(28.)),
                ),
        )
}
