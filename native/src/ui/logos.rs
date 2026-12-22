//! The wordmark, the platforms' logos and the icons pages can have.
//!
//! Logos are bundled at several times the size shown and scaled once, with
//! Lanczos, to the exact pixels they cover at the current display scale. A
//! texture drawn at its own pixel size on a whole pixel is never resampled
//! again by the GPU, so marks stay sharp at 100% to 200% and beyond.
use super::*;
use image::{GrayImage, RgbaImage, imageops};

macro_rules! images {
    ($folder:literal: $($id:literal)*) => {
        [$((
            $id,
            concat!($folder, "/", $id),
            include_bytes!(concat!("../../assets/", $folder, "/", $id, ".png")).as_slice(),
        )),*]
    };
}

/// ID, texture key, PNG.
type Bundled = (&'static str, &'static str, &'static [u8]);

/// A console or store, as the header and the platform carousel show it.
pub(super) struct Platform {
    pub id: &'static str,
    /// For tooltips and screen readers.
    pub full_name: &'static str,
    /// The compact symbol the platform carousel shows.
    png: &'static [u8],
    /// The whole logo, wordmark included, for the header, and its key.
    pub(super) full: (&'static str, &'static [u8]),
    /// Draw the compact logo in its own colors when selected, not in `brand`.
    own_colors: bool,
    /// Draw the compact logo's grays as solid lighter and darker tones.
    shaded: bool,
    /// Draw the full logo in its own colors, not in the text color.
    full_colors: bool,
    /// Tints a one-color logo when selected, and the platform's background.
    brand: Color32,
}

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

const PNGS: [Bundled; 29] = images!["platforms":
    "gamecube" "wii" "wiiu" "ps1" "ps2" "psp" "ps3" "saturn" "dreamcast" "xbox" "xbox360" "nes"
    "snes" "n64" "gb" "gbc" "gba" "nds" "n3ds" "genesis" "atari2600" "atari5200" "atari7800"
    "jaguar" "steam" "epic" "gog" "riot" "microsoft"
];

const FULL: [Bundled; 29] = images!["platforms/full":
    "gamecube" "wii" "wiiu" "ps1" "ps2" "psp" "ps3" "saturn" "dreamcast" "xbox" "xbox360" "nes"
    "snes" "n64" "gb" "gbc" "gba" "nds" "n3ds" "genesis" "atari2600" "atari5200" "atari7800"
    "jaguar" "steam" "epic" "gog" "riot" "microsoft"
];

/// By system ID: full name, whether the compact and the full logo keep their
/// colors, and the color that stands for it. No two look alike; each comes
/// from what the comment names.
const PLATFORMS: [(&str, &str, bool, bool, Color32); 29] = [
    ("gamecube", "Nintendo GameCube", false, false, rgb(0x6a4fd0)), // the indigo console
    ("wii", "Nintendo Wii", true, true, rgb(0x78cdf5)),             // the disc slot's light
    ("wiiu", "Nintendo Wii U", true, true, rgb(0x008ab8)),          // its logo
    ("ps1", "PlayStation", false, false, rgb(0xf2c200)),            // the yellow in its symbol
    ("ps2", "PlayStation 2", true, true, rgb(0x24459e)),            // its logo
    ("psp", "PlayStation Portable", false, false, rgb(0x7fe0b0)),   // the triangle button's green
    ("ps3", "PlayStation 3", false, false, rgb(0xe06ad0)),          // the square button's pink
    ("saturn", "Sega Saturn", false, false, rgb(0xd9b48f)),         // the ringed planet
    ("dreamcast", "Sega Dreamcast", true, true, rgb(0xe8601c)),     // the swirl
    ("xbox", "Xbox", true, true, rgb(0xb9de1c)),                    // the glow in its logo's X
    ("xbox360", "Xbox 360", true, true, rgb(0x6db33f)),             // the ring of light
    (
        "nes",
        "Nintendo Entertainment System",
        false,
        false,
        rgb(0xd9262c),
    ), // its logo
    ("snes", "Super Nintendo", true, true, rgb(0xb79ae6)),          // the purple buttons
    ("n64", "Nintendo 64", false, true, rgb(0x069330)),             // the logo's green faces
    ("gb", "Game Boy", false, false, rgb(0xa8246a)),                // the magenta buttons
    ("gbc", "Game Boy Color", true, true, rgb(0x00a596)),           // the teal console
    ("gba", "Game Boy Advance", true, true, rgb(0x3414d8)),         // its logo
    ("nds", "Nintendo DS", false, false, rgb(0x1fbfc4)),            // the turquoise console
    ("n3ds", "Nintendo 3DS", false, false, rgb(0xf58fbf)),          // the pink console
    ("genesis", "Sega Genesis", false, false, rgb(0x1f74e0)),       // Sonic
    ("atari2600", "Atari 2600", true, true, rgb(0x96602f)),         // the wood grain
    ("atari5200", "Atari 5200", true, true, rgb(0x6187e5)),         // its logo's blue
    ("atari7800", "Atari 7800", true, true, rgb(0x7c0f22)),         // its logo's dark red
    ("jaguar", "Atari Jaguar", true, true, rgb(0xe58a1a)),          // the cat's amber eyes
    ("steam", "Steam", true, true, rgb(0x47708f)),                  // the client's slate blue
    ("epic", "Epic Games", false, false, rgb(0xe0218a)),            // Fortnite's pink llama
    ("gog", "GOG", false, false, rgb(0xa62fc4)),                    // its purple logo
    ("riot", "Riot Games", false, false, rgb(0x9c8426)),            // League of Legends' gold
    ("microsoft", "Microsoft Store", true, true, rgb(0x00a8f5)),    // the logo's blue square
];

impl Platform {
    pub(super) fn png(&self) -> &'static [u8] {
        self.png
    }
}

