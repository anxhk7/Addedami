use crate::{
    catalog,
    library::{self, Folder, Library, Sources},
    thumbnails::{Images, Thumbnails},
};
use eframe::egui::{self, *};
use std::{
    collections::{BTreeMap, HashSet},
    path::PathBuf,
    sync::{
        Arc,
        mpsc::{self, Receiver, TryRecvError},
    },
    thread,
};

const NAVY: Color32 = Color32::from_rgb(16, 36, 64);
const PEARL: Color32 = Color32::from_rgb(246, 245, 240);
const MUTED: Color32 = Color32::from_rgb(154, 178, 205);
const MINT: Color32 = Color32::from_rgb(125, 231, 206);
const SURFACE: Color32 = Color32::from_rgb(26, 48, 76);
const CANVAS: Color32 = Color32::from_rgb(10, 23, 42);

pub struct App {
    logo: TextureHandle,
    sources: Sources,
    lib: Arc<Library>,
    scan: Option<Receiver<Library>>,
    art: Option<Thumbnails>,
    query: String,
    filter: &'static str,
    counts: BTreeMap<&'static str, usize>,
    favorites: usize,
    visible: Vec<usize>,
    reset_scroll: bool,
    settings: bool,
    message: Option<String>,
    confirm: Option<usize>,
    trusted: HashSet<PathBuf>,
}

impl App {
    pub fn new(ctx: &Context) -> Self {
        let logo = image::load_from_memory(include_bytes!(
            "../../src/assets/branding/Addedami-Pearl.png"
        ))
        .expect("bundled wordmark")
        .to_rgba8();
        let image = ColorImage::from_rgba_unmultiplied(
            [logo.width() as usize, logo.height() as usize],
            &logo,
        );
        let mut style = (*ctx.style()).clone();
        style.visuals = Visuals::dark();
        style.visuals.override_text_color = Some(PEARL);
        style.visuals.widgets.inactive.bg_fill = SURFACE;
        style.visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(34, 58, 89);
        style.visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(45, 80, 111);
        style.visuals.widgets.hovered.bg_fill = Color32::from_rgb(43, 75, 105);
        style.visuals.extreme_bg_color = SURFACE;
        style.visuals.selection.bg_fill = Color32::from_rgb(31, 104, 120);
        style.visuals.window_fill = NAVY;
        style.spacing.button_padding = vec2(12., 8.);
        style.spacing.item_spacing = vec2(10., 8.);
        style
            .text_styles
            .insert(TextStyle::Body, FontId::proportional(15.));
        style
            .text_styles
            .insert(TextStyle::Button, FontId::proportional(15.));
        ctx.set_style(style);
        let mut app = Self {
            logo: ctx.load_texture("Addedami", image, TextureOptions::LINEAR),
            sources: Sources::default(),
            lib: Arc::default(),
            scan: None,
            art: None,
            query: String::new(),
            filter: "All games",
            counts: BTreeMap::new(),
            favorites: 0,
            visible: vec![],
            reset_scroll: false,
            settings: false,
            message: None,
            confirm: None,
            trusted: HashSet::new(),
        };
        app.rescan(ctx);
        app
    }

    fn rescan(&mut self, ctx: &Context) {
        let (tx, rx) = mpsc::channel();
        self.scan = Some(rx);
        self.message = None;
        self.confirm = None;
        let sources = self.sources.clone();
        let ctx = ctx.clone();
        thread::spawn(move || {
            let _ = tx.send(library::scan(sources));
            ctx.request_repaint();
        });
    }

