//! Selecting several games in the grid, to remove or unhide them together.
use super::*;
use crate::store::ViewLayout;

#[derive(Default)]
pub(super) struct Selection {
    /// Indices into the library's games. Only games in view are ever ticked.
    pub(super) ticked: HashSet<usize>,
    /// Where Shift+click selects from.
    anchor: Option<usize>,
    /// Whether the question before removing them is open.
    pub(super) confirm: bool,
}

impl App {
    /// Ticks or unticks a game, or ticks all from the last one to this one.
    pub(super) fn tick(&mut self, index: usize, range: bool) {
        if self.lib.recovery_needed {
            return;
        }
        let place = |game| self.visible.iter().position(|&i| i == game);
        let selection = self.selection.get_or_insert_default();
        let from = selection.anchor.filter(|_| range).and_then(place);
        if let (Some(from), Some(to)) = (from, place(index)) {
            let games = &self.visible[from.min(to)..=from.max(to)];
            selection.ticked.extend(games);
        } else {
            if !selection.ticked.remove(&index) {
                selection.ticked.insert(index);
            }
            selection.anchor = Some(index);
        }
    }

    /// Unticks games that left the view, so nothing out of sight is removed.
    pub(super) fn keep_ticks_in_view(&mut self) {
        if self.layout() == ViewLayout::Carousel {
            self.selection = None;
        }
        if let Some(selection) = &mut self.selection {
            let shown = self.visible.iter().copied();
            selection.ticked = shown.filter(|i| selection.ticked.contains(i)).collect();
        }
    }

    pub(super) fn selection_bar(&mut self, ctx: &Context) {
        let Some(selection) = &mut self.selection else {
            return;
        };
        let count = selection.ticked.len();
        let all = count > 0 && count == self.visible.len();
        let ready = count > 0 && self.scan.is_none();
        let mut cancel = false;
        let mut unhide = false;
        TopBottomPanel::bottom("selection")
            .frame(
                Frame::new()
                    .fill(colors().panel)
                    .inner_margin(Margin::symmetric(26, 10)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    // As tall as the buttons, so the count lines up with them.
                    ui.set_height(33.);
                    ui.label(format!("{count} selected"));
                    // From the right, so no button moves as labels change.
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        cancel = ui.button("Cancel").clicked();
                        if self.filter == "Hidden" {
                            unhide = ui.add_enabled(ready, theme::primary("Unhide")).clicked();
                        } else if ui
                            .add_enabled(ready, theme::destructive("Remove…"))
                            .clicked()
                        {
                            selection.confirm = true;
                        }
                        let label = if all { "Deselect all" } else { "Select all" };
                        let any = !self.visible.is_empty();
                        if ui.add_enabled(any, Button::new(label)).clicked() {
                            selection.ticked.clear();
                            if !all {
                                selection.ticked.extend(&self.visible);
                            }
                        }
                    });
                });
            });
        if unhide {
            let games: Vec<_> = selection.ticked.iter().copied().collect();
            let edits = games.iter().map(|&i| self.hidden_edit(i, false));
            let edits = edits.collect();
            self.run(ctx, Change::EditAll(edits));
        } else if cancel {
            self.selection = None;
        }
    }

    fn hidden_edit(&self, index: usize, hidden: bool) -> (usize, PathBuf, Edits) {
        let game = &self.lib.games[index];
        let edits = Edits {
            hidden: Some(hidden),
            ..game.edits.clone()
        };
        (index, game.saved_as(), edits)
    }

    pub(super) fn confirm_remove(&mut self, ctx: &Context) {
        let Some(selection) = self.selection.as_ref().filter(|s| s.confirm) else {
            return;
        };
        // A scan would find any other game again, so those are hidden. That
        // includes ROMs in an added archive, which may hold others.
        let sources = &self.lib.sources;
        let programs = sources.programs.iter().map(|saved| &saved.path);
        let saved: HashSet<_> = sources
            .files
            .iter()
            .chain(programs)
            .map(|path| library::key(path))
            .collect();
        let count = selection.ticked.len();
        let mut unit = if count == 1 { "game" } else { "games" };
        let (mut forget, mut hide) = (vec![], vec![]);
        for &index in &selection.ticked {
            let game = &self.lib.games[index];
            if game.system == "programs" {
                unit = if count == 1 { "item" } else { "items" };
            }
            let files = std::iter::once(&game.path).chain(game.discs.iter());
            if files
                .clone()
                .any(|path| saved.contains(&library::key(path)))
            {
                forget.extend(files.cloned());
            } else {
                hide.push(self.hidden_edit(index, true));
            }
        }
        let ready = self.scan.is_none();
        let (mut cancel, mut remove) = (false, false);
        let modal = theme::dialog(ctx, "remove games", |ui| {
            ui.set_width(380.);
            ui.heading(format!("Remove {count} {unit}?"));
            let added = count - hide.len();
            if added > 0 {
                ui.label(format!("{added} you added will leave the library."));
            }
            if !hide.is_empty() {
                ui.label(format!(
                    "{} found by scans will move to Hidden, where you can unhide them.",
                    hide.len()
                ));
            }
            ui.colored_label(colors().muted, "All files stay on disk.");
            ui.horizontal(|ui| {
                cancel = ui.button("Cancel").clicked();
                remove = ui
                    .add_enabled(ready, theme::destructive("Remove"))
                    .clicked();
            });
        });
        if (remove || cancel || modal.should_close())
            && let Some(selection) = &mut self.selection
        {
            selection.confirm = false;
        }
        if remove {
            // The ticks stay until it is saved, so a failure can be retried.
            self.run(
                ctx,
                if forget.is_empty() {
                    Change::EditAll(hide)
                } else {
                    Change::Remove(forget, hide)
                },
            );
        }
    }
}

/// A ticked or empty circle, where Play is otherwise.
pub(super) fn paint_tick(p: &Painter, center: Pos2, ticked: bool) {
    if !ticked {
        p.circle(
            center,
            15.,
            colors().panel.gamma_multiply(0.8),
            Stroke::new(2_f32, PEARL),
        );
        return;
    }
    p.circle_filled(center, 17., colors().glow);
    let check = [vec2(-7., 0.), vec2(-2., 5.), vec2(7., -5.)].map(|v| center + v);
    p.line(check.to_vec(), Stroke::new(2.5_f32, colors().canvas));
}
