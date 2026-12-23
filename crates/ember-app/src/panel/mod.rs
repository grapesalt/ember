//! The tray panel: tabs and the screen of the selected one.

mod actions;
mod form;
mod overlays;

pub use form::{Editing, Field, Form};
pub use overlays::{ContextMenu, Target};
use overlays::{
    context_menu, delete_dialog, series_dialog, tasks_dialog, todo_dialog,
    undo_bar,
};

use ember_core::{Date, DeleteScope, Uuid};
use gpui::{
    Context, Entity, FontWeight, IntoElement, Render, Window, actions, div,
    prelude::*,
};

use crate::input::TextInput;

use crate::scale::{length, px};
use crate::screens::{edit, settings, stats, today, welcome};
use crate::store::Store;
use crate::theme::{SANS, Theme};
use crate::windows::Windows;

actions!(panel, [Close]);

/// The panel's keys.
pub fn bind_keys(cx: &mut gpui::App) {
    cx.bind_keys([gpui::KeyBinding::new("escape", Close, Some("Panel"))]);
}

/// The panel's size in points.
pub fn width() -> f32 {
    length(423.)
}

pub fn height() -> f32 {
    length(644.)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Today,
    Stats,
    Settings,
}

impl Tab {
    const ALL: [Self; 3] = [Self::Today, Self::Stats, Self::Settings];

    fn name(self) -> &'static str {
        match self {
            Self::Today => "Home",
            Self::Stats => "Stats",
            Self::Settings => "Settings",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum StatsTab {
    History,
    Week,
    Trends,
}

/// The Monday of the week a day is in.
pub fn monday(day: Date) -> Date {
    let back = i64::from(day.weekday().to_monday_zero_offset());
    day.checked_sub(jiff::Span::new().days(back)).unwrap_or(day)
}

pub struct Panel {
    pub store: Entity<Store>,
    pub tab: Tab,
    pub stats: StatsTab,
    /// Which list Home shows: 0 is today, and then each group of what is
    /// coming.
    pub page: usize,
    /// The day Stats shows, and the month, week and trend month around it.
    pub day: Date,
    pub month: Date,
    pub week: Date,
    pub trend: Date,
    /// The names (in lowercase) whose sessions are listed in Stats.
    pub expanded: std::collections::HashSet<String>,
    /// Whether the week lists every task, not the top five.
    pub all_tasks: bool,
    pub editing: Option<Editing>,
    pub form: Option<Form>,
    /// Whether Settings is waiting for the new launcher hotkey.
    pub recording: bool,
    pub hotkey_error: Option<String>,
    /// Whether Settings is asking to confirm deleting everything.
    pub confirm_delete: bool,
    /// A repeating to-do being deleted, which asks how much to delete.
    pub confirm_series: Option<Uuid>,
    /// Any other to-do being deleted, which asks to be sure.
    pub confirm_todo: Option<Uuid>,
    /// Tracked tasks being deleted, which asks to be sure.
    pub confirm_tasks: Option<Vec<Uuid>>,
    pub menu: Option<ContextMenu>,
    /// The box the running task's name is being typed in.
    pub renaming: Option<Entity<TextInput>>,
    pub focus: gpui::FocusHandle,
    /// The first-run step showing, if the first run is not over.
    pub welcome: Option<usize>,
    /// The box the first run lets the user try plain words in.
    pub welcome_input: Option<Entity<TextInput>>,
}

impl Panel {
    pub fn on(store: Entity<Store>, tab: Tab, cx: &mut Context<Self>) -> Self {
        cx.observe(&store, |_, _, cx| cx.notify()).detach();
        let today = store.read(cx).today();
        let welcome = (!store.read(cx).welcomed()).then_some(0);
        Self {
            day: today,
            month: today.first_of_month(),
            week: monday(today),
            trend: today.first_of_month(),
            expanded: Default::default(),
            all_tasks: false,
            store,
            recording: false,
            hotkey_error: None,
            confirm_delete: false,
            confirm_series: None,
            confirm_todo: None,
            confirm_tasks: None,
            menu: None,
            renaming: None,
            focus: cx.focus_handle(),
            tab,
            stats: StatsTab::History,
            page: 0,
            editing: None,
            form: None,
            welcome,
            welcome_input: None,
        }
    }

    /// Ends the first run, whichever way the user leaves it.
    pub fn finish_welcome(&mut self, cx: &mut Context<Self>) {
        self.welcome = None;
        self.store.update(cx, |store, _| store.finish_welcome());
        cx.notify();
    }

    pub fn theme(&self, window: &Window, cx: &gpui::App) -> Theme {
        self.store.read(cx).theme.theme(window.appearance())
    }
}

impl Panel {
    fn tabs(&self, theme: Theme, cx: &Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .gap(px(4.))
            .p(px(14.))
            .border_b_1()
            .border_color(theme.line)
            .children(Tab::ALL.map(|tab| {
                let selected = tab == self.tab;
                div()
                    .id(tab.name())
                    .flex_1()
                    .h(px(44.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(10.))
                    .text_size(px(14.))
                    .cursor_pointer()
                    .when(selected, |tab| {
                        tab.bg(theme.soft)
                            .text_color(theme.fg)
                            .font_weight(FontWeight::MEDIUM)
                    })
                    .when(!selected, |tab| tab.text_color(theme.mute))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.tab = tab;
                        this.editing = None;
                        cx.notify();
                    }))
                    .child(tab.name())
            }))
    }
}

