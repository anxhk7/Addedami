use super::*;

impl App {
    pub(super) fn library_status(&mut self, ui: &mut Ui) {
        if let Some(text) = &self.notice
            && theme::notice(ui, text, colors().glow)
        {
            self.notice = None;
        }
        if self.lib.recovery_needed {
            ui.horizontal_wrapped(|ui| {
                ui.set_row_height(33.);
                ui.colored_label(theme::WARNING, "Some saved library data is unavailable.");
                if ui
                    .add_enabled(self.scan.is_none(), Button::new("Review backups…"))
                    .clicked()
                {
                    self.backups = Some(Vec::new());
                    self.run(ui.ctx(), Change::Backups);
                }
                if ui.button("Scan notes").clicked() {
                    self.scan_notes = true;
                    self.settings = true;
                }
            });
            return;
        }
        if self.lib.database.is_some() && !self.lib.import_ready {
            ui.horizontal_wrapped(|ui| {
                ui.set_row_height(33.);
                ui.colored_label(
                    colors().muted,
                    "Import paused. Could not read all 0.3.0 files.",
                );
                if ui.button("Scan notes").clicked() {
                    self.scan_notes = true;
                    self.settings = true;
                }
            });
            return;
        }
        if !self.lib.first_run || (self.lib.games.is_empty() && self.lib.legacy.count() == 0) {
            return;
        }
        let mut change = None;
        Frame::new()
            .fill(colors().panel)
            .corner_radius(10)
            .inner_margin(14)
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(
                    RichText::new("Welcome to Addedami Native Preview")
                        .size(19.)
                        .color(colors().glow),
                );
                change = ui
                    .add_enabled_ui(self.scan.is_none(), |ui| kind_chips(ui, &self.lib.off))
                    .inner;
                ui.colored_label(colors().muted, "Change this later in Emulators & folders.");
                let profile = &self.lib.legacy;
                let live = profile.count() > 0;
                if live {
                    ui.label(format!(
                        "Found {} games and {} folders in Addedami 0.3.0. \
                         Keep reading live to see future changes, or review a fixed copy. \
                         Your original files stay untouched.",
                        profile.entries.len(),
                        profile.folders.len()
                    ));
                } else {
                    ui.label("Choose a game to play, or add an emulator and a games folder.");
                }
                ui.horizontal(|ui| {
                    if live && ui.add(theme::primary("Review import…")).clicked() {
                        self.review = true;
                    } else if !live && ui.add(theme::primary("Emulators & folders")).clicked() {
                        self.scan_notes = false;
                        self.settings = true;
                        self.lib.first_run = false;
                    }
                    if ui
                        .button(if live { "Keep reading live" } else { "Dismiss" })
                        .clicked()
                    {
                        self.lib.first_run = false;
                    }
                });
            });
        ui.add_space(8.);
        if let Some(change) = change {
            self.run(ui.ctx(), change);
        }
    }

    pub(super) fn backup_dialog(&mut self, ctx: &Context) {
        let Some(files) = &self.backups else { return };
        let mut change = None;
        let mut close = false;
        let busy = self.scan.is_some();
        let modal = theme::dialog(ctx, "library backups", |ui| {
            ui.set_width(500.);
            ui.heading("Library backups");
            if let Some(text) = &self.message {
                ui.colored_label(theme::WARNING, text);
            }
            if busy {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Working on your library…");
                });
                return;
            }
            if let Some(file) = self.restore.and_then(|i| files.get(i)) {
                ui.label("Restore this backup?");
                ui.colored_label(colors().glow, backup_label(&file.name));
                ui.label(
                    "This replaces native settings, imported data, edits, matches and chosen covers. \
                     Games and your 0.3.0 profile stay in place.",
                );
                ui.label(
                    "Addedami saves the current library first. If the database is corrupt, \
                     it keeps the damaged file separately.",
                );
                ui.label("Only restore backups you trust. They can change which executables run.");
                ui.horizontal(|ui| {
                    if ui.button("Cancel").clicked() {
                        self.restore = None;
                    }
                    if ui.add(theme::destructive("Restore library")).clicked() {
                        change = Some(Change::Restore(file.name.clone()));
                        self.restore = None;
                    }
                });
                return;
            }
            ui.label(
                "Backups include native settings, imported data, edits, matches and chosen covers. \
                 Games and downloaded artwork stay in their original locations.",
            );
            if let Some(root) = self.location.root() {
                let folder = root.join("backups");
                ui.colored_label(colors().muted, folder.display().to_string());
            }
            ui.separator();
            if files.is_empty() {
                ui.label("No backups found.");
            }
            ScrollArea::vertical()
                .auto_shrink([false, true])
                .max_height(210.)
                .show(ui, |ui| {
                    for (index, file) in files.iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.set_height(33.);
                            if ui.button("Restore…").clicked() {
                                self.restore = Some(index);
                            }
                            ui.label(format!("{} KiB", file.bytes.div_ceil(1024)));
                            ui.add(Label::new(backup_label(&file.name)).truncate())
                                .on_hover_text(&file.name);
                        });
                    }
                });
            ui.separator();
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(self.lib.database.is_some(), theme::primary("Back up now"))
                    .clicked()
                {
                    change = Some(Change::Backup);
                }
                if ui.button("Close").clicked() {
                    close = true;
                }
            });
        });
        if let Some(change) = change {
            self.run(ctx, change);
        } else if !busy && (close || modal.should_close()) && self.restore.take().is_none() {
            self.backups = None;
        }
    }
}

fn backup_label(name: &str) -> String {
    let mut parts = name.split('_');
    let (Some(date), Some(time), Some(reason)) = (parts.next(), parts.next(), parts.next()) else {
        return name.to_owned();
    };
    let reason = match reason {
        "manual" => "Manual backup",
        "before-upgrade" => "Before database upgrade",
        "before-restore" => "Before restore",
        "before-import" => "Before import",
        "before-live" => "Before switching to live data",
        "before-move" => "Before reconnecting a folder",
        _ => return name.to_owned(),
    };
    format!("{date}  {}    {reason}", time.replace('-', ":"))
}