/// A bundled image and the key its textures are cached under.
fn bundled(table: &[Bundled], id: &str) -> (&'static str, &'static [u8]) {
    table
        .iter()
        .find(|png| png.0 == id)
        .map_or(("", &[]), |png| (png.1, png.2))
}

/// The platform of a source, by the name its tab has.
pub(super) fn platform(name: &str) -> Option<Platform> {
    PLATFORMS
        .iter()
        .find(|platform| catalog::system_name(platform.0) == name)
        .map(
            |&(id, full_name, own_colors, full_colors, brand)| Platform {
                id,
                full_name,
                png: bundled(&PNGS, id).1,
                full: bundled(&FULL, id),
                own_colors,
                shaded: id == "n64",
                full_colors,
                brand,
            },
        )
}

/// Logos saved in place of the bundled ones, by platform ID and whether it
/// is the header's full logo.
pub(super) type Custom = HashMap<(&'static str, bool), &'static [u8]>;

/// Largest custom logo file read.
const CUSTOM_BYTES: u64 = 8 << 20;
/// Largest custom logo side decoded, in pixels.
const CUSTOM_SIDE: u32 = 4096;
/// Height a taller custom logo is scaled to once; bundled logos are 160.
const CUSTOM_HEIGHT: u32 = 320;

/// Reads `logos\<id>.png` (the platform bar) and `logos\full\<id>.png` (the
/// header) under `root`, and says why any file there was skipped.
pub(super) fn custom_logos(root: &std::path::Path) -> (Custom, Vec<String>) {
    let mut custom = Custom::new();
    let mut skipped = vec![];
    let dir = root.join("logos");
    if !dir.is_dir() {
        return (custom, skipped);
    }
    for &(id, ..) in &PLATFORMS {
        for full in [false, true] {
            let (folder, shown) = match full {
                false => (dir.clone(), format!("logos\\{id}")),
                true => (dir.join("full"), format!("logos\\full\\{id}")),
            };
            let path = folder.join(format!("{id}.png"));
            if !path.is_file() {
                if folder.join(format!("{id}.svg")).is_file() {
                    skipped.push(format!(
                        "{shown}.svg: SVG isn't supported. Save it as a PNG."
                    ));
                }
                continue;
            }
            match read_logo(&path) {
                // Kept for the whole run, like the bundled logos.
                Ok(png) => {
                    custom.insert((id, full), Box::leak(png.into_boxed_slice()));
                }
                Err(why) => skipped.push(format!("{shown}.png: {why}")),
            }
        }
    }
    (custom, skipped)
}

/// A custom logo as PNG bytes, trimmed to its edges and at most
/// `CUSTOM_HEIGHT` tall.
fn read_logo(path: &std::path::Path) -> Result<Vec<u8>, &'static str> {
    use std::io::Read;
    let file = std::fs::File::open(path).map_err(|_| "it can't be opened.")?;
    let mut bytes = vec![];
    file.take(CUSTOM_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "it can't be read.")?;
    if bytes.len() as u64 > CUSTOM_BYTES {
        return Err("it is larger than 8 MB.");
    }
    if image::guess_format(&bytes).ok() != Some(image::ImageFormat::Png) {
        return Err("it isn't a PNG.");
    }
    let mut reader =
        image::ImageReader::with_format(std::io::Cursor::new(&bytes), image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(CUSTOM_SIDE);
    limits.max_image_height = Some(CUSTOM_SIDE);
    reader.limits(limits);
    let image = reader
        .decode()
        .map_err(|_| "it isn't a readable PNG of at most 4096 pixels a side.")?
        .to_rgba8();
    let mut image = trimmed(&image).ok_or("it is fully transparent.")?;
    if image.height() > CUSTOM_HEIGHT {
        let width = (image.width() * CUSTOM_HEIGHT / image.height()).max(1);
        image = resized(&image, width, CUSTOM_HEIGHT);
    }
    let mut png = vec![];
    image
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .map_err(|_| "it can't be converted.")?;
    Ok(png)
}

/// The image cut to its visible pixels, as the bundled logos are, so optical
/// sizing sees the logo and not its margin.
fn trimmed(image: &RgbaImage) -> Option<RgbaImage> {
    let visible = |x, y| image.get_pixel(x, y)[3] > 2;
    let (w, h) = image.dimensions();
    let rows: Vec<u32> = (0..h).filter(|&y| (0..w).any(|x| visible(x, y))).collect();
    let cols: Vec<u32> = (0..w).filter(|&x| (0..h).any(|y| visible(x, y))).collect();
    let (&top, &bottom, &left, &right) = (rows.first()?, rows.last()?, cols.first()?, cols.last()?);
    Some(imageops::crop_imm(image, left, top, right - left + 1, bottom - top + 1).to_image())
}

/// Lanczos on premultiplied pixels, so clear pixels' color doesn't fringe
/// the edges.
fn resized(image: &RgbaImage, w: u32, h: u32) -> RgbaImage {
    let mut image = image.clone();
    for pixel in image.pixels_mut() {
        let a = pixel[3] as u16;
        for channel in &mut pixel.0[..3] {
            *channel = (*channel as u16 * a / 255) as u8;
        }
    }
    let mut image = imageops::resize(&image, w, h, imageops::FilterType::Lanczos3);
    for pixel in image.pixels_mut() {
        let a = pixel[3] as u16;
        for channel in &mut pixel.0[..3] {
            *channel = (*channel as u16 * 255 / a.max(1)).min(255) as u8;
        }
    }
    image
}

/// The wordmark, white on clear so it takes the text color.
const WORDMARK: &[u8] = include_bytes!("../../../src/assets/branding/Addedami-Pearl.png");

/// By the ID in `store::PAGE_ICONS`.
const PAGE_ICONS: [Bundled; 8] = images!["page-icons":
    "library" "games" "apps" "work" "star" "music" "film" "code"
];

/// Lucide icons for the bar, search and menus, by ID.
const ICONS: [Bundled; 38] = images!["icons":
    "layout-grid" "star" "eye-off" "scan-line" "settings" "menu" "search" "play"
    "info" "star-off" "monitor" "folder-open" "palette" "sliders-horizontal"
    "image" "refresh-cw" "rotate-ccw" "pencil" "eye" "folder-input" "disc"
    "gamepad-2" "shield" "arrow-left-right" "gallery-horizontal" "arrow-up-down"
    "list-filter" "scaling" "list-checks" "plus" "chevron-right" "chevron-left"
    "check" "trash-2" "circle-check" "triangle-alert" "circle-x" "x"
];

/// Kenney's controller buttons, by the names in the pack.
const GLYPHS: [Bundled; 36] = images!["glyphs":
    "playstation5_button_create"
    "playstation5_button_options"
    "playstation_button_circle"
    "playstation_button_cross"
    "playstation_button_l3"
    "playstation_button_square"
    "playstation_button_triangle"
    "playstation_trigger_l1_alternative"
    "playstation_trigger_l2_alternative"
    "playstation_trigger_r1_alternative"
    "playstation_trigger_r2_alternative"
    "switch_buttons_down"
    "switch_buttons_left"
    "switch_buttons_right"
    "switch_buttons_up"
    "switch_button_a"
    "switch_button_b"
    "switch_button_l"
    "switch_button_minus"
    "switch_button_plus"
    "switch_button_r"
    "switch_button_x"
    "switch_button_y"
    "switch_button_zl"
    "switch_button_zr"
    "xbox_button_a"
    "xbox_button_b"
    "xbox_button_menu"
    "xbox_button_view"
    "xbox_button_x"
    "xbox_button_y"
    "xbox_lb"
    "xbox_ls"
    "xbox_lt"
    "xbox_rb"
    "xbox_rt"
];

pub(super) fn glyph_png(id: &str) -> (&'static str, &'static [u8]) {
    bundled(&GLYPHS, id)
}

pub(super) fn icon_png(id: &str) -> (&'static str, &'static [u8]) {
    bundled(&ICONS, id)
}

pub(super) struct Icon {
    pub(super) texture: TextureHandle,
}

/// Every page icon, by ID.
pub(super) fn page_icons(ctx: &Context) -> HashMap<&'static str, Icon> {
    let options = TextureOptions::LINEAR.with_mipmap_mode(Some(TextureFilter::Linear));
    PAGE_ICONS
        .iter()
        .map(|&(id, _, png)| {
            let image = image::load_from_memory(png)
                .expect("bundled image")
                .to_rgba8();
            let size = [image.width() as usize, image.height() as usize];
            let image = ColorImage::from_rgba_unmultiplied(size, &image);
            (
                id,
                Icon {
                    texture: ctx.load_texture(id, image, options),
                },
            )
        })
        .collect()
}

