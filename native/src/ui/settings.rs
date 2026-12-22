//! Settings page rendered in the main content area beside the sidebar.
use super::*;

const SCAN_NOTES_SCROLL: &str = "settings scroll scan notes";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum SettingsTab {
    General,
    Appearance,
    Library,
    Emulators,
    Advanced,
    About,
}

impl SettingsTab {
    pub(super) const ALL: [Self; 6] = [
        Self::General,
        Self::Appearance,
        Self::Library,
        Self::Emulators,
        Self::Advanced,
        Self::About,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Appearance => "Appearance",
            Self::Library => "Library",
            Self::Emulators => "Emulators",
            Self::Advanced => "Advanced",
            Self::About => "About",
        }
    }

    pub(super) fn row_id(self) -> &'static str {
        match self {
            Self::General => "settings row general",
            Self::Appearance => "settings row appearance",
            Self::Library => "settings row library",
            Self::Emulators => "settings row emulators",
            Self::Advanced => "settings row advanced",
            Self::About => "settings row about",
        }
    }

    fn chip_id(self) -> &'static str {
        match self {
            Self::General => "settings tab general",
            Self::Appearance => "settings tab appearance",
            Self::Library => "settings tab library",
            Self::Emulators => "settings tab emulators",
            Self::Advanced => "settings tab advanced",
            Self::About => "settings tab about",
        }
    }

    fn chip_width(self) -> f32 {
        match self {
            Self::General => 70.,
            Self::Appearance => 94.,
            Self::Library => 66.,
            Self::Emulators => 84.,
            Self::Advanced => 82.,
            Self::About => 60.,
        }
    }

    fn tip(self) -> &'static str {
        match self {
            Self::General => "Library kinds and cover downloads",
            Self::Appearance => "Theme, accent color and controller buttons",
            Self::Library => "Add games, saved sources and scan notes",
            Self::Emulators => "Emulator executables and detected cores",
            Self::Advanced => "0.3.0 import and library backups",
            Self::About => "Version, updates and last scan",
        }
    }
}

/// Where a controller's first move in Settings lands: the open section's
/// row in the list, or its chip when the window is narrow.
pub(super) fn focus_target(ctx: &Context, tab: SettingsTab) -> Id {
    let row = Id::new(tab.row_id());
    if ctx.read_response(row).is_some() {
        row
    } else {
        Id::new(tab.chip_id())
    }
}

/// Scrolls the control that just took focus into sight, as a controller or
/// the arrow keys move through a long section.
pub(super) fn reveal_focus(ui: &Ui) {
    let Some(id) = ui.memory(|m| m.focused()) else {
        return;
    };
    if let Some(response) = ui.ctx().read_response(id)
        && response.gained_focus()
        && response.layer_id == ui.layer_id()
        && ui.min_rect().contains_rect(response.rect)
    {
        ui.scroll_to_rect(response.rect.expand(8.), None);
    }
}

impl App {
    pub(super) fn open_scan_notes(&mut self, ctx: &Context) {
        self.settings = Some(SettingsTab::Library);
        ctx.data_mut(|d| d.insert_temp(Id::new(SCAN_NOTES_SCROLL), true));
    }

    pub(super) fn settings_page(&mut self, ui: &mut Ui, tab: SettingsTab) {
        let c = colors();
        let mut close = false;
        ui.horizontal(|ui| {
            ui.set_height(36.);
            if back_button(ui).clicked() {
                close = true;
            }
            ui.add_space(4.);
            ui.label(
                RichText::new("Settings")
                    .font(theme::semibold(22.))
                    .color(c.text),
            );
        });
        if close {
            self.settings = None;
            return;
        }
        ui.add_space(12.);

        let mut current = tab;
        let wide = ui.available_width() >= 640.;
        // Opened or returned to by a controller or the keys: the outline
        // starts on the page's category, drawn from this first frame.
        if self.cursor.area != Area::Mouse
            && !self.dialog_open(ui.ctx())
            && ui.memory(|m| m.focused()).is_none()
        {
            let id = if wide { tab.row_id() } else { tab.chip_id() };
            ui.memory_mut(|m| m.request_focus(Id::new(id)));
        }
        let action = if wide {
            let body = ui.available_rect_before_wrap();
            let nav_width = 170.;
            let divider_x = body.left() + nav_width + 14.;
            let content_left = divider_x + 21.;
            let left_rect = Rect::from_min_size(body.min, vec2(nav_width, body.height()));
            let content_rect = Rect::from_min_max(
                pos2(content_left, body.top()),
                pos2(body.right().max(content_left + 1.), body.bottom()),
            );
            ui.scope_builder(UiBuilder::new().max_rect(left_rect), |ui| {
                category_list(ui, &mut current);
            });
            ui.painter().vline(
                divider_x,
                body.y_range(),
                Stroke::new(1_f32, c.outline.gamma_multiply(0.5)),
            );
            ui.scope_builder(UiBuilder::new().max_rect(content_rect), |ui| {
                self.settings_content(ui, current)
            })
            .inner
        } else {
            category_chips(ui, &mut current);
            ui.add_space(12.);
            self.settings_content(ui, current)
        };

        if self.settings.is_some() {
            self.settings = Some(current);
        }
        // A custom color changes all the while it is dragged.
        if self.saved_accent != self.accent && !ui.input(|i| i.pointer.any_down()) {
            self.saved_accent = self.accent;
            self.save_choice(VIEWS[0], store::ViewChoice::Accent(self.accent));
        }
        if let Some(action) = action {
            self.run(ui.ctx(), action);
        }
    }

