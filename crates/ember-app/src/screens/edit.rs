//! Editing a task, and editing a tracked time.

use ember_core::Date;
use gpui::{Context, IntoElement, deferred, div, prelude::*};
use jiff::Span;

use std::rc::Rc;

use crate::components::{
    Bound, Calendar, Clock, Dial, Handler, Kind, button, calendar, heading,
    label, segmented,
};
use crate::format;
use crate::input::TextInput;
use crate::panel::{Field, Form, Panel};
use crate::scale::px;
use crate::theme::Theme;

const REPEAT: [&str; 4] = ["Never", "Daily", "Weekly", "Monthly"];
const PRIORITY: [&str; 3] = ["Now", "Next", "Later"];

/// The form for a to-do, or for the time of a tracked task.
pub fn task(
    theme: Theme,
    panel: &Panel,
    cx: &Context<Panel>,
) -> impl IntoElement {
    let Some(edit) = panel.form.as_ref() else {
        return div();
    };
    let id = edit.id;
    let (today, now) = {
        let store = panel.store.read(cx);
        (store.today(), store.clock_now())
    };
    let bound = (edit.date.unwrap_or(today) == today).then_some(Bound {
        now,
        latest: edit.task,
    });
    let boxed = |input: &gpui::Entity<TextInput>| {
        div()
            .h(px(37.))
            .px(px(15.))
            .flex()
            .items_center()
            .rounded(px(9.))
            .border_1()
            .border_color(theme.line)
            .child(input.clone())
    };
    let times =
        if edit.task {
            div()
                .flex()
                .gap(px(14.))
                .child(
                    div()
                        .flex_1()
                        .child(label(theme, "Date"))
                        .child(date_picker(theme, edit, today, cx)),
                )
                .child(
                    div().w(px(92.)).child(label(theme, "Start")).child(
                        time_picker(theme, edit, Field::Start, bound, cx),
                    ),
                )
                .child(
                    div()
                        .w(px(92.))
                        .child(label(theme, "End"))
                        .child(time_picker(theme, edit, Field::End, bound, cx)),
                )
        } else {
            div()
                .flex()
                .gap(px(22.))
                .child(
                    div()
                        .flex_1()
                        .child(label(theme, "Date"))
                        .child(date_picker(theme, edit, today, cx)),
                )
                .child(
                    div().flex_1().child(label(theme, "Time")).child(
                        time_picker(theme, edit, Field::Start, bound, cx),
                    ),
                )
        };
    form(theme, cx)
        // A click anywhere else closes the calendar and the clock, and what
        // was picked stays.
        .on_mouse_down(
            gpui::MouseButton::Left,
            cx.listener(|panel, _, _, cx| {
                if let Some(form) = panel.form.as_mut() {
                    form.calendar = None;
                    form.clock = None;
                }
                cx.notify();
            }),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .child(heading(
                    18.,
                    if edit.new {
                        "Add time"
                    } else if edit.task {
                        "Edit time"
                    } else {
                        "Edit task"
                    },
                ))
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme.mute)
                        .pt(px(4.))
                        .child(edit.due.clone()),
                ),
        )
        .child(
            div()
                .child(label(
                    theme,
                    if edit.linked {
                        "Task (named after its to-do)"
                    } else {
                        "Task"
                    },
                ))
                .child(
                    boxed(&edit.title).when(edit.linked, |title| {
                        title.opacity(0.5).occlude()
                    }),
                ),
        )
        .child(times)
        .when(!edit.task, |form| {
            form.child(div().child(label(theme, "Priority")).child(segmented(
                theme,
                "priority",
                &PRIORITY,
                edit.priority,
                |index| {
                    Box::new(cx.listener(move |panel, _, _, cx| {
                        if let Some(form) = panel.form.as_mut() {
                            form.priority = index;
                        }
                        cx.notify();
                    }))
                },
            )))
            .child(div().child(label(theme, "Repeat")).child(segmented(
                theme,
                "repeat",
                &REPEAT,
                edit.repeat,
                |index| {
                    Box::new(cx.listener(move |panel, _, _, cx| {
                        if let Some(form) = panel.form.as_mut() {
                            form.repeat = index;
                        }
                        cx.notify();
                    }))
                },
            )))
            .child(
                button(
                    theme,
                    "push-back",
                    "Push back",
                    Kind::Secondary,
                    Box::new(cx.listener(move |panel, _, _, cx| {
                        panel
                            .store
                            .update(cx, |store, cx| store.push_back(id, cx));
                        panel.close_form(cx);
                    })),
                )
                .w_full(),
            )
        })
        .children(edit.error.clone().map(|error| {
            div()
                .text_size(px(12.))
                .text_color(theme.accent)
                .child(error)
        }))
        .child(div().flex_1())
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(if edit.task {
                    div().into_any_element()
                } else {
                    button(
                        theme,
                        "delete",
                        "Delete",
                        Kind::Quiet,
                        Box::new(cx.listener(move |panel, _, _, cx| {
                            panel.delete_todo(id, cx);
                        })),
                    )
                    .into_any_element()
                })
                .child(
                    div()
                        .flex()
                        .gap(px(11.))
                        .child(button(
                            theme,
                            "cancel",
                            "Cancel",
                            Kind::Secondary,
                            close(cx),
                        ))
                        .child(button(
                            theme,
                            "save",
                            "Save",
                            Kind::Primary,
                            Box::new(cx.listener(|panel, _, _, cx| {
                                panel.save_form(cx);
                            })),
                        )),
                ),
        )
}

