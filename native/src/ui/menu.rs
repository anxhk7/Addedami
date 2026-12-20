//! View options: one menu for the selected game and the library's look. It
//! opens from its button, from a right-click, and from Menu or M.
use super::*;
use crate::store::{CoverSize, ViewLayout, ViewSort};

const VIEW_OPTIONS: &str = "view options";

impl App {
    pub(super) fn view_options_button(&mut self, ui: &mut Ui, size: Vec2, compact: bool) {
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        let response = response.on_hover_cursor(CursorIcon::PointingHand);
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, "View options"));
        let c = colors();
        let open = Popup::is_id_open(ui.ctx(), Id::new(VIEW_OPTIONS));
        let lit = open || response.hovered() || response.has_focus();
        let p = ui.painter();
        p.rect(
            rect,
            10,
            if lit {
                c.hovered.gamma_multiply(0.5)
            } else {
                Color32::TRANSPARENT
            },
            Stroke::new(1_f32, c.outline.gamma_multiply(if lit { 1. } else { 0.8 })),
            StrokeKind::Inside,
        );
        let icon = if compact {
            rect.center()
        } else {
            rect.left_center() + vec2(20., 0.)
        };
        bar::paint_menu_icon(p, theme::snap_pos(p, icon), c.text);
        if !compact {
            let text = Rect::from_min_max(pos2(rect.left() + 38., rect.top()), rect.max);
            header::title_semibold(p, text, "View options", c.text, 14.5);
        }
        let response = if compact {
            response.on_hover_text("View options")
        } else {
            response
        };
        if std::mem::take(&mut self.open_menu) {
            self.focus_menu = true;
            Popup::open_id(ui.ctx(), Id::new(VIEW_OPTIONS));
        }
        let game = self.visible.get(self.cursor.pos).copied();
        let mut actions = GameActions::default();
        Popup::menu(&response)
            .id(Id::new(VIEW_OPTIONS))
            .align(RectAlign::BOTTOM_END)
            .show(|ui| self.options_menu(ui, game, &mut actions));
        self.apply_game_actions(ui.ctx(), actions);
    }

    /// Right-clicking a game shows the same menu, for that game.
    pub(super) fn game_context_menu(
        &mut self,
        ui: &mut Ui,
        index: usize,
        actions: &mut GameActions,
    ) {
        self.options_menu(ui, Some(index), actions);
    }

    pub(super) fn options_menu(
        &mut self,
        ui: &mut Ui,
        game: Option<usize>,
        actions: &mut GameActions,
    ) {
        theme::menu(ui);
        ui.set_min_width(240.);
        let game = game
            .filter(|_| self.scan.is_none() && self.selection.is_none() && self.settings.is_none());
        // A small window scrolls the menu instead of cutting off its last items.
        let room = ui.ctx().content_rect().height() - 48.;
        ScrollArea::vertical().max_height(room).show(ui, |ui| {
            if let Some(index) = game {
                section(ui, &self.lib.games[index].name);
                self.main_actions(ui, index, actions);
                // Submenus keep the first level short enough to read at a glance.
                ui.menu_button("More actions", |ui| {
                    theme::menu(ui);
                    self.game_actions(ui, index, actions);
                });
                ui.menu_button("Customize", |ui| {
                    theme::menu(ui);
                    self.organize(ui, index, actions);
                });
                ui.separator();
            }
            section(ui, "Library and view");
            self.library_options(ui);
        });
    }

    /// What most visits to the menu are for: play, look closer, or favorite.
    fn main_actions(&mut self, ui: &mut Ui, index: usize, actions: &mut GameActions) {
        let launch = ui.button("Launch game");
        self.focus_first(&launch);
        if launch.clicked() {
            actions.clicked = Some(index);
            ui.close();
        }
        if ui.button("Details…").clicked() {
            actions.inspect = Some(index);
            ui.close();
        }
        let game = &self.lib.games[index];
        let favorite = if game.favorite {
            "Remove from favorites"
        } else {
            "Add to favorites"
        };
        if ui.button(favorite).clicked() {
            let mut edits = game.edits.clone();
            edits.favorite = Some(!game.favorite);
            actions.change = Some(Change::Edit(index, game.saved_as(), edits));
            ui.close();
        }
    }

    fn game_actions(&mut self, ui: &mut Ui, index: usize, actions: &mut GameActions) {
        let game = &self.lib.games[index];
        let install = game.install().map(|install| &self.lib.installs[install]);
        if ui
            .add_enabled(game.system != "microsoft", Button::new("Show in folder"))
            .on_disabled_hover_text("Windows keeps Store games' files out of sight.")
            .clicked()
        {
            actions.show_in_folder = Some(index);
            ui.close();
        }
        if let Some(install) = install {
            launch::start_menu(ui, game, install, |disc| {
                actions.start_with = Some((index, disc));
            });
            if ui
                .add_enabled(!self.lib.recovery_needed, Button::new("Launch settings…"))
                .clicked()
            {
                self.launch_editor = Some((index, game.launch.clone()));
                ui.close();
            }
            let direct = game.archive.as_ref().is_none_or(|m| m.direct(install.emu));
            if ui
                .add_enabled(
                    self.shortcut.is_none() && direct,
                    Button::new("Create desktop shortcut…"),
                )
                .on_disabled_hover_text("Play from Addedami to extract this ROM.")
                .clicked()
            {
                self.shortcut = Some(launch::Shortcut::Confirm(index));
                ui.close();
            }
            if ui.button("Choose console & emulator…").clicked() {
                self.matching = Some(MatchDialog::Game(index));
                ui.close();
            }
        } else if game.program().is_some() {
            if ui.button("Launch as administrator").clicked() {
                actions.run_as_admin = Some(index);
                ui.close();
            }
            let to_pc = game.system != "pc";
            if ui
                .add_enabled(
                    !self.lib.recovery_needed,
                    Button::new(if to_pc {
                        "Move to PC"
                    } else {
                        "Move to Programs"
                    }),
                )
                .clicked()
            {
                actions.change = Some(Change::ProgramKind(game.path.clone(), to_pc));
                ui.close();
            }
        }
    }

    fn organize(&mut self, ui: &mut Ui, index: usize, actions: &mut GameActions) {
        let (chosen, problem) = match &mut self.art {
            Some(art) => (
                art.get(index, &self.lib.games[index])
                    .is_some_and(|images| images.chosen),
                art.problem(index).is_some(),
            ),
            None => (false, false),
        };
        if problem && ui.button("Retry cover download").clicked() {
            actions.retry = Some(index);
            ui.close();
        }
        if ui.button("Choose cover…").clicked() {
            actions.choose_cover = Some(index);
            ui.close();
        }
        if chosen && ui.button("Reset cover").clicked() {
            let game = &self.lib.games[index];
            actions.change = Some(Change::Cover(index, game.saved_as(), None));
            ui.close();
        }
        if let Some(edits) = self.page_menu(ui, index) {
            let path = self.lib.games[index].saved_as();
            actions.change = Some(Change::Edit(index, path, edits));
            ui.close();
        }
        let game = &self.lib.games[index];
        let mut edits = game.edits.clone();
        let hide = if game.hidden {
            "Unhide game"
        } else {
            "Hide game"
        };
        if ui.button("Rename…").clicked() {
            self.rename = Some((index, game.name.clone()));
            ui.close();
            return;
        } else if ui.button(hide).clicked() {
            edits.hidden = Some(!game.hidden);
        } else if ui.button("Reset game edits").clicked() {
            edits = Edits::default();
        } else {
            return;
        }
        actions.change = Some(Change::Edit(index, game.saved_as(), edits));
        ui.close();
    }

    fn library_options(&mut self, ui: &mut Ui) {
        let locked = self.lib.recovery_needed;
        let carousel = self.layout() == ViewLayout::Carousel;
        let other = if carousel {
            "Switch to Grid"
        } else {
            "Switch to Carousel"
        };
        let switch = ui.add_enabled(!locked, Button::new(other).shortcut_text("V"));
        self.focus_first(&switch);
        if switch.clicked() {
            self.toggle_layout();
            ui.close();
        }
        ui.add_enabled_ui(!locked, |ui| {
            ui.menu_button("Sort by", |ui| {
                theme::menu(ui);
                let mut sorts = vec![(ViewSort::Name, "A to Z"), (ViewSort::Own, "Your order")];
                if self.many_sources() {
                    sorts.push((ViewSort::Source, "By source"));
                }
                for (sort, label) in sorts {
                    if ui
                        .add(Button::selectable(self.sort() == sort, label))
                        .clicked()
                    {
                        self.set_sort(sort);
                        ui.close();
                    }
                }
            });
        });
        ui.add_enabled_ui(self.scan.is_none(), |ui| {
            ui.menu_button("Filters", |ui| {
                theme::menu(ui);
                for (id, label) in library::KINDS {
                    let shown = !self.lib.off.contains(id);
                    if ui.add(Button::selectable(shown, label)).clicked() {
                        let mut off = self.lib.off.clone();
                        if shown {
                            off.insert(id);
                        } else {
                            off.remove(id);
                        }
                        self.run(ui.ctx(), Change::Show(off));
                        ui.close();
                    }
                }
            });
        });
        ui.add_enabled_ui(!carousel, |ui| {
            ui.menu_button("Cover size", |ui| {
                theme::menu(ui);
                for size in [CoverSize::Small, CoverSize::Medium, CoverSize::Large] {
                    if ui
                        .add(Button::selectable(self.cover_size == size, size.label()))
                        .clicked()
                    {
                        self.set_cover_size(size);
                        ui.close();
                    }
                }
            });
        });
        let selecting = self.selection.is_some();
        if ui
            .add_enabled(
                !carousel && !locked,
                Button::selectable(selecting, "Select games"),
            )
            .on_hover_text("Or Ctrl+click and Shift+click games")
            .clicked()
        {
            self.selection = (!selecting).then(select::Selection::default);
            ui.close();
        }
        if ui
            .add_enabled(self.scan.is_none() && !locked, Button::new("New page…"))
            .clicked()
        {
            self.page_dialog = Some(pages::PageDialog::new_page(None));
            ui.close();
        }
        let issues = self.lib.issues.len();
        if issues > 0 && ui.button(format!("Scan notes ({issues})")).clicked() {
            self.open_scan_notes(ui.ctx());
            ui.close();
        }
    }

    /// Opened from the keyboard or a controller, the menu starts on its first item.
    fn focus_first(&mut self, item: &Response) {
        if std::mem::take(&mut self.focus_menu) {
            item.request_focus();
        }
    }

    pub(super) fn set_cover_size(&mut self, size: CoverSize) {
        if self.cover_size != size {
            self.cover_size = size;
            self.cursor.reveal = true;
            self.save_choice(VIEWS[0], store::ViewChoice::CoverSize(size));
        }
    }
}

fn section(ui: &mut Ui, title: &str) {
    ui.add(
        Label::new(
            RichText::new(title)
                .font(theme::semibold(12.))
                .color(colors().muted),
        )
        .truncate(),
    );
}