    fn settings_content(&mut self, ui: &mut Ui, tab: SettingsTab) -> Option<Change> {
        ui.spacing_mut().scroll.floating_allocated_width = theme::SCROLL_GUTTER;
        let inner_width = (ui.available_width() - theme::SCROLL_GUTTER).clamp(1., 680.);
        let jump_to_notes = tab == SettingsTab::Library
            && ui.ctx().data(|d| {
                d.get_temp::<bool>(Id::new(SCAN_NOTES_SCROLL))
                    .unwrap_or(false)
            });
        ScrollArea::vertical()
            .id_salt(("settings", tab))
            .animated(!jump_to_notes)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.set_max_width(inner_width);
                    let change = match tab {
                        SettingsTab::General => self.settings_general(ui),
                        SettingsTab::Appearance => {
                            self.settings_appearance(ui);
                            self.settings_buttons(ui);
                            None
                        }
                        SettingsTab::Library => self.settings_library(ui),
                        SettingsTab::Emulators => self.settings_emulators(ui),
                        SettingsTab::Advanced => self.settings_advanced(ui),
                        SettingsTab::About => {
                            self.settings_about(ui);
                            None
                        }
                    };
                    reveal_focus(ui);
                    change
                })
                .inner
            })
            .inner
    }

    fn settings_general(&mut self, ui: &mut Ui) -> Option<Change> {
        let mut action = None;
        let recovery_needed = self.lib.recovery_needed;
        let mut downloads = self.lib.downloads;
        ui.add_enabled_ui(self.scan.is_none(), |ui| {
            if !recovery_needed {
                if let Some(change) = kind_chips(ui, &self.lib.off) {
                    action = Some(change);
                }
                section_divider(ui);
            }
            section_heading(ui, "Covers");
            if switch(ui, &mut downloads, "Download missing covers automatically")
                .on_hover_text(
                    "Looks for art for the games in view on GameTDB, GitHub and the Epic, Riot \
                     and Microsoft stores, and for PC games on Steam. Art on this PC works \
                     offline.",
                )
                .changed()
            {
                action = Some(Change::Downloads(downloads));
            }
            if let Some(art) = &mut self.art {
                let count = art.missing_in_view().count();
                if count > 0
                    && ui
                        .button(format!("Retry missing covers ({count})"))
                        .clicked()
                {
                    art.retry_visible();
                    ui.ctx().request_repaint();
                }
            }
            section_divider(ui);
            section_heading(ui, "Startup");
            let mut open_at_sign_in = *self
                .open_at_sign_in
                .get_or_insert_with(crate::startup::enabled);
            if switch(
                ui,
                &mut open_at_sign_in,
                "Open Addedami when you sign in to Windows",
            )
            .changed()
            {
                if let Err(err) = crate::startup::set(open_at_sign_in) {
                    self.toasts.push(toast::Kind::Error, err);
                }
                self.open_at_sign_in = Some(crate::startup::enabled());
            }
        });
        action
    }

    fn settings_appearance(&mut self, ui: &mut Ui) {
        if self.lib.recovery_needed {
            return;
        }
        let mut accent = self.accent;
        let mut appearance = self.appearance;
        ui.add_enabled_ui(self.scan.is_none(), |ui| {
            appearance_chips(ui, &mut appearance);
            section_divider(ui);
            accent_chips(ui, &mut accent);
            section_divider(ui);
        });
        let appearance_changed = appearance != self.appearance;
        if appearance_changed {
            self.appearance = appearance;
            self.save_choice(VIEWS[0], store::ViewChoice::Appearance(appearance));
        }
        if appearance_changed || accent != self.accent {
            self.accent = accent;
            theme::apply(ui.ctx(), accent, appearance);
            ui.ctx().request_repaint();
        }
    }

    fn settings_buttons(&mut self, ui: &mut Ui) {
        section_heading(ui, "Controller buttons");
        let mut buttons = self.buttons;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().button_padding = vec2(10., 6.);
            ui.spacing_mut().item_spacing = vec2(6., 6.);
            ui.set_row_height(31.);
            for choice in store::Buttons::ALL {
                let active = buttons == choice;
                let chip = ui.add(
                    Button::new(RichText::new(choice.label()).font(theme::semibold(13.)))
                        .selected(active)
                        .corner_radius(15),
                );
                if active {
                    theme::paint_aero_sheen(ui.painter(), chip.rect, 15., 18);
                }
                if chip.clicked() {
                    buttons = choice;
                }
            }
        });
        ui.colored_label(
            colors().muted,
            "Automatic follows the controller in use, with simple shapes for one Windows can't name.",
        );
        if buttons != self.buttons {
            self.buttons = buttons;
            self.save_choice(VIEWS[0], store::ViewChoice::Buttons(buttons));
        }
    }

    fn settings_library(&mut self, ui: &mut Ui) -> Option<Change> {
        let mut action = None;
        let lib = &self.lib;
        ui.add_enabled_ui(self.scan.is_none(), |ui| {
            section_heading(ui, "Add to library");
            ui.horizontal_wrapped(|ui| {
                if ui
                    .button("Add game files…")
                    .on_hover_text(
                        "Add just the selected files, or drop games and folders into the library",
                    )
                    .clicked()
                    && let Some(paths) = pick_games()
                {
                    action = Some(Change::AddPaths(paths));
                }
                if ui
                    .button("Add program…")
                    .on_hover_text("Add a PC game or app from its .exe or shortcut")
                    .clicked()
                    && let Some(paths) = crate::shortcut::pick_programs()
                {
                    self.adding = Some((paths, None));
                }
                if ui
                    .button("Add mixed folder…")
                    .on_hover_text("Find games for all installed emulators in one folder")
                    .clicked()
                    && let Some(path) = rfd::FileDialog::new().pick_folder()
                {
                    action = Some(Change::AddFolder(library::MIXED.into(), path));
                }
                if !lib.pending.is_empty()
                    && ui
                        .button(format!("Review matches ({})…", lib.pending.len()))
                        .clicked()
                {
                    self.matching = Some(MatchDialog::Pending(0));
                }
            });

            if !lib.sources.folders.is_empty()
                || !lib.sources.files.is_empty()
                || !lib.sources.programs.is_empty()
            {
                section_divider(ui);
                section_heading(ui, "Saved sources");
                theme::section_card(ui, |ui| {
                    ui.colored_label(
                        colors().muted,
                        "Removing a choice leaves all files on disk.",
                    );
                    for folder in &lib.sources.folders {
                        ui.horizontal(|ui| {
                            let locate = ui
                                .button("Locate…")
                                .on_hover_text("Reconnect a moved folder");
                            if locate.clicked()
                                && let Some(path) = rfd::FileDialog::new().pick_folder()
                            {
                                action = Some(Change::Locate(folder.clone(), path));
                            }
                            if ui.add(theme::destructive("Remove")).clicked() {
                                action = Some(Change::RemoveFolder(folder.clone()));
                            }
                            ui.add(
                                Label::new(format!(
                                    "{}  /  {}",
                                    folder.emulator,
                                    folder.path.display()
                                ))
                                .wrap(),
                            );
                        });
                    }
                    if !lib.sources.files.is_empty() {
                        let any_missing = lib
                            .sources
                            .files
                            .iter()
                            .any(|path| lib.missing.contains(&library::key(path)));
                        CollapsingHeader::new(format!(
                            "Individual game files ({})",
                            lib.sources.files.len()
                        ))
                        .default_open(any_missing)
                        .show(ui, |ui| {
                            for path in &lib.sources.files {
                                let missing = lib.missing.contains(&library::key(path));
                                ui.horizontal(|ui| {
                                    if missing
                                        && ui
                                            .button("Locate…")
                                            .on_hover_text("Find the moved file")
                                            .clicked()
                                        && let Some(new) = rfd::FileDialog::new().pick_file()
                                    {
                                        action = Some(Change::LocateFile(path.clone(), new));
                                    }
                                    if ui.add(theme::destructive("Remove")).clicked() {
                                        action = Some(Change::RemoveFile(path.clone()));
                                    }
                                    if missing {
                                        ui.colored_label(colors().muted, "Missing");
                                    }
                                    ui.add(Label::new(path.display().to_string()).wrap());
                                });
                            }
                        });
                    }
                    if !lib.sources.programs.is_empty() {
                        let any_missing = lib
                            .sources
                            .programs
                            .iter()
                            .any(|saved| lib.missing.contains(&library::key(&saved.path)));
                        CollapsingHeader::new(format!("Programs ({})", lib.sources.programs.len()))
                            .default_open(any_missing)
                            .show(ui, |ui| {
                                for saved in &lib.sources.programs {
                                    let missing = lib.missing.contains(&library::key(&saved.path));
                                    ui.horizontal(|ui| {
                                        if missing
                                            && ui
                                                .button("Locate…")
                                                .on_hover_text("Find the moved file")
                                                .clicked()
                                            && let Some(new) = rfd::FileDialog::new()
                                                .add_filter("Program", &["exe"])
                                                .pick_file()
                                        {
                                            action =
                                                Some(Change::LocateFile(saved.path.clone(), new));
                                        }
                                        if ui.add(theme::destructive("Remove")).clicked() {
                                            action = Some(Change::RemoveFile(saved.path.clone()));
                                        }
                                        if missing {
                                            ui.colored_label(colors().muted, "Missing");
                                        }
                                        ui.add(Label::new(saved.path.display().to_string()).wrap());
                                    });
                                }
                            });
                    }
                });
            }
        });

        section_divider(ui);
        let notes_heading = section_heading(ui, "Scan notes");
        let scroll_to_notes = ui
            .ctx()
            .data_mut(|d| d.remove_temp::<bool>(Id::new(SCAN_NOTES_SCROLL)))
            .unwrap_or(false);
        theme::section_card(ui, |ui| {
            if lib.issues.is_empty() {
                ui.colored_label(
                    colors().glow,
                    RichText::new("No problems found during the last scan.")
                        .font(theme::semibold(14.)),
                );
            }
            for (i, issue) in lib.issues.iter().enumerate() {
                if i > 0 {
                    ui.separator();
                }
                // A plain first line; the path and Windows' words below it.
                let (what, detail) = issue.split_once('\n').unwrap_or((issue, ""));
                ui.add(Label::new(what).wrap().selectable(true));
                if !detail.is_empty() {
                    let detail = RichText::new(detail).size(12.5).color(colors().muted);
                    ui.add(Label::new(detail).wrap().selectable(true));
                }
            }
        });
        ui.add_space(4.);
        ui.colored_label(
            colors().muted,
            format!(
                "Reused {} disc headers and {} archive listings from the last scan.",
                lib.reused_headers, lib.reused_archives
            ),
        );
        if scroll_to_notes {
            ui.scroll_to_rect_animation(
                notes_heading.rect,
                Some(Align::TOP),
                style::ScrollAnimation::none(),
            );
        }
        action
    }

    fn settings_emulators(&mut self, ui: &mut Ui) -> Option<Change> {
        let mut action = None;
        let lib = &self.lib;
        ui.add_enabled_ui(self.scan.is_none(), |ui| {
            section_heading(ui, "Add emulator");
            if ui.add(theme::primary("Choose emulator…")).clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("Emulator", &["exe"])
                    .pick_file()
            {
                if let Some(emu) = catalog::identify(&path) {
                    action = Some(Change::Emulator(emu.id.into(), Some(path)));
                } else {
                    (self.toasts).push(
                        toast::Kind::Warning,
                        "Choose an emulator with its original filename.",
                    );
                }
            }
            if !lib.sources.executables.is_empty() {
                section_divider(ui);
                section_heading(ui, "Saved emulators");
                theme::section_card(ui, |ui| {
                    for (id, path) in &lib.sources.executables {
                        ui.horizontal(|ui| {
                            if ui.button("Use default").clicked() {
                                action = Some(Change::Emulator(id.clone(), None));
                            }
                            ui.add(Label::new(path.display().to_string()).wrap());
                        });
                    }
                });
            }
            if !lib.installs.is_empty() {
                section_divider(ui);
                section_heading(ui, "Detected emulators");
                for install in &lib.installs {
                    theme::section_card(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.set_height(32.);
                            ui.label(RichText::new(install.emu.name).font(theme::semibold(15.)));
                            if install.automatic {
                                Frame::new()
                                    .fill(colors().panel)
                                    .stroke(Stroke::new(1_f32, colors().glow.gamma_multiply(0.45)))
                                    .corner_radius(10)
                                    .inner_margin(Margin::symmetric(8, 2))
                                    .show(ui, |ui| {
                                        ui.label(
                                            RichText::new("Detected")
                                                .font(theme::semibold(11.5))
                                                .color(colors().glow),
                                        );
                                    });
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.button("Add games folder…").clicked()
                                    && let Some(path) = rfd::FileDialog::new().pick_folder()
                                {
                                    action = Some(Change::AddFolder(install.emu.id.into(), path));
                                }
                            });
                        });
                        ui.add(
                            Label::new(
                                RichText::new(install.path.display().to_string())
                                    .size(12.5)
                                    .color(colors().muted),
                            )
                            .wrap(),
                        );
                        if let Some(folder) = &install.core_dir {
                            if install.cores.is_empty() {
                                ui.label(NO_CORES);
                                ui.add(
                                    Label::new(
                                        RichText::new(folder.display().to_string())
                                            .color(colors().muted),
                                    )
                                    .wrap(),
                                );
                            } else {
                                ui.collapsing(
                                    format!("Compatible cores ({})", install.cores.len()),
                                    |ui| {
                                        ui.add(
                                            Label::new(
                                                RichText::new(folder.display().to_string())
                                                    .color(colors().muted),
                                            )
                                            .wrap(),
                                        );
                                        for core in &install.cores {
                                            let mut systems: Vec<_> = core
                                                .formats
                                                .iter()
                                                .map(|&(id, _)| catalog::system_name(id))
                                                .collect();
                                            systems.dedup();
                                            ui.label(format!(
                                                "{}   /   {}",
                                                core.name,
                                                systems.join(", ")
                                            ))
                                            .on_hover_text(core.path.display().to_string());
                                        }
                                        ui.label(CORE_HELP);
                                    },
                                );
                            }
                        }
                    });
                }
            }
        });
        action
    }

    fn settings_advanced(&mut self, ui: &mut Ui) -> Option<Change> {
        let mut action = None;
        let lib = &self.lib;
        section_heading(ui, "0.3.0 library");
        ui.horizontal_wrapped(|ui| {
            ui.set_row_height(33.);
            ui.colored_label(
                colors().muted,
                RichText::new(if lib.imported {
                    "Imported 0.3.0 library"
                } else {
                    "Live 0.3.0 library"
                })
                .font(theme::semibold(13.5)),
            );
            if ui
                .add_enabled(
                    self.scan.is_none() && lib.import_ready,
                    Button::new(if lib.imported {
                        "Review import"
                    } else {
                        "Review & import…"
                    }),
                )
                .clicked()
            {
                self.review = true;
            }
        });
        section_divider(ui);
        section_heading(ui, "Backups");
        if ui
            .add_enabled(self.scan.is_none(), Button::new("Backups…"))
            .clicked()
        {
            self.backups = Some(Vec::new());
            action = Some(Change::Backups);
        }
        action
    }

    fn settings_about(&mut self, ui: &mut Ui) {
        let c = colors();
        section_heading(ui, "Application");
        ui.label(
            RichText::new("Addedami")
                .font(theme::semibold(16.))
                .color(c.text),
        );
        ui.colored_label(c.muted, format!("Version {}", env!("CARGO_PKG_VERSION")));
        section_divider(ui);
        section_heading(ui, "Updates");
        let mut check_now = false;
        let mut install_path = None;
        match &self.update {
            UpdateState::NotInstalled => {
                ui.colored_label(c.muted, "Updates are available in the installed app.");
            }
            UpdateState::Checking => {
                ui.colored_label(c.muted, "Checking for updates…");
                ui.horizontal(|ui| {
                    ui.set_min_height(33.);
                });
            }
            UpdateState::Downloading(version) => {
                ui.colored_label(c.muted, format!("Downloading Addedami {version}…"));
                ui.horizontal(|ui| {
                    ui.set_min_height(33.);
                });
            }
            UpdateState::Current => {
                ui.colored_label(c.muted, "You have the newest version.");
                ui.horizontal(|ui| {
                    ui.set_min_height(33.);
                    if ui.button("Check again").clicked() {
                        check_now = true;
                    }
                });
            }
            UpdateState::Failed(reason) => {
                ui.colored_label(c.muted, format!("Couldn't check for updates. {reason}"));
                ui.horizontal(|ui| {
                    ui.set_min_height(33.);
                    if ui.button("Try again").clicked() {
                        check_now = true;
                    }
                });
            }
            UpdateState::Ready { version, path } => {
                ui.label(format!("Addedami {version} is ready."));
                ui.horizontal(|ui| {
                    ui.set_min_height(33.);
                    // A library job runs while `scan` is Some; closing would cut it short.
                    if ui
                        .add_enabled(self.scan.is_none(), theme::primary("Restart to update"))
                        .clicked()
                    {
                        install_path = Some(path.clone());
                    }
                });
            }
        }
        if check_now {
            self.check_for_updates(ui.ctx());
        } else if let Some(path) = install_path {
            match update::install(&path) {
                Ok(()) => ui.ctx().send_viewport_cmd(ViewportCommand::Close),
                Err(err) => {
                    self.toasts.push(toast::Kind::Error, err);
                }
            }
        }
        section_divider(ui);
        section_heading(ui, "Last scan");
        let count = self.lib.installs.len();
        let status = if self.scan.is_some() && self.saved_orders.is_empty() {
            "Scanning folders…".into()
        } else {
            format!(
                "{count} {} found · Last scan took {} ms",
                if count == 1 { "emulator" } else { "emulators" },
                self.lib.elapsed.as_millis(),
            )
        };
        ui.colored_label(c.muted, status);
    }
}

