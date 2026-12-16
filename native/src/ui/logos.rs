//! Console and store logos, which stand in for names in the sidebar, and the
//! icons of pages.
use super::*;

macro_rules! images {
    ($folder:literal: $($id:literal)*) => {
        [$((
            $id,
            include_bytes!(concat!("../../assets/", $folder, "/", $id, ".png")).as_slice(),
        )),*]
    };
}

/// By system ID. Tabs without one show their name.
const LOGOS: [(&str, &[u8]); 26] = images!["logos":
    "gamecube" "wii" "wiiu" "ps1" "ps2" "psp" "ps3" "saturn" "dreamcast" "xbox" "xbox360" "nes"
    "snes" "n64" "gb" "gbc" "gba" "nds" "n3ds" "genesis" "atari2600" "atari5200" "atari7800"
    "jaguar" "steam" "epic"
];
/// By the ID in `store::PAGE_ICONS`.
const PAGE_ICONS: [(&str, &[u8]); 8] = images!["page-icons":
    "library" "games" "apps" "work" "star" "music" "film" "code"
];
/// Keep their own colors. The rest are white, to take the tab's text color.
pub(super) const BADGES: [&str; 4] = ["gba", "genesis", "steam", "epic"];
/// Too small or wordless to name the tab, so the name stays beside them.
pub(super) const SYMBOLS: [&str; 4] = ["ps1", "dreamcast", "steam", "epic"];

/// Shared icon column width so symbol-prefixed sidebar labels align vertically.
pub(super) const SYMBOL_SLOT: f32 = 22.;

pub(super) struct Logo {
    pub(super) texture: TextureHandle,
    badge: bool,
    pub(super) symbol: bool,
    height: f32,
    max_width: f32,
}

/// Optical height and width cap for each brand mark so bold compact marks
/// (Wii, N64) never overpower stacked or ultra-wide marks (GameCube, GBA).
fn optical_bounds(id: &str) -> (f32, f32) {
    match id {
        // Symbols paired with text beside them.
        "ps1" | "dreamcast" | "steam" | "epic" => (17., 21.),
        // Bold, compact single-line wordmarks that look huge at 20px.
        "wii" => (14.5, 58.),
        "wiiu" => (15., 76.),
        "nes" | "ps2" | "psp" | "xbox" | "jaguar" => (15.5, 96.),
        // Heavy wide single-line wordmarks.
        "n64" => (13.5, 102.),
        "ps3" | "xbox360" => (14.5, 114.),
        // Stacked two-line emblems that need height to keep both lines legible.
        "gamecube" | "genesis" | "snes" | "atari2600" | "atari5200" | "atari7800" => (19.5, 116.),
        // Ultra-wide single-line marks that need extra horizontal room.
        "gba" | "gbc" | "gb" | "nds" | "n3ds" | "saturn" => (16., 126.),
        _ => (18., 116.),
    }
}

/// Every logo, by the name of its tab.
pub(super) fn load(ctx: &Context) -> HashMap<&'static str, Logo> {
    LOGOS
        .iter()
        .map(|&(id, png)| {
            let (height, max_width) = optical_bounds(id);
            let logo = Logo {
                texture: texture(ctx, id, png),
                badge: BADGES.contains(&id),
                symbol: SYMBOLS.contains(&id),
                height,
                max_width,
            };
            (catalog::system_name(id), logo)
        })
        .collect()
}

/// Every page icon, by ID.
pub(super) fn page_icons(ctx: &Context) -> HashMap<&'static str, Logo> {
    PAGE_ICONS
        .iter()
        .map(|&(id, png)| {
            let logo = Logo {
                texture: texture(ctx, id, png),
                badge: false,
                symbol: true,
                height: 17.,
                max_width: 18.,
            };
            (id, logo)
        })
        .collect()
}

/// High-resolution mipmapped wordmark (4x logical size) so strokes stay crisp
/// at 100%, 125%, 150%, and 200% Windows display scaling.
pub(super) fn wordmark(ctx: &Context) -> TextureHandle {
    let image = image::load_from_memory(include_bytes!(
        "../../../src/assets/branding/Addedami-Pearl.png"
    ))
    .expect("bundled wordmark")
    .to_rgba8();
    let mask = image::GrayImage::from_fn(image.width(), image.height(), |x, y| {
        image::Luma([image.get_pixel(x, y)[3]])
    });
    let mask = image::imageops::resize(&mask, 616, 130, image::imageops::FilterType::Lanczos3);
    let pixels = mask
        .iter()
        .map(|&alpha| Color32::from_rgba_unmultiplied(PEARL.r(), PEARL.g(), PEARL.b(), alpha))
        .collect();
    let options = TextureOptions::LINEAR.with_mipmap_mode(Some(TextureFilter::Linear));
    ctx.load_texture("Addedami", ColorImage::new([616, 130], pixels), options)
}

fn texture(ctx: &Context, id: &str, png: &[u8]) -> TextureHandle {
    let options = TextureOptions::LINEAR.with_mipmap_mode(Some(TextureFilter::Linear));
    ctx.load_texture(id, decode(png), options)
}

fn decode(png: &[u8]) -> ColorImage {
    let image = image::load_from_memory(png)
        .expect("bundled image")
        .to_rgba8();
    ColorImage::from_rgba_unmultiplied([image.width() as usize, image.height() as usize], &image)
}

impl Logo {
    /// Draws the logo at the left of `bounds` (centered inside `SYMBOL_SLOT`
    /// for icon symbols) and returns the painted rect.
    pub(super) fn paint(&self, p: &Painter, bounds: Rect, color: Color32) -> Rect {
        let size = self.texture.size_vec2();
        let max_w = bounds.width().clamp(0., self.max_width);
        let scale = (self.height / size.y).min(max_w / size.x);
        let drawn = size * scale;
        let rect = Align2::LEFT_CENTER.anchor_size(bounds.left_center(), drawn);
        let rect = theme::snap_rect(p, rect);
        let tint = if self.badge { Color32::WHITE } else { color };
        let uv = Rect::from_min_max(Pos2::ZERO, pos2(1., 1.));
        p.image(self.texture.id(), rect, uv, tint);
        rect
    }
}
