//! Menus. Right-clicking a game lists what can be done with that game;
//! right-clicking empty library space, or the Options button in the header,
//! lists how the library is shown. Menu or M, or a controller's Menu button,
//! opens the selected game's menu with the library's one row further down,
//! so keys and controllers reach everything a mouse does.
//!
//! With the mouse, submenus cascade beside the menu, as in Windows. With keys
//! or a controller they open in place, one level at a time, as on a console:
//! the menu stays one list a controller can walk, and never spills off a
//! small window.
use super::*;
use crate::store::{CoverSize, ViewLayout, ViewSort};
use eframe::egui::containers::menu::{MenuState, find_menu_root};
use std::time::Duration;

/// A submenu beside its row, as Windows 11 places one: overlapping the menu
/// by 4 px, its first row level with the row that opened it. On the right,
/// or the left when the screen's edge is near.
fn cascade(row: &Response) -> Popup<'static> {
    // The submenu's frame and inset sit above its first row.
    let inset = f32::from(Margin::same(4).top) + 1.;
    let anchor = row.rect.translate(vec2(0., -inset));
    Popup::new(
        row.id.with("cascade"),
        row.ctx.clone(),
        anchor,
        row.layer_id,
    )
    .align(RectAlign::RIGHT_START)
    .gap(-4.)
    .width(200.)
}

pub(super) const OPTIONS: &str = "view options";

/// Row height, as in Windows 11 menus.
const ROW: f32 = 34.;
const ICON: f32 = 18.;
/// Room left of a label for its icon, so labels line up with or without one.
const LEAD: f32 = 40.;
const PAD: f32 = 12.;
/// How long the mouse rests on a row before its submenu opens, or before a
/// deeper one closes, so passing over rows changes nothing.
const HOVER_DELAY: f64 = 0.22;

/// The submenus open beside the menu for the mouse.
#[derive(Default)]
pub(super) struct Cascade {
    /// The row each open submenu belongs to, by depth.
    open: Vec<Id>,
    /// Where each open submenu was drawn last frame.
    rects: Vec<Rect>,
    /// The row under the mouse and when it got there.
    hover: Option<(Id, f64)>,
    /// How many submenus deep the rows being drawn are.
    depth: usize,
}

/// A level of a menu below the first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Submenu {
    Customize,
    Manage,
    MoveToPage,
    StartWith,
    Library,
    Sort,
    Filters,
    CoverSize,
}

impl Submenu {
    fn label(self) -> &'static str {
        match self {
            Self::Customize => "Customize",
            Self::Manage => "Manage",
            Self::MoveToPage => "Move to page",
            Self::StartWith => "Start with",
            Self::Library => "Library and view",
            Self::Sort => "Sort by",
            Self::Filters => "Filters",
            Self::CoverSize => "Cover size",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Self::Customize => "palette",
            Self::Manage => "sliders-horizontal",
            Self::MoveToPage => "folder-input",
            Self::StartWith => "disc",
            Self::Library => "layout-grid",
            Self::Sort => "arrow-up-down",
            Self::Filters => "list-filter",
            Self::CoverSize => "scaling",
        }
    }

    /// Whether it lists a game's actions.
    fn for_game(self) -> bool {
        matches!(
            self,
            Self::Customize | Self::Manage | Self::MoveToPage | Self::StartWith
        )
    }
}