fn back_button(ui: &mut Ui) -> Response {
    let chevron = Id::new("settings back chevron");
    let button = Button::new((
        Atom::custom(chevron, vec2(10., 14.)),
        RichText::new("Back").font(theme::semibold(13.5)),
    ))
    .corner_radius(8)
    .atom_ui(ui);
    let chevron_rect = button.rect(chevron);
    let response = button.response.on_hover_cursor(CursorIcon::PointingHand);
    let c = colors();
    if response.has_focus() {
        ui.painter().rect_stroke(
            response.rect.expand(2.),
            10,
            Stroke::new(1.5_f32, c.glow),
            StrokeKind::Inside,
        );
    }
    if let Some(rect) = chevron_rect {
        let color = if response.hovered() || response.has_focus() {
            c.text
        } else {
            c.muted
        };
        let center = rect.center();
        ui.painter().line(
            vec![
                center + vec2(2.5, -4.5),
                center + vec2(-2.5, 0.),
                center + vec2(2.5, 4.5),
            ],
            Stroke::new(1.8_f32, color),
        );
    }
    response
}

fn category_list(ui: &mut Ui, current: &mut SettingsTab) {
    ui.spacing_mut().item_spacing.y = 4.;
    // The outline and the page shown always agree. egui's arrow search
    // from the page lands on whichever row is level with the control, so
    // arriving from the page returns to the page's own category; Tab from
    // another row brings its page along.
    let rows = SettingsTab::ALL.map(|tab| Id::new(tab.row_id()));
    let last = Id::new("settings focus before");
    let before = ui.data(|d| d.get_temp::<Option<Id>>(last)).flatten();
    let now = ui.memory(|m| m.focused());
    if let Some(at) = rows.iter().position(|row| Some(*row) == now)
        && SettingsTab::ALL[at] != *current
    {
        if before.is_some_and(|id| rows.contains(&id)) {
            *current = SettingsTab::ALL[at];
        } else {
            ui.memory_mut(|m| m.request_focus(Id::new(current.row_id())));
        }
    }
    let mut focused = None;
    for (i, &tab) in SettingsTab::ALL.iter().enumerate() {
        let res = category_row(ui, tab, *current == tab);
        if res.clicked() {
            *current = tab;
        }
        if res.has_focus() {
            focused = Some(i);
        }
    }
    if let Some(i) = focused {
        let step = if ui.input(|inp| inp.key_pressed(Key::ArrowDown)) {
            1
        } else if ui.input(|inp| inp.key_pressed(Key::ArrowUp)) {
            -1
        } else {
            0
        };
        if step != 0 {
            let max = SettingsTab::ALL.len() as isize - 1;
            let next = (i as isize + step).clamp(0, max) as usize;
            if next != i {
                let tab = SettingsTab::ALL[next];
                *current = tab;
                ui.ctx()
                    .memory_mut(|m| m.request_focus(Id::new(tab.row_id())));
                // The rows are drawn: show the outline on its new row now.
                redraw(ui.ctx(), "the Settings category moved after drawing");
            }
            // This list moved the focus: egui's own arrow search at the end
            // of the frame would move it one row further.
            ui.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
        }
    }
    let now = ui.memory(|m| m.focused());
    ui.data_mut(|d| d.insert_temp(last, now));
}

