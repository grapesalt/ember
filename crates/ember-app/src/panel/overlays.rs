//! The menus and dialogs drawn over the panel.

use std::rc::Rc;

use ember_core::{DeleteScope, Uuid};
use gpui::{Context, IntoElement};

use super::Panel;
use crate::components::{
    self, Answer, Choice, CloseMenu, Handler, Kind, confirm, menu_layer,
};
use crate::store::Store;
use crate::theme::Theme;

/// What a right click was on.
#[derive(Clone)]
pub enum Target {
    Todo(Uuid),
    /// One tracked task, which can be edited.
    Session(Uuid),
    /// Tasks with one name, which can only be deleted together.
    Sessions(Vec<Uuid>),
}

/// A menu opened by a right click.
pub struct ContextMenu {
    pub what: Target,
    pub at: gpui::Point<gpui::Pixels>,
}

/// Offers to bring back what was just deleted.
pub(super) fn undo_bar(
    theme: Theme,
    title: &str,
    all: bool,
    cx: &Context<Panel>,
) -> impl IntoElement {
    let message = if all {
        format!("Deleted “{title}” and its repeats")
    } else {
        format!("Deleted “{title}”")
    };
    components::undo(
        theme,
        message,
        Box::new(cx.listener(|panel, _, _, cx| {
            panel.store.update(cx, |store, cx| store.undo_delete(cx));
        })),
    )
}

/// Asks whether to delete everything.
pub(super) fn delete_dialog(
    theme: Theme,
    cx: &Context<Panel>,
) -> impl IntoElement {
    confirm(
        theme,
        "Delete all data?",
        "Every to-do, task and setting is deleted. This cannot be undone.",
        Box::new(cx.listener(|panel, _, _, cx| {
            panel.confirm_delete = false;
            cx.notify();
        })),
        vec![Answer {
            id: "delete-data",
            label: "Delete",
            kind: Kind::Danger,
            on_click: Box::new(cx.listener(|panel, _, _, cx| {
                panel.confirm_delete = false;
                panel.store.update(cx, |store, cx| store.delete_all(cx));
            })),
        }],
    )
}

/// Asks whether to delete tracked tasks.
pub(super) fn tasks_dialog(
    theme: Theme,
    ids: Vec<Uuid>,
    cx: &Context<Panel>,
) -> impl IntoElement {
    let title = if ids.len() > 1 {
        "Delete these tasks?"
    } else {
        "Delete this task?"
    };
    confirm(
        theme,
        title,
        "The tracked time is removed. This cannot be undone.",
        Box::new(cx.listener(|panel, _, _, cx| {
            panel.confirm_tasks = None;
            cx.notify();
        })),
        vec![Answer {
            id: "delete-tasks",
            label: "Delete",
            kind: Kind::Danger,
            on_click: Box::new(cx.listener(move |panel, _, _, cx| {
                panel.confirm_tasks = None;
                let ids = ids.clone();
                panel
                    .store
                    .update(cx, |store, cx| store.delete_tasks(&ids, cx));
            })),
        }],
    )
}

/// Asks whether to delete a to-do.
pub(super) fn todo_dialog(
    theme: Theme,
    id: Uuid,
    cx: &Context<Panel>,
) -> impl IntoElement {
    confirm(
        theme,
        "Delete this to-do?",
        "You can bring it back for a few seconds afterwards.",
        Box::new(cx.listener(|panel, _, _, cx| {
            panel.confirm_todo = None;
            cx.notify();
        })),
        vec![Answer {
            id: "delete-todo",
            label: "Delete",
            kind: Kind::Danger,
            on_click: Box::new(cx.listener(move |panel, _, _, cx| {
                panel.finish_delete(id, DeleteScope::Occurrence, cx);
            })),
        }],
    )
}

/// Asks whether to delete one repeat or all of them.
pub(super) fn series_dialog(
    theme: Theme,
    id: Uuid,
    cx: &Context<Panel>,
) -> impl IntoElement {
    confirm(
        theme,
        "Delete a repeating to-do?",
        "Delete only this one, or this one and every repeat after it.",
        Box::new(cx.listener(|panel, _, _, cx| {
            panel.confirm_series = None;
            cx.notify();
        })),
        vec![
            Answer {
                id: "delete-one",
                label: "This one",
                kind: Kind::Secondary,
                on_click: Box::new(cx.listener(move |panel, _, _, cx| {
                    panel.finish_delete(id, DeleteScope::Occurrence, cx);
                })),
            },
            Answer {
                id: "delete-series",
                label: "All repeats",
                kind: Kind::Danger,
                on_click: Box::new(cx.listener(move |panel, _, _, cx| {
                    panel.finish_delete(id, DeleteScope::Series, cx);
                })),
            },
        ],
    )
}

