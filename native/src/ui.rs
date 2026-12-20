use crate::{
    catalog,
    library::{self, Library},
    navigation::{Action, Area, Cursor, Input},
    store::{self, Change, Edits, GameMatch, Update, VIEWS},
    thumbnails::{Images, Thumbnails},
};
use eframe::egui::{self, *};
mod arrange;
mod carousel;
mod controls;
mod header;
mod launch;
mod logos;
mod pacing;
mod pages;
mod preview;
pub use preview::check_migration;
#[cfg(test)]
mod profile;
mod recovery;
mod select;
#[cfg(test)]
mod tests;
mod theme;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::PathBuf,
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
};
use theme::colors;

const PEARL: Color32 = Color32::from_rgb(246, 245, 240);
const SEARCH: &str = "library search";
/// Height under each grid cover for a two-line name.
const CARD_TEXT: f32 = 56.;
const NO_CORES: &str = "No compatible cores found. Install a core in RetroArch, then scan again.";
const CORE_HELP: &str = "To set a default for a console, set its playlist core in RetroArch \
    and scan again. For one game, right-click its card and select ‘Choose console & emulator’.";
const TRUST_CORE: &str = "RetroArch loads this core as executable code. \
    Only play if you trust both files.";
const TRUST_EMULATOR: &str = "Addedami found this executable by name. \
    Only play if you recognize the file.";

/// The store that starts a game it found, as Play and Launch details name it.
fn store_name(system: &str) -> &'static str {
    match system {
        "epic" => "the Epic Games Launcher",
        "riot" => "the Riot Client",
        system => catalog::system_name(system),
    }
}

#[derive(Clone, Copy)]
enum MatchDialog {
    Pending(usize),
    Game(usize),
}

type Loaded = Result<(Update, Option<Thumbnails>), String>;

fn import_notice(previous: &Library, current: &Library, report: String) -> String {
    let before: HashSet<_> = previous
        .games
        .iter()
        .filter(|g| !g.hidden)
        .map(|g| library::key(&g.saved_as()))
        .collect();
    let added: Vec<_> = current
        .games
        .iter()
        .filter(|g| !g.hidden && !before.contains(&library::key(&g.saved_as())))
        .collect();
    let pending: HashSet<_> = previous
        .pending
        .iter()
        .map(|f| library::key(&f.path))
        .collect();
    let review = current
        .pending
        .iter()
        .filter(|f| !pending.contains(&library::key(&f.path)))
        .count();
    let cards = match added.len() {
        0 => "No new cards.".into(),
        1 => "1 new card.".into(),
        n => format!("{n} new cards."),
    };
    let off: Vec<_> = library::KINDS
        .iter()
        .filter(|(id, _)| {
            // Files to review are ROMs, and their banner hides with the emulators.
            current.off.contains(id)
                && (added.iter().any(|g| g.kind() == *id) || (*id == "emulators" && review > 0))
        })
        .map(|&(_, label)| label)
        .collect();
    let mut notice = match review {
        0 => format!("{cards} {report}"),
        1 => format!("{cards} 1 file needs review. {report}"),
        n => format!("{cards} {n} files need review. {report}"),
    };
    if !off.is_empty() {
        notice += &format!(
            " Turn on {} in Emulators & folders to see everything you added.",
            off.join(", ")
        );
    }
    notice
}

pub struct App {
    location: store::Location,
    pacer: pacing::Pacer,
    logo: TextureHandle,
    /// Console and store logos, by the name of their source.
    logos: HashMap<&'static str, logos::Logo>,
    /// The icons a page can have, by ID.
    page_icons: HashMap<&'static str, logos::Icon>,
    lib: Box<Library>,
    scan: Option<Receiver<Loaded>>,
    saving: Option<store::PendingSave>,
    art: Option<Thumbnails>,
    query: String,
    /// The open tab, by name.
    filter: String,
    counts: BTreeMap<&'static str, usize>,
    /// Cards on each of the library's `pages`.
    page_counts: Vec<usize>,
    /// Cards on pages that All games shows too, so all but programs.
    paged_games: usize,
    page_dialog: Option<pages::PageDialog>,
    favorites: usize,
    hidden: usize,
    order: Vec<usize>,
    rename: Option<(usize, String)>,
    matching: Option<MatchDialog>,
    review: bool,
    backups: Option<Vec<store::BackupFile>>,
    restore: Option<usize>,
    notice: Option<String>,
    visible: Vec<usize>,
    reset_scroll: bool,
    carousel: carousel::State,
    /// The card being dragged to a new place.
    carry: Option<arrange::Carry>,
    /// The ticked games, while selecting several.
    selection: Option<select::Selection>,
    /// How fast the grid glides after a flick in Your order, in px a second.
    fling: f32,
    /// Where the finger scrolling the grid in Your order was last.
    swipe: Option<f32>,
    /// The last saved order of each view with a move that isn't saved yet.
    saved_orders: HashMap<String, Option<Vec<String>>>,
    view_saver: Option<store::ViewSaver>,
    accent: [u8; 3],
    /// Trails `accent` while a custom color is dragged.
    saved_accent: [u8; 3],
    appearance: store::Appearance,
    input: Input,
    cursor: Cursor,
    trust_selected: bool,
    settings: bool,
    scan_notes: bool,
    message: Option<String>,
    confirm: Option<usize>,
    trusted: HashSet<PathBuf>,
    trusted_args: HashSet<launch::ArgumentTrust>,
    launch_editor: Option<(usize, library::options::LaunchSettings)>,
    details: Option<launch::Details>,
    starting: Option<launch::Startup>,
    shortcut: Option<launch::Shortcut>,
    /// Programs waiting for the Game or Program choice.
    adding: Option<(Vec<PathBuf>, Option<bool>)>,
    /// The view to open once an add finishes, so new programs are in sight.
    add_view: Option<&'static str>,
}

impl App {
    // Let discovery overlap Windows and renderer startup. If the scan finishes
    // before the window exists, the first frame will already have its result.
    pub fn prepare(
        scan: impl FnOnce() -> Result<Update, String> + Send + 'static,
    ) -> impl FnOnce(&Context) -> Self {
        let (tx, rx) = mpsc::channel();
        let (ready, window) = mpsc::channel::<Context>();
        thread::spawn(move || {
            let _ = tx.send(scan().map(|update| {
                let art = match &update {
                    Update::Scanned(lib) => Some(Thumbnails::preload(lib)),
                    _ => None,
                };
                (update, art)
            }));
            if let Ok(ctx) = window.recv() {
                ctx.request_repaint();
            }
        });
        move |ctx| {
            let mut app = Self::empty(ctx, store::Location::User);
            app.scan = Some(rx);
            let _ = ready.send(ctx.clone());
            app
        }
    }

    fn empty(ctx: &Context, location: store::Location) -> Self {
        let accent = store::saved_accent(&location);
        let appearance = store::saved_appearance(&location);
        theme::install_fonts(ctx);
        theme::apply(ctx, accent, appearance);
        let input = Input::new(matches!(location, store::Location::User).then(|| ctx.clone()));
        Self {
            location,
            pacer: pacing::Pacer::default(),
            logo: logos::wordmark(ctx),
            logos: logos::load(ctx),
            page_icons: logos::page_icons(ctx),
            lib: Box::default(),
            scan: None,
            saving: None,
            art: None,
            query: String::new(),
            filter: "All games".into(),
            counts: BTreeMap::new(),
            page_counts: vec![],
            paged_games: 0,
            page_dialog: None,
            favorites: 0,
            hidden: 0,
            order: Vec::new(),
            rename: None,
            matching: None,
            review: false,
            backups: None,
            restore: None,
            notice: None,
            visible: vec![],
            reset_scroll: false,
            carousel: carousel::State::default(),
            carry: None,
            selection: None,
            fling: 0.,
            swipe: None,
            saved_orders: HashMap::new(),
            view_saver: None,
            accent,
            saved_accent: accent,
            appearance,
            input,
            cursor: Cursor::default(),
            trust_selected: false,
            settings: false,
            scan_notes: false,
            message: None,
            confirm: None,
            trusted: HashSet::new(),
            trusted_args: HashSet::new(),
            launch_editor: None,
            details: None,
            starting: None,
            shortcut: None,
            adding: None,
            add_view: None,
        }
    }

    pub(super) fn layout(&self) -> store::ViewLayout {
        self.lib
            .view_layouts
            .get(&self.filter)
            .copied()
            .unwrap_or_default()
    }

    pub(super) fn set_layout(&mut self, layout: store::ViewLayout) {
        if self.layout() == layout || self.lib.recovery_needed {
            return;
        }
        match layout {
            store::ViewLayout::Grid => {
                self.lib.view_layouts.remove(&self.filter);
            }
            store::ViewLayout::Carousel => {
                self.lib
                    .view_layouts
                    .insert(self.filter.clone(), store::ViewLayout::Carousel);
            }
        }
        self.selection = None;
        self.carousel.snap();
        self.fling = 0.;
        self.swipe = None;
        self.cursor.reveal = true;
        self.save_choice(store::ViewChoice::Layout(layout));
    }

    fn save_choice(&mut self, choice: store::ViewChoice) {
        self.view_saver
            .get_or_insert_with(|| store::ViewSaver::new(self.location.clone()))
            .save(&self.filter, choice);
    }

    /// A console's or store's tab has only its own games.
    pub(super) fn many_sources(&self) -> bool {
        VIEWS.contains(&self.filter.as_str())
            || self.lib.pages.iter().any(|page| page.name == self.filter)
    }

    pub(super) fn sort(&self) -> store::ViewSort {
        let saved = self.lib.view_sorts.get(&self.filter);
        saved.copied().unwrap_or_default()
    }

    pub(super) fn set_sort(&mut self, sort: store::ViewSort) {
        if self.sort() == sort || self.lib.recovery_needed {
            return;
        }
        match sort {
            store::ViewSort::Name => {
                self.lib.view_sorts.remove(&self.filter);
            }
            _ => {
                self.lib.view_sorts.insert(self.filter.clone(), sort);
            }
        }
        self.filter_in_place();
        self.save_choice(store::ViewChoice::Sort(sort));
    }

    pub(super) fn toggle_layout(&mut self) {
        let next = match self.layout() {
            store::ViewLayout::Grid => store::ViewLayout::Carousel,
            store::ViewLayout::Carousel => store::ViewLayout::Grid,
        };
        self.set_layout(next);
    }