fn category_row(ui: &mut Ui, tab: SettingsTab, active: bool) -> Response {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.), Sense::hover());
    let res = ui
        .interact(r, Id::new(tab.row_id()), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    res.widget_info(|| {
        WidgetInfo::selected(WidgetType::SelectableLabel, true, active, tab.label())
    });
    let p = ui.painter();
    let c = colors();
    let hovered = res.hovered() || res.has_focus();
    let color = if active || hovered { c.text } else { c.muted };
    // Windows 11 Settings: a quiet fill, and the accent only in a short pill.
    if active || hovered {
        let fill = if active {
            c.hovered
        } else {
            c.hovered.gamma_multiply(0.55)
        };
        p.rect_filled(r, 6, fill);
    }
    if active {
        let pill = Rect::from_center_size(pos2(r.left() + 3.5, r.center().y), vec2(3., 16.));
        p.rect_filled(pill, 1.5, c.glow);
    }
    if res.has_focus() {
        p.rect_stroke(
            r.expand(2.),
            10,
            Stroke::new(1.5_f32, c.glow),
            StrokeKind::Inside,
        );
    }
    let bounds = Rect::from_min_max(
        pos2(r.left() + 13., r.top()),
        pos2(r.right() - 10., r.bottom()),
    );
    if active {
        header::title_semibold(p, bounds, tab.label(), c.text, 14.5);
    } else {
        header::title(p, bounds, tab.label(), color, 14.5);
    }
    res
}