    fn refresh(&mut self, ctx: &Context) {
        if let Some(rx) = &self.scan {
            match rx.try_recv() {
                Ok(lib) => {
                    self.scan = None;
                    self.confirm = None;
                    self.counts.clear();
                    self.favorites = lib.games.iter().filter(|g| g.favorite).count();
                    for game in &lib.games {
                        *self
                            .counts
                            .entry(catalog::system_name(game.system))
                            .or_default() += 1;
                    }
                    self.lib = Arc::new(lib);
                    self.art = Some(Thumbnails::new(ctx.clone(), self.lib.clone()));
                    if !matches!(self.filter, "All games" | "Favorites")
                        && !self.counts.contains_key(self.filter)
                    {
                        self.filter = "All games";
                    }
                    self.filter_games();
                }
                Err(TryRecvError::Disconnected) => {
                    self.scan = None;
                    self.message = Some("Scan stopped unexpectedly. Try scanning again.".into());
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        if let Some(art) = &mut self.art {
            art.refresh(ctx);
        }
    }

    fn filter_games(&mut self) {
        let query = self.query.trim().to_lowercase();
        self.visible.clear();
        for (i, game) in self.lib.games.iter().enumerate() {
            let matches = match self.filter {
                "All games" => true,
                "Favorites" => game.favorite,
                console => catalog::system_name(game.system) == console,
            };
            if matches && game.search.contains(&query) {
                self.visible.push(i);
            }
        }
        self.reset_scroll = true;
    }

    fn launch(&mut self, index: usize) {
        let game = &self.lib.games[index];
        let install = &self.lib.installs[game.install];
        if install.automatic && !self.trusted.contains(&install.path) {
            self.confirm = Some(index);
            return;
        }
        self.message = match self
            .lib
            .command(index)
            .and_then(|mut c| c.spawn().map_err(|e| e.to_string()))
        {
            Ok(_) => None,
            Err(e) => Some(format!("Could not start {}. {e}", game.name)),
        };
    }

    fn sidebar(&mut self, ui: &mut Ui) {
        ui.add_space(9.);
        ui.image((self.logo.id(), vec2(153., 32.)));
        ui.add_space(21.);
        let mut selected = self.filter;
        for (name, count) in [
            ("All games", self.lib.games.len()),
            ("Favorites", self.favorites),
        ] {
            if nav(ui, name, count, selected == name) {
                selected = name;
            }
        }
        ui.add_space(14.);
        ui.label(
            RichText::new("  CONSOLES")
                .size(11.)
                .color(MUTED)
                .extra_letter_spacing(1.5),
        );
        ScrollArea::vertical()
            .max_height((ui.available_height() - 131.).max(55.))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (&name, &count) in &self.counts {
                    if nav(ui, name, count, selected == name) {
                        selected = name;
                    }
                }
            });
        if selected != self.filter {
            self.filter = selected;
            self.filter_games();
        }
        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            let status = if self.scan.is_some() {
                "Scanning folders…".into()
            } else {
                format!(
                    "{} emulators   /   {} ms",
                    self.lib.installs.len(),
                    self.lib.elapsed.as_millis()
                )
            };
            ui.label(RichText::new(status).size(12.).color(MUTED));
            let w = ui.available_width();
            if ui
                .add_enabled(
                    self.scan.is_none(),
                    Button::new("Scan again").min_size(vec2(w, 35.)),
                )
                .clicked()
            {
                self.rescan(ui.ctx());
            }
            let settings = if self.lib.issues.is_empty() {
                "Emulators & folders".to_string()
            } else {
                format!("Emulators & folders  • {}", self.lib.issues.len())
            };
            if ui
                .add_sized([w, 35.], Button::new(settings))
                .on_hover_text("Emulator paths, game folders and scan notes")
                .clicked()
            {
                self.settings = true;
            }
        });
    }

    fn library(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new(self.filter).size(29.).strong());
            ui.label(
                RichText::new(self.visible.len().to_string())
                    .size(17.)
                    .color(MINT),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let search = ui.add(
                    TextEdit::singleline(&mut self.query)
                        .hint_text("Search games    Ctrl+F")
                        .desired_width(218.)
                        .margin(Margin::symmetric(13, 10)),
                );
                if ui.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::F)) {
                    search.request_focus();
                }
                if search.changed() {
                    self.filter_games();
                }
                if !self.query.is_empty() && ui.small_button("Clear").clicked() {
                    self.query.clear();
                    self.filter_games();
                }
            });
        });
        ui.add_space(9.);
        if let Some(message) = self.message.clone() {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(Color32::LIGHT_RED, message);
                if ui.small_button("Dismiss").clicked() {
                    self.message = None;
                }
            });
        }
        if self.visible.is_empty() {
            ui.add_space(70.);
            ui.vertical_centered(|ui| {
                if self.scan.is_some() {
                    ui.spinner();
                    ui.label("Looking for emulators and games…");
                } else if self.lib.games.is_empty() {
                    ui.heading("Set up your game library");
                    ui.colored_label(
                        MUTED,
                        "Choose an emulator and point it to your games folder.",
                    );
                    if ui.button("Emulators & folders").clicked() {
                        self.settings = true;
                    }
                } else {
                    ui.label("No games match this view.");
                    if ui.button("Show all games").clicked() {
                        self.filter = "All games";
                        self.query.clear();
                        self.filter_games();
                    }
                }
            });
            return;
        }
        let width = ui.available_width() - 12.;
        let gap = 18.;
        let columns = ((width + gap) / 172.).floor().max(1.) as usize;
        let w = (width + gap) / columns as f32 - gap;
        let h = (w * 1.33).round() + 72.;
        let mut scroll = ScrollArea::vertical();
        if std::mem::take(&mut self.reset_scroll) {
            scroll = scroll.vertical_scroll_offset(0.);
        }
        let mut clicked = None;
        scroll.show_rows(ui, h, self.visible.len().div_ceil(columns), |ui, rows| {
            for row in rows {
                let (_, rect) = ui.allocate_space(vec2(width, h));
                for col in 0..columns {
                    let Some(&index) = self.visible.get(row * columns + col) else {
                        break;
                    };
                    let game = &self.lib.games[index];
                    let install = &self.lib.installs[game.install];
                    let card = Rect::from_min_size(
                        rect.min + vec2(col as f32 * (w + gap), 0.),
                        vec2(w, h),
                    );
                    let art = self.art.as_mut().and_then(|a| a.get(index));
                    let response = ui
                        .interact(card, ui.id().with(index), Sense::click())
                        .on_hover_cursor(CursorIcon::PointingHand);
                    paint_card(ui, &response, game, art);
                    if response.clicked() {
                        clicked = Some(index);
                    }
                    response.on_hover_text(format!(
                        "Play {} with {}\n{}",
                        game.name,
                        install.emu.name,
                        game.path.display()
                    ));
                }
            }
        });
        if let Some(index) = clicked {
            self.launch(index);
        }
    }

    fn setup(&mut self, ctx: &Context) {
        let mut open = self.settings;
        Window::new("Emulators & folders").open(&mut open).default_width(515.).show(ctx, |ui| {
            ui.colored_label(MUTED,"Folder and emulator changes last until you close this preview.");
            ui.add_enabled_ui(self.scan.is_none(),|ui| {
                if ui.button("Choose emulator…").clicked()
                    && let Some(path) = rfd::FileDialog::new().add_filter("Emulator",&["exe"]).pick_file() {
                    if let Some(emu) = catalog::identify(&path) {
                        self.sources.executables.insert(emu.id.into(),path);
                        self.rescan(ctx);
                    } else {
                        self.message = Some("Unrecognized emulator. Choose an executable with its original filename.".into());
                    }
                }
                let mut add = None;
                ScrollArea::vertical().max_height(360.).show(ui, |ui| {
                    for install in &self.lib.installs {
                        ui.separator();
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(install.emu.name).strong());
                            if install.automatic {ui.colored_label(MINT,"Detected");}
                            ui.with_layout(Layout::right_to_left(Align::Center),|ui| {
                                if ui.button("Add games folder…").clicked() {add=Some(install.emu.id);}
                            });
                        });
                        ui.label(RichText::new(install.path.display().to_string()).size(13.).color(MUTED));
                    }
                    if !self.lib.issues.is_empty() {
                        ui.separator();
                        ui.heading("Scan notes");
                        for issue in &self.lib.issues {ui.label(issue);}
                    }
                });
                if let Some(id) = add && let Some(path) = rfd::FileDialog::new().pick_folder() {
                    self.sources.folders.push(Folder{emulator:id.into(),path,recursive:true,removed:vec![]});
                    self.rescan(ctx);
                }
            });
        });
        self.settings = open;
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.refresh(ctx);
        SidePanel::left("navigation")
            .exact_width(215.)
            .resizable(false)
            .frame(Frame::new().fill(NAVY).inner_margin(18))
            .show(ctx, |ui| self.sidebar(ui));
        CentralPanel::default()
            .frame(Frame::new().fill(CANVAS).inner_margin(26))
            .show(ctx, |ui| self.library(ui));
        if self.settings {
            self.setup(ctx);
        }
        if let Some(index) = self.confirm {
            let exe = &self.lib.installs[self.lib.games[index].install].path;
            let modal = Modal::new(Id::new("trust")).show(ctx, |ui| {
                ui.set_max_width(460.);
                ui.heading("Use this emulator?");
                ui.label(
                    "Addedami found this executable by name. Only play if you recognize the file.",
                );
                ui.colored_label(MINT, exe.display().to_string());
                ui.horizontal(|ui| {
                    if ui.button("Cancel").clicked() {
                        self.confirm = None;
                    }
                    if ui.button("Trust for this session and play").clicked() {
                        self.trusted.insert(exe.clone());
                        self.confirm = None;
                        return true;
                    }
                    false
                })
                .inner
            });
            if modal.inner {
                self.launch(index);
            }
            if modal.should_close() {
                self.confirm = None;
            }
        }
    }
}