pub(super) fn page_icon_png(id: &str) -> Option<&'static [u8]> {
    PAGE_ICONS
        .iter()
        .find(|icon| icon.0 == id)
        .map(|icon| icon.2)
}

/// How a mark is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Tone {
    /// As one color: dark ink and color become the tint, light parts clear.
    Mono,
    /// As solid tones of one color: black becomes the tint, grays darker ones.
    Shaded,
    /// In its own colors, without the black and gray parts `Neutrals` draws.
    Hues,
    /// Only the black and gray parts, as a mask for the tint.
    Neutrals,
}

/// Black or gray, like most logos' lettering: it reads on light and dark
/// themes only once recolored. White stays, as it is usually set in a color.
fn neutral(p: &image::Rgba<u8>) -> bool {
    let max = p[0].max(p[1]).max(p[2]) as f32;
    let min = p[0].min(p[1]).min(p[2]) as f32;
    max < 0.8 * 255. && max - min < 0.25 * max.max(1.)
}

/// Marks scaled for the display, made on first use at each pixel height.
#[derive(Default)]
pub(super) struct Marks {
    textures: HashMap<(&'static str, u32, Tone), TextureHandle>,
    sizes: HashMap<&'static str, Vec2>,
    custom: Custom,
    /// Whether a logo is too faint in its own colors, by key, on a dark theme.
    faint: HashMap<(&'static str, bool), bool>,
    /// How much of its box a one-color mark covers, by key.
    inks: HashMap<&'static str, f32>,
}

impl Marks {
    pub(super) fn new(custom: Custom) -> Self {
        Self {
            custom,
            ..Self::default()
        }
    }

    /// The platform with any logo the user saved in place of a bundled one.
    /// A custom logo keeps its own colors, as one-color marks can't be told
    /// from color ones.
    pub(super) fn custom(&self, mut platform: Platform) -> Platform {
        if let Some(&png) = self.custom.get(&(platform.id, false)) {
            platform.png = png;
            platform.own_colors = true;
            platform.shaded = false;
        }
        if let Some(&png) = self.custom.get(&(platform.id, true)) {
            platform.full.1 = png;
            platform.full_colors = true;
        }
        platform
    }

    /// Draws the mark of `key` as large as fits `bounds`, placed by `align`,
    /// and returns where it went.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn paint(
        &mut self,
        p: &Painter,
        key: &'static str,
        png: &'static [u8],
        bounds: Rect,
        align: Align2,
        tone: Tone,
        tint: Color32,
    ) -> Rect {
        let natural = self.natural(key, png);
        let ppp = p.pixels_per_point();
        let scale = (bounds.width() / natural.x).min(bounds.height() / natural.y);
        // Whole pixels, so the texture lands on the screen's grid unscaled.
        let px = (natural * scale * ppp).round().max(Vec2::splat(1.));
        let rect = theme::snap_rect(p, align.align_size_within_rect(px / ppp, bounds));
        let rect = Rect::from_min_size(rect.min, px / ppp);
        let texture = self
            .textures
            .entry((key, px.y as u32, tone))
            .or_insert_with(|| {
                let image = scaled(png, [px.x as u32, px.y as u32], tone);
                p.ctx()
                    .load_texture(format!("{key} {}", px.y), image, TextureOptions::LINEAR)
            });
        let uv = Rect::from_min_max(Pos2::ZERO, pos2(1., 1.));
        p.image(texture.id(), rect, uv, tint);
        rect
    }

    /// The mark's size in pixels as bundled.
    /// The share of its box `png` covers drawn in one color, 0 to 1.
    pub(super) fn ink(&mut self, key: &'static str, png: &[u8]) -> f32 {
        *self.inks.entry(key).or_insert_with(|| {
            let Ok(image) = image::load_from_memory(png) else {
                return INK;
            };
            let mask = ink(&image.to_rgba8());
            let total: f32 = mask.iter().map(|&a| f32::from(a)).sum();
            total / 255. / mask.len().max(1) as f32
        })
    }

    pub(super) fn natural(&mut self, key: &'static str, png: &[u8]) -> Vec2 {
        *self.sizes.entry(key).or_insert_with(|| {
            let (w, h) = image::ImageReader::new(std::io::Cursor::new(png))
                .with_guessed_format()
                .ok()
                .and_then(|reader| reader.into_dimensions().ok())
                .unwrap_or((1, 1));
            vec2(w as f32, h as f32)
        })
    }

    pub(super) fn wordmark(
        &mut self,
        p: &Painter,
        bounds: Rect,
        align: Align2,
        color: Color32,
    ) -> Rect {
        self.paint(p, "wordmark", WORDMARK, bounds, align, Tone::Mono, color)
    }

    /// The logo's colors kept and its black and gray parts in `ink`, so it
    /// reads on the light and the dark theme alike.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn adaptive(
        &mut self,
        p: &Painter,
        key: &'static str,
        png: &'static [u8],
        bounds: Rect,
        align: Align2,
        ink: Color32,
        opacity: f32,
    ) -> Rect {
        let dark = colors().text.r() > 128;
        let canvas = colors().canvas;
        if *(self.faint.entry((key, dark))).or_insert_with(|| faint(png, canvas)) {
            let ink = ink.gamma_multiply(opacity);
            return self.paint(p, key, png, bounds, align, Tone::Mono, ink);
        }
        let white = Color32::WHITE.gamma_multiply(opacity);
        self.paint(p, key, png, bounds, align, Tone::Hues, white);
        let ink = ink.gamma_multiply(opacity);
        self.paint(p, key, png, bounds, align, Tone::Neutrals, ink)
    }

