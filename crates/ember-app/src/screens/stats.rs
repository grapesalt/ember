//! Stats: a calendar of days, a week of bars, and the trends of a month.

use gpui::{Context, FontWeight, IntoElement, div, prelude::*};

use ember_core::Date;
use jiff::Span;

use crate::components::{
    Handler, Kind, button, heading, nav, pager, segmented, tick,
};
use crate::format;
use crate::panel::{Panel, StatsTab, Tab, Target, monday};
use crate::scale::px;
use crate::store::Store;
use crate::theme::Theme;

const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

/// A day moved by a span, or the day itself if that is out of range.
fn shift(day: Date, span: Span) -> Date {
    day.checked_add(span).unwrap_or(day)
}

pub fn view(
    theme: Theme,
    panel: &Panel,
    store: &Store,
    cx: &Context<Panel>,
) -> impl IntoElement {
    if !store.has_tracked() {
        return empty(theme, cx).into_any_element();
    }
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .px(px(26.))
        .pt(px(22.))
        .gap(px(20.))
        .child(segmented(
            theme,
            "stats",
            &["History", "Week", "Trends"],
            panel.stats as usize,
            |index| {
                Box::new(cx.listener(move |panel, _, _, cx| {
                    panel.stats =
                        [StatsTab::History, StatsTab::Week, StatsTab::Trends]
                            [index];
                    cx.notify();
                }))
            },
        ))
        .child(match panel.stats {
            StatsTab::History => {
                history(theme, panel, store, cx).into_any_element()
            }
            StatsTab::Week => week(theme, panel, store, cx).into_any_element(),
            StatsTab::Trends => {
                trends(theme, panel, store, cx).into_any_element()
            }
        })
        .into_any_element()
}

fn empty(theme: Theme, cx: &Context<Panel>) -> impl IntoElement {
    div()
        .flex_1()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(11.))
        .child(heading(18., "No hours yet"))
        .child(
            div()
                .text_size(px(12.))
                .text_color(theme.mute)
                .child("Start a timer and your days will show up here."),
        )
        .child(div().pt(px(7.)).child(button(
            theme,
            "go-today",
            "Go to Today",
            Kind::Secondary,
            Box::new(cx.listener(|panel, _, _, cx| {
                panel.tab = Tab::Today;
                cx.notify();
            })),
        )))
}

