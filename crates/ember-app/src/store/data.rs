use ember_core::Settings;
use ember_platform::{Hotkey, HotkeyId};
use gpui::Context;

use crate::theme::ThemeMode;

use super::*;

impl Store {
    /// Deletes every to-do, task and setting, and goes back to the defaults.
    pub fn delete_all(&mut self, cx: &mut Context<Self>) {
        self.attempt(self.core.delete_all_data(), cx);
        self.pause_when_asleep = true;
        self.move_missed = true;
        self.notifications = true;
        self.resume_last = false;
        self.settings = Settings::default();
        self.settings_error = None;
        self.theme = ThemeMode::System;
        crate::scale::set(1.);
        self.away = None;
        self.recovered = None;
        self.pending_delete = None;
        self.note = None;
        if let Some(text) = HotkeyId::Launcher.default_hotkey()
            && let Ok(hotkey) = text.parse::<Hotkey>()
            && self.tray.bind_hotkey(HotkeyId::Launcher, &hotkey).is_ok()
        {
            self.launcher_key = text.to_owned();
        }
        self.changed(cx);
    }

    /// Asks where to save, and writes everything there as one zip of
    /// spreadsheets.
    pub fn export(&mut self, cx: &mut Context<Self>) {
        let folder = dirs::download_dir()
            .or_else(dirs::home_dir)
            .unwrap_or_default();
        let target = cx.prompt_for_new_path(&folder, Some("ember-export.zip"));
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(path))) = target.await else {
                return;
            };
            let _ = this.update(cx, |store, cx| {
                store.note = Some(match store.write_export(&path) {
                    Ok(()) => format!("Saved to {}", path.display()),
                    Err(error) => format!("Could not export: {error}"),
                });
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn write_export(
        &self,
        path: &std::path::Path,
    ) -> std::result::Result<(), String> {
        use std::io::Write;
        let failed = |error: &dyn std::fmt::Display| error.to_string();
        let export = self.core.export().map_err(|e| failed(&e))?;
        let file = std::fs::File::create(path).map_err(|e| failed(&e))?;
        let mut zip = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default();
        for (name, text) in [
            ("tasks.csv", &export.tasks),
            ("todos.csv", &export.todos),
            ("settings.csv", &export.settings),
        ] {
            zip.start_file(name, options).map_err(|e| failed(&e))?;
            zip.write_all(text.as_bytes()).map_err(|e| failed(&e))?;
        }
        zip.finish().map_err(|e| failed(&e))?;
        Ok(())
    }
}