    /// The header's whole logo: its own colors with theme-colored lettering,
    /// or all in `ink` for a one-color logo.
    pub(super) fn full_logo(
        &mut self,
        p: &Painter,
        platform: &Platform,
        bounds: Rect,
        ink: Color32,
    ) -> Rect {
        let (key, png) = platform.full;
        if platform.full_colors {
            self.adaptive(p, key, png, bounds, Align2::CENTER_CENTER, ink, 1.)
        } else {
            self.paint(p, key, png, bounds, Align2::CENTER_CENTER, Tone::Mono, ink)
        }
    }

    /// A platform's logo: its own or brand colors when `active`, else `muted`.
    pub(super) fn platform(
        &mut self,
        p: &Painter,
        platform: &Platform,
        bounds: Rect,
        active: bool,
        muted: Color32,
        opacity: f32,
    ) -> Rect {
        let (tone, tint) = match active {
            true if platform.own_colors => {
                let (key, png, text) = (platform.id, platform.png, colors().text);
                return self.adaptive(p, key, png, bounds, Align2::CENTER_CENTER, text, opacity);
            }
            // Pale brands, like Xbox's green, are deepened on the light theme.
            true => {
                let brand = brand(platform);
                (Tone::Mono, theme::legible(brand, colors().canvas, 3.))
            }
            false => (Tone::Mono, muted),
        };
        let (tone, tint) = match platform.shaded {
            // The tint is the lightest face. A light theme's is dark, so it
            // is lifted to leave room for the darker ones.
            true if colors().text.r() <= 128 => {
                (Tone::Shaded, tint.lerp_to_gamma(Color32::WHITE, 0.4))
            }
            true => (Tone::Shaded, tint),
            false => (tone, tint),
        };
        let tint = tint.gamma_multiply(opacity);
        self.paint(
            p,
            platform.id,
            platform.png,
            bounds,
            Align2::CENTER_CENTER,
            tone,
            tint,
        )
    }
}