fn history(
    theme: Theme,
    panel: &Panel,
    store: &Store,
    cx: &Context<Panel>,
) -> impl IntoElement {
    let first = panel.month;
    let today = store.today();
    let offset = first.weekday().to_monday_zero_offset() as usize;
    let count = first.days_in_month() as usize;
    // How long was tracked on each day, to shade it.
    let level: Vec<usize> = store
        .tracked_days(first, first.last_of_month())
        .iter()
        .map(|day| match day.tracked.as_secs() {
            0 => 0,
            1..3600 => 1,
            3600..12600 => 2,
            _ => 3,
        })
        .collect();
    let slots = (offset + count).div_ceil(7) * 7;
    let weeks: Vec<Vec<Option<usize>>> = (0..slots)
        .map(|slot| slot.checked_sub(offset).filter(|day| *day < count))
        .collect::<Vec<_>>()
        .chunks(7)
        .map(<[_]>::to_vec)
        .collect();
    let this_month = today.first_of_month();
    let step = move |months: i64| {
        move |panel: &mut Panel, _: &_, _: &mut _, cx: &mut Context<Panel>| {
            let month = shift(panel.month, Span::new().months(months));
            let today = panel.store.read(cx).today();
            let day = if month == today.first_of_month() {
                today
            } else {
                month
            };
            panel.select_day(day);
            cx.notify();
        }
    };
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .gap(px(13.))
        .child(pager(
            theme,
            first.strftime("%B %Y").to_string(),
            ("month-back", "month-forward"),
            Box::new(cx.listener(step(-1))),
            (first < this_month)
                .then(|| -> Handler { Box::new(cx.listener(step(1))) }),
        ))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(div().flex().children(
                    ["M", "T", "W", "T", "F", "S", "S"].map(|name| {
                        div()
                            .flex_1()
                            .flex()
                            .justify_center()
                            .text_size(px(11.))
                            .text_color(theme.mute)
                            .child(name)
                    }),
                ))
                .children(weeks.into_iter().map(|week| {
                    div().flex().children(week.into_iter().enumerate().map(
                        |(column, slot)| {
                            let cell = div()
                                .id(("day", slot.unwrap_or(100 + column)))
                                .flex_1()
                                .h(px(34.))
                                .flex()
                                .flex_col()
                                .gap(px(3.))
                                .items_center()
                                .justify_center()
                                .rounded(px(7.))
                                .text_size(px(12.));
                            let Some(index) = slot else { return cell };
                            let date =
                                shift(first, Span::new().days(index as i64));
                            let selected = date == panel.day;
                            let shade = level.get(index).copied().unwrap_or(0);
                            let future = date > today;
                            // A day that has not come cannot be picked.
                            if future {
                                return cell
                                    .text_color(theme.mute.opacity(0.5))
                                    .child((index + 1).to_string())
                                    .child(div().h(px(3.)));
                            }
                            let bar = match shade {
                                1 => theme.heat[1],
                                2 => theme.bar_secondary,
                                _ => theme.heat[2],
                            };
                            cell.relative()
                                .cursor_pointer()
                                .when(date == today && !selected, |cell| {
                                    cell.bg(theme.soft)
                                })
                                // The chosen day is filled.
                                .when(selected, |cell| {
                                    cell.bg(theme.fg).text_color(theme.bg)
                                })
                                .on_click(cx.listener(
                                    move |panel, _, _, cx| {
                                        panel.select_day(date);
                                        cx.notify();
                                    },
                                ))
                                .child((index + 1).to_string())
                                // How long was tracked is the bar below,
                                // centred with the number.
                                .child(
                                    div()
                                        .w(px(20.))
                                        .h(px(3.))
                                        .rounded_full()
                                        .when(shade > 0, |mark| mark.bg(bar)),
                                )
                        },
                    ))
                })),
        )
        .child(day_detail(theme, panel, store, cx))
}

fn week(
    theme: Theme,
    panel: &Panel,
    store: &Store,
    cx: &Context<Panel>,
) -> impl IntoElement {
    let monday_of = panel.week;
    let sunday = shift(monday_of, Span::new().days(6));
    let tracked = store.tracked_days(monday_of, sunday);
    let seconds: Vec<i64> = (0..7)
        .map(|at| {
            tracked
                .get(at)
                .map_or(0, |day| day.tracked.as_secs() as i64)
        })
        .collect();
    let total: i64 = seconds.iter().sum();
    let most = seconds.iter().copied().max().unwrap_or(0).max(3600);
    let current = monday(store.today());
    let step = move |weeks: i64| {
        move |panel: &mut Panel, _: &_, _: &mut _, cx: &mut Context<Panel>| {
            let day = shift(panel.day, Span::new().weeks(weeks));
            panel.select_day(day);
            cx.notify();
        }
    };
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .gap(px(13.))
        .child(pager(
            theme,
            format!(
                "{} – {}",
                monday_of.strftime("%b %-d"),
                sunday.strftime("%b %-d")
            ),
            ("week-back", "week-forward"),
            Box::new(cx.listener(step(-1))),
            (monday_of < current)
                .then(|| -> Handler { Box::new(cx.listener(step(1))) }),
        ))
        .child(
            div()
                .flex()
                .items_baseline()
                .gap(px(7.))
                .px(px(7.))
                .child(heading(26., format::duration(total))),
        )
        .child(div().flex().h(px(138.)).items_end().children(
            WEEKDAYS.iter().enumerate().map(|(at, name)| {
                let date = shift(monday_of, Span::new().days(at as i64));
                let secs = seconds[at];
                div()
                    .id(("bar", at))
                    .flex_1()
                    .h_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_end()
                    .gap(px(6.))
                    .pb(px(6.))
                    .rounded(px(7.))
                    .cursor_pointer()
                    .on_click(cx.listener(move |panel, _, _, cx| {
                        panel.select_day(date);
                        panel.stats = StatsTab::History;
                        cx.notify();
                    }))
                    .child(
                        div().text_size(px(10.)).text_color(theme.mute).child(
                            if secs >= 60 {
                                format!("{:.1}h", secs as f32 / 3600.)
                            } else {
                                String::new()
                            },
                        ),
                    )
                    .child(
                        div()
                            .w(px(14.))
                            .h(px(78. * secs as f32 / most as f32))
                            .rounded_t(px(4.))
                            .bg(theme.accent),
                    )
                    .child(div().text_size(px(12.)).child(*name))
            }),
        ))
        .child(top_tasks(theme, panel, store, cx))
}

