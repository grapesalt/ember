//! Today: the current task, its timer, and today's list.

use gpui::{Context, IntoElement, div, prelude::*};

use crate::components::{
    self, Kind, RightClick, TodoRow, button, heading, todo_row,
};
use crate::format;
use crate::panel::{Panel, Target};
use crate::scale::px;
use crate::store::{ListRow, Store};
use crate::theme::Theme;
use crate::windows::Windows;

pub fn view(
    theme: Theme,
    panel: &Panel,
    store: &Store,
    cx: &Context<Panel>,
) -> impl IntoElement {
    let rows = store.today_rows();
    let empty = rows.is_empty();
    let groups = store.upcoming();
    let names: Vec<&'static str> =
        groups.iter().map(|(name, _)| *name).collect();
    // What is coming may shrink under the page being shown.
    let page = panel.page.min(groups.len());
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .when_some(store.away.as_ref(), |view, away| {
            view.child(self::away(theme, away, cx))
        })
        .when_some(store.recovered.as_ref(), |view, task| {
            view.child(recovered(theme, task, cx))
        })
        .when(store.away.is_none() && store.recovered.is_none(), |view| {
            view.child(timer(theme, panel, store, cx))
        })
        .child(switch(theme, page, &names, cx))
        .child(if page > 0 {
            upcoming(theme, &groups[page - 1].1, cx).into_any_element()
        } else if empty {
            nothing_planned(theme, store).into_any_element()
        } else {
            list(theme, &rows, cx).into_any_element()
        })
        .child(footer(theme, store, cx))
}

fn timer(
    theme: Theme,
    panel: &Panel,
    store: &Store,
    cx: &Context<Panel>,
) -> impl IntoElement {
    let running = store.running.as_ref();
    div()
        .flex()
        .items_center()
        .justify_between()
        .px(px(36.))
        .pt(px(36.))
        .pb(px(32.))
        .border_b_1()
        .border_color(theme.line)
        .when(running.is_none(), |block| block.text_color(theme.mute))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(match (running, panel.renaming.as_ref()) {
                    (Some(_), Some(input)) => div()
                        .text_size(px(16.))
                        .border_b_1()
                        .border_color(theme.accent)
                        .on_key_down(cx.listener(
                            |panel, event: &gpui::KeyDownEvent, _, cx| {
                                if event.keystroke.key == "enter" {
                                    panel.finish_rename(cx);
                                }
                            },
                        ))
                        .child(input.clone())
                        .into_any_element(),
                    (Some(task), None) => div()
                        .id("title")
                        .text_size(px(16.))
                        .cursor_text()
                        .on_click(cx.listener(|panel, _, window, cx| {
                            panel.start_rename(window, cx);
                        }))
                        .child(task.task_title.clone())
                        .into_any_element(),
                    (None, _) => div()
                        .text_size(px(16.))
                        .child("Not tracking")
                        .into_any_element(),
                })
                .child(heading(
                    40.,
                    format::clock(store.elapsed().unwrap_or(0)),
                )),
        )
        .when(
            running.is_some() || !store.resume_last || store.last.is_some(),
            |block| {
                block.child(
                    div()
                        .id("stop")
                        .size(px(56.))
                        .rounded_full()
                        .bg(theme.accent)
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .on_click(cx.listener(move |panel, _, _, cx| {
                            panel.store.update(cx, |store, cx| {
                                if store.running.is_some() {
                                    store.stop(cx);
                                } else {
                                    store.play(cx);
                                }
                            });
                        }))
                        .child(if running.is_some() {
                            div()
                                .size(px(16.))
                                .rounded(px(3.))
                                .bg(theme.on_accent)
                                .into_any_element()
                        } else {
                            div()
                                .text_size(px(20.))
                                .text_color(theme.on_accent)
                                .child("▶")
                                .into_any_element()
                        }),
                )
            },
        )
}