/// What the menu offers for the priority: the one it would change to.
fn priority_label(store: &Store, id: Uuid) -> &'static str {
    match store.find_todo(id).map(|todo| todo.priority) {
        Some(ember_core::Priority::Now) => "Make it next",
        Some(ember_core::Priority::Next) => "Make it later",
        _ => "Make it now",
    }
}

/// Closes the menu, for a click anywhere outside it.
fn close_menu(cx: &Context<Panel>) -> CloseMenu {
    Rc::new(cx.listener(|panel, _: &gpui::MouseDownEvent, _, cx| {
        panel.menu = None;
        cx.notify();
    }))
}

/// The menu of a to-do, over a layer that closes it when clicked.
pub(super) fn context_menu(
    theme: Theme,
    menu: &ContextMenu,
    store: &Store,
    cx: &Context<Panel>,
) -> impl IntoElement {
    let id = match &menu.what {
        Target::Todo(id) => *id,
        Target::Session(id) => {
            return session_menu(theme, menu, vec![*id], true, cx)
                .into_any_element();
        }
        Target::Sessions(ids) => {
            return session_menu(theme, menu, ids.clone(), false, cx)
                .into_any_element();
        }
    };
    let done = store
        .find_todo(id)
        .is_some_and(|todo| todo.completed_at.is_some());
    // What a choice does to the store, and then the menu goes away.
    let act = |run: fn(&mut Store, Uuid, &mut Context<Store>)| -> Handler {
        Box::new(cx.listener(move |panel, _, _, cx| {
            panel.menu = None;
            panel.store.update(cx, |store, cx| run(store, id, cx));
        }))
    };
    let mut choices = Vec::new();
    if !done {
        choices.push(Choice {
            label: "Start",
            danger: false,
            on_click: act(|store, id, cx| store.start_todo(id, cx)),
        });
    }
    choices.push(Choice {
        label: if done { "Mark not done" } else { "Mark done" },
        danger: false,
        on_click: act(|store, id, cx| store.toggle_todo(id, cx)),
    });
    if !done {
        choices.push(Choice {
            label: priority_label(store, id),
            danger: false,
            on_click: act(|store, id, cx| store.cycle_priority(id, cx)),
        });
    }
    choices.push(Choice {
        label: "Edit",
        danger: false,
        on_click: Box::new(cx.listener(move |panel, _, window, cx| {
            panel.menu = None;
            panel.edit_todo(id, window, cx);
        })),
    });
    if !done {
        choices.push(Choice {
            label: "Push back",
            danger: false,
            on_click: act(|store, id, cx| store.push_back(id, cx)),
        });
    }
    choices.push(Choice {
        label: "Delete",
        danger: true,
        on_click: Box::new(cx.listener(move |panel, _, _, cx| {
            panel.delete_todo(id, cx);
        })),
    });
    menu_layer(theme, menu.at, choices, close_menu(cx)).into_any_element()
}

/// The menu of tracked tasks: edit, when it is one, and delete.
fn session_menu(
    theme: Theme,
    menu: &ContextMenu,
    ids: Vec<Uuid>,
    editable: bool,
    cx: &Context<Panel>,
) -> impl IntoElement {
    let mut choices = Vec::new();
    if let (true, Some(&id)) = (editable, ids.first()) {
        choices.push(Choice {
            label: "Edit",
            danger: false,
            on_click: Box::new(cx.listener(move |panel, _, window, cx| {
                panel.menu = None;
                panel.edit_task(id, window, cx);
            })),
        });
    }
    choices.push(Choice {
        label: "Delete",
        danger: true,
        on_click: Box::new(cx.listener(move |panel, _, _, cx| {
            panel.menu = None;
            panel.confirm_tasks = Some(ids.clone());
            cx.notify();
        })),
    });
    menu_layer(theme, menu.at, choices, close_menu(cx))
}