/// What a row shows at its right end.
#[derive(Clone, Copy)]
enum Tail {
    Nothing,
    /// The key that does the same from the library.
    Key(&'static str),
    /// An arrow: the row opens a submenu.
    Opens,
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
        self.icon(&p, "menu", glyph, c.text);
        // With a controller, LT beside it, as LB and RB flank the platforms.
        // Drawn in the header's free space, so nothing moves when it shows.
        if self.cursor.gamepad && self.cursor.area != Area::Mouse {
            let h = 22.;
            let pad = glyphs::Pad::LeftTrigger;
            let w = glyphs::width(pad, h);
            let at = Rect::from_center_size(rect.left_center() - vec2(8. + w / 2., 0.), vec2(w, h));
            glyphs::paint(&p, at, self.family(), pad, c.muted);
        }
        if response.clicked() {
            self.menu_game = false;
        }
        let game_menu = std::mem::take(&mut self.open_menu);
        if game_menu || std::mem::take(&mut self.open_library) {
            self.menu_game = game_menu;
            self.focus_menu = true;
            self.menu_keys = true;
            self.submenu.clear();
            self.menu_return.clear();
            Popup::open_id(ui.ctx(), Id::new(OPTIONS));
        }
        let game = (self.visible.get(self.cursor.pos).copied()).filter(|_| self.menu_game);
        let mut actions = GameActions::default();
        Popup::menu(&response)
            .id(Id::new(OPTIONS))
            .align(RectAlign::BOTTOM_END)
            // Opening a submenu is a click inside; only one outside closes it.
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| self.options_menu(ui, game, true, &mut actions));
        self.apply_game_actions(ui.ctx(), actions);
    }

    /// Right-clicking a game shows its menu; right-clicking empty space, the library's.
    pub(super) fn context_menu(
        &mut self,
        response: &Response,
        game: Option<usize>,
        actions: &mut GameActions,
    ) {
        self.open_context_menu(response, response.secondary_clicked(), game, actions);
    }

    /// The menu `context_menu` shows, opened when `open` rather than only on
    /// a right-click that `response` itself received.
    pub(super) fn open_context_menu(
        &mut self,
        response: &Response,
        open: bool,
        game: Option<usize>,
        actions: &mut GameActions,
    ) {
        if open {
            self.submenu.clear();
            self.menu_return.clear();
            self.cascade = Cascade::default();
            self.menu_claimed = true;
        }
        let set = if open {
            Some(SetOpenCommand::Bool(true))
        } else if response.clicked() {
            Some(SetOpenCommand::Bool(false))
        } else {
            None
        };
        Popup::menu(response)
            .open_memory(set)
            .at_pointer_fixed()
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| self.options_menu(ui, game, false, actions));
    }

    /// Submenus cascade for the mouse and open in place for keys and controllers.
    fn cascades(&self) -> bool {
        self.cursor.area == Area::Mouse && !self.menu_keys
    }

    fn options_menu(
        &mut self,
        ui: &mut Ui,
        game: Option<usize>,
        options: bool,
        actions: &mut GameActions,
    ) {
        self.menu_shown = true;
        self.cascade.depth = 0;
        theme::menu(ui);
        ui.set_min_width(240.);
        let game = game
            .filter(|_| self.scan.is_none() && self.selection.is_none() && self.settings.is_none());
        if game.is_none() && self.submenu.iter().any(|s| s.for_game()) {
            self.submenu.clear();
            self.menu_return.clear();
        }
        let level = self.submenu.len();
        // A small window scrolls the menu instead of cutting off its last items.
        let room = ui.ctx().content_rect().height() - 48.;
        // egui sizes a popup by its last contents (or 400 px the first
        // time), which would hold a long list to a short submenu's height.
        ui.set_max_height(room);
        ScrollArea::vertical().max_height(room).show(ui, |ui| {
            match (self.submenu.last().copied(), game) {
                (Some(submenu), _) => {
                    let back = self.row(ui, Some("chevron-left"), submenu.label(), Tail::Nothing);
                    if back.clicked() {
                        self.menu_back();
                    }
                    separator(ui);
                    self.submenu_items(ui, submenu, game, actions);
                }
                (None, Some(index)) => {
                    self.game_header(ui, index);
                    self.game_menu(ui, index, actions);
                    if options {
                        separator(ui);
                        self.drill(ui, true, Submenu::Library, game, actions);
                    }
                }
                (None, None) => self.library_options(ui, actions),
            }
            // A row opened or left a level while drawing: the rows drawn
            // are the old level's, so focus waits for the new one's pass.
            if self.submenu.len() == level {
                self.walk_menu(ui);
            } else {
                redraw(ui.ctx(), "the menu changed level while drawing");
            }
        });
        // While a submenu is open the menu leaves clicks to it, as egui's
        // own do; a click on neither closes both.
        if !self.cascade.open.is_empty() && ui.input(|i| i.pointer.any_click()) {
            let at = ui.input(|i| i.pointer.interact_pos());
            let on_menu = (at.and_then(|at| ui.ctx().layer_id_at(at)))
                .is_some_and(|layer| layer.order == Order::Foreground);
            if !on_menu {
                ui.close();
            }
        }
    }

    fn submenu_items(
        &mut self,
        ui: &mut Ui,
        submenu: Submenu,
        game: Option<usize>,
        actions: &mut GameActions,
    ) {
        match (submenu, game) {
            (Submenu::Customize, Some(index)) => self.customize(ui, index, actions),
            (Submenu::Manage, Some(index)) => self.manage(ui, index, actions),
            (Submenu::MoveToPage, Some(index)) => self.move_to_page(ui, index, actions),
            (Submenu::StartWith, Some(index)) => self.start_with(ui, index, actions),
            (Submenu::Library, _) => self.library_options(ui, actions),
            (Submenu::Sort, _) => {
                let mut sorts = vec![(ViewSort::Name, "A to Z"), (ViewSort::Own, "Your order")];
                if self.many_sources() {
                    sorts.push((ViewSort::Source, "By source"));
                }
                for (sort, label) in sorts {
                    if self.choice(ui, self.sort() == sort, label).clicked() {
                        self.set_sort(sort);
                        ui.close();
                    }
                }
            }
            (Submenu::Filters, _) => {
                for (id, label) in library::KINDS {
                    let shown = !self.lib.off.contains(id);
                    if self.choice(ui, shown, label).clicked() {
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
                    if self
                        .choice(ui, self.cover_size == size, size.label())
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

    /// A row that opens `to`: beside the menu for the mouse, in its place
    /// for keys and controllers.
    fn drill(
        &mut self,
        ui: &mut Ui,
        enabled: bool,
        to: Submenu,
        game: Option<usize>,
        actions: &mut GameActions,
    ) -> Response {
        let response = ui
            .add_enabled_ui(enabled, |ui| {
                self.row(ui, Some(to.icon()), to.label(), Tail::Opens)
            })
            .inner;
        if self.cascades() {
            let depth = self.cascade.depth;
            if self.cascade.open.get(depth) == Some(&response.id) {
                let id = response.id.with("cascade");
                // The menu leaves clicks to its open submenu, so a click
                // inside it does not count as one outside the menu.
                let parent = find_menu_root(ui).id;
                MenuState::from_id(ui.ctx(), parent, |state| state.open_item = Some(id));
                self.cascade.depth += 1;
                let shown = cascade(&response)
                    .open(true)
                    .layout(Layout::top_down_justified(Align::Min))
                    .frame(Frame::menu(ui.style()))
                    .close_behavior(PopupCloseBehavior::IgnoreClicks)
                    .info(UiStackInfo::new(UiKind::Menu))
                    .show(|ui| {
                        theme::menu(ui);
                        ui.set_min_width(200.);
                        let room = ui.ctx().content_rect().height() - 48.;
                        // As for the first level: otherwise the popup keeps the
                        // height of the submenu it last showed, and a click on a
                        // longer one's last rows falls through to the library.
                        ui.set_max_height(room);
                        ScrollArea::vertical()
                            .max_height(room)
                            .show(ui, |ui| self.submenu_items(ui, to, game, actions));
                    });
                self.cascade.depth = depth;
                if let Some(shown) = shown {
                    self.cascade.rects.truncate(depth);
                    self.cascade.rects.push(shown.response.rect);
                    // A row inside chose something: close the whole menu.
                    if shown.response.should_close() {
                        ui.close();
                    }
                }
            }
        } else if response.clicked()
            || (response.has_focus() && self.menu_step == Some(Action::Right))
        {
            self.submenu.push(to);
            self.menu_return.push(response.id);
            // Keys and buttons go on to the first item; a click leaves focus be.
            self.focus_menu = !ui.input(|i| i.pointer.any_click());
        }
        response
    }

    /// One level up, back on the row that opened this one; or closed.
    pub(super) fn menu_back(&mut self) {
        if self.submenu.pop().is_some() {
            self.menu_focus = self.menu_return.pop();
            self.focus_menu = self.menu_focus.is_none();
        } else {
            self.menu_close = true;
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
            Some(usize::from(!self.submenu.is_empty()).min(items.len().saturating_sub(1)))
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
            let moved = focused != Some(id);
            ui.memory_mut(|m| m.request_focus(id));
            ui.scroll_to_rect(rect, None);
            // The rows are drawn already. Without another frame the outline
            // would wait for the next press.
            if moved {
                redraw(ui.ctx(), "menu focus moved after its rows were drawn");
            }
        }
    }

    /// What most visits to a game's menu are for, then the rest a level down.
    fn game_menu(&mut self, ui: &mut Ui, index: usize, actions: &mut GameActions) {
        let game = &self.lib.games[index];
        let play = if game.system == "programs" {
            "Open"
        } else {
            "Play"
        };
        if self
            .row(ui, Some("play"), play, Tail::Key("Enter"))
            .clicked()
        {
            actions.clicked = Some(index);
            ui.close();
        }
        if self
            .row(ui, Some("info"), "Details…", Tail::Key("I"))
            .clicked()
        {
            actions.inspect = Some(index);
            ui.close();
        }
        let game = &self.lib.games[index];
        let (icon, favorite) = if game.favorite {
            ("star-off", "Remove from favorites")
        } else {
            ("star", "Add to favorites")
        };
        if self.row(ui, Some(icon), favorite, Tail::Key("F")).clicked() {
            let game = &self.lib.games[index];
            let mut edits = game.edits.clone();
            edits.favorite = Some(!game.favorite);
            actions.change = Some(Change::Edit(index, game.saved_as(), edits));
            ui.close();
        }
        let game = &self.lib.games[index];
        // Whether a shortcut can start it without extracting first.
        let direct = game.install().map(|install| {
            let emu = self.lib.installs[install].emu;
            game.archive.as_ref().is_none_or(|m| m.direct(emu))
        });
        if let Some(direct) = direct {
            let ready = self.shortcut.is_none() && direct;
            let response = ui
                .add_enabled_ui(ready, |ui| {
                    self.row(
                        ui,
                        Some("monitor"),
                        "Create desktop shortcut…",
                        Tail::Nothing,
                    )
                })
                .inner
                .on_disabled_hover_text("Play it once from Addedami to extract this ROM first.");
            if response.clicked() {
                self.shortcut = Some(launch::Shortcut::Confirm(index));
                ui.close();
            }
        }
        // Windows keeps Store games' files out of sight.
        if self.lib.games[index].system != "microsoft"
            && self
                .row(ui, Some("folder-open"), "Show in folder", Tail::Nothing)
                .clicked()
        {
            actions.show_in_folder = Some(index);
            ui.close();
        }
        separator(ui);
        self.drill(ui, true, Submenu::Customize, Some(index), actions);
        let game = &self.lib.games[index];
        if game.install().is_some() || game.program().is_some() {
            self.drill(ui, true, Submenu::Manage, Some(index), actions);
        }
    }

    /// How a game is started and where it belongs.
    fn manage(&mut self, ui: &mut Ui, index: usize, actions: &mut GameActions) {
        let locked = self.lib.recovery_needed;
        let game = &self.lib.games[index];
        if game.install().is_some() {
            if !game.discs.is_empty() {
                self.drill(ui, true, Submenu::StartWith, Some(index), actions);
            }
            let settings = ui
                .add_enabled_ui(!locked, |ui| {
                    self.row(ui, Some("settings"), "Launch settings…", Tail::Nothing)
                })
                .inner;
            if settings.clicked() {
                let game = &self.lib.games[index];
                self.launch_editor = Some((index, game.launch.clone()));
                ui.close();
            }
            let emulator = "Choose console & emulator…";
            if self
                .row(ui, Some("gamepad-2"), emulator, Tail::Nothing)
                .clicked()
            {
                self.matching = Some(MatchDialog::Game(index));
                ui.close();
            }
        } else if game.program().is_some() {
            let to_pc = game.system != "pc";
            if self
                .row(ui, Some("shield"), "Launch as administrator", Tail::Nothing)
                .clicked()
            {
                actions.run_as_admin = Some(index);
                ui.close();
            }
            let label = if to_pc {
                "Move to PC"
            } else {
                "Move to Programs"
            };
            let moved = ui
                .add_enabled_ui(!locked, |ui| {
                    self.row(ui, Some("arrow-left-right"), label, Tail::Nothing)
                })
                .inner;
            if moved.clicked() {
                let path = self.lib.games[index].path.clone();
                actions.change = Some(Change::ProgramKind(path, to_pc));
                ui.close();
            }
        }
    }

    /// How a game looks and where it is listed.
    fn customize(&mut self, ui: &mut Ui, index: usize, actions: &mut GameActions) {
        let (chosen, problem) = match &mut self.art {
            Some(art) => (
                art.get(index, &self.lib.games[index])
                    .is_some_and(|images| images.chosen),
                art.problem(index).is_some(),
            ),
            None => (false, false),
        };
        if self
            .row(ui, Some("pencil"), "Rename…", Tail::Nothing)
            .clicked()
        {
            self.rename = Some((index, self.lib.games[index].name.clone()));
            ui.close();
        }
        if self
            .row(ui, Some("image"), "Choose cover…", Tail::Nothing)
            .clicked()
        {
            actions.choose_cover = Some(index);
            ui.close();
        }
        if problem
            && self
                .row(
                    ui,
                    Some("refresh-cw"),
                    "Retry cover download",
                    Tail::Nothing,
                )
                .clicked()
        {
            actions.retry = Some(index);
            ui.close();
        }
        if chosen
            && self
                .row(ui, Some("rotate-ccw"), "Reset cover", Tail::Nothing)
                .clicked()
        {
            let game = &self.lib.games[index];
            actions.change = Some(Change::Cover(index, game.saved_as(), None));
            ui.close();
        }
        let locked = self.lib.recovery_needed;
        self.drill(ui, !locked, Submenu::MoveToPage, Some(index), actions);
        let game = &self.lib.games[index];
        let (icon, hide) = if game.hidden {
            ("eye", "Unhide game")
        } else {
            ("eye-off", "Hide game")
        };
        let mut edits = None;
        if self.row(ui, Some(icon), hide, Tail::Nothing).clicked() {
            let game = &self.lib.games[index];
            let mut hidden = game.edits.clone();
            hidden.hidden = Some(!game.hidden);
            edits = Some(hidden);
        }
        separator(ui);
        if self
            .row(ui, Some("rotate-ccw"), "Reset game edits", Tail::Nothing)
            .clicked()
        {
            edits = Some(Edits::default());
        }
        if let Some(edits) = edits {
            let game = &self.lib.games[index];
            actions.change = Some(Change::Edit(index, game.saved_as(), edits));
            ui.close();
        }
    }

    fn move_to_page(&mut self, ui: &mut Ui, index: usize, actions: &mut GameActions) {
        let current = self.lib.page(&self.lib.games[index]);
        let mut target = None;
        let names: Vec<String> = self.lib.pages.iter().map(|p| p.name.clone()).collect();
        for (i, name) in names.into_iter().enumerate() {
            let here = current == Some(i);
            if self.choice(ui, here, &name).clicked() && !here {
                target = Some(Some(name));
            }
        }
        if current.is_some() {
            let system = catalog::system_name(self.lib.games[index].system);
            let back = format!("Back to {system}");
            if self.row(ui, None, &back, Tail::Nothing).clicked() {
                target = Some(None);
            }
        }
        separator(ui);
        if self
            .row(ui, Some("plus"), "New page…", Tail::Nothing)
            .clicked()
        {
            self.page_dialog = Some(pages::PageDialog::new_page(Some(index)));
            ui.close();
        }
        if let Some(page) = target {
            let game = &self.lib.games[index];
            let edits = Edits {
                page,
                ..game.edits.clone()
            };
            actions.change = Some(Change::Edit(index, game.saved_as(), edits));
            ui.close();
        }
    }

    /// Which disc an emulator starts, or its own playlist.
    fn start_with(&mut self, ui: &mut Ui, index: usize, actions: &mut GameActions) {
        let game = &self.lib.games[index];
        let Some(install) = game.install().map(|install| &self.lib.installs[install]) else {
            return;
        };
        let native = game.native_playlist(install);
        let start = game.start_disc;
        let discs: Vec<(String, String)> = (game.discs.iter())
            .map(|path| {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                (name.into_owned(), path.display().to_string())
            })
            .collect();
        if native && self.choice(ui, start.is_none(), "M3U playlist").clicked() {
            actions.start_with = Some((index, None));
            ui.close();
        }
        for (i, (name, path)) in discs.iter().enumerate() {
            let selected = start.map_or(!native && i == 0, |disc| disc == i);
            let label = format!("Disc {}: {name}", i + 1);
            if self
                .choice(ui, selected, &label)
                .on_hover_text(path)
                .clicked()
            {
                actions.start_with = Some((index, Some(i)));
                ui.close();
            }
        }
        separator(ui);
        note(ui, "Resets on the next scan.");
    }

    fn library_options(&mut self, ui: &mut Ui, actions: &mut GameActions) {
        let locked = self.lib.recovery_needed;
        let carousel = self.layout() == ViewLayout::Carousel;
        let (icon, other) = if carousel {
            ("layout-grid", "Switch to Grid")
        } else {
            ("gallery-horizontal", "Switch to Carousel")
        };
        let switch = ui
            .add_enabled_ui(!locked, |ui| {
                self.row(ui, Some(icon), other, Tail::Key("V"))
            })
            .inner;
        if switch.clicked() {
            self.toggle_layout();
            ui.close();
        }
        self.drill(ui, !locked, Submenu::Sort, None, actions);
        let ready = self.scan.is_none();
        self.drill(ui, ready, Submenu::Filters, None, actions);
        self.drill(ui, !carousel, Submenu::CoverSize, None, actions)
            .on_disabled_hover_text("Grid view only");
        separator(ui);
        let selecting = self.selection.is_some();
        let select = if selecting {
            "Stop selecting"
        } else {
            "Select games"
        };
        let response = ui
            .add_enabled_ui(!carousel && !locked, |ui| {
                self.row(ui, Some("list-checks"), select, Tail::Nothing)
            })
            .inner
            .on_hover_text("Or Ctrl+click and Shift+click games")
            .on_disabled_hover_text("Grid view only");
        if response.clicked() {
            self.selection = (!selecting).then(select::Selection::default);
            ui.close();
        }
        let page = ui
            .add_enabled_ui(ready && !locked, |ui| {
                self.row(ui, Some("plus"), "New page…", Tail::Nothing)
            })
            .inner;
        if page.clicked() {
            self.page_dialog = Some(pages::PageDialog::new_page(None));
            ui.close();
        }
        let issues = self.lib.issues.len();
        if issues > 0
            && self
                .row(
                    ui,
                    Some("scan-line"),
                    &format!("Scan notes ({issues})"),
                    Tail::Nothing,
                )
                .clicked()
        {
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

    /// A plain row, for menus built elsewhere.
    pub(super) fn menu_row(&mut self, ui: &mut Ui, icon: &'static str, label: &str) -> Response {
        self.row(ui, Some(icon), label, Tail::Nothing)
    }

    /// The mouse on a row: once it rests there, the row opens its submenu
    /// or closes a deeper one. A click opens at once. Rows crossed on the way
    /// into an open submenu change nothing.
    fn hover_intent(&mut self, ui: &Ui, response: &Response, opens: bool) {
        if !self.cascades() || !ui.is_enabled() {
            return;
        }
        let depth = self.cascade.depth;
        let cascade = &mut self.cascade;
        if opens && response.clicked() {
            cascade.open.truncate(depth);
            cascade.open.push(response.id);
            cascade.hover = None;
            return;
        }
        let settled = cascade.open.get(depth) == Some(&response.id)
            || (!opens && cascade.open.len() <= depth);
        if !response.hovered() || settled {
            if cascade.hover.is_some_and(|(id, _)| id == response.id) {
                cascade.hover = None;
            }
            return;
        }
        let now = ui.input(|i| i.time);
        let heading_in = cascade.open.len() > depth
            && (cascade.rects.get(depth))
                .is_some_and(|rect| ui.input(|i| i.pointer.is_moving_towards_rect(rect)));
        let since = match cascade.hover {
            Some((id, since)) if id == response.id && !heading_in => since,
            _ => now,
        };
        let left = HOVER_DELAY - (now - since);
        if left > 0. {
            cascade.hover = Some((response.id, since));
            ui.ctx()
                .request_repaint_after(Duration::from_secs_f64(left));
        } else {
            cascade.open.truncate(depth);
            cascade.rects.truncate(depth);
            if opens {
                cascade.open.push(response.id);
            }
            cascade.hover = None;
        }
    }

    /// One of a set of choices, ticked when it is the current one.
    fn choice(&mut self, ui: &mut Ui, on: bool, label: &str) -> Response {
        let response = self.paint_row(ui, on.then_some("check"), label, Tail::Nothing);
        response.widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, true, on, label));
        response
    }

    /// A row: icon, label, and the key for it or an arrow at the right.
    /// Disabled by the `Ui` it is in.
    fn row(
        &mut self,
        ui: &mut Ui,
        icon: Option<&'static str>,
        label: &str,
        tail: Tail,
    ) -> Response {
        let response = self.paint_row(ui, icon, label, tail);
        let enabled = ui.is_enabled();
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, label));
        response
    }

    fn paint_row(
        &mut self,
        ui: &mut Ui,
        icon: Option<&'static str>,
        label: &str,
        tail: Tail,
    ) -> Response {
        let c = colors();
        let enabled = ui.is_enabled();
        // Disabled: the label stays readable in muted ink; only the icon fades.
        let (ink, icon_ink) = if enabled {
            (c.text, c.text)
        } else {
            (c.muted, c.muted.gamma_multiply(0.55))
        };
        let galley = ui
            .painter()
            .layout_no_wrap(label.to_owned(), FontId::proportional(14.5), ink);
        let key = match tail {
            Tail::Key(key) => Some(ui.painter().layout_no_wrap(
                key.to_owned(),
                FontId::proportional(13.),
                c.muted,
            )),
            _ => None,
        };
        let tail_width = match (&tail, &key) {
            (Tail::Key(_), Some(key)) => key.size().x + 28.,
            (Tail::Opens, _) => ICON + 20.,
            _ => 0.,
        };
        let desired = vec2(LEAD + galley.size().x + tail_width + PAD, ROW);
        let response = ui.allocate_response(desired, Sense::click());
        let rect = response.rect;
        if !ui.is_rect_visible(rect) {
            return response;
        }
        self.hover_intent(ui, &response, matches!(tail, Tail::Opens));
        let open = self.cascades() && self.cascade.open.contains(&response.id);
        let focused = response.has_focus();
        let p = ui.painter().clone();
        let lit = response.hovered() || focused;
        if enabled && (lit || open) {
            // Pressed goes a shade deeper; a row whose submenu is open, with
            // the pointer gone into it, keeps a lighter fill to show the path.
            let fill = if response.is_pointer_button_down_on() {
                c.hovered.lerp_to_gamma(c.text, 0.1)
            } else if lit {
                c.hovered
            } else {
                c.hovered.lerp_to_gamma(c.panel, 0.45)
            };
            p.rect_filled(rect, 6, fill);
        }
        // Keys and controllers get an outline too, so the row they are on
        // shows even under a resting mouse pointer.
        if focused && !response.hovered() {
            p.rect_stroke(rect, 6, Stroke::new(1.5_f32, c.glow), StrokeKind::Inside);
        }
        let mid = rect.center().y;
        if let Some(icon) = icon {
            let at =
                Rect::from_center_size(pos2(rect.left() + PAD + ICON / 2., mid), Vec2::splat(ICON));
            self.icon(&p, icon, at, icon_ink);
        }
        let at = pos2(rect.left() + LEAD, mid - galley.size().y / 2.);
        p.galley(theme::snap_pos(&p, at), galley, ink);
        match (tail, key) {
            // With a controller, its button where it has one; a key it
            // cannot press is left out. The room stays, so nothing moves.
            (Tail::Key(name), Some(_))
                if self.cursor.gamepad && self.cursor.area != Area::Mouse =>
            {
                let pad = match name {
                    "Enter" => Some(glyphs::Pad::South),
                    "F" => Some(glyphs::Pad::West),
                    "V" => Some(glyphs::Pad::Select),
                    _ => None,
                };
                if let Some(pad) = pad {
                    let size = 18.;
                    let at = Rect::from_center_size(
                        pos2(rect.right() - PAD - size / 2., mid),
                        Vec2::splat(size),
                    );
                    glyphs::paint(&p, at, self.family(), pad, c.muted);
                }
            }
            (Tail::Key(_), Some(key)) => {
                let at = pos2(rect.right() - PAD - key.size().x, mid - key.size().y / 2.);
                p.galley(theme::snap_pos(&p, at), key, c.muted);
            }
            (Tail::Opens, _) => {
                let at = Rect::from_center_size(
                    pos2(rect.right() - PAD - ICON / 2., mid),
                    Vec2::splat(ICON),
                );
                let chevron = if open || lit { c.text } else { c.muted };
                // Points where the submenu opens, left when the screen's edge is near.
                let best = cascade(&response).get_best_align();
                let left = self.cascades() && best.parent.x() == Align::Min;
                self.icon(
                    &p,
                    if left {
                        "chevron-left"
                    } else {
                        "chevron-right"
                    },
                    at.shrink(1.),
                    if enabled { chevron } else { icon_ink },
                );
            }
            _ => {}
        }
        response
    }
}

impl App {
    /// Whose menu it is: the game's icon and name, over its rows.
    fn game_header(&mut self, ui: &mut Ui, index: usize) {
        let c = colors();
        let game = &self.lib.games[index];
        let icon = (self.art.as_mut())
            .and_then(|art| art.get(index, game))
            .and_then(|images| images.icon.clone());
        let mut job = egui::text::LayoutJob::simple_singleline(
            game.name.clone(),
            theme::semibold(14.),
            c.text,
        );
        // Long names end in an ellipsis rather than widening the menu.
        job.wrap.max_width = 300.;
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        let galley = ui.painter().layout_job(job);
        let elided = galley.text() != game.name;
        let width = LEAD + galley.size().x + PAD;
        let response = ui.allocate_response(vec2(width, ROW + 4.), Sense::hover());
        let rect = response.rect;
        let mid = rect.center().y;
        let slot = Rect::from_center_size(pos2(rect.left() + PAD + 10., mid), Vec2::splat(20.));
        match &icon {
            Some(icon) => paint_icon(ui, icon, slot),
            None => paint_placeholder(ui, slot, game, None),
        }
        let at = pos2(rect.left() + LEAD, mid - galley.size().y / 2.);
        ui.painter()
            .galley(theme::snap_pos(ui.painter(), at), galley, c.text);
        if elided {
            response.on_hover_text(&self.lib.games[index].name);
        }
    }
}

fn note(ui: &mut Ui, text: &str) {
    let c = colors();
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), FontId::proportional(12.5), c.muted);
    let response = ui.allocate_response(vec2(galley.size().x + 2. * PAD, 26.), Sense::hover());
    let at = pos2(
        response.rect.left() + PAD,
        response.rect.center().y - galley.size().y / 2.,
    );
    ui.painter()
        .galley(theme::snap_pos(ui.painter(), at), galley, c.muted);
}

fn separator(ui: &mut Ui) {
    let response = ui.allocate_response(vec2(0., 7.), Sense::hover());
    let rect = response.rect;
    ui.painter().hline(
        (rect.left() - 2.)..=(rect.right() + 2.),
        rect.center().y,
        Stroke::new(1_f32, colors().outline.gamma_multiply(0.75)),
    );
}
