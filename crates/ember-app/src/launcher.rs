//! The launcher: type a task, or `/` for commands.

use gpui::{
    App, Context, Entity, FocusHandle, Focusable, FontWeight, HighlightStyle,
    IntoElement, KeyBinding, Render, ScrollHandle, StyledText, Window, actions,
    div, prelude::*, size,
};

use ember_core::{Suggestion, Task};

use crate::format;
use crate::input::{Changed, TextInput};
use crate::panel::Tab;
use crate::scale::{length, px};
use crate::store::Store;
use crate::theme::{SANS, Theme};
use crate::windows::Windows;

/// The launcher's size in points.
pub fn width() -> f32 {
    length(552.)
}

/// The height to open at, so the window never has to resize on open.
pub fn opening_height(store: &Store) -> f32 {
    task_height(1 + store.suggest("", SUGGESTIONS).len())
}

/// Grows with the rows, up to the same height as the commands.
pub fn task_height(rows: usize) -> f32 {
    // The input, the list's padding and the hint, then 46 for each row.
    length((153. + 46. * rows as f32).min(383.))
}

/// No hint at the bottom, so there is room for six rows.
pub fn commands_height() -> f32 {
    length(378.)
}

actions!(launcher, [Close, Next, Previous, Confirm, Complete]);

/// The launcher's keys.
pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("escape", Close, Some("Launcher")),
        KeyBinding::new("down", Next, Some("Launcher")),
        KeyBinding::new("up", Previous, Some("Launcher")),
        KeyBinding::new("ctrl-n", Next, Some("Launcher")),
        KeyBinding::new("ctrl-p", Previous, Some("Launcher")),
        KeyBinding::new("enter", Confirm, Some("Launcher")),
        KeyBinding::new("tab", Complete, Some("Launcher")),
    ]);
}

const COMMANDS: [(&str, &str); 8] = [
    ("/stop", "Stop the current timer"),
    ("/push", "Push this task back"),
    ("/todo", "Add a to-do for today"),
    ("/complete", "Mark a to-do done"),
    ("/edit", "Change a to-do or a tracked time"),
    ("/export", "Save your data as a zip"),
    ("/stats", "See your tracked hours"),
    ("/settings", "Change how Ember works"),
];

/// How many suggestions are listed under what is typed.
const SUGGESTIONS: usize = 8;

/// What `/complete` and `/edit` do with the to-do that is picked.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pick {
    Complete,
    Edit,
}

/// One line of the list.
enum Row {
    /// Start a task, or add a to-do, with what is typed.
    Start,
    /// Start a suggested task.
    Task(Suggestion),
    /// A command, by its place in `COMMANDS`.
    Command(usize),
    /// A to-do to complete or edit.
    Todo(Pick, Suggestion),
    /// A tracked task to edit, with when it ran.
    Past(Task, String),
}

pub struct Launcher {
    store: Entity<Store>,
    input: Entity<TextInput>,
    rows: Vec<Row>,
    selected: usize,
    /// ⌘ is held, so rows show the number that picks them.
    command: bool,
    scroll: ScrollHandle,
    pub focus: FocusHandle,
}

impl Launcher {
    pub fn new(
        store: Entity<Store>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let theme = store.read(cx).theme.theme(window.appearance());
        let input = cx
            .new(|cx| TextInput::new(cx, theme, 22., "Start a task or to-do"));
        let focus = input.read(cx).focus_handle(cx);
        cx.subscribe_in(&input, window, |this, _, _: &Changed, window, cx| {
            this.refresh(window, cx);
        })
        .detach();
        let mut launcher = Self {
            store,
            input,
            rows: Vec::new(),
            selected: 0,
            command: false,
            scroll: ScrollHandle::new(),
            focus,
        };
        launcher.rows = launcher.rows_for("", cx);
        launcher.resize(window, cx);
        launcher
    }

    fn text(&self, cx: &App) -> String {
        self.input.read(cx).text().to_owned()
    }