fn category_chips(ui: &mut Ui, current: &mut SettingsTab) {
    let choices: Vec<_> = SettingsTab::ALL
        .iter()
        .map(|&t| (t, t.chip_id(), t.label(), t.chip_width(), t.tip()))
        .collect();
    let row_width = |slice: &[(SettingsTab, &str, &str, f32, &str)]| -> f32 {
        slice.iter().map(|c| c.3 + 2.).sum::<f32>() + 4.
    };
    let full = row_width(&choices);
    if ui.available_width() >= full {
        if let Some(picked) = header::chips(ui, full, *current, false, &choices) {
            *current = picked;
        }
    } else {
        let (top, bottom) = choices.split_at(3);
        if let Some(picked) = header::chips(ui, row_width(top), *current, false, top) {
            *current = picked;
        }
        ui.add_space(4.);
        if let Some(picked) = header::chips(ui, row_width(bottom), *current, false, bottom) {
            *current = picked;
        }
    }
}

fn section_heading(ui: &mut Ui, text: &str) -> Response {
    let heading = ui.label(
        RichText::new(text)
            .font(theme::semibold(15.))
            .color(colors().text),
    );
    ui.add_space(2.);
    heading
}

/// A setting that is on or off: its label, and a switch at the right of the
/// row, as in Windows 11. The whole row toggles it, for mouse, keys and pads.
fn switch(ui: &mut Ui, on: &mut bool, label: &str) -> Response {
    let c = colors();
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, 36.), Sense::hover());
    let mut response = ui.interact(rect, Id::new(("switch", label)), Sense::click());
    response.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, *on, label));
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let p = ui.painter();
    let enabled = ui.is_enabled();
    if enabled && (response.hovered() || response.has_focus()) {
        p.rect_filled(rect.expand2(vec2(6., 0.)), 6, c.hovered.gamma_multiply(0.5));
    }
    if response.has_focus() {
        p.rect_stroke(
            rect.expand2(vec2(6., 0.)),
            6,
            Stroke::new(1.5_f32, c.glow),
            StrokeKind::Inside,
        );
    }
    let ink = if enabled { c.text } else { c.muted };
    let text = p.layout_no_wrap(label.to_owned(), FontId::proportional(14.5), ink);
    let at = pos2(rect.left(), rect.center().y - text.size().y / 2.);
    p.galley(theme::snap_pos(p, at), text, ink);
    let track = Rect::from_center_size(pos2(rect.right() - 22., rect.center().y), vec2(40., 20.));
    let t = ui.ctx().animate_bool_with_time(response.id, *on, 0.12);
    let fill = c.surface.lerp_to_gamma(c.accent, t);
    let stroke = c.muted.lerp_to_gamma(c.accent, t);
    p.rect(
        track,
        10,
        fill,
        Stroke::new(1_f32, stroke),
        StrokeKind::Inside,
    );
    let knob = c.muted.lerp_to_gamma(c.on_accent, t);
    let x = track.left() + 10. + t * 20.;
    p.circle_filled(pos2(x, track.center().y), 5. + t, knob);
    response
}