    fn run(&mut self, ctx: &Context, change: Change) {
        if self.scan.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let (done, saving) = store::PendingSave::new(&change);
        self.saving = (!matches!(change, Change::Refresh)).then_some(done);
        self.scan = Some(rx);
        self.message = None;
        self.notice = None;
        self.confirm = None;
        let ctx = ctx.clone();
        let location = self.location.clone();
        thread::spawn(move || {
            let result = location.run(change, Some(saving));
            drop(location);
            let _ = tx.send(result.map(|update| (update, None)));
            ctx.request_repaint();
        });
    }

    fn refresh(&mut self, ctx: &Context) {
        if let Some(rx) = &self.scan {
            let result = rx.try_recv();
            // Only the add that set it may use it, even if that add failed.
            let add_view = if matches!(result, Err(TryRecvError::Empty)) {
                None
            } else {
                self.add_view.take()
            };
            match result {
                // Already on screen, and the user may be dragging the next card.
                Ok(Ok((Update::Arranged(view, order), _))) => {
                    self.scan = None;
                    self.order_saved(ctx, view, order);
                }
                Ok(Ok((update, preloaded))) => {
                    self.scan = None;
                    self.confirm = None;
                    let selected = self
                        .visible
                        .get(self.cursor.pos)
                        .map(|&index| self.lib.games[index].saved_as());
                    let previous = self.cursor.pos;
                    let mut edited = matches!(update, Update::Edited(..) | Update::EditedAll(_));
                    match update {
                        Update::Backups(files) => {
                            if self.backups.is_some() {
                                self.backups = Some(files);
                            }
                            return;
                        }
                        Update::Scanned(mut lib) => {
                            self.details = None;
                            self.launch_editor = None;
                            // It goes by place in the library that this replaces.
                            let selecting = self.selection.take().is_some();
                            if let Some(report) = lib.add_report.take() {
                                self.notice = Some(import_notice(&self.lib, &lib, report));
                                self.settings = false;
                                self.query.clear();
                                self.filter = add_view.unwrap_or("All games").into();
                            } else if lib.restored {
                                self.backups = None;
                                self.restore = None;
                                self.trusted.clear();
                                self.trusted_args.clear();
                                self.query.clear();
                                self.filter = "All games".into();
                                self.settings = false;
                                self.notice = Some("Library restored.".into());
                                self.accent = store::saved_accent(&self.location);
                                self.saved_accent = self.accent;
                                self.appearance = store::saved_appearance(&self.location);
                                theme::apply(ctx, self.accent, self.appearance);
                            } else if self.lib.imported != lib.imported
                                && self.lib.database.is_some()
                                && !lib.recovery_needed
                            {
                                self.settings = false;
                                self.notice = Some(if lib.imported {
                                    "Snapshot imported. The previous library is backed up."
                                } else {
                                    "Reading 0.3.0 live again. Your previous snapshot is backed up."
                                }.into());
                            } else {
                                edited = selecting;
                            }
                            self.matching = None;
                            // A scan can read the table before the newest choice is saved, so
                            // this session's choices win unless a backup was just restored.
                            if self.view_saver.is_some() && !lib.restored {
                                lib.view_layouts = std::mem::take(&mut self.lib.view_layouts);
                                lib.view_sorts = std::mem::take(&mut self.lib.view_sorts);
                            }
                            self.lib = lib;
                            self.order = (0..self.lib.games.len()).collect();
                            // Disposable checks use placeholder covers. Detached artwork
                            // workers could keep the temporary SQLite file open on Windows.
                            self.art = matches!(self.location, store::Location::User)
                                .then(|| preloaded.unwrap_or_else(|| Thumbnails::new(&self.lib)));
                        }
                        Update::Launch(index, settings) => {
                            self.lib.games[index].launch = settings;
                            self.notice = Some("Launch settings saved.".into());
                            return;
                        }
                        Update::Cover(index) => {
                            if let Some(art) = &mut self.art {
                                art.invalidate(index);
                            }
                            return;
                        }
                        Update::Shown(off) => self.lib.off = off,
                        Update::Page(change) => self.page_changed(change),
                        Update::Arranged(..) => unreachable!(),
                        Update::EditedAll(edits) => {
                            for (index, _, edits) in edits {
                                self.lib.games[index].apply(edits);
                            }
                            self.selection = None;
                        }
                        Update::Edited(index, edits) => {
                            let game = &mut self.lib.games[index];
                            let renamed = game.edits.title != edits.title;
                            game.apply(edits);
                            if renamed {
                                // An added game's name can decide its cover.
                                if game.program().is_some()
                                    && let Some(art) = &mut self.art
                                {
                                    art.invalidate(index);
                                }
                                self.order.sort_unstable_by(|&a, &b| {
                                    let (a, b) = (&self.lib.games[a], &self.lib.games[b]);
                                    a.search.cmp(&b.search).then_with(|| a.path.cmp(&b.path))
                                });
                            }
                        }
                    }
                    self.counts.clear();
                    self.hidden = 0;
                    self.favorites = 0;
                    self.page_counts = vec![0; self.lib.pages.len()];
                    self.paged_games = 0;
                    for game in &self.lib.games {
                        if !self.lib.shows(game) {
                            continue;
                        }
                        if game.hidden {
                            self.hidden += 1;
                            continue;
                        }
                        self.favorites += usize::from(game.favorite);
                        if let Some(page) = self.lib.page(game) {
                            self.page_counts[page] += 1;
                            self.paged_games += usize::from(game.system != "programs");
                            continue;
                        }
                        *self
                            .counts
                            .entry(catalog::system_name(game.system))
                            .or_default() += 1;
                    }
                    if !VIEWS.contains(&self.filter.as_str())
                        && !self.counts.contains_key(self.filter.as_str())
                        && !self.lib.pages.iter().any(|page| page.name == self.filter)
                    {
                        self.filter = "All games".into();
                    }
                    self.filter_games();
                    if let Some(path) = selected {
                        self.cursor.pos = self
                            .visible
                            .iter()
                            .position(|&i| self.lib.games[i].saved_as() == path)
                            .unwrap_or_else(|| previous.min(self.visible.len().saturating_sub(1)));
                    }
                    if edited {
                        self.reset_scroll = false;
                        self.carousel.snap();
                    }
                }
                Ok(Err(err)) => {
                    self.scan = None;
                    self.message = Some(format!("Library operation failed. {err}"));
                    self.undo_orders();
                }
                Err(TryRecvError::Disconnected) => {
                    self.scan = None;
                    self.message = Some("Scan stopped unexpectedly. Try scanning again.".into());
                    self.undo_orders();
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        if let Some(err) = self.view_saver.as_ref().and_then(|saver| saver.failure()) {
            self.message = Some(format!("Could not save the layout, order or color. {err}"));
        }
        let target = crate::thumbnails::target_size(
            self.layout() == store::ViewLayout::Carousel,
            ctx.pixels_per_point(),
        );
        if let Some(art) = &mut self.art {
            art.set_target(target);
            art.refresh(ctx);
        }
    }

    /// Keeps the same game selected, wherever it moved to.
    fn filter_in_place(&mut self) {
        let selected = self.visible.get(self.cursor.pos).copied();
        self.filter_games();
        let moved = self.visible.iter().position(|&i| Some(i) == selected);
        self.cursor.pos = moved.unwrap_or(0);
    }

    fn filter_games(&mut self) {
        self.carry = None;
        self.fling = 0.;
        self.swipe = None;
        let query = self.query.trim().to_lowercase();
        self.visible.clear();
        for &i in &self.order {
            let game = &self.lib.games[i];
            if game.hidden != (self.filter == "Hidden") || !self.lib.shows(game) {
                continue;
            }
            let matches = match self.filter.as_str() {
                "All games" => game.system != "programs",
                "Hidden" => true,
                "Favorites" => game.favorite,
                tab => match self.lib.page(game) {
                    Some(page) => self.lib.pages[page].name == tab,
                    None => catalog::system_name(game.system) == tab,
                },
            };
            if matches && game.search.contains(&query) {
                self.visible.push(i);
            }
        }
        self.lib.arrange(&self.filter, &mut self.visible);
        self.keep_ticks_in_view();
        self.reset_scroll = true;
        self.cursor.pos = 0;
        self.cursor.reveal = true;
        self.carousel.snap();
    }

    /// Source tabs in sidebar order: consoles, then Windows sources.
    fn sources(&self) -> impl Iterator<Item = (&'static str, usize)> + '_ {
        let tabs = |windows| {
            self.counts
                .iter()
                .filter(move |&(&name, _)| on_windows(name) == windows)
                .map(|(&name, &count)| (name, count))
        };
        tabs(false).chain(tabs(true))
    }

    fn all_games_count(&self) -> usize {
        let programs = self.counts.get("Programs").copied().unwrap_or(0);
        self.counts.values().sum::<usize>() - programs + self.paged_games
    }

    fn sidebar(&mut self, ui: &mut Ui) {
        let c = colors();
        let panel_rect = ui.max_rect().expand(16.);
        theme::paint_vertical_gradient(ui.painter(), panel_rect, c.panel_top, c.panel_bottom);
        // Subtle vertical glass edge separating sidebar from the main library stage.
        ui.painter().vline(
            panel_rect.right() - 0.5,
            panel_rect.y_range(),
            Stroke::new(1_f32, c.glass_edge.gamma_multiply(0.35)),
        );
        // Subtle luminous ambient glow behind the Addedami wordmark.
        theme::paint_radial_glow(
            ui.painter(),
            pos2(panel_rect.center().x, panel_rect.top() + 34.),
            120.,
            56.,
            c.ambient.gamma_multiply(0.24),
        );

        ui.add_space(6.);
        let logo_size = vec2(147., 31.);
        let (logo_rect, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), 34.), Sense::hover());
        let snapped = theme::snap_rect(
            ui.painter(),
            Align2::LEFT_CENTER.anchor_size(logo_rect.left_center() + vec2(4., 0.), logo_size),
        );
        ui.painter().image(
            self.logo.id(),
            snapped,
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            c.text,
        );
        ui.add_space(12.);
        let mut selected = None;
        let sidebar = self.cursor.area == Area::Sidebar;
        let reveal = std::mem::take(&mut self.cursor.reveal_filter);
        for (name, count, icon) in [
            ("All games", self.all_games_count(), "library"),
            ("Favorites", self.favorites, "star"),
            ("Hidden", self.hidden, ""),
        ] {
            if nav(
                ui,
                name,
                self.page_icons.get(icon),
                count,
                self.filter == name,
                sidebar,
                false,
            )
            .clicked()
            {
                selected = Some(name.to_owned());
            }
        }
        ui.add_space(12.);
        self.pages_heading(ui);
        ScrollArea::vertical()
            .max_height(
                (ui.available_height()
                    - if self.lib.issues.is_empty() {
                        124.
                    } else {
                        152.
                    })
                .max(55.),
            )
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_max_width(ui.available_width() - theme::SCROLL_GUTTER);
                selected = self.page_tabs(ui, reveal).or(selected.take());
                if !self.lib.pages.is_empty() {
                    ui.add_space(12.);
                }
                let mut group = None;
                for (name, count) in self.sources() {
                    let heading = if on_windows(name) {
                        "WINDOWS"
                    } else {
                        "CONSOLES"
                    };
                    if group != Some(heading) {
                        if group.is_some() {
                            ui.add_space(12.);
                        }
                        pages::heading(ui, heading);
                        group = Some(heading);
                    }
                    let active = self.filter == name;
                    if nav(ui, name, None, count, active, sidebar, reveal).clicked() {
                        selected = Some(name.to_owned());
                    }
                }
            });
        if let Some(selected) = selected
            && selected != self.filter
        {
            self.cursor.area = Area::Mouse;
            self.filter = selected;
            self.filter_games();
        }
        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            let status = if self.scan.is_some() && self.saved_orders.is_empty() {
                "Scanning folders…".into()
            } else {
                format!(
                    "{} {} found",
                    self.lib.installs.len(),
                    if self.lib.installs.len() == 1 {
                        "emulator"
                    } else {
                        "emulators"
                    },
                )
            };
            ui.horizontal(|ui| {
                ui.add_space(4.);
                ui.label(
                    RichText::new(status)
                        .size(12.)
                        .color(c.muted.gamma_multiply(0.85)),
                )
                .on_hover_text(format!(
                    "Last scan took {} ms",
                    self.lib.elapsed.as_millis()
                ));
            });
            let w = ui.available_width();
            if ui
                .add_enabled_ui(self.scan.is_none(), |ui| {
                    ui.add_sized(
                        [w, 33.],
                        Button::new(RichText::new("Scan again").font(theme::semibold(13.5)))
                            .fill(c.surface_deep)
                            .stroke(Stroke::new(1_f32, c.outline.gamma_multiply(0.85)))
                            .corner_radius(8),
                    )
                })
                .inner
                .clicked()
            {
                self.run(ui.ctx(), Change::Refresh);
            }
            let settings_btn = ui
                .add_sized(
                    [w, 34.],
                    Button::new(RichText::new("Emulators & folders").font(theme::semibold(13.5)))
                        .fill(c.button)
                        .stroke(Stroke::new(1_f32, c.glass_edge.gamma_multiply(0.45)))
                        .corner_radius(8),
                )
                .on_hover_text(
                    "Add games and programs, manage sources, or change the accent color",
                );
            theme::paint_aero_sheen(ui.painter(), settings_btn.rect, 8., 14);
            if settings_btn.clicked() {
                self.scan_notes = false;
                self.settings = true;
            }
            if !self.lib.issues.is_empty()
                && ui
                    .add_sized(
                        [w, 23.],
                        Button::new(
                            RichText::new(format!("Scan notes ({})", self.lib.issues.len()))
                                .font(theme::semibold(12.5))
                                .color(c.glow),
                        )
                        .frame(false),
                    )
                    .clicked()
            {
                self.scan_notes = true;
                self.settings = true;
            }
            // Subtle glass divider above footer actions.
            let (sep, _) = ui.allocate_exact_size(vec2(w, 6.), Sense::hover());
            ui.painter().hline(
                sep.x_range(),
                sep.center().y,
                Stroke::new(1_f32, c.outline.gamma_multiply(0.45)),
            );
        });
    }

    fn library(&mut self, ui: &mut Ui) {
        self.library_header(ui);
        ui.add_space(12.);
        self.library_status(ui);
        if let Some(startup) = &self.starting {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.add(Label::new(format!("Starting {}…", startup.title)).truncate());
            });
        }
        if matches!(self.shortcut, Some(launch::Shortcut::Writing(_))) {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Creating desktop shortcut…");
            });
        }
        if let Some(message) = &self.message
            && theme::notice(ui, message, colors().warning)
        {
            self.message = None;
        }
        if !self.lib.pending.is_empty() && !self.lib.off.contains("emulators") {
            let c = colors();
            Frame::new()
                .fill(c.panel)
                .stroke(Stroke::new(1_f32, c.glow.gamma_multiply(0.4)))
                .corner_radius(10)
                .inner_margin(Margin::symmetric(14, 8))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.set_height(32.);
                        let count = self.lib.pending.len();
                        ui.colored_label(
                            c.glow,
                            RichText::new(if count == 1 {
                                "1 file needs a match".into()
                            } else {
                                format!("{count} files need matches")
                            })
                            .font(theme::semibold(14.)),
                        );
                        if ui
                            .add_enabled(self.scan.is_none(), Button::new("Review matches…"))
                            .clicked()
                        {
                            self.matching = Some(MatchDialog::Pending(0));
                        }
                    });
                });
            ui.add_space(8.);
        }
        if self.visible.is_empty() {
            if let Some(art) = &mut self.art {
                art.set_view(&[]);
            }
            ui.add_space(((ui.available_height() - 190.) * 0.38).max(0.));
            ui.vertical_centered(|ui| {
                let c = colors();
                if self.scan.is_some() && self.saved_orders.is_empty() {
                    ui.spinner();
                    ui.add_space(6.);
                    ui.label(RichText::new("Looking for emulators and games…").font(theme::semibold(15.)));
                } else if !self.query.trim().is_empty() {
                    ui.heading("No matching games");
                    ui.colored_label(
                        c.muted,
                        format!("Try another title in {}.", self.filter),
                    );
                    ui.add_space(6.);
                    if ui.add(theme::primary("Clear search")).clicked() {
                        self.clear_search(ui.ctx());
                    }
                } else if self.lib.games.is_empty() {
                    let (orb, _) = ui.allocate_exact_size(Vec2::splat(78.), Sense::hover());
                    theme::paint_radial_glow(
                        ui.painter(),
                        orb.center(),
                        84.,
                        84.,
                        c.ambient.gamma_multiply(0.32),
                    );
                    ui.painter().circle(
                        orb.center(),
                        36.,
                        c.panel,
                        Stroke::new(1.2_f32, c.glow.gamma_multiply(0.55)),
                    );
                    ui.painter().image(
                        self.page_icons["games"].texture.id(),
                        theme::snap_rect(
                            ui.painter(),
                            Rect::from_center_size(orb.center(), Vec2::splat(36.)),
                        ),
                        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                        c.glow,
                    );
                    ui.add_space(8.);
                    ui.heading("Set up your game library");
                    ui.colored_label(
                        c.muted,
                        "Drop games, folders or shortcuts here, or choose an emulator to get started.",
                    );
                    ui.add_space(6.);
                    if ui.add(theme::primary("Emulators & folders")).clicked() {
                        self.scan_notes = false;
                        self.settings = true;
                    }
                } else {
                    // Hidden would be empty too, so lead to the chips instead.
                    let turned_off =
                        self.filter == "All games" && self.hidden == 0 && !self.lib.off.is_empty();
                    let (title, tip) = match self.filter.as_str() {
                        "Favorites" => (
                            "No favorites yet",
                            "Right-click a game or press F to add it here.",
                        ),
                        "Hidden" => ("No hidden games", "Games you hide will appear here."),
                        page if self.lib.pages.iter().any(|p| p.name == page) => (
                            "Nothing to show on this page",
                            "Right-click a game and choose Move to page.",
                        ),
                        _ if turned_off => (
                            "No visible games",
                            "Enable a source in Emulators & folders.",
                        ),
                        _ if !self.lib.off.is_empty() => (
                            "No visible games",
                            "Check Hidden or enable a source in Emulators & folders.",
                        ),
                        _ => ("No visible games", "Check Hidden or add a games folder."),
                    };
                    ui.heading(title);
                    ui.colored_label(c.muted, tip);
                    ui.add_space(6.);
                    if turned_off {
                        if ui.button("Emulators & folders").clicked() {
                            self.scan_notes = false;
                            self.settings = true;
                        }
                    } else if ui
                        .button(if self.filter == "All games" {
                            "Show hidden games"
                        } else {
                            "Show all games"
                        })
                        .clicked()
                    {
                        self.filter = if self.filter == "All games" {
                            "Hidden"
                        } else {
                            "All games"
                        }
                        .into();
                        self.query.clear();
                        self.filter_games();
                    }
                }
            });
            return;
        }
        if self.layout() == store::ViewLayout::Carousel {
            self.carousel_view(ui);
            return;
        }
        let width = (ui.available_width() - theme::SCROLL_GUTTER).max(1.);
        let gap = 20.;
        // Keep row heights stable while images arrive. A single console can
        // use its usual box shape without disturbing the mixed library grid.
        let (pitch, ratio) = match self.lib.games[self.visible[0]].system {
            system if self.filter != catalog::system_name(system) => (172., 1.33),
            "snes" | "n64" => (265., 0.72),
            "ps1" | "dreamcast" | "nds" | "n3ds" | "gb" | "gbc" | "gba" => (215., 1.0),
            // Steam's and Microsoft's posters are 2:3, GOG Galaxy's 342x482.
            "steam" | "microsoft" => (172., 1.5),
            "gog" => (172., 1.41),
            // Riot's library cards are 3:2, logo included.
            "riot" => (265., 0.67),
            _ => (172., 1.33),
        };
        let columns = ((width + gap) / pitch).floor().max(1.) as usize;
        let w = (width + gap) / columns as f32 - gap;
        let h = (w * ratio).round() + CARD_TEXT;
        // Full width, so the bar sits in the gutter and not on the last column.
        let mut scroll = ScrollArea::vertical()
            .id_salt("games")
            .auto_shrink([false, true]);
        if let Some(offset) = self.cursor.scroll(
            columns,
            h,
            ui.spacing().item_spacing.y,
            ui.available_height(),
            std::mem::take(&mut self.reset_scroll),
        ) {
            scroll = scroll.vertical_scroll_offset(offset);
            self.fling = 0.;
        }
        let pitch = vec2(w + gap, h + ui.spacing().item_spacing.y);
        let moving = self.carry_scroll(ui, columns, pitch.y);
        if let Some(offset) = moving.or_else(|| self.glide(ui, columns, pitch.y)) {
            scroll = scroll.vertical_scroll_offset(offset);
        }
        let can_arrange = self.can_arrange();
        let sense = if can_arrange {
            Sense::click_and_drag()
        } else {
            Sense::click()
        };
        let mut actions = GameActions::default();
        let result = scroll.show_rows(ui, h, self.visible.len().div_ceil(columns), |ui, rows| {
            if let Some(art) = &mut self.art {
                art.set_view(
                    &self.visible
                        [rows.start * columns..(rows.end * columns).min(self.visible.len())],
                );
            }
            for row in rows {
                let (_, rect) = ui.allocate_space(vec2(width, h));
                for col in 0..columns {
                    let Some(&index) = self.visible.get(row * columns + col) else {
                        break;
                    };
                    let card = Rect::from_min_size(
                        rect.min + vec2(col as f32 * (w + gap), 0.),
                        vec2(w, h),
                    );
                    if self.carry.as_ref().is_some_and(|c| c.index == index) {
                        let game = &self.lib.games[index];
                        let art = self.art.as_mut().and_then(|a| a.get(index, game));
                        let poster = card.with_max_y(card.bottom() - CARD_TEXT);
                        let slot_rect =
                            theme::snap_rect(ui.painter(), card_art_rect(poster, game, art));
                        ui.painter().rect_filled(
                            slot_rect,
                            7,
                            colors().surface.gamma_multiply(0.4),
                        );
                        continue;
                    }
                    let (chosen, has_problem, response) = {
                        let game = &self.lib.games[index];
                        let art = self.art.as_mut().and_then(|a| a.get(index, game));
                        let chosen = art.is_some_and(|images| images.chosen);
                        let response = ui
                            .interact(card, ui.id().with(index), sense)
                            .on_hover_cursor(CursorIcon::PointingHand);
                        response.widget_info(|| {
                            WidgetInfo::labeled(WidgetType::Button, true, &game.name)
                        });
                        let mouse = self.cursor.area == Area::Mouse && self.carry.is_none();
                        let ticks = self.selection.as_ref();
                        let selected = self.cursor.area == Area::Grid
                            && row * columns + col == self.cursor.pos;
                        paint_card(
                            ui,
                            card,
                            index,
                            game,
                            art,
                            selected,
                            (mouse && response.hovered()) || response.has_focus(),
                            ticks.map(|s| s.ticked.contains(&index)),
                        );
                        let has_problem = self
                            .art
                            .as_ref()
                            .is_some_and(|art| art.problem(index).is_some());
                        (chosen, has_problem, response)
                    };
                    if can_arrange {
                        self.lift(ui, &response, row * columns + col, index);
                    }
                    if response.clicked() || response.secondary_clicked() {
                        self.cursor.pos = row * columns + col;
                    }
                    if response.clicked() {
                        let keys = ui.input(|i| i.modifiers);
                        // Ctrl and Shift start selecting, as in File Explorer.
                        if self.selection.is_some() || keys.ctrl || keys.shift {
                            self.tick(index, keys.shift);
                        } else {
                            actions.clicked = Some(index);
                        }
                    }
                    if self.selection.is_some() {
                        continue;
                    }
                    if self.scan.is_none() {
                        response.context_menu(|ui| {
                            self.game_context_menu(ui, index, chosen, has_problem, &mut actions);
                        });
                    }
                    if self.cursor.area == Area::Mouse && response.hovered() && self.carry.is_none()
                    {
                        response.on_hover_ui(|ui| self.game_hover_ui(ui, index));
                    }
                }
            }
        });
        self.cursor.scrolled(result.state.offset.y);
        self.carry_card(ui, result.inner_rect, columns, vec2(w, h), pitch);
        self.apply_game_actions(ui.ctx(), actions);
    }

    pub(super) fn game_context_menu(
        &mut self,
        ui: &mut Ui,
        index: usize,
        chosen: bool,
        has_problem: bool,
        actions: &mut GameActions,
    ) {
        theme::menu(ui);
        let game = &self.lib.games[index];
        let install = game.install().map(|install| &self.lib.installs[install]);
        if let Some(install) = install {
            launch::start_menu(ui, game, install, |disc| {
                actions.start_with = Some((index, disc));
            });
        }
        if ui.button("Launch details…").clicked() {
            actions.inspect = Some(index);
            ui.close();
            return;
        }
        let Some(install) = install else {
            if game.program().is_none() {
                return self.cover_and_edit_menu(ui, index, chosen, has_problem, actions);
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
                return;
            }
            return self.cover_and_edit_menu(ui, index, chosen, has_problem, actions);
        };
        if ui
            .add_enabled(!self.lib.recovery_needed, Button::new("Launch settings…"))
            .clicked()
        {
            self.launch_editor = Some((index, game.launch.clone()));
            ui.close();
            return;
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
            return;
        }
        if ui.button("Choose console & emulator…").clicked() {
            self.matching = Some(MatchDialog::Game(index));
            ui.close();
            return;
        }
        self.cover_and_edit_menu(ui, index, chosen, has_problem, actions);
    }

    fn cover_and_edit_menu(
        &mut self,
        ui: &mut Ui,
        index: usize,
        chosen: bool,
        has_problem: bool,
        actions: &mut GameActions,
    ) {
        let game = &self.lib.games[index];
        ui.separator();
        if has_problem && ui.button("Retry cover download").clicked() {
            actions.retry = Some(index);
            ui.close();
            return;
        }
        if ui.button("Choose cover…").clicked() {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("Cover image", &["png", "jpg", "jpeg"])
                .pick_file()
            {
                actions.change = Some(Change::Cover(index, game.saved_as(), Some(path)));
            }
            ui.close();
            return;
        }
        if chosen && ui.button("Reset cover").clicked() {
            actions.change = Some(Change::Cover(index, game.saved_as(), None));
            ui.close();
            return;
        }
        ui.separator();
        if let Some(edits) = self.page_menu(ui, index) {
            let path = self.lib.games[index].saved_as();
            actions.change = Some(Change::Edit(index, path, edits));
            ui.close();
            return;
        }
        let game = &self.lib.games[index];
        let mut edits = game.edits.clone();
        if ui
            .button(if game.favorite {
                "Remove from favorites"
            } else {
                "Add to favorites"
            })
            .clicked()
        {
            edits.favorite = Some(!game.favorite);
        } else if ui.button("Rename…").clicked() {
            self.rename = Some((index, game.name.clone()));
            ui.close();
            return;
        } else if ui
            .button(if game.hidden {
                "Unhide game"
            } else {
                "Hide game"
            })
            .clicked()
        {
            edits.hidden = Some(!game.hidden);
        } else if ui.button("Reset game edits").clicked() {
            edits = Edits::default();
        } else {
            return;
        }
        actions.change = Some(Change::Edit(index, game.saved_as(), edits));
        ui.close();
    }

    pub(super) fn game_hover_ui(&self, ui: &mut Ui, index: usize) {
        let game = &self.lib.games[index];
        let problem = self.art.as_ref().and_then(|art| art.problem(index));
        let c = colors();
        ui.label(
            RichText::new(match game.install() {
                Some(install) => format!(
                    "Play {} with {}",
                    game.name,
                    self.lib.installs[install].label(game.core)
                ),
                None => format!("Play {}", game.name),
            })
            .font(theme::semibold(14.))
            .color(c.text),
        );
        ui.label(
            RichText::new(catalog::system_name(game.system))
                .font(theme::semibold(12.))
                .color(c.glow),
        );
        let path_text = |s: String| RichText::new(s).size(12.).color(c.muted);
        if let Some(member) = &game.archive {
            ui.label(path_text(member.path.display().to_string()));
            ui.label(path_text(member.name.clone()));
        } else if game.discs.is_empty() {
            ui.label(path_text(game.path.display().to_string()));
        } else {
            if let Ok(plan) = self.lib.plan(index) {
                ui.label(path_text(plan.game.display().to_string()));
            }
            ui.label(
                RichText::new("Right-click → Start with to choose a disc")
                    .size(12.)
                    .color(c.muted),
            );
        }
        if let Some(problem) = problem {
            ui.label(RichText::new(problem).size(12.5).color(c.warning));
            ui.label(
                RichText::new("Right-click to retry or choose a cover")
                    .size(12.)
                    .color(c.muted),
            );
        } else {
            ui.label(
                RichText::new("Right-click for options")
                    .size(12.)
                    .color(c.muted.gamma_multiply(0.85)),
            );
        }
    }

    pub(super) fn apply_game_actions(&mut self, ctx: &Context, actions: GameActions) {
        if let Some((index, disc)) = actions.start_with {
            self.lib.games[index].start_disc = disc;
            let target = disc.map_or_else(|| "the playlist".into(), |i| format!("disc {}", i + 1));
            self.notice = Some(format!(
                "{} will start with {target} until the next scan.",
                self.lib.games[index].name
            ));
            Popup::close_all(ctx);
        }
        if let (Some(art), Some(index)) = (&mut self.art, actions.retry) {
            art.retry(index);
            ctx.request_repaint();
        }
        if let Some(change) = actions.change {
            self.run(ctx, change);
        }
        if let Some(index) = actions.inspect {
            self.inspect(ctx, index);
        } else if let Some(index) = actions.clicked {
            self.launch(ctx, index);
        }
    }

    fn setup(&mut self, ctx: &Context) {
        let mut open = self.settings;
        let mut action = None;
        let size = vec2(648., (ctx.content_rect().height() - 110.).clamp(220., 572.));
        let window = Window::new("Emulators & folders")
            .open(&mut open)
            .constrain_to(ctx.content_rect().shrink(12.))
            .min_width(400.)
            .collapsible(false)
            .default_size(size)
            .default_pos(ctx.content_rect().center() - size * 0.5 - vec2(15., 36.));
        window.show(ctx, |ui| {
            ui.spacing_mut().scroll.floating_allocated_width = 14.;
            let notes_label = format!("Scan notes ({})", self.lib.issues.len());
            if let Some(picked) = header::chips(
                ui,
                214.,
                self.scan_notes,
                false,
                &[
                    (false, "setup tab library", "Library", 78., "Library sources and appearance"),
                    (true, "setup tab notes", notes_label.as_str(), 126., "Issues and scan summary"),
                ],
            ) {
                self.scan_notes = picked;
            }
            ui.add_space(4.);
            ScrollArea::vertical()
                .id_salt(("setup", self.scan_notes))
                .max_height((ctx.content_rect().height() - 182.).max(120.))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if self.scan_notes {
                        let lib = &self.lib;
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
                                ui.add(Label::new(issue).wrap().selectable(true));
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
                        return;
                    }
                    action = self.setup_library(ui);
                });
        });
        self.settings = open;
        if let Some(action) = action {
            self.run(ctx, action);
        }
    }

    fn setup_library(&mut self, ui: &mut Ui) -> Option<Change> {
        let lib = &self.lib;
        let mut action = None;
        let mut accent = self.accent;
        let mut appearance = self.appearance;
        if let Some(message) = &self.message {
            ui.colored_label(colors().warning, message);
        }
        ui.add_enabled_ui(self.scan.is_none(), |ui| {
            theme::section_card(ui, |ui| {
                ui.label(
                    RichText::new("ADD TO LIBRARY")
                        .font(theme::semibold(11.))
                        .color(colors().muted.gamma_multiply(0.85))
                        .extra_letter_spacing(1.4),
                );
                ui.horizontal_wrapped(|ui| {
                    if ui.add(theme::primary("Choose emulator…")).clicked()
                        && let Some(path) = rfd::FileDialog::new()
                            .add_filter("Emulator", &["exe"])
                            .pick_file()
                    {
                        if let Some(emu) = catalog::identify(&path) {
                            action = Some(Change::Emulator(emu.id.into(), Some(path)));
                        } else {
                            self.message =
                                Some("Choose an emulator with its original filename.".into());
                        }
                    }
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
            });
            ui.add_space(4.);
            theme::section_card(ui, |ui| {
                if !lib.recovery_needed
                    && let Some(change) = kind_chips(ui, &lib.off)
                {
                    action = Some(change);
                }
                if !lib.recovery_needed {
                    ui.add_space(4.);
                    appearance_chips(ui, &mut appearance);
                    ui.add_space(4.);
                    accent_chips(ui, &mut accent);
                }
                ui.add_space(4.);
                let mut downloads = lib.downloads;
                ui.scope(|ui| {
                    ui.spacing_mut().icon_width = 18.;
                    ui.spacing_mut().icon_spacing = 7.;
                    ui.spacing_mut().interact_size.y = 26.;
                    ui.visuals_mut().widgets.inactive.bg_stroke =
                        Stroke::new(1_f32, colors().muted);
                    if ui
                        .checkbox(&mut downloads, "Download missing covers automatically")
                        .on_hover_text(
                            "Check GameTDB, GitHub, and Epic's, Riot's and Microsoft's store art for games \
                             in view. Cards under PC are searched on Steam by name. Local artwork works \
                             offline.",
                        )
                        .changed()
                    {
                        action = Some(Change::Downloads(downloads));
                    }
                });
                if let Some(art) = &mut self.art {
                    let count = art.missing_in_view().count();
                    if count > 0
                        && ui
                            .button(format!("Retry missing covers in view ({count})"))
                            .clicked()
                    {
                        art.retry_visible();
                        ui.ctx().request_repaint();
                    }
                }
            });
            ui.add_space(4.);
            theme::section_card(ui, |ui| {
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
                    if ui
                        .add_enabled(self.scan.is_none(), Button::new("Backups…"))
                        .clicked()
                    {
                        self.backups = Some(Vec::new());
                        action = Some(Change::Backups);
                    }
                });
            });
            if !lib.sources.folders.is_empty()
                || !lib.sources.executables.is_empty()
                || !lib.sources.files.is_empty()
                || !lib.sources.programs.is_empty()
            {
                ui.add_space(4.);
                theme::section_card(ui, |ui| {
                    ui.label(RichText::new("Saved choices").font(theme::semibold(15.)));
                    ui.colored_label(
                        colors().muted,
                        "Removing a choice leaves all files on disk.",
                    );
                    for (id, path) in &lib.sources.executables {
                        ui.horizontal(|ui| {
                            if ui.button("Use default").clicked() {
                                action = Some(Change::Emulator(id.clone(), None));
                            }
                            ui.add(Label::new(path.display().to_string()).wrap());
                        });
                    }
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
                        ui.collapsing(
                            format!("Individual game files ({})", lib.sources.files.len()),
                            |ui| {
                                for path in &lib.sources.files {
                                    ui.horizontal(|ui| {
                                        if ui.add(theme::destructive("Remove")).clicked() {
                                            action = Some(Change::RemoveFile(path.clone()));
                                        }
                                        ui.add(Label::new(path.display().to_string()).wrap());
                                    });
                                }
                            },
                        );
                    }
                    if !lib.sources.programs.is_empty() {
                        ui.collapsing(format!("Programs ({})", lib.sources.programs.len()), |ui| {
                            for saved in &lib.sources.programs {
                                ui.horizontal(|ui| {
                                    if ui.add(theme::destructive("Remove")).clicked() {
                                        action = Some(Change::RemoveFile(saved.path.clone()));
                                    }
                                    ui.add(Label::new(saved.path.display().to_string()).wrap());
                                });
                            }
                        });
                    }
                });
            }
            if !lib.installs.is_empty() {
                ui.add_space(6.);
                ui.label(
                    RichText::new("DETECTED EMULATORS")
                        .font(theme::semibold(11.))
                        .color(colors().muted.gamma_multiply(0.85))
                        .extra_letter_spacing(1.4),
                );
            }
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
                    ui.label(
                        RichText::new(install.path.display().to_string())
                            .size(12.5)
                            .color(colors().muted),
                    );
                    if let Some(folder) = &install.core_dir {
                        if install.cores.is_empty() {
                            ui.label(NO_CORES);
                            ui.colored_label(colors().muted, folder.display().to_string());
                        } else {
                            ui.collapsing(
                                format!("Compatible cores ({})", install.cores.len()),
                                |ui| {
                                    ui.colored_label(colors().muted, folder.display().to_string());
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
        });
        let appearance_changed = appearance != self.appearance;
        if appearance_changed {
            self.appearance = appearance;
            self.save_choice(store::ViewChoice::Appearance(appearance));
        }
        if appearance_changed || accent != self.accent {
            self.accent = accent;
            theme::apply(ui.ctx(), accent, appearance);
            ui.ctx().request_repaint();
        }
        // A custom color changes all the while it is dragged.
        if self.saved_accent != accent && !ui.input(|i| i.pointer.any_down()) {
            self.saved_accent = accent;
            self.save_choice(store::ViewChoice::Accent(accent));
        }
        action
    }

    fn choose_match(&mut self, ctx: &Context) {
        let Some(dialog) = self.matching else { return };
        let lib = &self.lib;
        let mut action = None;
        let modal = theme::dialog(ctx, "match", |ui| {
            ui.set_width(440.);
            ui.heading("Choose console & emulator");
            let (path, manual, current) = match dialog {
                MatchDialog::Game(i) => {
                    let game = &lib.games[i];
                    (
                        &game.path,
                        game.manual,
                        game.install().map(|i| (i, game.system, game.core)),
                    )
                }
                MatchDialog::Pending(i) => {
                    let item = &lib.pending[i];
                    let count = lib.pending.len();
                    if count > 1 {
                        ui.horizontal(|ui| {
                            ui.label(format!("File {} of {count}", i + 1));
                            if ui.add_enabled(i > 0, Button::new("Previous")).clicked() {
                                self.matching = Some(MatchDialog::Pending(i - 1));
                            }
                            if ui.add_enabled(i + 1 < count, Button::new("Next")).clicked() {
                                self.matching = Some(MatchDialog::Pending(i + 1));
                            }
                        });
                    }
                    ui.colored_label(colors().glow, &item.reason);
                    (&item.path, item.manual, None)
                }
            };
            ui.add_space(6.);
            ScrollArea::vertical()
                .id_salt("match path")
                .max_height(74.)
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(path.file_name().unwrap_or_default().to_string_lossy())
                            .strong(),
                    );
                    if let Some(parent) = path.parent() {
                        ui.colored_label(colors().muted, parent.display().to_string());
                    }
                });
            ui.separator();
            if lib.choices(path).next().is_some() {
                ui.label("Select a match to save it for this file.");
            } else {
                ui.label("Add a compatible emulator in Emulators & folders.");
            }
            ScrollArea::vertical().max_height(190.).show(ui, |ui| {
                for target in lib.choices(path) {
                    let install = &lib.installs[target.install];
                    let system = target.system;
                    let selected = current == Some((target.install, system, target.core));
                    let status = match (selected, manual) {
                        (true, true) => "   •   Saved",
                        (true, false) => "   •   Automatic",
                        _ => "",
                    };
                    let label = format!(
                        "{}    /    {}{status}",
                        catalog::system_name(system),
                        install.label(target.core)
                    );
                    if ui
                        .add_sized(
                            [ui.available_width(), 32.],
                            Button::new(label).selected(selected),
                        )
                        .on_hover_text(
                            install
                                .core(target.core)
                                .map_or(&install.path, |c| &c.path)
                                .display()
                                .to_string(),
                        )
                        .clicked()
                    {
                        action = Some(Change::Match(
                            path.clone(),
                            Some(GameMatch {
                                emulator: install.match_id(target.core).into(),
                                system: system.into(),
                            }),
                        ));
                    }
                }
            });
            ui.separator();
            ui.horizontal(|ui| {
                if manual && ui.button("Use automatic matching").clicked() {
                    action = Some(Change::Match(path.clone(), None));
                }
                if ui.button("Cancel").clicked() {
                    self.matching = None;
                }
            });
        });
        if let Some(action) = action {
            self.matching = None;
            self.run(ctx, action);
        } else if modal.should_close() {
            self.matching = None;
        }
    }

    fn review_import(&mut self, ctx: &Context) {
        let profile = &self.lib.legacy;
        let mut executables: Vec<_> = profile.executables.iter().collect();
        executables.sort_unstable_by_key(|(id, _)| *id);
        let folders_at = executables.len();
        let games_at = folders_at + profile.folders.len();
        let total = games_at + profile.entries.len();
        let imported = self.lib.imported;
        let modal = theme::dialog(ctx, "import", |ui| {
            ui.set_width(510.);
            ui.heading("Addedami 0.3.0 library");
            ui.colored_label(
                colors().glow,
                format!(
                    "{} emulators   /   {} folders   /   {} games",
                    executables.len(),
                    profile.folders.len(),
                    profile.entries.len()
                ),
            );
            if imported {
                ui.label(
                    "Switching back removes the saved copy and reads 0.3.0 live again. \
                    Your native choices and game edits stay in place.",
                );
            } else {
                ui.label(
                    "Save a copy of the listed entries, including titles, icons and favorites. \
                    Future edits in 0.3.0 will stop syncing. Games and covers stay in place.",
                );
            }
            if profile.skipped > 0 {
                ui.colored_label(
                    colors().muted,
                    format!(
                        "Skipped {} unsupported entries or invalid paths.",
                        profile.skipped
                    ),
                );
            }
            ui.label("Addedami will back up the native library before changing it.");
            ui.separator();
            ScrollArea::vertical()
                .max_height((ctx.content_rect().height() - 338.).clamp(64., 216.))
                .show_rows(ui, 19., total, |ui, rows| {
                    for i in rows {
                        let (kind, id, path) = if i < folders_at {
                            ("Emulator", executables[i].0, executables[i].1)
                        } else if i < games_at {
                            let folder = &profile.folders[i - folders_at];
                            ("Folder", &folder.emulator, &folder.path)
                        } else {
                            let game = &profile.entries[i - games_at];
                            ("Game", &game.emulator, &game.target)
                        };
                        ui.horizontal(|ui| {
                            ui.allocate_ui(vec2(70., 19.), |ui| {
                                ui.colored_label(colors().muted, kind);
                            });
                            let label = format!("{}  /  {}", id, path.display());
                            ui.add(Label::new(&label).truncate()).on_hover_text(label);
                        });
                    }
                });
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Close").clicked() {
                    self.review = false;
                }
                let action = if imported {
                    "Switch back to live data"
                } else {
                    "Import snapshot"
                };
                ui.add_enabled(imported || total > 0, theme::primary(action))
                    .clicked()
            })
            .inner
        });
        if modal.inner {
            let change = if imported {
                Change::UseLive
            } else {
                Change::Import(profile.clone())
            };
            self.review = false;
            self.run(ctx, change);
        }
        if modal.should_close() {
            self.review = false;
        }
    }

    fn rename_game(&mut self, ctx: &Context) {
        let Some((index, mut title)) = self.rename.take() else {
            return;
        };
        let modal = theme::dialog(ctx, "rename", |ui| {
            ui.heading("Rename game");
            let input = ui.add(
                TextEdit::singleline(&mut title)
                    .id_salt(("rename", index))
                    .margin(Margin::symmetric(10, 8))
                    .desired_width(340.)
                    .char_limit(200),
            );
            let enter = (input.has_focus() || input.lost_focus())
                && ui.input(|i| i.key_pressed(Key::Enter));
            if ui.memory(|m| m.focused().is_none()) {
                input.request_focus();
            }
            ui.horizontal(|ui| {
                if ui.button("Cancel").clicked() {
                    return Some(false);
                }
                // The Enter that opened the dialog must not save the old title.
                let new = title.trim();
                let game = self.lib.games.get(index);
                let ready = !new.is_empty() && game.is_some_and(|game| game.name != new);
                let save = ui.add_enabled(ready, theme::primary("Save title"));
                if save.clicked() || ready && enter {
                    return Some(true);
                }
                None
            })
            .inner
        });
        if modal.inner == Some(true) {
            let game = &self.lib.games[index];
            let mut edits = game.edits.clone();
            edits.title = Some(title.trim().into());
            self.run(ctx, Change::Edit(index, game.saved_as(), edits));
        } else if modal.inner.is_none() && !modal.should_close() {
            self.rename = Some((index, title));
        }
    }
}

