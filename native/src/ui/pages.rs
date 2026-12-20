//! Pages the user makes: sidebar tabs for games moved there by hand.
use super::*;
use crate::store::{PAGE_ICONS, Page, PageChange};

pub(super) enum PageDialog {
    /// A new page, or `old` edited. A new page can take one game with it.
    Edit {
        old: Option<Page>,
        game: Option<usize>,
        page: Page,
    },
    Remove(String),
}

impl PageDialog {
    pub(super) fn new_page(game: Option<usize>) -> Self {
        Self::Edit {
            old: None,
            game,
            page: Page {
                name: String::new(),
                icon: PAGE_ICONS[0].0,
            },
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
                    .add_enabled(
                        ready,
                        Button::new(RichText::new("+").size(19.)).min_size(Vec2::splat(28.)),
                    )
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
        let in_library = self.settings.is_none();
        let sidebar = in_library && self.cursor.area == Area::Sidebar;
        let ready = self.scan.is_none() && !self.lib.recovery_needed;
        for (page, &count) in self.lib.pages.iter().zip(&self.page_counts) {
            let name = &page.name;
            let icon = self.page_icons.get(page.icon);
            let active = in_library && self.filter == *name;
            let tab = nav(ui, name, icon, count, active, sidebar, reveal);
            if tab.clicked() {
                selected = Some(name.clone());
            }
            if ready {
                tab.context_menu(|ui| {
                    theme::menu(ui);
                    if ui.button("Edit page…").clicked() {
                        self.page_dialog = Some(PageDialog::Edit {
                            old: Some(page.clone()),
                            game: None,
                            page: page.clone(),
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
                theme::menu(ui);
                ScrollArea::vertical().max_height(250.).show(ui, |ui| {
                    for (i, Page { name, .. }) in self.lib.pages.iter().enumerate() {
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
        let modal = theme::dialog(ctx, "page", |ui| {
            ui.set_width(340.);
            match dialog {
                PageDialog::Edit { old, game, page } => {
                    ui.heading(if old.is_some() {
                        "Edit page"
                    } else {
                        "New page"
                    });
                    let current = old.as_ref().map(|page| page.name.as_str());
                    let field = ui.add(
                        TextEdit::singleline(&mut page.name)
                            // Its own caret, not the last page's.
                            .id_salt(current)
                            .hint_text("Page name")
                            .margin(Margin::symmetric(10, 8))
                            .desired_width(f32::INFINITY)
                            .char_limit(store::MAX_PAGE_NAME),
                    );
                    // Elsewhere, Enter presses the focused icon or button.
                    let enter = (field.has_focus() || field.lost_focus())
                        && ui.input(|i| i.key_pressed(Key::Enter));
                    // Typing works at once, and Tab still reaches the icons.
                    if ui.memory(|m| m.focused().is_none()) {
                        field.request_focus();
                    }
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.;
                        ui.spacing_mut().button_padding = Vec2::splat(7.);
                        for (id, label) in PAGE_ICONS {
                            let image = Image::from_texture((
                                self.page_icons[id].texture.id(),
                                Vec2::splat(20.),
                            ));
                            let chosen = page.icon == id;
                            let image = image.tint(if chosen {
                                colors().text
                            } else {
                                colors().muted
                            });
                            let button = Button::image(image).selected(chosen);
                            if ui.add(button).on_hover_text(label).clicked() {
                                page.icon = id;
                            }
                        }
                    });
                    let checked =
                        store::page_name(&page.name, &self.lib.pages, current).map(|name| Page {
                            name,
                            icon: page.icon,
                        });
                    // The Enter that opened the dialog must not save it unchanged.
                    let ready = ready && old.as_ref() != checked.as_ref().ok();
                    // Always drawn, so the buttons don't move while typing.
                    ui.colored_label(
                        if checked.is_err() && !page.name.trim().is_empty() {
                            colors().warning
                        } else {
                            colors().muted
                        },
                        match checked {
                            Err(problem) if !page.name.trim().is_empty() => problem,
                            _ => "Right-click a game to move it to a page.",
                        },
                    );
                    ui.horizontal(|ui| {
                        cancel = ui.button("Cancel").clicked();
                        let save = if old.is_some() { "Save" } else { "Create" };
                        let clicked = ui
                            .add_enabled(ready && checked.is_ok(), theme::primary(save))
                            .clicked();
                        if let Ok(page) = checked
                            && ready
                            && (clicked || enter)
                        {
                            change = Some(match old.take() {
                                Some(old) => PageChange::Edit(old.name, page),
                                None => PageChange::Add(
                                    page,
                                    game.map(|i| (i, self.lib.games[i].saved_as())),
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
                        if ui
                            .add_enabled(ready, theme::destructive("Remove page"))
                            .clicked()
                        {
                            change = Some(PageChange::Remove(name.clone()));
                        }
                    });
                }
            }
        });
        if let Some(change) = change {
            self.page_dialog = None;
            // Waits for choices still being saved under the page's old name.
            self.view_saver = None;
            self.run(ctx, Change::Page(change));
        } else if cancel || modal.should_close() {
            self.page_dialog = None;
        }
    }

    /// Brings the loaded library in line with a saved change, without a scan.
    pub(super) fn page_changed(&mut self, change: PageChange) {
        let lib = &mut self.lib;
        match change {
            PageChange::Add(page, game) => {
                let name = &page.name;
                if let Some((index, _)) = game {
                    lib.games[index].edits.page = Some(name.clone());
                } else {
                    self.filter = name.clone();
                    self.query.clear();
                }
                lib.pages.push(page);
            }
            PageChange::Edit(old, page) => {
                let new = page.name.clone();
                for saved in &mut lib.pages {
                    if saved.name == old {
                        *saved = page.clone();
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
                if let Some(sort) = lib.view_sorts.remove(&old) {
                    lib.view_sorts.insert(new.clone(), sort);
                }
                if let Some(order) = lib.view_orders.remove(&old) {
                    lib.view_orders.insert(new.clone(), order);
                }
                if self.filter == old {
                    self.filter = new;
                }
            }
            PageChange::Remove(name) => {
                lib.pages.retain(|page| page.name != name);
                for game in &mut lib.games {
                    game.edits.page.take_if(|page| *page == name);
                }
                lib.view_layouts.remove(&name);
                lib.view_sorts.remove(&name);
                lib.view_orders.remove(&name);
            }
        }
        lib.pages.sort_by_key(|page| page.name.to_lowercase());
    }
}

pub(super) fn heading(ui: &mut Ui, text: &str) {
    ui.label(
        RichText::new(format!("  {text}"))
            .font(theme::semibold(11.))
            .color(colors().muted.gamma_multiply(0.8))
            .extra_letter_spacing(1.6),
    );
}
