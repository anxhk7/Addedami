//! The wordmark and the icons of sidebar tabs.
use super::*;

macro_rules! images {
    ($folder:literal: $($id:literal)*) => {
        [$((
            $id,
            include_bytes!(concat!("../../assets/", $folder, "/", $id, ".png")).as_slice(),
        )),*]
    };
}

/// By the ID in `store::PAGE_ICONS`.
const PAGE_ICONS: [(&str, &[u8]); 8] = images!["page-icons":
    "library" "games" "apps" "work" "star" "music" "film" "code"
];

/// Width of the sidebar's icon column, so every tab's name starts at one margin.
pub(super) const ICON_SLOT: f32 = 22.;

pub(super) struct Icon {
    pub(super) texture: TextureHandle,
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