/// One chip per kind of card, any mix. Returns the change a click asks for.
fn kind_chips(ui: &mut Ui, off: &HashSet<&'static str>) -> Option<Change> {
    let mut change = None;
    ui.label(
        RichText::new("SHOW IN LIBRARY")
            .font(theme::semibold(11.))
            .color(colors().muted.gamma_multiply(0.85))
            .extra_letter_spacing(1.4),
    );
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().button_padding = vec2(10., 6.);
        ui.spacing_mut().item_spacing = vec2(6., 6.);
        for (id, label) in library::KINDS {
            let shown = !off.contains(id);
            let text = RichText::new(label)
                .font(theme::semibold(13.))
                .color(if shown { colors().text } else { colors().muted });
            let btn = ui.add(Button::new(text).selected(shown).corner_radius(8));
            if shown {
                theme::paint_aero_sheen(ui.painter(), btn.rect, 8., 18);
            }
            if btn.clicked() {
                let mut off = off.clone();
                if shown {
                    off.insert(id);
                } else {
                    off.remove(id);
                }
                change = Some(Change::Show(off));
            }
        }
    });
    change
}

fn appearance_chips(ui: &mut Ui, appearance: &mut store::Appearance) {
    ui.label(
        RichText::new("THEME")
            .font(theme::semibold(11.))
            .color(colors().muted.gamma_multiply(0.85))
            .extra_letter_spacing(1.4),
    );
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

/// The accent presets with glossy Aero swatch orbs, plus a custom color picker.
fn accent_chips(ui: &mut Ui, accent: &mut [u8; 3]) {
    ui.label(
        RichText::new("ACCENT COLOR")
            .font(theme::semibold(11.))
            .color(colors().muted.gamma_multiply(0.85))
            .extra_letter_spacing(1.4),
    );
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().button_padding = vec2(10., 6.);
        ui.spacing_mut().item_spacing = vec2(6., 6.);
        ui.set_row_height(31.);
        for (name, color) in theme::PRESETS {
            let dot = Id::new("accent dot");
            let active = *accent == color;
            let chip = Button::new((
                Atom::custom(dot, Vec2::splat(16.)),
                RichText::new(name).font(theme::semibold(13.)),
            ))
            .selected(active)
            .corner_radius(15)
            .atom_ui(ui);
            if active {
                theme::paint_aero_sheen(ui.painter(), chip.response.rect, 15., 18);
            }
            if let Some(rect) = chip.rect(dot) {
                let [r, g, b] = color;
                let center = theme::snap_pos(ui.painter(), rect.center());
                ui.painter().circle(
                    center,
                    7.5,
                    Color32::from_rgb(r, g, b),
                    Stroke::new(
                        1.2_f32,
                        if active {
                            colors().text
                        } else {
                            colors().text.gamma_multiply(0.47)
                        },
                    ),
                );
                // Glossy Aero orb highlight.
                ui.painter().circle_filled(
                    center - vec2(1.5, 2.2),
                    2.6,
                    Color32::from_white_alpha(95),
                );
            }
            if chip.response.clicked() {
                *accent = color;
            }
        }
        ui.label(RichText::new("Custom").size(13.).color(colors().muted));
        ui.visuals_mut().widgets.inactive.bg_fill = colors().muted;
        ui.color_edit_button_srgb(accent)
            .on_hover_text("Choose a custom accent color");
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

impl eframe::App for App {
    fn raw_input_hook(&mut self, ctx: &Context, raw: &mut RawInput) {
        self.read_controls(ctx, raw);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if let Some(done) = self.saving.take() {
            done.finish();
        }
        self.finish_orders();
    }

    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.pacer.wait();
        self.draw(ctx);
    }
}

impl App {
    fn handle_drop(&mut self, ctx: &Context) {
        let (hover, files) = ctx.input_mut(|input| {
            (
                !input.raw.hovered_files.is_empty(),
                std::mem::take(&mut input.raw.dropped_files),
            )
        });
        if !hover && files.is_empty() {
            return;
        }
        let blocked = self.scan.is_some()
            || self.confirm.is_some()
            || self.dialog_open(ctx)
            || self.lib.recovery_needed;
        if hover {
            let c = colors();
            let painter = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::new("drop games")));
            let full = ctx.content_rect();
            painter.rect_filled(full, 0., Color32::from_black_alpha(150));
            let rect = full.shrink(18.);
            theme::paint_radial_glow(
                &painter,
                rect.center(),
                rect.width() * 0.42,
                rect.height() * 0.4,
                c.ambient.gamma_multiply(0.32),
            );
            painter.rect(
                rect,
                14.,
                c.panel.gamma_multiply(0.86),
                Stroke::new(2_f32, c.glow),
                StrokeKind::Inside,
            );
            painter.hline(
                (rect.left() + 18.)..=(rect.right() - 18.),
                rect.top() + 1.,
                Stroke::new(1_f32, Color32::from_white_alpha(64)),
            );
            let card = Rect::from_center_size(rect.center(), vec2(440., 112.));
            painter.rect(
                card,
                12.,
                c.surface_deep.gamma_multiply(0.92),
                Stroke::new(1_f32, c.glass_edge.gamma_multiply(0.55)),
                StrokeKind::Inside,
            );
            painter.text(
                card.center() - vec2(0., 12.),
                Align2::CENTER_CENTER,
                if blocked {
                    "Return to the library when it’s ready"
                } else {
                    "Drop games, folders or programs to add them"
                },
                theme::semibold(19.),
                c.text,
            );
            painter.text(
                card.center() + vec2(0., 16.),
                Align2::CENTER_CENTER,
                if blocked {
                    "Close open dialogs first"
                } else {
                    "ROMs, disc images, archives, folders, and Windows shortcuts"
                },
                FontId::proportional(13.),
                c.muted,
            );
        }
        if files.is_empty() {
            return;
        }
        if blocked {
            self.message = Some(
                "Drop skipped. Close dialogs and wait for the library to finish loading.".into(),
            );
            return;
        }
        let (programs, paths): (Vec<_>, Vec<_>) = files
            .into_iter()
            .filter_map(|file| file.path)
            .partition(|path| library::program_file(path));
        if !programs.is_empty() {
            self.adding = Some((programs, None));
        }
        if !paths.is_empty() {
            self.run(ctx, Change::AddPaths(paths));
        }
    }

    fn add_programs(&mut self, ctx: &Context) {
        let ready = self.scan.is_none();
        let Some((paths, kind)) = &mut self.adding else {
            return;
        };
        let mut cancel = false;
        let mut add = None;
        let modal = theme::dialog(ctx, "add programs", |ui| {
            ui.set_width(440.);
            ui.heading(match paths.as_slice() {
                [one] => format!("Add {}", catalog::title(one, "")),
                many => format!("Add {} programs", many.len()),
            });
            ui.horizontal(|ui| {
                ui.set_height(33.);
                ui.label("Show as");
                if ui
                    .add(Button::new("Game").selected(*kind == Some(true)))
                    .clicked()
                {
                    *kind = Some(true);
                }
                if ui
                    .add(Button::new("Program").selected(*kind == Some(false)))
                    .clicked()
                {
                    *kind = Some(false);
                }
            });
            ui.colored_label(
                colors().muted,
                "Games show under PC and All games. Programs show only under Programs.",
            );
            ui.separator();
            ui.horizontal(|ui| {
                cancel = ui.button("Cancel").clicked();
                if ui
                    .add_enabled(ready && kind.is_some(), theme::primary("Add"))
                    .clicked()
                {
                    add = *kind;
                }
            });
        });
        if let Some(game) = add
            && let Some((paths, _)) = self.adding.take()
        {
            self.add_view = Some(if game { "PC" } else { "Programs" });
            self.run(ctx, Change::AddPrograms(paths, game));
        } else if cancel || modal.should_close() {
            self.adding = None;
        }
    }

    fn draw(&mut self, ctx: &Context) {
        theme::sync(ctx);
        // Windows can turn animations on or off while the app is open.
        let animation_time = if carousel::animations_enabled() {
            0.11
        } else {
            0.
        };
        if ctx.style().animation_time != animation_time {
            ctx.all_styles_mut(|style| style.animation_time = animation_time);
        }
        self.check_startup();
        self.navigate(ctx);
        self.refresh(ctx);
        self.handle_drop(ctx);
        SidePanel::left("navigation")
            .exact_width(226.)
            .resizable(false)
            .frame(Frame::new().fill(colors().panel).inner_margin(16))
            .show(ctx, |ui| self.sidebar(ui));
        if self.cursor.area != Area::Mouse {
            TopBottomPanel::bottom("controls")
                .frame(
                    Frame::new()
                        .fill(colors().panel_bottom)
                        .stroke(Stroke::new(1_f32, colors().outline.gamma_multiply(0.45)))
                        .inner_margin(Margin::symmetric(24, 9)),
                )
                .show(ctx, |ui| self.hints(ui));
        }
        self.selection_bar(ctx);
        CentralPanel::default()
            .frame(Frame::new().fill(colors().canvas).inner_margin(24))
            .show(ctx, |ui| {
                let c = colors();
                let bg = ui.max_rect().expand(24.);
                theme::paint_vertical_gradient(ui.painter(), bg, c.canvas_top, c.canvas_bottom);
                // Restrained XMB / Aero twilight ambient glow behind the upper gallery.
                theme::paint_radial_glow(
                    ui.painter(),
                    pos2(bg.left() + bg.width() * 0.42, bg.top() + 80.),
                    bg.width() * 0.58,
                    bg.height() * 0.48,
                    c.ambient.gamma_multiply(0.18),
                );
                self.library(ui);
            });
        if self.settings {
            self.setup(ctx);
        }
        if self.review {
            self.review_import(ctx);
        }
        self.backup_dialog(ctx);
        self.rename_game(ctx);
        self.edit_page(ctx);
        self.choose_match(ctx);
        self.edit_launch(ctx);
        self.launch_details(ctx);
        self.desktop_shortcut(ctx);
        self.add_programs(ctx);
        self.confirm_remove(ctx);
        if let Some(index) = self.confirm {
            let game = &self.lib.games[index];
            let modal = theme::dialog(ctx, "trust", |ui| {
                ui.set_width(460.);
                match &game.runner {
                    library::Runner::Store { client, .. } if game.system == "gog" => {
                        ui.heading("Use this GOG game?");
                        ui.label(
                            "Addedami found this game in GOG's list of installs. \
                            Only play if you recognize the file and its arguments.",
                        );
                        theme::inset_box(ui, |ui| {
                            ScrollArea::vertical().max_height(240.).show(ui, |ui| {
                                ui.colored_label(
                                    colors().glow,
                                    client.target.display().to_string(),
                                );
                                if !client.arguments.is_empty() {
                                    ui.colored_label(colors().glow, &client.arguments);
                                }
                            });
                        });
                    }
                    library::Runner::Store { client, .. } => {
                        let store = store_name(game.system);
                        ui.heading(format!("Use this copy of {store}?"));
                        ui.label(format!(
                            "Addedami found {store} in this folder. \
                            Only play if you recognize the file."
                        ));
                        theme::inset_box(ui, |ui| {
                            ScrollArea::vertical().max_height(240.).show(ui, |ui| {
                                ui.colored_label(
                                    colors().glow,
                                    client.target.display().to_string(),
                                );
                            });
                        });
                    }
                    library::Runner::Program(program) => {
                        ui.heading("Use this shortcut?");
                        ui.label("Only play if you trust these shortcut arguments.");
                        theme::inset_box(ui, |ui| {
                            ScrollArea::vertical().max_height(240.).show(ui, |ui| {
                                ui.colored_label(
                                    colors().glow,
                                    program.target.display().to_string(),
                                );
                                ui.monospace(&program.arguments);
                            });
                        });
                    }
                    library::Runner::Emulator(install) => {
                        let install = &self.lib.installs[*install];
                        let core = install.core(game.core);
                        ui.heading("Use this emulator?");
                        if core.is_some() {
                            ui.label(TRUST_CORE);
                        } else if install.automatic {
                            ui.label(TRUST_EMULATOR);
                        }
                        theme::inset_box(ui, |ui| {
                            ScrollArea::vertical().max_height(240.).show(ui, |ui| {
                                ui.colored_label(
                                    colors().glow,
                                    install.path.display().to_string(),
                                );
                                if let Some(core) = core {
                                    ui.colored_label(
                                        colors().glow,
                                        core.path.display().to_string(),
                                    );
                                }
                                if game.launch.extra().next().is_some() {
                                    ui.add_space(4.);
                                    ui.label(
                                        "Only play if you trust these custom arguments for this game.",
                                    );
                                    ui.monospace(
                                        game.launch.extra().collect::<Vec<_>>().join("\n"),
                                    );
                                }
                            });
                        });
                    }
                }
                ui.horizontal(|ui| {
                    if ui
                        .add(Button::new("Cancel").selected(!self.trust_selected))
                        .clicked()
                    {
                        self.confirm = None;
                    }
                    if ui
                        .add(
                            Button::new("Trust for this session and play")
                                .selected(self.trust_selected),
                        )
                        .clicked()
                    {
                        self.confirm = None;
                        return true;
                    }
                    false
                })
                .inner
            });
            if modal.inner {
                self.trust_launch(index);
                self.launch(ctx, index);
            }
            if modal.should_close() {
                self.confirm = None;
            }
        }
    }
}

