//! What the panel does in answer to clicks and keys.

use ember_core::{Date, DeleteScope, Uuid};
use gpui::Window;
use gpui::{AppContext as _, Context};

use super::{ContextMenu, Panel, Target, height, monday, width};
use crate::components::{CHOICE_HEIGHT, MENU_WIDTH};
use crate::input::TextInput;

impl Panel {
    /// Takes the next key combination as the launcher's hotkey.
    pub(super) fn record(
        &mut self,
        event: &gpui::KeyDownEvent,
        cx: &mut Context<Self>,
    ) {
        let keystroke = &event.keystroke;
        if keystroke.key == "escape" {
            self.recording = false;
            cx.notify();
            return;
        }
        let modifiers = keystroke.modifiers;
        let mut text = String::new();
        for (held, name) in [
            (modifiers.control, "Ctrl"),
            (modifiers.alt, "Alt"),
            (modifiers.shift, "Shift"),
            (modifiers.platform, "Cmd"),
        ] {
            if held {
                text.push_str(name);
                text.push('+');
            }
        }
        let mut letters = keystroke.key.chars();
        if let Some(first) = letters.next() {
            text.extend(first.to_uppercase());
            text.push_str(letters.as_str());
        }
        let result = self
            .store
            .update(cx, |store, cx| store.set_hotkey(&text, cx));
        self.hotkey_error = result.err();
        self.recording = false;
        cx.notify();
    }

    /// Starts typing a new name for the running task.
    pub fn start_rename(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(task) = self.store.read(cx).running.clone() else {
            return;
        };
        let theme = self.theme(window, cx);
        let input = cx.new(|cx| TextInput::new(cx, theme, 16., "Task"));
        input.update(cx, |input, cx| input.set_text(&task.task_title, cx));
        let focus = gpui::Focusable::focus_handle(input.read(cx), cx);
        window.focus(&focus, cx);
        self.renaming = Some(input);
        cx.notify();
    }

    /// Gives the running task the name that was typed.
    pub fn finish_rename(&mut self, cx: &mut Context<Self>) {
        if let Some(input) = self.renaming.take() {
            let title = input.read(cx).text().to_owned();
            self.store
                .update(cx, |store, cx| store.rename_running(&title, cx));
        }
        cx.notify();
    }

    /// Opens the menu of a to-do where it was right clicked, kept inside the
    /// window.
    pub fn open_menu(
        &mut self,
        what: Target,
        event: &gpui::MouseDownEvent,
        cx: &mut Context<Self>,
    ) {
        // How many choices the menu will have, to keep it all in the window.
        let choices = match &what {
            Target::Todo(_) => 6,
            Target::Session(_) => 2,
            Target::Sessions(_) => 1,
        };
        let room = gpui::point(
            gpui::px(width() - crate::scale::length(MENU_WIDTH) - 8.),
            gpui::px(
                height()
                    - crate::scale::length(
                        CHOICE_HEIGHT * choices as f32 + 20.,
                    ),
            ),
        );
        let at = gpui::point(
            event.position.x.min(room.x),
            event.position.y.min(room.y),
        );
        self.menu = Some(ContextMenu { what, at });
        cx.notify();
    }

    /// Shows a day in Stats, with its month and week.
    pub fn select_day(&mut self, day: Date) {
        self.day = day;
        self.month = day.first_of_month();
        self.week = monday(day);
    }

    /// Deletes a to-do, after asking if it repeats.
    pub fn delete_todo(&mut self, id: Uuid, cx: &mut Context<Self>) {
        self.menu = None;
        if self.store.read(cx).asks_scope(id) {
            self.confirm_series = Some(id);
            cx.notify();
        } else {
            self.confirm_todo = Some(id);
            cx.notify();
        }
    }

    pub(super) fn finish_delete(
        &mut self,
        id: Uuid,
        scope: DeleteScope,
        cx: &mut Context<Self>,
    ) {
        self.confirm_series = None;
        self.confirm_todo = None;
        self.store
            .update(cx, |store, cx| store.delete_todo(id, scope, cx));
        self.close_form(cx);
    }
}