fn form(_theme: Theme, _cx: &Context<Panel>) -> gpui::Div {
    div()
        .flex_1()
        .flex()
        .flex_col()
        .gap(px(20.))
        .px(px(33.))
        .py(px(29.))
}

/// Closes the form.
fn close(cx: &Context<Panel>) -> Handler {
    Box::new(cx.listener(|panel, _, _, cx| {
        panel.close_form(cx);
    }))
}

/// The date, which opens a calendar to pick another from.
fn date_picker(
    theme: Theme,
    form: &Form,
    today: Date,
    cx: &Context<Panel>,
) -> impl IntoElement {
    let text = form.date.map_or("No date".to_owned(), format::date);
    let toggle = div()
        .id("date")
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
            cx.stop_propagation()
        })
        .h(px(37.))
        .px(px(15.))
        .flex()
        .items_center()
        .rounded(px(9.))
        .border_1()
        .border_color(theme.line)
        .cursor_pointer()
        .text_size(px(13.))
        .text_color(if form.date.is_some() {
            theme.fg
        } else {
            theme.mute
        })
        .on_click(cx.listener(move |panel, _, _, cx| {
            if let Some(form) = panel.form.as_mut() {
                form.clock = None;
                form.calendar = match form.calendar {
                    Some(_) => None,
                    None => Some(form.date.unwrap_or(today).first_of_month()),
                };
            }
            cx.notify();
        }))
        .child(text);
    div()
        .relative()
        .child(toggle)
        .children(form.calendar.map(|first| {
            deferred(
                div().absolute().top(px(42.)).left_0().child(month(
                    theme, first, form.date, today, form.task, cx,
                )),
            )
            .with_priority(1)
        }))
}

/// The calendar of the form, which picks the date of what is being edited.
fn month(
    theme: Theme,
    first: Date,
    chosen: Option<Date>,
    today: Date,
    task: bool,
    cx: &Context<Panel>,
) -> impl IntoElement {
    let step = |by: i64| -> Handler {
        Box::new(cx.listener(move |panel, _, _, cx| {
            if let Some(form) = panel.form.as_mut()
                && let Some(first) = form.calendar
                && let Ok(next) = first.checked_add(Span::new().months(by))
            {
                form.calendar = Some(next);
            }
            cx.notify();
        }))
    };
    let pick = |date: Option<Date>| -> Handler {
        Box::new(cx.listener(move |panel, _, _, cx| {
            if let Some(form) = panel.form.as_mut() {
                form.date = date;
                form.calendar = None;
            }
            cx.notify();
        }))
    };
    // A to-do cannot be put in the past, nor a tracked task in the future.
    let unavailable = |date: Date| {
        if task { date > today } else { date < today }
    };
    calendar(
        theme,
        Calendar {
            first,
            chosen,
            today,
            unavailable: &unavailable,
            clearable: !task,
            month: &step,
            pick: &pick,
        },
    )
}