/// The tasks tracked on the chosen day.
fn day_detail(
    theme: Theme,
    panel: &Panel,
    store: &Store,
    cx: &Context<Panel>,
) -> impl IntoElement {
    let day = panel.day;
    let groups = store.day_groups(day);
    let total: i64 = groups.iter().map(|group| group.seconds).sum();
    let sessions: usize = groups.iter().map(|group| group.rows.len()).sum();
    let summary = match sessions {
        0 => "Nothing tracked".to_owned(),
        1 => format!("{} · 1 task", format::duration(total)),
        n => format!("{} · {n} tasks", format::duration(total)),
    };
    let mut list: Vec<gpui::AnyElement> = Vec::new();
    for (at, group) in groups.into_iter().enumerate() {
        if let [row] = group.rows.as_slice() {
            let id = row.id;
            list.push(
                div()
                    .id(("task", at))
                    .on_mouse_down(
                        gpui::MouseButton::Right,
                        cx.listener(move |panel, event, _, cx| {
                            panel.open_menu(Target::Session(id), event, cx)
                        }),
                    )
                    .min_h(px(42.))
                    .px(px(7.))
                    .flex()
                    .items_center()
                    .gap(px(11.))
                    .cursor_pointer()
                    .on_click(cx.listener(move |panel, _, window, cx| {
                        panel.edit_task(id, window, cx);
                    }))
                    .child(tick(theme))
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(13.))
                            .child(group.title.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.mute)
                            .child(format::time(row.start)),
                    )
                    .child(length(row.seconds))
                    .child(div().w(px(12.)))
                    .into_any_element(),
            );
            continue;
        }
        let key = group.title.to_lowercase();
        let open = panel.expanded.contains(&key);
        let ids: Vec<ember_core::Uuid> =
            group.rows.iter().map(|row| row.id).collect();
        list.push(
            div()
                .id(("group", at))
                .on_mouse_down(
                    gpui::MouseButton::Right,
                    cx.listener(move |panel, event, _, cx| {
                        panel.open_menu(
                            Target::Sessions(ids.clone()),
                            event,
                            cx,
                        )
                    }),
                )
                .min_h(px(42.))
                .px(px(7.))
                .flex()
                .items_center()
                .gap(px(11.))
                .cursor_pointer()
                .on_click(cx.listener(move |panel, _, _, cx| {
                    if !panel.expanded.remove(&key) {
                        panel.expanded.insert(key.clone());
                    }
                    cx.notify();
                }))
                .child(tick(theme))
                .child(
                    div()
                        .flex_1()
                        .text_size(px(13.))
                        .child(group.title.clone()),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(theme.mute)
                        .child(format!("{} sessions", group.rows.len())),
                )
                .child(length(group.seconds))
                .child(
                    div()
                        .w(px(12.))
                        .text_size(px(11.))
                        .text_color(theme.mute)
                        .child(if open { "▾" } else { "▸" }),
                )
                .into_any_element(),
        );
        if open {
            for (index, row) in group.rows.iter().enumerate() {
                let id = row.id;
                list.push(
                    div()
                        .id(("session", at * 1000 + index))
                        .on_mouse_down(
                            gpui::MouseButton::Right,
                            cx.listener(move |panel, event, _, cx| {
                                panel.open_menu(Target::Session(id), event, cx)
                            }),
                        )
                        .min_h(px(34.))
                        .pl(px(35.))
                        .pr(px(7.))
                        .flex()
                        .items_center()
                        .gap(px(11.))
                        .cursor_pointer()
                        .on_click(cx.listener(move |panel, _, window, cx| {
                            panel.edit_task(id, window, cx);
                        }))
                        .child(
                            div()
                                .flex_1()
                                .text_size(px(12.))
                                .text_color(theme.mute)
                                .child(format!(
                                    "{} – {}",
                                    format::time(row.start),
                                    format::time(row.end)
                                )),
                        )
                        .child(length(row.seconds))
                        .child(div().w(px(12.)))
                        .into_any_element(),
                );
            }
        }
    }
    let step = move |days: i64| {
        move |panel: &mut Panel, _: &_, _: &mut _, cx: &mut Context<Panel>| {
            let day = shift(panel.day, Span::new().days(days));
            panel.select_day(day);
            cx.notify();
        }
    };
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .gap(px(6.))
        .pt(px(13.))
        .border_t_1()
        .border_color(theme.line)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .px(px(7.))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .child(heading(14., format::date(day)))
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(theme.mute)
                                .child(summary),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .child(
                            button(
                                theme,
                                "add-time",
                                "+ Add time",
                                Kind::Secondary,
                                Box::new(cx.listener(
                                    |panel, _, window, cx| {
                                        panel.add_time(window, cx);
                                    },
                                )),
                            )
                            .h(px(31.))
                            .px(px(13.)),
                        )
                        .child(nav(
                            theme,
                            "day-back",
                            "‹",
                            Some(Box::new(cx.listener(step(-1)))),
                        ))
                        .child(nav(
                            theme,
                            "day-forward",
                            "›",
                            (day < store.today()).then(|| -> Handler {
                                Box::new(cx.listener(step(1)))
                            }),
                        )),
                ),
        )
        .child(
            div()
                .id("day-rows")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .children(list),
        )
}