/// Whether a source tab holds Windows programs or store games, not emulated ones.
fn on_windows(name: &str) -> bool {
    catalog::WINDOWS
        .systems
        .iter()
        .any(|&id| catalog::system_name(id) == name)
}

fn nav(
    ui: &mut Ui,
    name: &str,
    icon: Option<&logos::Icon>,
    count: usize,
    active: bool,
    sidebar: bool,
    reveal: bool,
) -> Response {
    let (r, res) = ui.allocate_exact_size(vec2(ui.available_width(), 34.), Sense::click());
    res.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, true, active, name));
    let p = ui.painter();
    let c = colors();
    let hovered = res.hovered() || res.has_focus();
    let color = if active || hovered {
        c.text
    } else {
        c.text.gamma_multiply(0.92)
    };

    if active {
        p.rect(
            r,
            9,
            c.selected,
            Stroke::new(1_f32, c.glow.gamma_multiply(0.65)),
            StrokeKind::Inside,
        );
        theme::paint_aero_sheen(p, r, 9., 22);
        // Crisp GameCube / PS3 XMB-inspired luminous left accent bar.
        let bar = Rect::from_min_size(
            pos2(r.left() + 3., r.top() + 7.),
            vec2(3., r.height() - 14.),
        );
        p.rect_filled(bar, 1.5, c.glow);
    } else if hovered {
        p.rect(
            r,
            9,
            c.surface.gamma_multiply(0.85),
            Stroke::new(1_f32, c.outline.gamma_multiply(0.75)),
            StrokeKind::Inside,
        );
    }
    if active && reveal {
        res.scroll_to_me(None);
    }
    if (active && sidebar) || res.has_focus() {
        p.rect_stroke(
            r.expand(2.),
            10,
            Stroke::new(1.5_f32, c.glow),
            StrokeKind::Inside,
        );
    }
    let badge = p.text(
        r.right_center() - vec2(10., 0.),
        Align2::RIGHT_CENTER,
        count,
        if active {
            theme::semibold(12.5)
        } else {
            FontId::proportional(12.5)
        },
        if active {
            c.glow
        } else {
            c.muted.gamma_multiply(0.85)
        },
    );
    let mut bounds = Rect::from_min_max(
        pos2(r.left() + 13., r.top()),
        pos2(badge.left() - 8., r.bottom()),
    );
    let res = res.on_hover_cursor(CursorIcon::PointingHand);
    if name == "Hidden" {
        let center = pos2(bounds.left() + logos::ICON_SLOT * 0.5, bounds.center().y);
        let stroke = Stroke::new(1.5_f32, if active { c.glow } else { color });
        p.add(Shape::ellipse_stroke(center, vec2(7.2, 4.8), stroke));
        p.circle_filled(center, 1.8, if active { c.glow } else { color });
        p.line_segment([center - vec2(6.5, 6.8), center + vec2(6.5, 6.8)], stroke);
    }
    if let Some(icon) = icon {
        icon.paint(p, bounds, if active { c.glow } else { color });
    }
    // Sources have no icon, so their names line up with their group's heading.
    if icon.is_some() || name == "Hidden" {
        bounds.min.x += logos::ICON_SLOT + 8.;
    }
    let (_, cut) = if active {
        header::title_semibold(p, bounds, name, c.text, 14.5)
    } else {
        header::title(p, bounds, name, color, 14.5)
    };
    if cut { res.on_hover_text(name) } else { res }
}