    /// The rows for what has been typed.
    fn rows_for(&self, text: &str, cx: &App) -> Vec<Row> {
        let store = self.store.read(cx);
        let command = |index: usize| Row::Command(index);
        if let Some(typed) = text.strip_prefix('/') {
            // After a space, what follows is the command's argument.
            let Some((word, argument)) = typed.split_once(' ') else {
                return (0..COMMANDS.len())
                    .filter(|&at| COMMANDS[at].0[1..].starts_with(typed))
                    .map(command)
                    .collect();
            };
            let pick = match word {
                "complete" => Pick::Complete,
                "edit" => Pick::Edit,
                "todo" => return vec![command(2)],
                _ => return Vec::new(),
            };
            // To-dos first, a few of them, so that tracked tasks show too.
            let limit = if pick == Pick::Edit { 5 } else { SUGGESTIONS };
            let mut rows: Vec<Row> = store
                .suggest(argument.trim(), SUGGESTIONS)
                .into_iter()
                .filter(|suggestion| suggestion.todo_id.is_some())
                .take(limit)
                .map(|suggestion| Row::Todo(pick, suggestion))
                .collect();
            if pick == Pick::Edit {
                let room = SUGGESTIONS - rows.len();
                rows.extend(
                    store.recent_tasks(argument, room).into_iter().map(
                        |task| {
                            let line = store.task_line(&task);
                            Row::Past(task, line)
                        },
                    ),
                );
            }
            return rows;
        }
        let typed = text.trim().to_lowercase();
        let mut rows = vec![Row::Start];
        rows.extend(
            store
                .suggest(&typed, SUGGESTIONS)
                .into_iter()
                .map(Row::Task),
        );
        if !typed.is_empty() {
            rows.extend(
                (0..COMMANDS.len())
                    .filter(|&at| COMMANDS[at].0[1..].starts_with(&typed))
                    .map(command),
            );
        }
        rows
    }

    /// Fits the window to the text, at the current scale.
    pub fn resize(&self, window: &mut Window, cx: &App) {
        let height = if self.text(cx).starts_with('/') {
            commands_height()
        } else {
            task_height(self.rows.len())
        };
        // Already scaled, so not `crate::scale::px`.
        window.resize(size(gpui::px(width()), gpui::px(height)));
    }

    fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.text(cx);
        self.rows = self.rows_for(&text, cx);
        self.selected = 0;
        self.resize(window, cx);
        cx.notify();
    }

    /// Fills in the selected row, or the first suggestion when the row that
    /// starts what is typed is selected.
    fn complete(&mut self, cx: &mut Context<Self>) {
        let row = match self.rows.get(self.selected) {
            Some(Row::Start) | None => {
                self.rows.iter().find(|row| !matches!(row, Row::Start))
            }
            row => row,
        };
        let text = match row {
            Some(Row::Task(suggestion)) => suggestion.title.clone(),
            Some(Row::Command(at)) => {
                let command = COMMANDS[*at].0;
                match command {
                    "/todo" | "/complete" | "/edit" => format!("{command} "),
                    _ => command.to_owned(),
                }
            }
            Some(Row::Todo(pick, suggestion)) => {
                let command = match pick {
                    Pick::Complete => "/complete",
                    Pick::Edit => "/edit",
                };
                format!("{command} {}", suggestion.title)
            }
            _ => return,
        };
        self.input.update(cx, |input, cx| input.set_text(&text, cx));
    }

    fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.text(cx);
        let store = self.store.clone();
        match self.rows.get(self.selected) {
            None => return,
            Some(Row::Start) => {
                let title = text.trim();
                if title.is_empty() {
                    return;
                }
                let parsed = store.read(cx).parse(title);
                if parsed.is_todo() {
                    store.update(cx, |store, cx| store.add_parsed(&parsed, cx));
                } else {
                    store.update(cx, |store, cx| store.start_text(title, cx));
                }
            }
            Some(Row::Task(suggestion)) => {
                store.update(cx, |store, cx| {
                    store.start_suggestion(suggestion, cx)
                });
            }
            Some(Row::Past(task, _)) => {
                let id = task.task_id;
                window.remove_window();
                Windows::get(cx).edit_task(cx, id);
                return;
            }
            Some(Row::Todo(pick, suggestion)) => {
                let Some(id) = suggestion.todo_id else { return };
                match pick {
                    Pick::Complete => {
                        store.update(cx, |store, cx| store.toggle_todo(id, cx));
                        Windows::dismiss(window, cx);
                    }
                    Pick::Edit => {
                        window.remove_window();
                        Windows::get(cx).edit_todo(cx, id);
                    }
                }
                return;
            }
            Some(&Row::Command(index)) => {
                self.run(index, &text, window, cx);
                return;
            }
        }
        Windows::dismiss(window, cx);
    }

    /// Runs a command, or, for one that needs more, waits for the rest.
    fn run(
        &mut self,
        index: usize,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let store = self.store.clone();
        let command = COMMANDS[index].0;
        if matches!(command, "/todo" | "/complete" | "/edit") {
            // `/todo buy milk` is complete. Anything else asks for more.
            let title = text
                .strip_prefix(command)
                .filter(|_| command == "/todo")
                .unwrap_or_default()
                .trim();
            if title.is_empty() {
                let more = format!("{command} ");
                self.input.update(cx, |input, cx| input.set_text(&more, cx));
            } else {
                store.update(cx, |store, cx| store.add_todo(title, cx));
                Windows::dismiss(window, cx);
            }
            return;
        }
        // The panel takes the place of the launcher, so nothing is handed back.
        if matches!(command, "/stats" | "/settings") {
            window.remove_window();
            let tab = if command == "/stats" {
                Tab::Stats
            } else {
                Tab::Settings
            };
            Windows::get(cx).show_panel(cx, tab);
            return;
        }
        match command {
            "/stop" => store.update(cx, |store, cx| store.stop(cx)),
            "/push" => {
                store.update(cx, |store, cx| store.push_back_running(cx))
            }
            _ => store.update(cx, |store, cx| store.export(cx)),
        }
        Windows::dismiss(window, cx);
    }
}