/// How long, at the right of a row.
fn length(seconds: i64) -> gpui::Div {
    div()
        .w(px(59.))
        .flex()
        .justify_end()
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .child(format::duration(seconds))
}

/// The tasks of the week with the same name counted together, the most worked
/// on first.
fn top_tasks(
    theme: Theme,
    panel: &Panel,
    store: &Store,
    cx: &Context<Panel>,
) -> impl IntoElement {
    let groups = store.week_groups(panel.week);
    let all = groups.len();
    let shown = if panel.all_tasks { all } else { all.min(5) };
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .gap(px(4.))
        .pt(px(13.))
        .border_t_1()
        .border_color(theme.line)
        .child(
            div()
                .px(px(7.))
                .flex()
                .flex_col()
                .child(heading(14., "Top tasks"))
                .child(div().text_size(px(11.)).text_color(theme.mute).child(
                    {
                        let sessions: usize =
                            groups.iter().map(|g| g.rows.len()).sum();
                        match (all, sessions) {
                            (0, _) => "Nothing tracked".to_owned(),
                            (1, 1) => "1 task · 1 session".to_owned(),
                            (n, m) => format!("{n} tasks · {m} sessions"),
                        }
                    },
                )),
        )
        .child(
            div()
                .id("top-tasks")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .when(all == 0, |list| {
                    list.child(
                        div()
                            .px(px(7.))
                            .pt(px(6.))
                            .text_size(px(12.))
                            .text_color(theme.mute)
                            .child("Nothing tracked this week."),
                    )
                })
                .children(groups.into_iter().take(shown).enumerate().map(
                    |(at, group)| {
                        let ids: Vec<ember_core::Uuid> =
                            group.rows.iter().map(|row| row.id).collect();
                        div()
                            .id(("top", at))
                            .on_mouse_down(
                                gpui::MouseButton::Right,
                                cx.listener(move |panel, event, _, cx| {
                                    panel.open_menu(
                                        Target::Sessions(ids.clone()),
                                        event,
                                        cx,
                                    )
                                }),
                            )
                            .min_h(px(36.))
                            .px(px(7.))
                            .flex()
                            .items_center()
                            .gap(px(11.))
                            .child(
                                div()
                                    .flex_1()
                                    .text_size(px(13.))
                                    .child(group.title.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(theme.mute)
                                    .child(if group.rows.len() == 1 {
                                        "1 session".to_owned()
                                    } else {
                                        format!("{} sessions", group.rows.len())
                                    }),
                            )
                            .child(length(group.seconds))
                    },
                ))
                .when(all > 5, |list| {
                    list.child(
                        div()
                            .id("view-all")
                            .px(px(7.))
                            .py(px(10.))
                            .text_size(px(12.))
                            .text_color(theme.accent)
                            .cursor_pointer()
                            .on_click(cx.listener(|panel, _, _, cx| {
                                panel.all_tasks = !panel.all_tasks;
                                cx.notify();
                            }))
                            .child(if panel.all_tasks {
                                "Show less".to_owned()
                            } else {
                                format!("View all {all}")
                            }),
                    )
                }),
        )
}

fn trends(
    theme: Theme,
    panel: &Panel,
    store: &Store,
    cx: &Context<Panel>,
) -> impl IntoElement {
    let first = panel.trend;
    let trend = store.trend(first);
    let month = first.strftime("%B").to_string();
    // Which one of a few, by the month, so it stays put while you look.
    let pick = |words: [String; 3]| words[first.month() as usize % 3].clone();
    let title = if trend.tracked == 0 {
        pick([
            format!("Nothing tracked in {month}"),
            format!("{month} is still empty"),
            format!("A quiet {month}"),
        ])
    } else if trend.tracked >= trend.before {
        pick([
            format!("{month} is going well"),
            format!("{month} is on a roll"),
            format!("A busy {month}"),
        ])
    } else {
        pick([
            format!("{month} is quieter"),
            format!("Taking it easy in {month}"),
            format!("{month} is a slower one"),
        ])
    };
    let busiest = trend.days.iter().copied().max().unwrap_or(0);
    let busiest_day = trend
        .days
        .iter()
        .position(|seconds| *seconds == busiest && busiest > 0)
        .map(|at| shift(first, Span::new().days(at as i64)));
    let count = first.days_in_month() as usize;
    let this_month = store.today().first_of_month();
    let step = move |months: i64| {
        move |panel: &mut Panel, _: &_, _: &mut _, cx: &mut Context<Panel>| {
            panel.trend = shift(panel.trend, Span::new().months(months));
            cx.notify();
        }
    };
    // Whole hours, which is how much fits under a number.
    let tracked = match trend.tracked {
        seconds if seconds >= 3600 => format!("{}h", seconds / 3600),
        seconds => format::duration(seconds),
    };
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .gap(px(16.))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.))
                .px(px(7.))
                .child(div().flex_1().min_w_0().child(heading(15., title)))
                .child(
                    div()
                        .flex()
                        .gap(px(7.))
                        .child(arrow(
                            theme,
                            "trend-back",
                            "←",
                            Some(Box::new(cx.listener(step(-1)))),
                        ))
                        .child(arrow(
                            theme,
                            "trend-forward",
                            "→",
                            (first < this_month).then(|| -> Handler {
                                Box::new(cx.listener(step(1)))
                            }),
                        )),
                ),
        )
        .child(
            div().flex().px(px(7.)).children(
                [
                    (trend.tasks.to_string(), "Tasks done"),
                    (tracked, "Tracked"),
                    (format!("{}d", trend.active_days), "Active days"),
                ]
                .map(|(number, name)| {
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(heading(21., number))
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(theme.mute)
                                .child(name),
                        )
                }),
            ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(10.))
                .px(px(7.))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .child(heading(15., "Hours each day"))
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(theme.mute)
                                .child(match busiest_day {
                                    Some(day) => format!(
                                        "Busiest {} · {}",
                                        day.strftime("%b %-d"),
                                        format::duration(busiest)
                                    ),
                                    None => String::new(),
                                }),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .h(px(66.))
                        .items_end()
                        .gap(px(3.))
                        .border_b_1()
                        .border_color(theme.line)
                        .children((0..count).map(|at| {
                            let seconds =
                                trend.days.get(at).copied().unwrap_or(0);
                            let share = if busiest > 0 {
                                seconds as f32 / busiest as f32
                            } else {
                                0.
                            };
                            div()
                                .flex_1()
                                .h(px(share * 66.))
                                .rounded_t(px(3.))
                                .bg(if seconds == busiest && busiest > 0 {
                                    theme.accent
                                } else {
                                    theme.bar_secondary
                                })
                        })),
                )
                .child(
                    div()
                        .relative()
                        .h(px(14.))
                        .text_size(px(10.))
                        .text_color(theme.mute)
                        .children(
                            [1, 8, 15, 22, 29]
                                .into_iter()
                                .filter(|d| *d <= count)
                                .map(|day| {
                                    div()
                                        .absolute()
                                        .left(gpui::relative(
                                            (day - 1) as f32 / count as f32,
                                        ))
                                        .child(day.to_string())
                                }),
                        ),
                ),
        )
        .child(heatmap(theme, store))
}