#[derive(Default)]
pub(super) struct GameActions {
    pub clicked: Option<usize>,
    pub start_with: Option<(usize, Option<usize>)>,
    pub inspect: Option<usize>,
    pub retry: Option<usize>,
    pub change: Option<Change>,
}

/// Natural cover aspect ratio (width / height) for placeholder sleeves.
fn system_aspect(system: &str) -> f32 {
    match system {
        "snes" | "n64" => 1.40,
        "riot" => 1.50,
        "ps1" | "dreamcast" | "gb" | "gbc" | "gba" => 1.0,
        "nds" | "n3ds" => 1.12,
        "steam" | "microsoft" => 0.67,
        _ => 0.71,
    }
}

pub(super) fn paint_placeholder(
    ui: &Ui,
    poster: Rect,
    game: &library::Game,
    icon: Option<&TextureHandle>,
) {
    let p = ui.painter();
    let c = colors();
    let center = poster.center();
    let scale = (poster.width() / 136.).min(poster.height() / 150.).min(1.);
    // Sleek collector-case sleeve with glass top sheen and subtle system label.
    p.rect(
        poster,
        8,
        c.surface_deep,
        Stroke::new(1_f32, c.glass_edge.gamma_multiply(0.32)),
        StrokeKind::Inside,
    );
    theme::paint_aero_sheen(p, poster, 8., 12);

    if let Some(tex) = icon {
        let orb_center = center - vec2(0., 12. * scale);
        p.circle(
            orb_center,
            34. * scale,
            c.surface,
            Stroke::new(1_f32, c.glass_edge.gamma_multiply(0.4)),
        );
        paint_icon(
            ui,
            tex,
            Rect::from_center_size(orb_center, vec2(44., 44.) * scale),
        );
        p.text(
            center + vec2(0., 34. * scale),
            Align2::CENTER_CENTER,
            catalog::system_name(game.system),
            theme::semibold((12.5 * scale).max(9.)),
            c.muted,
        );
    } else {
        let tints = [
            c.glow,
            Color32::from_rgb(138, 196, 255),
            Color32::from_rgb(246, 192, 114),
            Color32::from_rgb(188, 168, 255),
        ];
        let tint = tints[crc32fast::hash(game.name.as_bytes()) as usize % tints.len()];
        theme::paint_radial_glow(
            p,
            center - vec2(0., 8. * scale),
            poster.width() * 0.48,
            poster.height() * 0.42,
            tint.gamma_multiply(0.14),
        );
        let badge = Rect::from_center_size(center - vec2(0., 10. * scale), vec2(66., 66.) * scale);
        p.rect(
            badge,
            14. * scale,
            c.panel,
            Stroke::new(1.2_f32, tint.gamma_multiply(0.65)),
            StrokeKind::Inside,
        );
        theme::paint_aero_sheen(p, badge, 14. * scale, 18);
        p.text(
            badge.center(),
            Align2::CENTER_CENTER,
            game.name.chars().next().unwrap_or('?').to_ascii_uppercase(),
            theme::bold((30. * scale).max(12.)),
            tint,
        );
        for (i, half_w) in [24., 18., 12.].into_iter().enumerate() {
            let y = center.y + (34. + i as f32 * 5.5) * scale;
            p.hline(
                (center.x - half_w * scale)..=(center.x + half_w * scale),
                y,
                Stroke::new((1.6_f32 * scale).max(1.), tint.gamma_multiply(0.38)),
            );
        }
    }
}

