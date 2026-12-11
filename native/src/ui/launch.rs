use super::*;
use crate::library::launch::Plan;

type Outcome = Result<(), String>;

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
fn background(ctx: &Context, work: impl FnOnce() -> Outcome + Send + 'static) -> Receiver<Outcome> {
    let (tx, rx) = mpsc::channel();
    let ctx = ctx.clone();
    thread::spawn(move || {
        let _ = tx.send(work());
        ctx.request_repaint();
    });
    rx
}

fn poll(worker: &Receiver<Outcome>) -> Option<Outcome> {
    match worker.try_recv() {
        Ok(result) => Some(result),
        Err(TryRecvError::Empty) => None,
        Err(TryRecvError::Disconnected) => {
            Some(Err("The launch check stopped unexpectedly.".into()))
        }
    }
}

impl App {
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
        if self.lib.installs[game.install].automatic && !self.trusted.contains(&plan.executable) {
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
                plan.emulator.name,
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
                if let Some(dir) = plan.executable.parent() {
                    field("Working folder", dir.display().to_string());
                }
                if !plan.emulator.args.is_empty() {
                    field("Options before game file", plan.emulator.args.join("  "));
                }
                field("Game file", plan.game.display().to_string());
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