/// What to do about a task that was running when Ember was not closed
/// properly.
fn recovered(
    theme: Theme,
    task: &ember_core::Task,
    cx: &Context<Panel>,
) -> impl IntoElement {
    let zone = ember_core::TimeZone::system();
    let ended = task
        .end_time
        .map_or_else(String::new, |end| format::time_of(end, &zone));
    div().p(px(12.)).child(
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .p(px(18.))
            .rounded(px(12.))
            .border_1()
            .border_color(theme.accent)
            .child(heading(14., "Ember was closed".to_owned()))
            .child(div().text_size(px(12.)).text_color(theme.mute).child(
                format!(
                    "{} was running, and ended at {ended}. Continue it?",
                    task.task_title
                ),
            ))
            .child(
                div()
                    .flex()
                    .gap(px(10.))
                    .pt(px(8.))
                    .child(button(
                        theme,
                        "leave",
                        "Leave it",
                        Kind::Primary,
                        Box::new(cx.listener(|panel, _, _, cx| {
                            panel.store.update(cx, |store, cx| {
                                store.leave_recovered(cx)
                            });
                        })),
                    ))
                    .child(button(
                        theme,
                        "continue",
                        "Continue",
                        Kind::Secondary,
                        Box::new(cx.listener(|panel, _, _, cx| {
                            panel.store.update(cx, |store, cx| {
                                store.continue_recovered(cx)
                            });
                        })),
                    ))
                    .child(button(
                        theme,
                        "count",
                        "Count until now",
                        Kind::Secondary,
                        Box::new(cx.listener(|panel, _, _, cx| {
                            panel.store.update(cx, |store, cx| {
                                store.count_recovered(cx)
                            });
                        })),
                    )),
            ),
    )
}

/// What to do about time spent away.
fn away(
    theme: Theme,
    away: &crate::store::Away,
    cx: &Context<Panel>,
) -> impl IntoElement {
    let zone = ember_core::TimeZone::system();
    let minutes = away.to.duration_since(away.from).as_secs();
    div().p(px(12.)).child(
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .p(px(18.))
            .rounded(px(12.))
            .border_1()
            .border_color(theme.accent)
            .child(heading(
                14.,
                format!("You were away for {}", format::duration(minutes)),
            ))
            .child(div().text_size(px(12.)).text_color(theme.mute).child(
                format!(
                    "From {} to {}. Count it toward {}?",
                    format::time_of(away.from, &zone),
                    format::time_of(away.to, &zone),
                    away.title
                ),
            ))
            .child(
                div()
                    .flex()
                    .gap(px(10.))
                    .pt(px(8.))
                    .child(button(
                        theme,
                        "discard",
                        "Discard",
                        Kind::Primary,
                        Box::new(cx.listener(|panel, _, _, cx| {
                            panel
                                .store
                                .update(cx, |store, cx| store.discard_away(cx));
                        })),
                    ))
                    .child(button(
                        theme,
                        "keep",
                        "Keep the time",
                        Kind::Secondary,
                        Box::new(cx.listener(|panel, _, _, cx| {
                            panel
                                .store
                                .update(cx, |store, cx| store.keep_away(cx));
                        })),
                    )),
            ),
    )
}

