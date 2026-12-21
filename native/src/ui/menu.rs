//! Options: one menu for the selected game and the library's look. It opens
//! from its button, from a right-click, and from Menu or M.
//!
//! Its submenus open in place, one level at a time, as on a console: the
//! menu stays one list in one scroll area that a controller can walk, and
//! never spills off a small window.
use super::*;
use crate::store::{CoverSize, ViewLayout, ViewSort};

pub(super) const OPTIONS: &str = "view options";

/// A level of Options below the first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Submenu {
    More,
    Customize,
    MoveToPage,
    StartWith,
    Sort,
    Filters,
    CoverSize,
}

impl Submenu {
    fn label(self) -> &'static str {
        match self {
            Self::More => "More actions",
            Self::Customize => "Customize",
            Self::MoveToPage => "Move to page",
            Self::StartWith => "Start with",
            Self::Sort => "Sort by",
            Self::Filters => "Filters",
            Self::CoverSize => "Cover size",
        }
    }

    fn parent(self) -> Option<Self> {
        match self {
            Self::MoveToPage => Some(Self::Customize),
            Self::StartWith => Some(Self::More),
            _ => None,
        }
    }

    /// Whether it lists the selected game's actions.
    fn for_game(self) -> bool {
        matches!(
            self,
            Self::More | Self::Customize | Self::MoveToPage | Self::StartWith
        )
    }
}

