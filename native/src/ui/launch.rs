use super::*;
use crate::library::launch::Plan;

type Outcome<T = ()> = Result<T, String>;

pub(super) fn start_menu(
    ui: &mut Ui,
    game: &library::Game,
    install: &library::Install,
    mut choose: impl FnMut(Option<usize>),
) {
    if game.discs.is_empty() {
        return;
    }
    ui.menu_button("Start with", |ui| {
        let native = game.native_playlist(install);
        if native
            && ui
                .selectable_label(game.start_disc.is_none(), "M3U playlist")
                .clicked()
        {
            choose(None);
            ui.close();
        }
        ScrollArea::vertical().max_height(250.).show(ui, |ui| {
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
        });
        ui.colored_label(MUTED, "Resets on the next scan.");
    });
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
        let modal = Modal::new(Id::new("desktop shortcut")).show(ctx, |ui| {
            ui.set_width(480.);
            ui.heading("Create desktop shortcut?");
            ui.add(Label::new(RichText::new(&game.name).color(MINT).strong()).truncate())
                .on_hover_text(&game.name);
            ui.label(
                "This shortcut opens the game directly in the emulator, even when Addedami \
                 is closed. Only create it if you trust the emulator and any listed core.",
            );
            ScrollArea::vertical().max_height(205.).show(ui, |ui| {
                ui.colored_label(MUTED, "Emulator");
                ui.add(
                    Label::new(plan.executable.display().to_string())
                        .wrap()
                        .selectable(true),
                );
                if let Some(core) = &plan.core {
                    ui.colored_label(MUTED, "RetroArch core");
                    ui.add(
                        Label::new(core.path.display().to_string())
                            .wrap()
                            .selectable(true),
                    );
                }
                ui.colored_label(MUTED, "Game");
                ui.add(
                    Label::new(plan.game.display().to_string())
                        .wrap()
                        .selectable(true),
                );
            });
            ui.label("The shortcut uses the save icon when available.");
            ui.horizontal(|ui| {
                if ui.button("Cancel").clicked() {
                    self.shortcut = None;
                }
                ui.button("Create shortcut").clicked()
            })
            .inner
        });
        if modal.inner {
            let game = game.clone();
            let covers = self.lib.covers.clone();
            let location = self.location.clone();
            self.message = None;
            self.notice = None;
            self.shortcut = Some(Shortcut::Writing(background(ctx, move || {
                crate::shortcut::create(&plan, &game, &covers, &location).map_err(|e| e.to_string())
            })));
        } else if modal.should_close() {
            self.shortcut = None;
        }
    }

    pub(super) fn trust_launch(&mut self, index: usize) {
        let game = &self.lib.games[index];
        let install = &self.lib.installs[game.install];
        self.trusted.insert(install.path.clone());
        if let Some(core) = install.core(game.core) {
            self.trusted.insert(core.path.clone());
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
        if (self.lib.installs[game.install].automatic && !self.trusted.contains(&plan.executable))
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
        let automatic = self.lib.installs[game.install].automatic;
        let mut close = false;
        let mut retry = false;
        let modal = Modal::new(Id::new("launch details")).show(ctx, |ui| {
            ui.set_width(500.);
            ui.heading("Launch details");
            ui.add(Label::new(RichText::new(&game.name).color(MINT).strong()).truncate())
                .on_hover_text(&game.name);
            ui.label(format!(
                "{}   /   {}   /   {}",
                catalog::system_name(plan.system),
                self.lib.installs[game.install].label(game.core),
                if automatic {
                    "Automatically detected"
                } else {
                    "Saved emulator"
                }
            ));
            ui.separator();
            ScrollArea::vertical().max_height(230.).show(ui, |ui| {
                let mut field = |name: &str, value: String| {
                    ui.colored_label(MUTED, name);
                    ui.add(Label::new(value).wrap().selectable(true));
                };
                field("Executable", plan.executable.display().to_string());
                if let Some(core) = &plan.core {
                    field("RetroArch core (-L)", core.path.display().to_string());
                }
                if let Some(dir) = plan.executable.parent() {
                    field("Working folder", dir.display().to_string());
                }
                if !plan.emulator.args.is_empty() {
                    field("Options before game file", plan.emulator.args.join("  "));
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
            ui.separator();
            match &details.result {
                None => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Checking files…");
                    });
                }
                Some(Ok(())) => {
                    ui.colored_label(MINT, "Files found. Close this panel to play.");
                }
                Some(Err(error)) => {
                    ui.colored_label(Color32::LIGHT_RED, error);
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
