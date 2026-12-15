//! Pages the user makes: sidebar tabs for games moved there by hand.
use super::*;
use crate::store::PageChange;

pub(super) enum PageDialog {
    /// A new page, or `old` renamed. A new page can take one game with it.
    Name {
        old: Option<String>,
        game: Option<usize>,
        name: String,
    },
    Remove(String),
}

impl PageDialog {
    pub(super) fn new_page(game: Option<usize>) -> Self {
        Self::Name {
            old: None,
            game,
            name: String::new(),
        }
    }
}

impl App {
    /// The heading over the pages. It stays in place with none, for the +.
    pub(super) fn pages_heading(&mut self, ui: &mut Ui) {
        let ready = self.scan.is_none() && !self.lib.recovery_needed;
        ui.horizontal(|ui| {
            heading(ui, "PAGES");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().button_padding = Vec2::ZERO;
                if ui
                    .add_enabled(ready, Button::new("+").min_size(Vec2::splat(22.)))
                    .on_hover_text("New page")
                    .clicked()
                {
                    self.page_dialog = Some(PageDialog::new_page(None));
                }
            });
        });
    }

    /// The tabs of the pages. Returns the one clicked.
    pub(super) fn page_tabs(&mut self, ui: &mut Ui, reveal: bool) -> Option<String> {
        let mut selected = None;
        let sidebar = self.cursor.area == Area::Sidebar;
        let ready = self.scan.is_none() && !self.lib.recovery_needed;
        for (name, &count) in self.lib.pages.iter().zip(&self.page_counts) {
            let tab = nav(ui, name, None, count, self.filter == *name, sidebar, reveal);
            if tab.clicked() {
                selected = Some(name.clone());
            }
            if ready {
                tab.context_menu(|ui| {
                    if ui.button("Rename page…").clicked() {
                        self.page_dialog = Some(PageDialog::Name {
                            old: Some(name.clone()),
                            game: None,
                            name: name.clone(),
                        });
                        ui.close();
                    } else if ui.button("Remove page…").clicked() {
                        self.page_dialog = Some(PageDialog::Remove(name.clone()));
                        ui.close();
                    }
                });
            }
        }
        selected
    }

    /// The "Move to page" submenu. Returns the game's edits once it is moved.
    pub(super) fn page_menu(&mut self, ui: &mut Ui, index: usize) -> Option<Edits> {
        let game = &self.lib.games[index];
        let current = self.lib.page(game);
        let mut target = None;
        ui.add_enabled_ui(!self.lib.recovery_needed, |ui| {
            ui.menu_button("Move to page", |ui| {
                ScrollArea::vertical().max_height(250.).show(ui, |ui| {
                    for (i, name) in self.lib.pages.iter().enumerate() {
                        let here = current == Some(i);
                        if ui.add(Button::new(name).selected(here)).clicked() && !here {
                            target = Some(Some(name.clone()));
                        }
                    }
                });
                if current.is_some()
                    && ui
                        .button(format!("Back to {}", catalog::system_name(game.system)))
                        .clicked()
                {
                    target = Some(None);
                }
                if ui.button("New page…").clicked() {
                    self.page_dialog = Some(PageDialog::new_page(Some(index)));
                    ui.close();
                }
            });
        });
        target.map(|page| Edits {
            page,
            ..game.edits.clone()
        })
    }

    pub(super) fn edit_page(&mut self, ctx: &Context) {
        let Some(dialog) = &mut self.page_dialog else {
            return;
        };
        let ready = self.scan.is_none();
        let mut change = None;
        let mut cancel = false;
        let modal = Modal::new(Id::new("page")).show(ctx, |ui| {
            ui.set_width(340.);
            match dialog {
                PageDialog::Name { old, game, name } => {
                    ui.heading(if old.is_some() {
                        "Rename page"
                    } else {
                        "New page"
                    });
                    ui.add(
                        TextEdit::singleline(name)
                            // Its own caret, not the last page's.
                            .id_salt(&*old)
                            .hint_text("Page name")
                            .desired_width(f32::INFINITY)
                            .char_limit(store::MAX_PAGE_NAME),
                    )
                    .request_focus();
                    let checked = store::page_name(name, &self.lib.pages, old.as_deref());
                    // The Enter that opened the dialog must not save the old name.
                    let ready = ready && checked.as_ref().ok() != old.as_ref();
                    // Always drawn, so the buttons don't move while typing.
                    ui.colored_label(
                        MUTED,
                        match checked {
                            Err(problem) if !name.trim().is_empty() => problem,
                            _ => "Right-click a game to move it to a page.",
                        },
                    );
                    ui.horizontal(|ui| {
                        cancel = ui.button("Cancel").clicked();
                        let save = if old.is_some() { "Save" } else { "Create" };
                        let clicked = ui
                            .add_enabled(ready && checked.is_ok(), Button::new(save))
                            .clicked();
                        if let Ok(name) = checked
                            && ready
                            && (clicked || ui.input(|i| i.key_pressed(Key::Enter)))
                        {
                            change = Some(match old.take() {
                                Some(old) => PageChange::Rename(old, name),
                                None => PageChange::Add(
                                    name,
                                    game.map(|i| (i, self.lib.games[i].path.clone())),
                                ),
                            });
                        }
                    });
                }
                PageDialog::Remove(name) => {
                    ui.heading(format!("Remove {name}?"));
                    ui.label(
                        "Its games go back to the tab of their console or store. \
                         Nothing is deleted.",
                    );
                    ui.horizontal(|ui| {
                        cancel = ui.button("Cancel").clicked();
                        if ui.add_enabled(ready, Button::new("Remove page")).clicked() {
                            change = Some(PageChange::Remove(name.clone()));
                        }
                    });
                }
            }
        });
        if let Some(change) = change {
            self.page_dialog = None;
            // Waits for layouts still being saved under the page's old name.
            self.layouts = None;
            self.run(ctx, Change::Page(change));
        } else if cancel || modal.should_close() {
            self.page_dialog = None;
        }
    }

    /// Brings the loaded library in line with a saved change, without a scan.
    pub(super) fn page_changed(&mut self, change: PageChange) {
        let lib = &mut self.lib;
        match change {
            PageChange::Add(name, game) => {
                if let Some((index, _)) = game {
                    lib.games[index].edits.page = Some(name.clone());
                } else {
                    self.filter = name.clone();
                    self.query.clear();
                }
                lib.pages.push(name);
            }
            PageChange::Rename(old, new) => {
                for page in &mut lib.pages {
                    if *page == old {
                        *page = new.clone();
                    }
                }
                for game in &mut lib.games {
                    if game.edits.page.as_ref() == Some(&old) {
                        game.edits.page = Some(new.clone());
                    }
                }
                if let Some(layout) = lib.view_layouts.remove(&old) {
                    lib.view_layouts.insert(new.clone(), layout);
                }
                if self.filter == old {
                    self.filter = new;
                }
            }
            PageChange::Remove(name) => {
                lib.pages.retain(|page| *page != name);
                for game in &mut lib.games {
                    game.edits.page.take_if(|page| *page == name);
                }
                lib.view_layouts.remove(&name);
            }
        }
        lib.pages.sort_by_key(|page| page.to_lowercase());
    }
}

pub(super) fn heading(ui: &mut Ui, text: &str) {
    ui.label(
        RichText::new(format!("  {text}"))
            .size(11.)
            .color(MUTED)
            .extra_letter_spacing(1.5),
    );
}