pub(super) fn paint_badges(p: &Painter, art_rect: Rect, game: &library::Game) {
    if game.archive.is_some() || !game.discs.is_empty() {
        let text = if let Some(member) = &game.archive {
            catalog::format(&member.path)
                .unwrap_or_default()
                .to_ascii_uppercase()
        } else if game.discs.len() == 1 {
            "M3U".into()
        } else {
            format!("{} discs", game.discs.len())
        };
        let galley = p.layout_no_wrap(text, theme::semibold(11.5), PEARL);
        let w = (galley.size().x + 14.).max(40.);
        let badge = theme::snap_rect(
            p,
            Rect::from_min_size(art_rect.right_top() + vec2(-w - 7., 7.), vec2(w, 22.)),
        );
        p.rect(
            badge,
            6,
            Color32::from_rgba_unmultiplied(10, 18, 32, 222),
            Stroke::new(1_f32, Color32::from_white_alpha(52)),
            StrokeKind::Inside,
        );
        p.galley(
            theme::snap_pos(p, badge.center() - galley.size() * 0.5),
            galley,
            PEARL,
        );
    }
    if game.favorite {
        let center = theme::snap_pos(p, art_rect.left_top() + vec2(17., 17.));
        p.circle(
            center,
            11.,
            Color32::from_rgba_unmultiplied(10, 18, 32, 222),
            Stroke::new(1_f32, theme::FAVORITE_GOLD.gamma_multiply(0.8)),
        );
        p.text(
            center + vec2(0., -0.5),
            Align2::CENTER_CENTER,
            "★",
            FontId::proportional(13.5),
            theme::FAVORITE_GOLD,
        );
    }
}