impl App {
    pub(super) fn view_options_button(&mut self, ui: &mut Ui, size: Vec2) {
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        let response = response
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text("Options");
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, "Options"));
        let c = colors();
        let open = Popup::is_id_open(ui.ctx(), Id::new(OPTIONS));
        let lit = open || response.hovered() || response.has_focus();
        let p = ui.painter().clone();
        if lit {
            p.rect_filled(rect, 10, c.hovered.gamma_multiply(0.5));
        }
        let glyph = Rect::from_center_size(rect.center(), Vec2::splat(24.));
        // The button that opens it: Menu, Options or Plus with a controller.
        if self.cursor.gamepad && self.cursor.area != Area::Mouse {
            glyphs::paint(&p, glyph, self.family(), glyphs::Pad::Start, c.text);
        } else {
            self.icon(&p, "menu", glyph, c.text);
        }
        if std::mem::take(&mut self.open_menu) {
            self.focus_menu = true;
            self.submenu = None;
            Popup::open_id(ui.ctx(), Id::new(OPTIONS));
        }
        let game = self.visible.get(self.cursor.pos).copied();
        let mut actions = GameActions::default();
        Popup::menu(&response)
            .id(Id::new(OPTIONS))
            .align(RectAlign::BOTTOM_END)
            // Opening a submenu is a click inside; only one outside closes it.
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| self.options_menu(ui, game, &mut actions));
        self.apply_game_actions(ui.ctx(), actions);
    }

    /// Right-clicking a game shows the same menu, for that game.
    pub(super) fn context_menu(
        &mut self,
        response: &Response,
        game: Option<usize>,
        actions: &mut GameActions,
    ) {
        if response.secondary_clicked() {
            self.submenu = None;
        }
        Popup::context_menu(response)
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| self.options_menu(ui, game, actions));
    }

    pub(super) fn options_menu(
        &mut self,
        ui: &mut Ui,
        game: Option<usize>,
        actions: &mut GameActions,
    ) {
        self.menu_shown = true;
        theme::menu(ui);
        ui.set_min_width(240.);
        let game = game
            .filter(|_| self.scan.is_none() && self.selection.is_none() && self.settings.is_none());
        if game.is_none() && self.submenu.is_some_and(Submenu::for_game) {
            self.submenu = None;
        }
        // A small window scrolls the menu instead of cutting off its last items.
        let room = ui.ctx().content_rect().height() - 48.;
        // egui sizes a popup by its last contents (or 400 px the first
        // time), which would hold a long list to a short submenu's height.
        ui.set_max_height(room);
        ScrollArea::vertical().max_height(room).show(ui, |ui| {
            match (self.submenu, game) {
                (Some(submenu), _) => {
                    let back = ui.add(
                        Button::new(RichText::new(format!("‹   {}", submenu.label())).strong())
                            .frame(false),
                    );
                    if back.clicked() {
                        self.menu_back();
                    }
                    ui.separator();
                    self.submenu_items(ui, submenu, game, actions);
                }
                (None, Some(index)) => {
                    section(ui, &self.lib.games[index].name);
                    self.main_actions(ui, index, actions);
                    self.drill(ui, true, Submenu::More);
                    self.drill(ui, true, Submenu::Customize);
                    ui.separator();
                    section(ui, "Library and view");
                    self.library_options(ui);
                }
                (None, None) => {
                    section(ui, "Library and view");
                    self.library_options(ui);
                }
            }
            self.walk_menu(ui);
        });
    }

    fn submenu_items(
        &mut self,
        ui: &mut Ui,
        submenu: Submenu,
        game: Option<usize>,
        actions: &mut GameActions,
    ) {
        match (submenu, game) {
            (Submenu::More, Some(index)) => self.game_actions(ui, index, actions),
            (Submenu::Customize, Some(index)) => self.organize(ui, index, actions),
            (Submenu::MoveToPage, Some(index)) => {
                if let Some(edits) = self.page_items(ui, index) {
                    let path = self.lib.games[index].saved_as();
                    actions.change = Some(Change::Edit(index, path, edits));
                    ui.close();
                }
            }
            (Submenu::StartWith, Some(index)) => {
                let game = &self.lib.games[index];
                if let Some(install) = game.install().map(|install| &self.lib.installs[install]) {
                    launch::start_items(ui, game, install, |disc| {
                        actions.start_with = Some((index, disc));
                    });
                }
            }
            (Submenu::Sort, _) => {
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
            }
            (Submenu::Filters, _) => {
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
            }
            (Submenu::CoverSize, _) => {
                for size in [CoverSize::Small, CoverSize::Medium, CoverSize::Large] {
                    if ui
                        .add(Button::selectable(self.cover_size == size, size.label()))
                        .clicked()
                    {
                        self.set_cover_size(size);
                        ui.close();
                    }
                }
            }
            (_, None) => {}
        }
    }

    /// A row that opens `to` in place of the list.
    fn drill(&mut self, ui: &mut Ui, enabled: bool, to: Submenu) {
        let response = ui.add_enabled(enabled, Button::new(to.label()).right_text("›"));
        if response.clicked() {
            self.submenu = Some(to);
            self.menu_return = Some(response.id);
            // Keys and buttons go on to the first item; a click leaves focus be.
            self.focus_menu = !ui.input(|i| i.pointer.any_click());
        }
    }

    /// One level up, back on the row that opened this one; or closed.
    pub(super) fn menu_back(&mut self) {
        match self.submenu.take() {
            Some(submenu) => {
                self.submenu = submenu.parent();
                self.menu_focus = self.menu_return.take();
                self.focus_menu = self.menu_focus.is_none();
            }
            None => self.menu_close = true,
        }
    }

    /// Moves focus along the menu for the keys and buttons `read_controls`
    /// set aside, and keeps the focused item in sight. Only this menu's items
    /// can take focus, so nothing behind it moves.
    fn walk_menu(&mut self, ui: &mut Ui) {
        // egui lays a new popup out once unseen, with its rows disabled:
        // keep any request for the frame that shows them.
        if ui.is_sizing_pass() {
            return;
        }
        let width = ui.min_rect().width();
        let wide: Vec<(Id, Rect)> = ui.ctx().viewport(|viewport| {
            (viewport.this_pass.widgets.get_layer(ui.layer_id()))
                // The scroll bar is narrow; the menu's rows span its width.
                .filter(|w| w.enabled && w.sense.is_focusable() && w.rect.width() > width * 0.6)
                .map(|w| (w.id, w.rect))
                .collect()
        });
        // The popup and its scroll area take clicks too; a row holds no other.
        let mut items: Vec<(Id, Rect)> = (wide.iter().copied())
            .filter(|(id, rect)| {
                !wide
                    .iter()
                    .any(|(other, inner)| other != id && rect.contains_rect(*inner))
            })
            .collect();
        if items.is_empty() {
            return;
        }
        items.sort_by(|a, b| a.1.top().total_cmp(&b.1.top()));
        let focused = ui.memory(|m| m.focused());
        let at = items.iter().position(|item| Some(item.0) == focused);
        let target = if let Some(id) = self.menu_focus.take() {
            items.iter().position(|item| item.0 == id)
        } else if std::mem::take(&mut self.focus_menu) {
            // The first item, past the row that leads back.
            Some(usize::from(self.submenu.is_some()).min(items.len().saturating_sub(1)))
        } else {
            let last = items.len().checked_sub(1);
            match (self.menu_step.take(), at) {
                (Some(Action::Up), Some(at)) => Some(at.saturating_sub(1)),
                (Some(Action::Down), Some(at)) => Some((at + 1).min(last.unwrap_or(0))),
                (Some(Action::First), _) => Some(0),
                (Some(Action::Last), _) => last,
                // Nothing focused yet, as after opening it with the mouse.
                (Some(Action::Up | Action::Down), None) => Some(0),
                _ => None,
            }
        };
        if let Some(&(id, rect)) = target.and_then(|i| items.get(i)) {
            ui.memory_mut(|m| m.request_focus(id));
            ui.scroll_to_rect(rect, None);
        }
    }

    /// What most visits to the menu are for: play, look closer, a desktop
    /// shortcut, or favorite.
    fn main_actions(&mut self, ui: &mut Ui, index: usize, actions: &mut GameActions) {
        let launch = ui.button("Launch game");
        if launch.clicked() {
            actions.clicked = Some(index);
            ui.close();
        }
        if ui.button("Details…").clicked() {
            actions.inspect = Some(index);
            ui.close();
        }
        let game = &self.lib.games[index];
        // Whether a shortcut can start it without extracting first.
        let direct = game.install().map(|install| {
            let emu = self.lib.installs[install].emu;
            game.archive.as_ref().is_none_or(|m| m.direct(emu))
        });
        if let Some(direct) = direct
            && ui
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
        let emulated = game.install().is_some();
        let discs = !game.discs.is_empty();
        if ui
            .add_enabled(game.system != "microsoft", Button::new("Show in folder"))
            .on_disabled_hover_text("Windows keeps Store games' files out of sight.")
            .clicked()
        {
            actions.show_in_folder = Some(index);
            ui.close();
        }
        if emulated {
            if discs {
                self.drill(ui, true, Submenu::StartWith);
            }
            let game = &self.lib.games[index];
            if ui
                .add_enabled(!self.lib.recovery_needed, Button::new("Launch settings…"))
                .clicked()
            {
                self.launch_editor = Some((index, game.launch.clone()));
                ui.close();
            }
            if ui.button("Choose console & emulator…").clicked() {
                self.matching = Some(MatchDialog::Game(index));
                ui.close();
            }
        } else if self.lib.games[index].program().is_some() {
            let game = &self.lib.games[index];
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
        self.drill(ui, !self.lib.recovery_needed, Submenu::MoveToPage);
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
        if ui
            .add_enabled(!locked, Button::new(other).shortcut_text("V"))
            .clicked()
        {
            self.toggle_layout();
            ui.close();
        }
        self.drill(ui, !locked, Submenu::Sort);
        self.drill(ui, self.scan.is_none(), Submenu::Filters);
        self.drill(ui, !carousel, Submenu::CoverSize);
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
