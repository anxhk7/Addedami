//! The wordmark, console and store logos for the library header, and the
//! icons of sidebar tabs.
use super::*;

macro_rules! images {
    ($folder:literal: $($id:literal)*) => {
        [$((
            $id,
            include_bytes!(concat!("../../assets/", $folder, "/", $id, ".png")).as_slice(),
        )),*]
    };
}

/// By system ID. Sources without one show their name.
const LOGOS: [(&str, &[u8]); 29] = images!["logos":
    "gamecube" "wii" "wiiu" "ps1" "ps2" "psp" "ps3" "saturn" "dreamcast" "xbox" "xbox360" "nes"
    "snes" "n64" "gb" "gbc" "gba" "nds" "n3ds" "genesis" "atari2600" "atari5200" "atari7800"
    "jaguar" "steam" "epic" "gog" "riot" "microsoft"
];
/// Keep their own colors. The rest are white, to take the text color.
pub(super) const BADGES: [&str; 4] = ["gba", "genesis", "epic", "microsoft"];

/// By the ID in `store::PAGE_ICONS`.
const PAGE_ICONS: [(&str, &[u8]); 8] = images!["page-icons":
    "library" "games" "apps" "work" "star" "music" "film" "code"
];

/// Sidebar icon for Settings, kept outside `store::PAGE_ICONS`.
const SETTINGS_ICON: &[u8] = include_bytes!("../../assets/page-icons/settings.png");

/// Width of the sidebar's icon column, so names beside icons start at one margin.
pub(super) const ICON_SLOT: f32 = 22.;

pub(super) struct Icon {
    pub(super) texture: TextureHandle,
}

pub(super) struct Logo {
    pub(super) texture: TextureHandle,
    badge: bool,
    height: f32,
    max_width: f32,
}

/// Height and width cap per point of the title they stand in for, so bold
/// compact marks (Wii, N64) don't overpower stacked or very wide ones
/// (GameCube, GBA).
fn optical_bounds(id: &str) -> (f32, f32) {
    let (height, width) = match id {
        // A tall badge whose "GAMES" is small.
        "epic" => (20.5, 30.),
        // Badge and lettering side by side, so it's wide.
        "nes" => (21., 220.),
        "wii" => (14.5, 58.),
        "wiiu" => (15., 76.),
        "ps1" | "ps2" | "psp" | "xbox" | "jaguar" => (15.5, 96.),
        "n64" => (13.5, 102.),
        "ps3" | "xbox360" => (14.5, 114.),
        // Two lines, which need height to stay legible.
        "gamecube" | "genesis" | "snes" | "atari2600" | "atari5200" | "atari7800" | "gog"
        | "riot" => (19.5, 116.),
        "gba" | "gbc" | "gb" | "nds" | "n3ds" | "saturn" => (16., 126.),
        _ => (18., 116.),
    };
    // Tuned for 14.5pt.
    (height / 14.5, width / 14.5)
}

/// Every logo, by the name of its source.
pub(super) fn load(ctx: &Context) -> HashMap<&'static str, Logo> {
    LOGOS
        .iter()
        .map(|&(id, png)| {
            let (height, max_width) = optical_bounds(id);
            let logo = Logo {
                texture: texture(ctx, id, png),
                badge: BADGES.contains(&id),
                height,
                max_width,
            };
            (catalog::system_name(id), logo)
        })
        .collect()
}

/// Every page icon, by ID.
pub(super) fn page_icons(ctx: &Context) -> HashMap<&'static str, Icon> {
    PAGE_ICONS
        .iter()
        .map(|&(id, png)| {
            (
                id,
                Icon {
                    texture: texture(ctx, id, png),
                },
            )
        })
        .collect()
}

pub(super) fn settings_icon(ctx: &Context) -> Icon {
    Icon {
        texture: texture(ctx, "settings", SETTINGS_ICON),
    }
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
        .map(|&alpha| Color32::from_rgba_unmultiplied(255, 255, 255, alpha))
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

impl Icon {
    /// Draws the icon at the left of `bounds`, in `color`.
    pub(super) fn paint(&self, p: &Painter, bounds: Rect, color: Color32) {
        let size = self.texture.size_vec2();
        let scale = (17. / size.y).min(bounds.width().clamp(0., 18.) / size.x);
        let rect = Align2::LEFT_CENTER.anchor_size(bounds.left_center(), size * scale);
        let uv = Rect::from_min_max(Pos2::ZERO, pos2(1., 1.));
        p.image(self.texture.id(), theme::snap_rect(p, rect), uv, color);
    }
}

impl Logo {
    /// Draws the logo at the left of `bounds`, sized to stand in for `text_size`
    /// text.
    pub(super) fn paint(&self, p: &Painter, bounds: Rect, color: Color32, text_size: f32) {
        let size = self.texture.size_vec2();
        let max_width = bounds.width().clamp(0., self.max_width * text_size);
        let scale = (self.height * text_size / size.y).min(max_width / size.x);
        let rect = Align2::LEFT_CENTER.anchor_size(bounds.left_center(), size * scale);
        let rect = theme::snap_rect(p, rect);
        let tint = if self.badge { Color32::WHITE } else { color };
        let uv = Rect::from_min_max(Pos2::ZERO, pos2(1., 1.));
        p.image(self.texture.id(), rect, uv, tint);
    }
}