/// A size for a mark of `natural` proportions that looks as large as a
/// `side` square: a square symbol fills it, a long wordmark is lower and
/// wider, up to `max_width`.
pub(super) fn optical(natural: Vec2, side: f32, max_width: f32) -> Vec2 {
    let aspect = natural.x / natural.y.max(1.);
    let height = (side * side * 1.15 / aspect)
        .sqrt()
        .clamp(side * 0.42, side);
    let size = vec2(height * aspect, height);
    size * (max_width / size.x).min(1.)
}

/// The share of its box a typical platform mark covers.
const INK: f32 = 0.42;

/// `size` made larger for a light mark and smaller for a heavy one, so the
/// NES's thin lettering and the Nintendo 64's solid symbol weigh about the
/// same as the rest; within limits, and still inside `side` and `max_width`.
pub(super) fn weighed(size: Vec2, ink: f32, side: f32, max_width: f32) -> Vec2 {
    let size = size * (INK / ink.max(0.01)).powf(0.35).clamp(0.8, 1.25);
    size * (side / size.y).min(max_width / size.x).min(1.)
}

/// Whether most of a logo's color is too close to `canvas` to see, as the
/// Nintendo 64 wordmark's is on a dark theme. Such a logo is drawn in one
/// color there, as the brands' own one-color versions are.
fn faint(png: &[u8], canvas: Color32) -> bool {
    let Ok(image) = image::load_from_memory(png) else {
        return false;
    };
    let (mut hues, mut lost) = (0_usize, 0_usize);
    for p in image
        .to_rgba8()
        .pixels()
        .filter(|p| p[3] >= 128 && !neutral(p))
    {
        hues += 1;
        let color = Color32::from_rgb(p[0], p[1], p[2]);
        lost += usize::from(theme::contrast(color, canvas) < 2.);
    }
    lost * 100 > hues * 35
}

