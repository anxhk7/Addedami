use super::*;
use crate::library::launch::Plan;
use crate::library::options::{boot_choice, display_flags};

type Outcome<T = ()> = Result<T, String>;

/// The "Start with" choices: the playlist or one disc.
pub(super) fn start_items(
    ui: &mut Ui,
    game: &library::Game,
    install: &library::Install,
    mut choose: impl FnMut(Option<usize>),
) {
    let native = game.native_playlist(install);
    if native
        && ui
            .selectable_label(game.start_disc.is_none(), "M3U playlist")
            .clicked()
    {
        choose(None);
        ui.close();
    }
    for (i, path) in game.discs.iter().enumerate() {
        let selected = game.start_disc.map_or(!native && i == 0, |disc| disc == i);
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let button = Button::new(format!("Disc {}   /   {name}", i + 1))
            .truncate()
            .selected(selected);
        if ui
            .add_sized([270., 30.], button)
            .on_hover_text(path.display().to_string())
            .clicked()
        {
            choose(Some(i));
            ui.close();
        }
    }
    ui.colored_label(colors().muted, "Resets on the next scan.");
}

pub(super) enum Shortcut {
    Confirm(usize),
    Writing(Receiver<Outcome<String>>),
}

pub(super) struct Startup {
    pub title: String,
    worker: Receiver<Outcome>,
}

pub(super) struct Details {
    index: usize,
    plan: Plan,
    worker: Receiver<Outcome>,
    result: Option<Outcome>,
}

#[derive(PartialEq, Eq, Hash)]
pub(super) struct ArgumentTrust {
    game: PathBuf,
    emulator: PathBuf,
    core: Option<PathBuf>,
    /// A shortcut's start folder, which a re-added shortcut can change.
    folder: Option<PathBuf>,
    arguments: String,
}

fn argument_trust(lib: &Library, game: &library::Game) -> Option<ArgumentTrust> {
    match &game.runner {
        library::Runner::Program(program) => {
            (!program.arguments.is_empty()).then(|| ArgumentTrust {
                game: game.path.clone(),
                emulator: program.target.clone(),
                core: None,
                folder: program.start_in.clone(),
                arguments: program.arguments.clone(),
            })
        }
        library::Runner::Emulator(install) => {
            let install = &lib.installs[*install];
            game.launch.extra().next()?;
            Some(ArgumentTrust {
                game: game.path.clone(),
                emulator: install.path.clone(),
                core: install.core(game.core).map(|c| c.path.clone()),
                folder: None,
                arguments: game.launch.arguments.clone(),
            })
        }
        // Addedami writes the other stores' arguments itself, from the
        // store's IDs. GOG's show in the store trust prompt with its .exe.
        library::Runner::Store { .. } => None,
    }
}

// Files on disconnected drives and Windows process startup can both stall.
// Wake the UI once when work finishes, even when the window has lost focus.
fn background<T: Send + 'static>(
    ctx: &Context,
    work: impl FnOnce() -> Outcome<T> + Send + 'static,
) -> Receiver<Outcome<T>> {
    let (tx, rx) = mpsc::channel();
    let ctx = ctx.clone();
    thread::spawn(move || {
        let _ = tx.send(work());
        ctx.request_repaint();
    });
    rx
}

fn poll<T>(worker: &Receiver<Outcome<T>>) -> Option<Outcome<T>> {
    match worker.try_recv() {
        Ok(result) => Some(result),
        Err(TryRecvError::Empty) => None,
        Err(TryRecvError::Disconnected) => {
            Some(Err("The background task stopped unexpectedly.".into()))
        }
    }
}