impl Focusable for Launcher {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

/// A title with the letters that matched in the accent colour.
fn highlighted(theme: Theme, suggestion: &Suggestion) -> StyledText {
    let starts: Vec<usize> = suggestion
        .title
        .char_indices()
        .map(|(at, _)| at)
        .chain([suggestion.title.len()])
        .collect();
    let highlights = suggestion.indices.iter().filter_map(|&index| {
        let index = index as usize;
        let from = *starts.get(index)?;
        let to = *starts.get(index + 1)?;
        Some((
            from..to,
            HighlightStyle {
                color: Some(theme.accent.into()),
                ..Default::default()
            },
        ))
    });
    StyledText::new(suggestion.title.clone()).with_highlights(highlights)
}

impl Render for Launcher {
    fn render(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = self.store.read(cx).theme.theme(window.appearance());
        let selected = self.selected;
        let command = self.command;
        let row = |index: usize| {
            div()
                .id(("row", index))
                .h(px(46.))
                .flex_none()
                .mx(px(13.))
                .px(px(15.))
                .flex()
                .items_center()
                .justify_between()
                .rounded(px(7.))
                .text_size(px(13.))
                .cursor_pointer()
                .relative()
                .when(index == selected, |row| row.bg(theme.soft))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.selected = index;
                    this.confirm(window, cx);
                }))
        };
        let enter = |index: usize| {
            div()
                .when(index != selected, |mark| mark.invisible())
                .text_color(theme.mute)
                .child("↵")
        };
        let hint = |left: &'static str, right: &'static str| {
            div()
                .flex()
                .justify_between()
                .px(px(28.))
                .py(px(15.))
                .border_t_1()
                .border_color(theme.line)
                .text_size(px(12.))
                .text_color(theme.mute)
                .child(left)
                .child(right)
        };
        let text = self.text(cx);
        let totals = self.store.read(cx).week_totals();
        let list = div().flex().flex_col().py(px(6.)).children(
            self.rows.iter().enumerate().map(|(at, line)| {
                let item = match line {
                    Row::Start => {
                        let parsed = self.store.read(cx).parse(text.trim());
                        let (label, meta) = if text.trim().is_empty() {
                            ("Start a task or to-do".to_owned(), String::new())
                        } else if parsed.is_todo() {
                            (
                                format!("Add to-do “{}”", parsed.title),
                                Store::describe(&parsed),
                            )
                        } else {
                            (format!("Start “{}”", text.trim()), String::new())
                        };
                        row(at)
                            .font_weight(FontWeight::MEDIUM)
                            .child(label)
                            .child(
                                div()
                                    .flex()
                                    .gap(px(12.))
                                    .text_size(px(12.))
                                    .font_weight(FontWeight::NORMAL)
                                    .text_color(theme.mute)
                                    .child(meta)
                                    .child(enter(at)),
                            )
                    }
                    Row::Task(suggestion) => {
                        let meta = totals
                            .get(&suggestion.title.to_lowercase())
                            .filter(|seconds| **seconds >= 60)
                            .map(|seconds| {
                                format!(
                                    "{} this week",
                                    format::duration(*seconds)
                                )
                            })
                            .unwrap_or_default();
                        row(at).child(highlighted(theme, suggestion)).child(
                            div()
                                .flex()
                                .gap(px(12.))
                                .text_size(px(12.))
                                .text_color(theme.mute)
                                .child(meta)
                                .child(enter(at)),
                        )
                    }
                    Row::Command(index) => {
                        let (name, about) = COMMANDS[*index];
                        row(at)
                            .child(
                                div()
                                    .flex()
                                    .child(
                                        div()
                                            .w(px(103.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .child(name),
                                    )
                                    .child(
                                        div()
                                            .text_color(theme.mute)
                                            .child(about),
                                    ),
                            )
                            .child(enter(at))
                    }
                    Row::Todo(_, suggestion) => row(at)
                        .child(highlighted(theme, suggestion))
                        .child(enter(at)),
                    Row::Past(task, line) => {
                        row(at).child(task.task_title.clone()).child(
                            div()
                                .flex()
                                .gap(px(12.))
                                .text_size(px(12.))
                                .text_color(theme.mute)
                                .child(line.clone())
                                .child(enter(at)),
                        )
                    }
                };
                // Last, so it paints over the row's own content.
                item.when(command && at < 6, |item| {
                    item.child(
                        div()
                            .absolute()
                            .right(px(10.))
                            .top(px(11.))
                            .w(px(24.))
                            .h(px(24.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(6.))
                            .bg(theme.bg)
                            .border_1()
                            .border_color(theme.line)
                            .text_size(px(12.))
                            .text_color(theme.mute)
                            .child((at + 1).to_string()),
                    )
                })
            }),
        );
        // The rows are the direct children, so scrolling to one works.
        let list = list
            .id("list")
            .flex_1()
            .min_h_0()
            .border_t_1()
            .border_color(theme.line)
            .overflow_y_scroll()
            .track_scroll(&self.scroll);
        let count = self.rows.len();
        div()
            .size_full()
            .key_context("Launcher")
            .capture_any_mouse_down(cx.listener(|this, _, window, cx| {
                window.focus(&this.focus, cx);
            }))
            .on_modifiers_changed(cx.listener(
                |this, event: &gpui::ModifiersChangedEvent, _, cx| {
                    let held = event.modifiers.secondary(cx);
                    if this.command != held {
                        this.command = held;
                        cx.notify();
                    }
                },
            ))
            .capture_key_down(cx.listener(
                |this, event: &gpui::KeyDownEvent, window, cx| {
                    let keystroke = &event.keystroke;
                    if !keystroke.modifiers.secondary(cx) {
                        return;
                    }
                    let Some(number) = keystroke
                        .key
                        .parse::<usize>()
                        .ok()
                        .filter(|n| (1..=6).contains(n))
                    else {
                        return;
                    };
                    if number <= this.rows.len() {
                        this.selected = number - 1;
                        cx.stop_propagation();
                        this.confirm(window, cx);
                    }
                },
            ))
            .on_action(cx.listener(|_, _: &Close, window, cx| {
                Windows::dismiss(window, cx);
            }))
            .on_action(cx.listener(move |this, _: &Next, _, cx| {
                this.selected = (this.selected + 1).min(count.max(1) - 1);
                this.scroll.scroll_to_item(this.selected);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &Previous, _, cx| {
                this.selected = this.selected.saturating_sub(1);
                this.scroll.scroll_to_item(this.selected);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &Complete, _, cx| {
                this.complete(cx);
            }))
            .on_action(cx.listener(|this, _: &Confirm, window, cx| {
                this.confirm(window, cx);
            }))
            .bg(theme.bg)
            .text_color(theme.fg)
            .font_family(SANS)
            .rounded(px(15.))
            .border_1()
            .border_color(theme.line)
            .overflow_hidden()
            .flex()
            .flex_col()
            .child(div().px(px(28.)).py(px(31.)).child(self.input.clone()))
            .child(list)
            .when(!text.starts_with('/'), |view| {
                view.child(hint("Type / for commands", "esc to close"))
            })
    }
}