fn nav(ui: &mut Ui, name: &str, count: usize, active: bool) -> bool {
    let (r, res) = ui.allocate_exact_size(vec2(ui.available_width(), 32.), Sense::click());
    let p = ui.painter();
    let color = if active { CANVAS } else { PEARL };
    if active || res.hovered() || res.has_focus() {
        p.rect_filled(r, 7, if active { MINT } else { SURFACE });
    }
    p.text(
        r.left_center() + vec2(10., 0.),
        Align2::LEFT_CENTER,
        name,
        FontId::proportional(15.),
        color,
    );
    p.text(
        r.right_center() - vec2(10., 0.),
        Align2::RIGHT_CENTER,
        count,
        FontId::proportional(13.),
        if active { CANVAS } else { MUTED },
    );
    res.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

fn paint_card(
    ui: &Ui,
    res: &Response,
    game: &library::Game,
    images: Option<&Images<TextureHandle>>,
) {
    let p = ui.painter();
    let rect = res.rect;
    let poster = Rect::from_min_size(rect.min, rect.size() - vec2(0., 72.));
    let hover = res.hovered() || res.has_focus();
    p.rect_filled(poster, 8, SURFACE);
    let system = catalog::system_name(game.system);
    let icon = images.and_then(|a| a.icon.as_ref());
    if let Some(texture) = images.and_then(|a| a.cover.as_ref()) {
        let size = texture.size_vec2();
        let fit = (poster.size() / size).min_elem();
        let image_rect = Rect::from_center_size(poster.center(), size * fit);
        Image::new(texture)
            .corner_radius(7)
            .paint_at(ui, image_rect);
    } else {
        let c = poster.center();
        if let Some(tex) = icon {
            Image::new(tex).paint_at(
                ui,
                Rect::from_center_size(c - vec2(0., 14.), Vec2::splat(46.)),
            );
            p.text(
                c + vec2(0., 26.),
                Align2::CENTER_CENTER,
                system,
                FontId::proportional(14.),
                PEARL,
            );
        } else {
            let colors = [
                MINT,
                Color32::from_rgb(255, 184, 115),
                Color32::from_rgb(139, 184, 255),
                Color32::from_rgb(211, 170, 255),
            ];
            let tint = colors[crc32fast::hash(game.name.as_bytes()) as usize % colors.len()];
            let cartridge = Rect::from_center_size(c, vec2(104., 112.));
            p.rect_filled(cartridge.translate(vec2(0., 5.)), 7, CANVAS);
            p.rect_filled(cartridge, 7, tint);
            p.rect_filled(
                Rect::from_center_size(c - vec2(0., 11.), vec2(84., 70.)),
                4,
                NAVY,
            );
            p.text(
                c - vec2(0., 12.),
                Align2::CENTER_CENTER,
                game.name.chars().next().unwrap_or('?'),
                FontId::proportional(39.),
                tint,
            );
            for y in [35., 40., 45.] {
                p.hline(
                    c.x - 24.0..=c.x + 24.0,
                    c.y + y,
                    Stroke::new(2_f32, NAVY.gamma_multiply(0.6)),
                );
            }
        }
    }
    if game.favorite {
        p.circle_filled(poster.left_top() + vec2(18., 18.), 12., NAVY);
        p.text(
            poster.left_top() + vec2(18., 18.),
            Align2::CENTER_CENTER,
            "★",
            FontId::proportional(16.),
            MINT,
        );
    }
    if hover {
        p.rect_stroke(poster, 8, Stroke::new(2_f32, MINT), StrokeKind::Inside);
        let c = poster.right_bottom() - vec2(26., 26.);
        p.circle_filled(c, 17., MINT);
        p.add(Shape::convex_polygon(
            vec![c + vec2(-4., -7.), c + vec2(8., 0.), c + vec2(-4., 7.)],
            CANVAS,
            Stroke::NONE,
        ));
    }
    let mut job = egui::text::LayoutJob::simple_singleline(
        game.name.clone(),
        FontId::proportional(15.),
        if hover { MINT } else { PEARL },
    );
    job.wrap.max_width = rect.width();
    job.wrap.max_rows = 2;
    job.break_on_newline = true;
    let galley = p.layout_job(job);
    let text_height = galley.size().y;
    p.galley(poster.left_bottom() + vec2(0., 8.), galley, PEARL);
    let mut label = poster.left_bottom() + vec2(0., text_height + 19.);
    if let Some(texture) = icon {
        Image::new(texture).paint_at(
            ui,
            Rect::from_center_size(label + vec2(7., 0.), Vec2::splat(14.)),
        );
        label.x += 20.;
    }
    p.text(
        label,
        Align2::LEFT_CENTER,
        system,
        FontId::proportional(13.),
        MUTED,
    );
}