/// A time, which opens a clock to set it on like an alarm.
fn time_picker(
    theme: Theme,
    form: &Form,
    field: Field,
    bound: Option<Bound>,
    cx: &Context<Panel>,
) -> impl IntoElement {
    let time = match field {
        Field::Start => form.when,
        Field::End => form.end,
    };
    // A running task has no end to set.
    let fixed = form.task && form.running && field == Field::End;
    let text = if fixed {
        "Running".to_owned()
    } else {
        time.map_or("No time".to_owned(), format::time)
    };
    // Like an alarm, an end before the start is on the next day.
    let next_day = !fixed
        && field == Field::End
        && form.task
        && time.zip(form.when).is_some_and(|(end, start)| end < start);
    let index = usize::from(field == Field::End);
    let open = form.clock.is_some() && form.field == field && !fixed;
    let toggle = div()
        .id(("time", index))
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
            cx.stop_propagation()
        })
        .h(px(37.))
        .px(px(15.))
        .flex()
        .items_center()
        .rounded(px(9.))
        .border_1()
        .border_color(theme.line)
        .text_size(px(13.))
        .text_color(if time.is_some() && !fixed {
            theme.fg
        } else {
            theme.mute
        })
        .when(!fixed, |toggle| {
            toggle.cursor_pointer().on_click(cx.listener(
                move |panel, _, _, cx| {
                    if let Some(form) = panel.form.as_mut() {
                        form.calendar = None;
                        form.clock =
                            if form.clock.is_some() && form.field == field {
                                None
                            } else {
                                form.field = field;
                                Some(Dial::Hour)
                            };
                    }
                    cx.notify();
                },
            ))
        })
        .child(text)
        .when(next_day, |toggle| {
            toggle.gap(px(4.)).child(
                div().text_size(px(10.)).text_color(theme.mute).child("+1"),
            )
        });
    // Opens toward the left from the right-hand column, so it stays in the
    // panel.
    let right = !form.task || field == Field::End;
    div()
        .relative()
        .child(toggle)
        .children(form.clock.filter(|_| open).map(|dial| {
            let popup = div().absolute().top(px(42.));
            let popup = if right {
                popup.right_0()
            } else {
                popup.left_0()
            };
            deferred(popup.child(face(theme, form, dial, bound, cx)))
                .with_priority(1)
        }))
}

/// The clock of the form, which sets the time of what is being edited.
fn face(
    theme: Theme,
    form: &Form,
    dial: Dial,
    bound: Option<Bound>,
    cx: &Context<Panel>,
) -> impl IntoElement {
    let (time, original) = (form.slot(), form.original_slot());
    let panel = cx.entity();
    let set = Rc::new({
        let panel = panel.clone();
        move |time, cx: &mut gpui::App| {
            panel.update(cx, |panel, cx| {
                if let Some(form) = panel.form.as_mut() {
                    form.set_slot(Some(time));
                }
                cx.notify();
            });
        }
    });
    let next = Rc::new(move |dial, cx: &mut gpui::App| {
        panel.update(cx, |panel, cx| {
            if let Some(form) = panel.form.as_mut() {
                form.clock = Some(dial);
            }
            cx.notify();
        });
    });
    Clock {
        theme,
        dial,
        time,
        bound,
        set,
        next,
        clear: (!form.task).then(|| -> Handler {
            Box::new(cx.listener(|panel, _, _, cx| {
                if let Some(form) = panel.form.as_mut() {
                    form.set_slot(None);
                    form.clock = None;
                }
                cx.notify();
            }))
        }),
        cancel: Box::new(cx.listener(move |panel, _, _, cx| {
            if let Some(form) = panel.form.as_mut() {
                form.set_slot(original);
                form.clock = None;
            }
            cx.notify();
        })),
    }
}
