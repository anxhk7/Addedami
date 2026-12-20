use super::*;

impl App {
    pub(super) fn library_status(&mut self, ui: &mut Ui) {
        if let Some(text) = &self.notice
            && theme::notice(ui, text, colors().glow)
        {
            self.notice = None;
        }
        if self.lib.recovery_needed {
            let c = colors();
            Frame::new()
                .fill(c.warning_fill)
                .stroke(Stroke::new(1_f32, c.warning.gamma_multiply(0.45)))
                .corner_radius(10)
                .inner_margin(Margin::symmetric(14, 9))
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.set_row_height(32.);
                        ui.colored_label(
                            c.warning,
                            RichText::new("Some saved library data is unavailable.")
                                .font(theme::semibold(14.)),
                        );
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
                });
            ui.add_space(6.);
            return;
        }
        if self.lib.database.is_some() && !self.lib.import_ready {
            Frame::new()
                .fill(colors().panel)
                .stroke(Stroke::new(1_f32, colors().outline.gamma_multiply(0.8)))
                .corner_radius(10)
                .inner_margin(Margin::symmetric(14, 9))
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.set_row_height(32.);
                        ui.colored_label(
                            colors().muted,
                            "Import paused. Could not read all 0.3.0 files.",
                        );
                        if ui.button("Scan notes").clicked() {
                            self.scan_notes = true;
                            self.settings = true;
                        }
                    });
                });
            ui.add_space(6.);
            return;
        }
        if !self.lib.first_run || (self.lib.games.is_empty() && self.lib.legacy.count() == 0) {
            return;
        }
        let mut change = None;
        let c = colors();
        Frame::new()
            .fill(c.panel)
            .stroke(Stroke::new(1_f32, c.glass_edge.gamma_multiply(0.45)))
            .corner_radius(12)
            .inner_margin(16)
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                let card = ui.max_rect().expand(16.);
                let glow_clip = card.with_max_y(card.top() + 140.).intersect(ui.clip_rect());
                let clipped = ui.painter().with_clip_rect(glow_clip);
                theme::paint_radial_glow(
                    &clipped,
                    pos2(card.left() + 160., card.top() + 20.),
                    260.,
                    120.,
                    c.ambient.gamma_multiply(0.24),
                );
                clipped.hline(
                    (card.left() + 14.)..=(card.right() - 14.),
                    card.top() + 1.,
                    Stroke::new(1_f32, Color32::from_white_alpha(38)),
                );
                ui.label(
                    RichText::new("Welcome to Addedami Native Preview")
                        .font(theme::semibold(19.))
                        .color(c.glow),
                );
                ui.add_space(2.);
                change = ui
                    .add_enabled_ui(self.scan.is_none(), |ui| kind_chips(ui, &self.lib.off))
                    .inner;
                ui.colored_label(c.muted, "Change this later in Emulators & folders.");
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
                ui.add_space(4.);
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
        ui.add_space(10.);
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
                ui.colored_label(colors().warning, text);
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
                theme::inset_box(ui, |ui| {
                    ui.label(
                        RichText::new(folder.display().to_string())
                            .size(12.5)
                            .color(colors().muted),
                    );
                });
            }
            ui.add_space(2.);
            if files.is_empty() {
                ui.colored_label(colors().muted, "No backups found.");
            }
            ScrollArea::vertical()
                .auto_shrink([false, true])
                .max_height(210.)
                .show(ui, |ui| {
                    for (index, file) in files.iter().enumerate() {
                        theme::inset_box(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.set_height(30.);
                                if ui.button("Restore…").clicked() {
                                    self.restore = Some(index);
                                }
                                ui.colored_label(
                                    colors().glow,
                                    RichText::new(format!("{} KiB", file.bytes.div_ceil(1024)))
                                        .font(theme::semibold(13.)),
                                );
                                ui.add(Label::new(backup_label(&file.name)).truncate())
                                    .on_hover_text(&file.name);
                            });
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