fn section_divider(ui: &mut Ui) {
    ui.add_space(10.);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.), Sense::hover());
    ui.painter().hline(
        rect.x_range(),
        rect.center().y,
        Stroke::new(1_f32, colors().outline.gamma_multiply(0.45)),
    );
    ui.add_space(10.);
}

fn appearance_chips(ui: &mut Ui, appearance: &mut store::Appearance) {
    section_heading(ui, "Theme");
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().button_padding = vec2(10., 6.);
        ui.spacing_mut().item_spacing = vec2(6., 6.);
        ui.set_row_height(31.);
        for (name, choice) in [
            ("Light", store::Appearance::Light),
            ("Dark", store::Appearance::Dark),
            ("System", store::Appearance::System),
        ] {
            let active = *appearance == choice;
            let chip = ui.add(
                Button::new(RichText::new(name).font(theme::semibold(13.)))
                    .selected(active)
                    .corner_radius(15),
            );
            if active {
                theme::paint_aero_sheen(ui.painter(), chip.rect, 15., 18);
            }
            if chip.clicked() {
                *appearance = choice;
            }
        }
    });
}

/// A swatch: the color, and when chosen a ring around it and a check on it.
fn paint_swatch(p: &Painter, rect: Rect, color: Option<Color32>, active: bool) {
    let c = colors();
    let center = theme::snap_pos(p, rect.center());
    match color {
        Some(color) => {
            p.circle(
                center,
                7.5,
                color,
                Stroke::new(1_f32, c.text.gamma_multiply(0.3)),
            );
            // Glossy Aero orb highlight.
            p.circle_filled(center - vec2(1.5, 2.2), 2.6, Color32::from_white_alpha(95));
        }
        // No custom color yet: an empty swatch with a plus.
        None => {
            p.circle_stroke(center, 7., Stroke::new(1.2_f32, c.muted));
            let plus = Stroke::new(1.4_f32, c.muted);
            p.hline((center.x - 3.5)..=(center.x + 3.5), center.y, plus);
            p.vline(center.x, (center.y - 3.5)..=(center.y + 3.5), plus);
        }
    }
    if active && let Some(color) = color {
        p.circle_stroke(center, 10., Stroke::new(1.6_f32, c.text));
        let ink = if theme::contrast(color, Color32::WHITE) >= 3. {
            Color32::WHITE
        } else {
            Color32::BLACK
        };
        theme::paint_check(p, Rect::from_center_size(center, Vec2::splat(11.)), ink);
    }
}

