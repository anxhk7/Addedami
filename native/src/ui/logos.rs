//! Console and store logos, which stand in for names in the sidebar.
use super::*;

macro_rules! logos {
    ($($id:literal)*) => {
        [$(($id, include_bytes!(concat!("../../assets/logos/", $id, ".png")).as_slice())),*]
    };
}

/// By system ID. Tabs without one show their name.
const LOGOS: [(&str, &[u8]); 26] = logos![
    "gamecube" "wii" "wiiu" "ps1" "ps2" "psp" "ps3" "saturn" "dreamcast" "xbox" "xbox360" "nes"
    "snes" "n64" "gb" "gbc" "gba" "nds" "n3ds" "genesis" "atari2600" "atari5200" "atari7800"
    "jaguar" "steam" "epic"
];
/// Keep their own colors. The rest are white, to take the tab's text color.
pub(super) const BADGES: [&str; 4] = ["gba", "genesis", "steam", "epic"];
/// Too small or wordless to name the tab, so the name stays beside them.
pub(super) const SYMBOLS: [&str; 4] = ["ps1", "dreamcast", "steam", "epic"];

const HEIGHT: f32 = 20.;
const MAX_WIDTH: f32 = 118.;

pub(super) struct Logo {
    pub(super) texture: TextureHandle,
    badge: bool,
    pub(super) symbol: bool,
}

/// Every logo, by the name of its tab.
pub(super) fn load(ctx: &Context) -> HashMap<&'static str, Logo> {
    // The files are three times the size shown, so they are shrunk smoothly.
    let options = TextureOptions::LINEAR.with_mipmap_mode(Some(TextureFilter::Linear));
    LOGOS
        .iter()
        .map(|&(id, png)| {
            let logo = Logo {
                texture: ctx.load_texture(id, decode(png), options),
                badge: BADGES.contains(&id),
                symbol: SYMBOLS.contains(&id),
            };
            (catalog::system_name(id), logo)
        })
        .collect()
}

pub(super) fn decode(png: &[u8]) -> ColorImage {
    let image = image::load_from_memory(png)
        .expect("bundled image")
        .to_rgba8();
    ColorImage::from_rgba_unmultiplied([image.width() as usize, image.height() as usize], &image)
}

impl Logo {
    /// Draws it at the left of `bounds` and returns where.
    pub(super) fn paint(&self, p: &Painter, bounds: Rect, color: Color32) -> Rect {
        let size = self.texture.size_vec2();
        let scale = (HEIGHT / size.y).min(bounds.width().clamp(0., MAX_WIDTH) / size.x);
        let rect = Align2::LEFT_CENTER.anchor_size(bounds.left_center(), size * scale);
        let tint = if self.badge { Color32::WHITE } else { color };
        let uv = Rect::from_min_max(Pos2::ZERO, pos2(1., 1.));
        p.image(self.texture.id(), rect, uv, tint);
        rect
    }
}