/// Fits an icon inside its slot; PS3 and PSP icons are about 1.8:1.
pub(super) fn paint_icon(ui: &Ui, texture: &TextureHandle, slot: Rect) {
    let size = texture.size_vec2();
    let fit = (slot.size() / size).min_elem();
    let rect = theme::snap_rect(
        ui.painter(),
        Rect::from_center_size(slot.center(), size * fit),
    );
    Image::new(texture).paint_at(ui, rect);
}

/// Bottom-aligned cover rectangle inside a grid card's poster area, shared by
/// card painting, drag outlines, and drop-slot placeholders.
pub(super) fn card_art_rect(
    poster: Rect,
    game: &library::Game,
    images: Option<&Images<TextureHandle>>,
) -> Rect {
    let natural = if let Some(texture) = images.and_then(|a| a.cover.as_ref()) {
        texture.size_vec2()
    } else {
        vec2(system_aspect(game.system), 1.)
    };
    let fit = (poster.size() / natural).min_elem();
    let drawn = natural * fit;
    Rect::from_min_size(
        pos2(poster.center().x - drawn.x * 0.5, poster.bottom() - drawn.y),
        drawn,
    )
}

/// "Midnight Aero Shelf" card: bottom-aligned physical cover resting on a
/// shared shelf baseline with authentic aspect ratio, grounded contact shadow,
/// translucent glass rim, cover-anchored badges, and smooth hover lift.
#[allow(clippy::too_many_arguments)]
fn paint_card(
    ui: &Ui,
    rect: Rect,
    index: usize,
    game: &library::Game,
    images: Option<&Images<TextureHandle>>,
    selected: bool,
    pointed: bool,
    ticked: Option<bool>,
) {
    let p = ui.painter();
    let c = colors();
    let poster = Rect::from_min_size(rect.min, rect.size() - vec2(0., CARD_TEXT));
    let hover = selected || pointed;
    let lift_t = ui
        .ctx()
        .animate_bool(ui.id().with(("card_lift", index)), hover);
    let icon = images.and_then(|a| a.icon.as_ref());

    // Compute the physical cover rect resting cleanly on `poster.bottom()`.
    // Snap size once and position per-frame so hover lift never jitters by 1 physical px.
    let base_art_rect = card_art_rect(poster, game, images);
    let snapped_size = theme::snap_size(p, base_art_rect.size());
    let snapped_min = theme::snap_pos(p, base_art_rect.min + vec2(0., -4. * lift_t));
    let art_rect = Rect::from_min_size(snapped_min, snapped_size);

    // Grounded shelf contact shadow + delicate luminous glass shelf reflection lip.
    theme::paint_soft_shadow(p, art_rect, 8., lift_t);
    let shelf_y = poster.bottom() + 2.;
    p.hline(
        (art_rect.left() + 4.)..=(art_rect.right() - 4.),
        shelf_y + 1.,
        Stroke::new(2_f32, Color32::from_black_alpha(72)),
    );
    p.hline(
        (art_rect.left() + 6.)..=(art_rect.right() - 6.),
        shelf_y,
        Stroke::new(
            1_f32,
            if lift_t > 0.01 {
                c.glow.gamma_multiply(0.28 + 0.48 * lift_t)
            } else {
                c.glass_edge.gamma_multiply(0.28)
            },
        ),
    );

    if let Some(texture) = images.and_then(|a| a.cover.as_ref()) {
        Image::new(texture).corner_radius(7).paint_at(ui, art_rect);
        // Subtle translucent case rim & top specular glass edge.
        p.rect_stroke(
            art_rect,
            7,
            Stroke::new(1_f32, Color32::from_white_alpha(38)),
            StrokeKind::Inside,
        );
        p.hline(
            (art_rect.left() + 8.)..=(art_rect.right() - 8.),
            art_rect.top() + 1.,
            Stroke::new(1_f32, Color32::from_white_alpha(68)),
        );
    } else {
        paint_placeholder(ui, art_rect, game, icon);
    }

    paint_badges(p, art_rect, game);

    if lift_t > 0.01 || ticked == Some(true) {
        let strength = if ticked == Some(true) { 1.0 } else { lift_t };
        p.rect_stroke(
            art_rect.expand(2.5),
            9.5,
            Stroke::new(4_f32, c.glow.gamma_multiply(0.22 * strength)),
            StrokeKind::Outside,
        );
        p.rect_stroke(
            art_rect,
            7.5,
            Stroke::new(
                if selected { 2.5_f32 } else { 2.0_f32 },
                c.glow.gamma_multiply(0.45 + 0.55 * strength),
            ),
            StrokeKind::Inside,
        );
    }

    let action_center = theme::snap_pos(
        p,
        pos2(
            (art_rect.right() - 24.).max(art_rect.center().x),
            (art_rect.bottom() - 24.).max(art_rect.center().y),
        ),
    );
    if let Some(ticked) = ticked {
        select::paint_tick(p, action_center, ticked);
    } else if lift_t > 0.02 {
        let r = 15.5 + 1.5 * lift_t;
        p.circle_filled(
            action_center + vec2(0., 2.),
            r + 1.5,
            Color32::from_black_alpha((115. * lift_t) as u8),
        );
        p.circle(
            action_center,
            r,
            c.glow.gamma_multiply(lift_t),
            Stroke::new(1_f32, Color32::from_white_alpha((150. * lift_t) as u8)),
        );
        // Glossy Aero upper highlight arc on the Play orb.
        p.circle_filled(
            action_center - vec2(0., r * 0.38),
            r * 0.45,
            Color32::from_white_alpha((64. * lift_t) as u8),
        );
        p.add(Shape::convex_polygon(
            vec![
                action_center + vec2(-3.5, -6.5),
                action_center + vec2(7.5, 0.),
                action_center + vec2(-3.5, 6.5),
            ],
            c.canvas.gamma_multiply(lift_t),
            Stroke::NONE,
        ));
    }

    // Crisp aligned caption right below the shared shelf baseline.
    let text = theme::snap_pos(p, poster.left_bottom() + vec2(2., 10.));
    // The icon's slot is kept while it loads so names never wrap anew.
    let width = rect.width() - 28.;
    if let Some(texture) = icon {
        let center = poster.right_bottom() + vec2(-10., 19.);
        paint_icon(
            ui,
            texture,
            Rect::from_center_size(center, Vec2::splat(18.)),
        );
    }
    let mut job = egui::text::LayoutJob::simple_singleline(
        game.name.clone(),
        theme::semibold(14.),
        if hover { c.glow } else { c.text },
    );
    job.wrap.max_width = width.max(0.);
    job.wrap.max_rows = 2;
    job.break_on_newline = true;
    p.galley(text, p.layout_job(job), c.text);
}