/// How far a brand color moves toward white on a dark theme.
const LIFT: f32 = 0.3;

/// The platform's brand color, lifted to read on dark backgrounds.
pub(super) fn brand(platform: &Platform) -> Color32 {
    if colors().text.r() > 128 {
        // Light text means a dark theme.
        platform.brand.lerp_to_gamma(Color32::WHITE, LIFT)
    } else {
        platform.brand
    }
}

/// The color that marks a game of `system` as selected: its platform's, or
/// the app accent when the platform has none, always clear on the canvas.
pub(super) fn accent(system: &str) -> Color32 {
    let c = colors();
    let brand = platform(catalog::system_name(system)).map_or(c.glow, |p| brand(&p));
    theme::legible(brand, c.canvas, 3.)
}

fn scaled(png: &[u8], [w, h]: [u32; 2], tone: Tone) -> ColorImage {
    let image = image::load_from_memory(png)
        .expect("bundled image")
        .to_rgba8();
    let filter = imageops::FilterType::Lanczos3;
    let size = [w as usize, h as usize];
    let mask = |gray: &GrayImage| {
        let mask = imageops::resize(gray, w, h, filter);
        let pixels = mask
            .iter()
            .map(|&a| Color32::from_rgba_premultiplied(a, a, a, a))
            .collect();
        ColorImage::new(size, pixels)
    };
    match tone {
        Tone::Mono => mask(&ink(&image)),
        Tone::Shaded => {
            let clear = GrayImage::from_fn(image.width(), image.height(), |x, y| {
                image::Luma([image.get_pixel(x, y)[3]])
            });
            let (mut tones, cover) = (mask(&ink(&image)), mask(&clear));
            for (tone, cover) in tones.pixels.iter_mut().zip(cover.pixels) {
                let v = tone.r().min(cover.a());
                *tone = Color32::from_rgba_premultiplied(v, v, v, cover.a());
            }
            tones
        }
        Tone::Neutrals => mask(&GrayImage::from_fn(
            image.width(),
            image.height(),
            |x, y| {
                let p = image.get_pixel(x, y);
                image::Luma([if neutral(p) { p[3] } else { 0 }])
            },
        )),
        Tone::Hues => {
            // Premultiplied, so clear pixels' black doesn't fringe the edges.
            let mut image = image;
            for pixel in image.pixels_mut().filter(|p| neutral(p)) {
                pixel[3] = 0;
            }
            for pixel in image.pixels_mut() {
                let a = pixel[3] as u16;
                for channel in &mut pixel.0[..3] {
                    *channel = (*channel as u16 * a / 255) as u8;
                }
            }
            let mut image = imageops::resize(&image, w, h, filter);
            for pixel in image.pixels_mut() {
                let a = pixel[3];
                for channel in &mut pixel.0[..3] {
                    *channel = (*channel).min(a);
                }
            }
            ColorImage::from_rgba_premultiplied(size, &image)
        }
    }
}