impl App {
    pub(super) fn edit_launch(&mut self, ctx: &Context) {
        let Some((index, mut draft)) = self.launch_editor.take() else {
            return;
        };
        let game = &self.lib.games[index];
        // Programs take their arguments from the shortcut instead.
        let Some(install) = game.install() else {
            return;
        };
        let install = &self.lib.installs[install];
        let id = install.emu.id;
        let mut cancel = false;
        let modal = theme::dialog(ctx, "launch settings", |ui| {
            ui.set_width(470.);
            ui.heading("Launch settings");
            ui.add(
                Label::new(
                    RichText::new(&game.name)
                        .font(theme::semibold(15.5))
                        .color(colors().glow),
                )
                .truncate(),
            )
            .on_hover_text(&game.name);
            ui.colored_label(
                colors().muted,
                format!("Saved for this game with {}", install.label(game.core)),
            );
            ui.add_space(4.);
            if !display_flags(id, true).is_empty() || boot_choice(id) {
                theme::section_card(ui, |ui| {
                    if !display_flags(id, true).is_empty() {
                        ui.horizontal(|ui| {
                            ui.set_height(32.);
                            ui.label(RichText::new("Display").font(theme::semibold(14.)));
                            ui.add_space(6.);
                            ui.selectable_value(&mut draft.fullscreen, None, "Default");
                            ui.selectable_value(&mut draft.fullscreen, Some(true), "Fullscreen");
                            if !display_flags(id, false).is_empty() {
                                ui.selectable_value(&mut draft.fullscreen, Some(false), "Windowed");
                            }
                        });
                    }
                    if boot_choice(id) {
                        ui.horizontal(|ui| {
                            ui.set_height(32.);
                            ui.label(RichText::new("Boot").font(theme::semibold(14.)));
                            ui.add_space(6.);
                            ui.selectable_value(&mut draft.fast_boot, None, "Default");
                            ui.selectable_value(&mut draft.fast_boot, Some(true), "Fast");
                            ui.selectable_value(&mut draft.fast_boot, Some(false), "Full");
                        });
                    }
                });
            }
            theme::section_card(ui, |ui| {
                ui.label(RichText::new("Custom arguments").font(theme::semibold(14.)));
                ui.colored_label(
                    colors().muted,
                    "One argument per line. Put values on separate lines, without quotes.",
                );
                ui.colored_label(
                    colors().muted,
                    "Addedami supplies the game path and any RetroArch core.",
                );
                ScrollArea::vertical().max_height(104.).show(ui, |ui| {
                    ui.add(
                        TextEdit::multiline(&mut draft.arguments)
                            .margin(Margin::symmetric(10, 8))
                            .id_salt(("launch arguments", index))
                            .desired_width(f32::INFINITY)
                            .desired_rows(3)
                            .font(TextStyle::Monospace),
                    );
                });
            });
            let validation = draft.flags(install.emu).map(drop);
            if let Err(problem) = validation {
                ui.colored_label(colors().warning, problem);
            } else {
                ui.colored_label(
                    colors().muted,
                    "Use only options you trust. Recreate existing shortcuts after changes.",
                );
            }
            ui.add_space(2.);
            ui.horizontal(|ui| {
                let save = ui
                    .add_enabled(validation.is_ok(), theme::primary("Save settings"))
                    .clicked();
                cancel = ui.button("Cancel").clicked();
                if ui.button("Reset to defaults").clicked() {
                    draft = Default::default();
                }
                save
            })
            .inner
        });
        if modal.inner {
            draft.arguments = draft.extra().collect::<Vec<_>>().join("\n");
            let target = install.match_id(game.core).to_owned();
            self.run(ctx, Change::Launch(index, game.path.clone(), target, draft));
        } else if !cancel && !modal.should_close() {
            self.launch_editor = Some((index, draft));
        }
    }