/// The accent presets as swatches, and Custom last, which opens a picker.
fn accent_chips(ui: &mut Ui, accent: &mut [u8; 3]) {
    section_heading(ui, "Accent color");
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().button_padding = vec2(10., 6.);
        ui.spacing_mut().item_spacing = vec2(6., 6.);
        ui.set_row_height(31.);
        let preset = theme::PRESETS.iter().any(|&(_, color)| *accent == color);
        let chips = (theme::PRESETS
            .iter()
            .map(|&(name, color)| (name, Some(color))))
        .chain([("Custom", (!preset).then_some(*accent))]);
        for (name, color) in chips {
            let dot = Id::new(("accent dot", name));
            let active = color == Some(*accent);
            let chip = Button::new((
                Atom::custom(dot, Vec2::splat(20.)),
                RichText::new(name).font(theme::semibold(13.)),
            ))
            .selected(active)
            .corner_radius(15)
            .atom_ui(ui);
            if let Some(rect) = chip.rect(dot) {
                let swatch = color.map(|[r, g, b]| Color32::from_rgb(r, g, b));
                paint_swatch(ui.painter(), rect, swatch, active);
            }
            if name != "Custom" {
                if chip.response.clicked() {
                    *accent = color.expect("a preset's color");
                }
                continue;
            }
            let chip = chip.response.on_hover_text("Choose any accent color");
            Popup::from_toggle_button_response(&chip)
                .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
                .show(|ui| {
                    let [r, g, b] = *accent;
                    let mut color = Color32::from_rgb(r, g, b);
                    let alpha = egui::color_picker::Alpha::Opaque;
                    if egui::color_picker::color_picker_color32(ui, &mut color, alpha) {
                        *accent = [color.r(), color.g(), color.b()];
                    }
                });
        }
    });
}

fn pick_games() -> Option<Vec<PathBuf>> {
    let mut formats: Vec<_> = catalog::EMULATORS
        .iter()
        .flat_map(|e| e.systems)
        .flat_map(|system| catalog::formats(system))
        .chain(catalog::ARCHIVES)
        .collect();
    formats.sort_unstable();
    formats.dedup();
    rfd::FileDialog::new()
        .set_title("Add game files")
        .add_filter("Game files", &formats)
        .pick_files()
}