impl Render for Panel {
    fn render(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = self.theme(window, cx);
        let store_entity = self.store.clone();
        let store = store_entity.read(cx);
        let cx: &Context<Self> = cx;
        let screen = match (self.editing, self.tab) {
            (Some(Editing::Task), _) if self.form.is_some() => {
                edit::task(theme, self, cx).into_any_element()
            }
            (Some(Editing::Time), _) if self.form.is_some() => {
                edit::task(theme, self, cx).into_any_element()
            }
            (Some(_), _) => div().into_any_element(),
            (None, Tab::Today) => {
                today::view(theme, self, store, cx).into_any_element()
            }
            (None, Tab::Stats) => {
                stats::view(theme, self, store, cx).into_any_element()
            }
            (None, Tab::Settings) => {
                settings::view(theme, self, store, cx).into_any_element()
            }
        };
        div()
            .size_full()
            .key_context("Panel")
            .relative()
            .track_focus(&self.focus)
            // Clicking anything that cannot take focus must not leave the
            // window without it, or the keys stop working.
            .capture_any_mouse_down(cx.listener(|panel, _, window, cx| {
                if !panel.recording {
                    window.focus(&panel.focus, cx);
                }
            }))
            .on_action(cx.listener(|panel, _: &Close, window, cx| {
                if panel.confirm_todo.take().is_some()
                    || panel.confirm_tasks.take().is_some()
                    || panel.confirm_series.take().is_some()
                    || panel.menu.take().is_some()
                    || panel.renaming.take().is_some()
                    || std::mem::take(&mut panel.confirm_delete)
                {
                    cx.notify();
                } else if panel.recording {
                    panel.recording = false;
                    cx.notify();
                } else {
                    Windows::dismiss(window, cx);
                }
            }))
            .on_key_down(cx.listener(
                |panel, event: &gpui::KeyDownEvent, _, cx| {
                    if panel.recording {
                        panel.record(event, cx);
                    }
                },
            ))
            .flex()
            .flex_col()
            .bg(theme.bg)
            .text_color(theme.fg)
            .font_family(SANS)
            .rounded(px(16.))
            .border_1()
            .border_color(theme.line)
            .overflow_hidden()
            .map(|panel| {
                if let Some(step) = self.welcome {
                    panel.child(welcome::view(theme, step, self, store, cx))
                } else {
                    panel
                        .child(self.tabs(theme, cx))
                        .child(screen)
                        .when(
                            store.pending_delete.is_some()
                                || store.notice.is_some(),
                            |panel| {
                                // The notice is above the undo bar.
                                panel.child(
                                    crate::components::toasts()
                                        .children(store.notice.as_ref().map(
                                            |notice| {
                                                crate::components::notice(
                                                    theme,
                                                    notice.message.clone(),
                                                )
                                            },
                                        ))
                                        .children(
                                            store.pending_delete.as_ref().map(
                                                |pending| {
                                                    let all = pending.scope
                                                        == DeleteScope::Series;
                                                    undo_bar(
                                                        theme,
                                                        &pending.title,
                                                        all,
                                                        cx,
                                                    )
                                                },
                                            ),
                                        ),
                                )
                            },
                        )
                        .children(
                            self.menu.as_ref().map(|menu| {
                                context_menu(theme, menu, store, cx)
                            }),
                        )
                        .when(self.confirm_delete, |panel| {
                            panel.child(delete_dialog(theme, cx))
                        })
                        .children(
                            self.confirm_tasks
                                .clone()
                                .map(|ids| tasks_dialog(theme, ids, cx)),
                        )
                        .children(
                            self.confirm_todo
                                .map(|id| todo_dialog(theme, id, cx)),
                        )
                        .children(
                            self.confirm_series
                                .map(|id| series_dialog(theme, id, cx)),
                        )
                }
            })
    }
}