    pub(super) fn desktop_shortcut(&mut self, ctx: &Context) {
        let index = match &self.shortcut {
            None => return,
            Some(Shortcut::Confirm(index)) => *index,
            Some(Shortcut::Writing(worker)) => {
                if let Some(result) = poll(worker) {
                    self.shortcut = None;
                    ctx.request_repaint();
                    match result {
                        Ok(name) => self.notice = Some(format!("Created {name} on your desktop.")),
                        Err(err) => {
                            self.message = Some(format!("Could not create shortcut. {err}"))
                        }
                    }
                }
                return;
            }
        };
        let Ok(plan) = self.lib.plan(index) else {
            self.shortcut = None;
            return;
        };
        let game = &self.lib.games[index];
        let (cover, icon) = match self.art.as_mut().and_then(|art| art.get(index, game)) {
            Some(images) => (images.cover.clone(), images.icon.clone()),
            None => (None, None),
        };
        let emulator = match game.install() {
            Some(install) => self.lib.installs[install].label(game.core),
            None => plan.emulator.name.into(),
        };
        let platform = catalog::system_name(game.system);
        let modal = theme::dialog(ctx, "desktop shortcut", |ui| {
            ui.set_width(440.);
            let c = colors();
            ui.heading("Create desktop shortcut");
            ui.add_space(4.);
            // The game as the library shows it, so it is plain which one this is.
            ui.horizontal(|ui| {
                let (art, _) = ui.allocate_exact_size(vec2(48., 64.), Sense::hover());
                match &cover {
                    Some(cover) => paint_icon(ui, cover, art),
                    None => paint_placeholder(ui, art, game, icon.as_ref()),
                }
                ui.vertical(|ui| {
                    ui.add_space(8.);
                    ui.add(
                        Label::new(RichText::new(&game.name).font(theme::semibold(16.))).truncate(),
                    )
                    .on_hover_text(&game.name);
                    ui.add(
                        Label::new(
                            RichText::new(format!("{platform}  ·  {emulator}")).color(c.muted),
                        )
                        .truncate(),
                    );
                });
            });
            ui.add_space(4.);
            ui.label(format!(
                "Puts an icon on your desktop that starts the game in {emulator}, even when \
                 Addedami is closed."
            ));
            // The trust warning stays in sight; the paths it is about are below.
            ui.label(
                RichText::new(format!("Only create it if you trust {emulator}."))
                    .font(theme::semibold(14.)),
            );
            let details = CollapsingHeader::new("Advanced details")
                .id_salt("shortcut details")
                .show(ui, |ui| {
                    ScrollArea::vertical().max_height(180.).show(ui, |ui| {
                        let field = |ui: &mut Ui, name: &str, value: String| {
                            ui.colored_label(c.muted, name);
                            ui.add(Label::new(value).wrap().selectable(true));
                        };
                        field(ui, "Emulator", plan.executable.display().to_string());
                        if let Some(core) = &plan.core {
                            field(ui, "RetroArch core", core.path.display().to_string());
                        }
                        if !plan.flags.is_empty() {
                            ui.colored_label(c.muted, "Options before game file");
                            ui.monospace(plan.flags.join("\n"));
                        }
                        field(ui, "Game", plan.game.display().to_string());
                        field(
                            ui,
                            "Icon",
                            "From the game's save when there is one, otherwise from its art."
                                .into(),
                        );
                    });
                })
                .header_response
                .id;
            ui.add_space(6.);
            // Windows 11 order, at the right: the action, then Cancel.
            let create = ui
                .horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("Cancel").clicked() {
                            self.shortcut = None;
                        }
                        ui.add(theme::primary("Create shortcut")).clicked()
                    })
                    .inner
                })
                .inner;
            (create, details)
        });
        let (create, details) = modal.inner;
        // Once only: it takes the Escape key it reports.
        let close = modal.should_close();
        // Advanced details start folded each time the dialog opens.
        if (create || close || self.shortcut.is_none())
            && let Some(state) = egui::collapsing_header::CollapsingState::load(ctx, details)
        {
            state.remove(ctx);
        }
        if create {
            let game = game.clone();
            let covers = self.lib.covers.clone();
            let location = self.location.clone();
            self.message = None;
            self.notice = None;
            self.shortcut = Some(Shortcut::Writing(background(ctx, move || {
                crate::shortcut::create(&plan, &game, &covers, &location).map_err(|e| e.to_string())
            })));
        } else if close {
            self.shortcut = None;
        }
    }

    pub(super) fn trust_launch(&mut self, index: usize) {
        let game = &self.lib.games[index];
        if let Some(key) = argument_trust(&self.lib, game) {
            self.trusted_args.insert(key);
        }
        if let Some(install) = game.install() {
            let install = &self.lib.installs[install];
            self.trusted.insert(install.path.clone());
            if let Some(core) = install.core(game.core) {
                self.trusted.insert(core.path.clone());
            }
        }
        if let library::Runner::Store { client, .. } = &game.runner {
            self.trusted.insert(client.target.clone());
        }
    }

    pub(super) fn launch(&mut self, ctx: &Context, index: usize) {
        if self.starting.is_some() || self.scan.is_some() {
            return;
        }
        let plan = match self.lib.plan(index) {
            Ok(plan) => plan,
            Err(error) => {
                self.message = Some(error);
                return;
            }
        };
        let game = &self.lib.games[index];
        // A store's .exe comes from the registry, like a detected emulator's.
        // GOG's key is admin-only, but the game folders it names usually
        // let any program replace the .exe. Microsoft Store games come from
        // Windows' own list and Windows starts them, so there is no file to
        // recognize.
        let automatic = (matches!(game.runner, library::Runner::Store { .. })
            && game.system != "microsoft")
            || game
                .install()
                .is_some_and(|install| self.lib.installs[install].automatic);
        if (automatic && !self.trusted.contains(&plan.executable))
            || argument_trust(&self.lib, game).is_some_and(|key| !self.trusted_args.contains(&key))
            || plan
                .core
                .as_ref()
                .is_some_and(|core| !self.trusted.contains(&core.path))
        {
            self.trust_selected = false;
            self.confirm = Some(index);
            return;
        }
        self.message = None;
        self.starting = Some(Startup {
            title: game.name.clone(),
            worker: background(ctx, move || plan.start()),
        });
        ctx.request_repaint();
    }

    pub(super) fn check_startup(&mut self) {
        if let Some(startup) = &self.starting
            && let Some(result) = poll(&startup.worker)
        {
            if let Err(problem) = result {
                self.message = Some(format!("Could not start {}. {problem}", startup.title));
            }
            self.starting = None;
        }
    }

    pub(super) fn inspect(&mut self, ctx: &Context, index: usize) {
        let Ok(plan) = self.lib.plan(index) else {
            return;
        };
        let check = plan.clone();
        self.details = Some(Details {
            index,
            plan,
            worker: background(ctx, move || check.check()),
            result: None,
        });
    }

    pub(super) fn launch_details(&mut self, ctx: &Context) {
        let Some(details) = &mut self.details else {
            return;
        };
        if details.result.is_none() {
            details.result = poll(&details.worker);
        }
        let index = details.index;
        let plan = &details.plan;
        let game = &self.lib.games[index];
        let runner = match game.install() {
            Some(install) => {
                let install = &self.lib.installs[install];
                format!(
                    "{}   /   {}",
                    install.label(game.core),
                    if install.automatic {
                        "Automatically detected"
                    } else {
                        "Saved emulator"
                    }
                )
            }
            None if game.program().is_some() => "Added program".into(),
            None => format!("Found in {}", super::store_name(game.system)),
        };
        let mut close = false;
        let mut retry = false;
        let modal = theme::dialog(ctx, "launch details", |ui| {
            ui.set_width(500.);
            ui.heading("Launch details");
            ui.add(
                Label::new(
                    RichText::new(&game.name)
                        .font(theme::semibold(15.5))
                        .color(colors().glow),
                )
                .truncate(),
            )
            .on_hover_text(&game.name);
            ui.colored_label(
                colors().muted,
                format!("{}   /   {runner}", catalog::system_name(plan.system)),
            );
            ui.add_space(4.);
            theme::inset_box(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.;
                ScrollArea::vertical().max_height(230.).show(ui, |ui| {
                    let mut field = |name: &str, value: String| {
                        ui.label(
                            RichText::new(name)
                                .font(theme::semibold(12.))
                                .color(colors().muted),
                        );
                        ui.add(Label::new(value).wrap().selectable(true));
                    };
                    if let Some(program) = &plan.program {
                        field("Program", program.target.display().to_string());
                        field("Start folder", program.start_in().display().to_string());
                        if !program.arguments.is_empty() {
                            field("Arguments", program.arguments.clone());
                        }
                        // A Microsoft Store game's path is its app ID, shown above.
                        if game.system == "microsoft" {
                            return;
                        }
                        if game.program().is_none() {
                            field("Game folder", game.path.display().to_string());
                        } else if game.path != program.target {
                            field("Shortcut", game.path.display().to_string());
                        }
                        return;
                    }
                    field("Executable", plan.executable.display().to_string());
                    if let Some(core) = &plan.core {
                        field("RetroArch core (-L)", core.path.display().to_string());
                    }
                    if let Some(dir) = plan.executable.parent() {
                        field("Working folder", dir.display().to_string());
                    }
                    if !plan.flags.is_empty() {
                        field("Options before game file", plan.flags.join("\n"));
                    }
                    if let Some(member) = &game.archive {
                        field("Archive", plan.game.display().to_string());
                        let label = if member.direct(plan.emulator) {
                            "ROM (emulator opens archive)"
                        } else {
                            "ROM (temporary copy for play)"
                        };
                        field(label, member.name.clone());
                        if let Some(folder) = plan.rom_folder() {
                            field(
                                "Temporary ROM and adjacent saves",
                                folder.display().to_string(),
                            );
                        }
                    } else {
                        field("Game file", plan.game.display().to_string());
                    }
                    if catalog::playlist(&game.path) && plan.game != game.path {
                        field("Playlist", game.path.display().to_string());
                    }
                    for (i, disc) in game.discs.iter().enumerate() {
                        field(&format!("Disc {}", i + 1), disc.display().to_string());
                    }
                });
            });
            ui.add_space(4.);
            match &details.result {
                None => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Checking files…");
                    });
                }
                Some(Ok(())) => {
                    ui.colored_label(colors().glow, "Files found. Close this panel to play.");
                }
                Some(Err(error)) => {
                    ui.colored_label(colors().warning, error);
                }
            }
            ui.horizontal(|ui| {
                close = ui.button("Close").clicked();
                retry = ui
                    .add_enabled(details.result.is_some(), Button::new("Check again"))
                    .clicked();
            });
        });
        if close || modal.should_close() {
            self.details = None;
        } else if retry {
            self.inspect(ctx, index);
        }
    }
}