/// The heading of the list, with arrows at the right to move between today
/// and each group of what is coming. A group is only there if it has to-dos.
fn switch(
    theme: Theme,
    page: usize,
    names: &[&'static str],
    cx: &Context<Panel>,
) -> impl IntoElement {
    let name = match page {
        0 => "Today",
        _ => names[page - 1],
    };
    let go = |to: usize| -> crate::components::Handler {
        Box::new(cx.listener(move |panel, _, _, cx| {
            panel.page = to;
            cx.notify();
        }))
    };
    div()
        .flex_none()
        .flex()
        .items_center()
        .justify_between()
        .px(px(36.))
        .pt(px(24.))
        .pb(px(12.))
        .text_color(theme.mute)
        .child(heading(13., name))
        .child(
            div()
                .flex()
                .gap(px(6.))
                .child(components::nav(
                    theme,
                    "earlier",
                    "‹",
                    (page > 0).then(|| go(page - 1)),
                ))
                .child(components::nav(
                    theme,
                    "later",
                    "›",
                    (page < names.len()).then(|| go(page + 1)),
                )),
        )
}

fn list(
    theme: Theme,
    rows: &[ListRow],
    cx: &Context<Panel>,
) -> impl IntoElement {
    // The heading stays; only the rows scroll.
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .px(px(36.))
        .child(
            div()
                .id("today-list")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .pb(px(24.))
                .children(rows.iter().enumerate().map(|(index, row)| {
                    let id = row.id;
                    let toggle =
                        move |panel: &mut Panel,
                              _: &_,
                              _: &mut _,
                              cx: &mut Context<Panel>| {
                            panel.store.update(cx, |store, cx| {
                                store.toggle_todo(id, cx)
                            });
                        };
                    todo_row(
                        theme,
                        TodoRow {
                            list: "today-row",
                            index,
                            title: row.title.clone(),
                            note: None,
                            right: row.right.clone(),
                            priority: row.priority,
                            done: row.done,
                            due: row.due,
                            on_click: Box::new(cx.listener(toggle)),
                            on_ring: Some(Box::new(cx.listener(toggle))),
                            on_menu: menu_handler(id, cx),
                        },
                    )
                })),
        )
}

/// What a right click on a to-do does.
fn menu_handler(id: ember_core::Uuid, cx: &Context<Panel>) -> RightClick {
    Box::new(cx.listener(move |panel, event, _, cx| {
        panel.open_menu(Target::Todo(id), event, cx)
    }))
}

fn footer(
    theme: Theme,
    store: &Store,
    cx: &Context<Panel>,
) -> impl IntoElement {
    div()
        .id("new-task")
        .flex()
        .justify_between()
        .px(px(36.))
        .py(px(22.))
        .border_t_1()
        .border_color(theme.line)
        .text_size(px(12.))
        .text_color(theme.mute)
        .cursor_pointer()
        .on_click(
            cx.listener(|_, _, _, cx| Windows::get(cx).toggle_launcher(cx)),
        )
        .child("New task")
        .child(format::shortcut(&store.launcher_key))
}

/// Nothing is planned, whether or not a task is running.
fn nothing_planned(theme: Theme, store: &Store) -> impl IntoElement {
    div()
        .flex_1()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(10.))
        .child(heading(17., "Nothing planned yet"))
        .child(
            div()
                .text_size(px(12.))
                .text_color(theme.mute)
                .child(format!(
                    "Press {} to {}.",
                    format::shortcut(&store.launcher_key),
                    if store.running.is_some() {
                        "plan a to-do"
                    } else {
                        "start your first task"
                    }
                )),
        )
}

/// One group of what is coming.
fn upcoming(
    theme: Theme,
    rows: &[ListRow],
    cx: &Context<Panel>,
) -> impl IntoElement {
    div()
        .id("upcoming-list")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .px(px(36.))
        .pb(px(24.))
        .children(
            rows.iter()
                .enumerate()
                .map(|(index, row)| upcoming_item(theme, index, row, cx)),
        )
}

fn upcoming_item(
    theme: Theme,
    index: usize,
    row: &ListRow,
    cx: &Context<Panel>,
) -> impl IntoElement {
    let id = row.id;
    todo_row(
        theme,
        TodoRow {
            list: "later-row",
            index,
            title: row.title.clone(),
            note: row.note.clone(),
            right: row.right.clone(),
            priority: row.priority,
            done: false,
            due: false,
            on_click: Box::new(cx.listener(move |panel, _, window, cx| {
                panel.edit_todo(id, window, cx);
            })),
            on_ring: None,
            on_menu: menu_handler(id, cx),
        },
    )
}