/// How much of each pixel a one-color mark covers. A light mark, like the
/// wordmark, is all ink; otherwise darker means more ink, so a logo's white
/// lettering stays a cut-out.
fn ink(image: &RgbaImage) -> GrayImage {
    let luma = |p: &image::Rgba<u8>| {
        (0.2126 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.0722 * p[2] as f32) / 255.
    };
    let (mut sum, mut weight, mut darkest) = (0., 0., 1_f32);
    for p in image.pixels() {
        let a = p[3] as f32 / 255.;
        sum += luma(p) * a;
        weight += a;
        if a > 0.5 {
            darkest = darkest.min(luma(p));
        }
    }
    let light = weight == 0. || sum / weight > 0.8;
    GrayImage::from_fn(image.width(), image.height(), |x, y| {
        let p = image.get_pixel(x, y);
        let ink = if light {
            1.
        } else {
            ((1. - luma(p)) / (1. - darkest).max(0.01)).min(1.)
        };
        image::Luma([(p[3] as f32 * ink).round() as u8])
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_platform_has_a_logo_and_a_name() {
        for (id, ..) in PLATFORMS {
            let platform = platform(catalog::system_name(id)).unwrap();
            assert!(!platform.png.is_empty(), "{id}");
            assert!(!platform.full_name.is_empty(), "{id}");
        }
        assert!(platform("PC").is_none());
        assert!(platform("Programs").is_none());
    }

    #[test]
    fn every_platform_has_a_color_of_its_own() {
        for lift in [0., LIFT] {
            let shown = PLATFORMS.map(|(id, .., brand)| {
                let [r, g, b, _] = brand.lerp_to_gamma(Color32::WHITE, lift).to_array();
                (id, theme::oklab([r, g, b]))
            });
            for (i, (a, x)) in shown.iter().enumerate() {
                for (b, y) in &shown[..i] {
                    let apart = (0..3).map(|k| (x[k] - y[k]).powi(2)).sum::<f32>().sqrt();
                    assert!(apart > 0.06, "{a} and {b}: {apart}");
                }
            }
        }
    }

    #[test]
    fn colored_logos_too_faint_on_a_theme_take_one_color_there() {
        let (dark, light) = (
            Color32::from_rgb(16, 16, 18),
            Color32::from_rgb(246, 245, 240),
        );
        let full = |id| bundled(&FULL, id).1;
        let bar = |id| bundled(&PNGS, id).1;
        assert!(faint(full("n64"), dark) && !faint(full("n64"), light));
        assert!(faint(bar("steam"), dark) && !faint(bar("steam"), light));
        assert!(faint(full("xbox360"), light) && !faint(full("xbox360"), dark));
        assert!(faint(full("xbox"), light) && !faint(full("xbox"), dark));
        for id in [
            "dreamcast",
            "snes",
            "ps2",
            "wiiu",
            "atari7800",
            "microsoft",
            "jaguar",
        ] {
            assert!(!faint(full(id), dark) && !faint(full(id), light), "{id}");
        }
    }

    #[test]
    fn the_nintendo_64_mark_shades_its_faces_in_solid_tones_of_one_color() {
        let n64 = platform("Nintendo 64").unwrap();
        assert!(!n64.own_colors && n64.shaded);
        let mark = scaled(n64.png, [160, 160], Tone::Shaded);
        // The top, left and right faces, as shares of the tint.
        for share in [1., 0.72, 0.45] {
            let ink = (255. * share) as u8;
            let near = |p: &&Color32| p.a() == 255 && p.r().abs_diff(ink) < 4;
            assert!(mark.pixels.iter().filter(near).count() > 1000, "{share}");
        }
        assert_eq!(mark.pixels[0].a(), 0);
    }

    #[test]
    fn light_marks_grow_and_heavy_ones_shrink_within_their_room() {
        let size = vec2(40., 20.);
        assert_eq!(weighed(size, INK, 28., 72.), size);
        let light = weighed(size, 0.3, 28., 72.);
        let heavy = weighed(size, 0.71, 28., 72.);
        assert!(light.y > size.y && heavy.y < size.y);
        assert!(heavy.y >= size.y * 0.8);
        // Never past the tile, and the same shape.
        let capped = weighed(vec2(70., 26.), 0.1, 28., 72.);
        assert!(capped.x <= 72. && capped.y <= 28.);
        assert!((capped.x / capped.y - 70. / 26.).abs() < 1e-3);
    }

    #[test]
    fn symbols_and_wordmarks_get_similar_weight() {
        assert_eq!(optical(vec2(100., 100.), 26., 72.), vec2(26., 26.));
        let wide = optical(vec2(600., 100.), 26., 72.);
        assert!(wide.y < 14. && wide.x > 60. && wide.x <= 72., "{wide:?}");
        let widest = optical(vec2(900., 100.), 26., 72.);
        assert_eq!(widest.x, 72.);
    }

    #[test]
    fn ink_keeps_white_lettering_clear_on_a_dark_logo_but_not_on_a_light_one() {
        let dark_logo = RgbaImage::from_fn(2, 1, |x, _| match x {
            0 => image::Rgba([0, 0, 0, 255]),
            _ => image::Rgba([255, 255, 255, 255]),
        });
        assert_eq!(ink(&dark_logo).into_raw(), [255, 0]);
        let light_logo = RgbaImage::from_pixel(2, 1, image::Rgba([250, 250, 250, 128]));
        assert_eq!(ink(&light_logo).into_raw(), [128, 128]);
    }

    #[test]
    fn colors_scale_without_dark_fringes() {
        // A red pixel beside a clear black one must stay red as it shrinks.
        let mut png = Vec::new();
        let image = RgbaImage::from_fn(8, 8, |x, _| match x < 4 {
            true => image::Rgba([255, 0, 0, 255]),
            false => image::Rgba([0, 0, 0, 0]),
        });
        image
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let scaled = scaled(&png, [4, 4], Tone::Hues);
        for pixel in scaled.pixels.iter().filter(|p| p.a() > 0) {
            let [r, g, b, a] = pixel.to_srgba_unmultiplied();
            assert!(r > 200 && g == 0 && b == 0, "{r} {g} {b} {a}");
        }
    }

    #[test]
    fn custom_logos_replace_bundled_ones_trimmed_and_bad_files_are_named() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("logos");
        std::fs::create_dir_all(dir.join("full")).unwrap();
        let png = |image: &RgbaImage| {
            let mut bytes = vec![];
            image
                .write_to(
                    &mut std::io::Cursor::new(&mut bytes),
                    image::ImageFormat::Png,
                )
                .unwrap();
            bytes
        };
        // A 20x10 logo in a wide clear margin.
        let padded = RgbaImage::from_fn(100, 50, |x, y| {
            let inside = (40..60).contains(&x) && (20..30).contains(&y);
            image::Rgba([200, 0, 0, if inside { 255 } else { 0 }])
        });
        std::fs::write(dir.join("n64.png"), png(&padded)).unwrap();
        let tall = RgbaImage::from_pixel(100, 1000, image::Rgba([0, 0, 200, 255]));
        std::fs::write(dir.join("full").join("n64.png"), png(&tall)).unwrap();
        std::fs::write(dir.join("snes.png"), b"not a picture").unwrap();
        let clear = RgbaImage::new(8, 8);
        std::fs::write(dir.join("gb.png"), png(&clear)).unwrap();
        std::fs::write(dir.join("full").join("wii.svg"), "<svg/>").unwrap();
        std::fs::write(dir.join("unknown.png"), png(&padded)).unwrap();

        let (custom, skipped) = custom_logos(root.path());
        assert_eq!(custom.len(), 2);
        use image::GenericImageView;
        let size = |png: &[u8]| image::load_from_memory(png).unwrap().dimensions();
        assert_eq!(size(custom[&("n64", false)]), (20, 10));
        assert_eq!(size(custom[&("n64", true)]), (32, CUSTOM_HEIGHT));
        assert_eq!(skipped.len(), 3, "{skipped:?}");
        assert!(
            skipped
                .iter()
                .any(|s| s.starts_with("logos\\snes.png: it isn't a PNG"))
        );
        assert!(
            skipped
                .iter()
                .any(|s| s.starts_with("logos\\gb.png: it is fully transparent"))
        );
        assert!(
            skipped
                .iter()
                .any(|s| s.starts_with("logos\\full\\wii.svg"))
        );

        let marks = Marks::new(custom);
        let n64 = marks.custom(platform("Nintendo 64").unwrap());
        assert!(n64.own_colors && n64.full_colors && !n64.shaded);
        assert_eq!(size(n64.png), (20, 10));
        let bundled = platform("Nintendo 64").unwrap();
        assert!(!bundled.own_colors && bundled.full_colors);
        let wii = marks.custom(platform("Wii").unwrap());
        assert_eq!(wii.full.1, platform("Wii").unwrap().full.1);
    }
}