/// A round button with an arrow, dimmed when it cannot be used.
fn arrow(
    theme: Theme,
    id: &'static str,
    symbol: &'static str,
    on_click: Option<Handler>,
) -> impl IntoElement {
    let button = div()
        .id(id)
        .size(px(28.))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(theme.soft)
        .text_size(px(12.))
        .text_color(if on_click.is_some() {
            theme.fg
        } else {
            theme.mute.opacity(0.4)
        })
        .child(symbol);
    match on_click {
        Some(handler) => button.cursor_pointer().on_click(handler),
        None => button,
    }
}

/// The last 18 weeks of days, Monday first, shaded by the time tracked.
fn heatmap(theme: Theme, store: &Store) -> impl IntoElement {
    let today = store.today();
    let start = shift(monday(today), Span::new().weeks(-17));
    let tracked = store.tracked_days(start, today);
    // None, under 3h 30m, and 3h 30m or more.
    let level = |week: usize, day: usize| -> usize {
        let seconds = tracked
            .get(week * 7 + day)
            .map_or(0, |day| day.tracked.as_secs());
        match seconds {
            0 => 0,
            1..12600 => 1,
            _ => 2,
        }
    };
    div()
        .flex()
        .flex_col()
        .gap(px(12.))
        .p(px(14.))
        .rounded(px(12.))
        .border_1()
        .border_color(theme.line)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(heading(15., "Your last 18 weeks"))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .text_size(px(10.))
                        .text_color(theme.mute)
                        .child(div().pr(px(2.)).child("Less"))
                        .children(theme.heat.map(|colour| {
                            div().size(px(11.)).rounded(px(3.)).bg(colour)
                        }))
                        .child(div().pl(px(2.)).child("More")),
                ),
        )
        .child(
            div()
                .flex()
                .gap(px(8.))
                .child(div().flex().flex_col().gap(px(4.)).children(
                    ["M", "", "W", "", "F", "", "S"].map(|name| {
                        div()
                            .h(px(15.))
                            .w(px(9.))
                            .text_size(px(10.))
                            .text_color(theme.mute)
                            .child(name)
                    }),
                ))
                .child(div().flex_1().flex().gap(px(4.)).children(
                    (0..18).map(|week| {
                        div().flex_1().flex().flex_col().gap(px(4.)).children(
                            (0..7).map(move |day| {
                                div()
                                    .h(px(15.))
                                    .rounded(px(4.))
                                    .bg(theme.heat[level(week, day)])
                            }),
                        )
                    }),
                )),
        )
}
