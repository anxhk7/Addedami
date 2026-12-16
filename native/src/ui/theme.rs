//! The app's colors, all derived from the accent the user picks.
use super::{PEARL, carousel};
use crate::store::NAVY;
use eframe::egui::*;
use std::cell::Cell;

/// Each accent as its chip names it.
pub(super) const PRESETS: [(&str, [u8; 3]); 6] = [
    ("Navy", NAVY),
    ("Aqua", [0x16, 0x83, 0xc0]),
    ("Leaf", [0x3a, 0x8a, 0x2c]),
    ("Ember", [0xcf, 0x5a, 0x17]),
    ("Orchid", [0x9b, 0x3f, 0xa8]),
    ("Graphite", [0x4b, 0x55, 0x63]),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Colors {
    pub canvas: Color32,
    pub panel: Color32,
    pub surface: Color32,
    pub muted: Color32,
    /// Marks what is selected, focused or ready.
    pub glow: Color32,
    pub button: Color32,
    pub hovered: Color32,
    hovered_fill: Color32,
    pub selected: Color32,
    pub outline: Color32,
}

/// The brand's look. Other accents keep its lightness, so text stays readable.
const BRAND: Colors = Colors {
    canvas: Color32::from_rgb(10, 23, 42),
    panel: Color32::from_rgb(16, 36, 64),
    surface: Color32::from_rgb(26, 48, 76),
    muted: Color32::from_rgb(154, 178, 205),
    glow: Color32::from_rgb(125, 231, 206),
    button: Color32::from_rgb(34, 58, 89),
    hovered: Color32::from_rgb(45, 80, 111),
    hovered_fill: Color32::from_rgb(43, 75, 105),
    selected: Color32::from_rgb(31, 104, 120),
    outline: Color32::from_rgb(48, 74, 100),
};

thread_local! {
    // Painting happens on one thread, and each test has its own.
    static COLORS: Cell<Colors> = const { Cell::new(BRAND) };
}

pub(super) fn colors() -> Colors {
    COLORS.get()
}

pub(super) const WARNING: Color32 = Color32::from_rgb(255, 168, 157);

pub(super) fn dialog<T>(
    ctx: &Context,
    name: &str,
    contents: impl FnOnce(&mut Ui) -> T,
) -> ModalResponse<T> {
    Modal::new(Id::new(name))
        .frame(Frame::window(&ctx.style()).inner_margin(18))
        .backdrop_color(Color32::from_black_alpha(148))
        .show(ctx, |ui| {
            // Keep the scrollbar off long file paths and the ends of arguments.
            ui.spacing_mut().scroll.floating_allocated_width = 14.;
            contents(ui)
        })
}

pub(super) fn primary(label: &str) -> impl Widget {
    let label = RichText::new(label).color(colors().canvas);
    move |ui: &mut Ui| {
        let response = ui.add(Button::new(label).fill(colors().glow));
        if response.hovered() || response.has_focus() || response.is_pointer_button_down_on() {
            let stroke = if response.is_pointer_button_down_on() {
                Stroke::new(3_f32, colors().canvas)
            } else {
                Stroke::new(1.5_f32, PEARL)
            };
            ui.painter()
                .rect_stroke(response.rect.expand(2.), 8, stroke, StrokeKind::Inside);
        }
        response
    }
}

pub(super) fn menu(ui: &mut Ui) {
    ui.spacing_mut().button_padding = vec2(8., 5.);
    ui.spacing_mut().item_spacing.y = 3.;
    ui.spacing_mut().interact_size.y = 28.;
}

pub(super) fn notice(ui: &mut Ui, text: &str, color: Color32) -> bool {
    ui.horizontal_wrapped(|ui| {
        ui.set_row_height(28.);
        ui.colored_label(color, text);
        ui.add(Button::new(RichText::new("Dismiss").size(13.)).min_size(vec2(72., 28.)))
            .clicked()
    })
    .inner
}

pub(super) fn destructive(label: &str) -> Button<'static> {
    Button::new(RichText::new(label).color(WARNING)).fill(Color32::from_rgb(76, 37, 48))
}

pub(super) fn apply(ctx: &Context, accent: [u8; 3]) {
    let colors = derive(accent);
    COLORS.set(colors);
    ctx.all_styles_mut(|style| {
        style.animation_time = if carousel::animations_enabled() {
            0.09
        } else {
            0.
        };
        style.spacing.window_margin = Margin::same(14);
        style.spacing.button_padding = vec2(12., 8.);
        style.spacing.item_spacing = vec2(10., 8.);
        for kind in [TextStyle::Body, TextStyle::Button] {
            style.text_styles.insert(kind, FontId::proportional(15.));
        }
        style.spacing.menu_margin = Margin::same(6);
        style.spacing.scroll.dormant_handle_opacity = 0.55;
        style.spacing.scroll.floating_width = 4.;
        style.spacing.scroll.handle_min_length = 26.;
        style
            .text_styles
            .insert(TextStyle::Heading, FontId::proportional(21.));
        let visuals = &mut style.visuals;
        *visuals = Visuals::dark();
        visuals.override_text_color = Some(PEARL);
        visuals.weak_text_color = Some(colors.muted);
        visuals.window_corner_radius = 10.into();
        visuals.menu_corner_radius = 7.into();
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1_f32, colors.outline);
        for widget in [
            &mut visuals.widgets.inactive,
            &mut visuals.widgets.hovered,
            &mut visuals.widgets.active,
            &mut visuals.widgets.open,
        ] {
            widget.corner_radius = 6.into();
            widget.expansion = 0.;
        }
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.5_f32, colors.glow);
        visuals.widgets.active.bg_stroke = Stroke::new(2_f32, PEARL);
        visuals.widgets.active.bg_fill = colors.selected;
        visuals.widgets.active.weak_bg_fill = colors.selected;
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.5_f32, colors.muted);
        visuals.widgets.inactive.bg_fill = colors.surface;
        visuals.widgets.inactive.weak_bg_fill = colors.button;
        visuals.widgets.hovered.weak_bg_fill = colors.hovered;
        visuals.widgets.hovered.bg_fill = colors.hovered_fill;
        visuals.extreme_bg_color = colors.surface;
        visuals.selection.bg_fill = colors.selected;
        visuals.selection.stroke = Stroke::new(1.5_f32, colors.glow);
        visuals.text_cursor.stroke = Stroke::new(1.5_f32, colors.glow);
        visuals.window_fill = colors.panel;
        visuals.widgets.open.bg_fill = colors.surface;
        visuals.widgets.open.weak_bg_fill = colors.surface;
        visuals.window_stroke = Stroke::new(1_f32, colors.outline);
    });
}

fn derive(accent: [u8; 3]) -> Colors {
    if accent == NAVY {
        return BRAND;
    }
    let [_, a, b] = oklab(accent);
    let [_, navy_a, navy_b] = oklab(NAVY);
    let (chroma, hue) = (a.hypot(b), b.atan2(a));
    // A gray accent gives grays.
    let strength = (chroma / navy_a.hypot(navy_b)).min(1.);
    let tint = |brand: Color32| {
        let [light, a, b] = oklab([brand.r(), brand.g(), brand.b()]);
        let chroma = a.hypot(b) * strength;
        rgb([light, chroma * hue.cos(), chroma * hue.sin()])
    };
    Colors {
        canvas: tint(BRAND.canvas),
        panel: tint(BRAND.panel),
        surface: tint(BRAND.surface),
        muted: tint(BRAND.muted),
        glow: tint(BRAND.glow),
        button: tint(BRAND.button),
        hovered: tint(BRAND.hovered),
        hovered_fill: tint(BRAND.hovered_fill),
        selected: tint(BRAND.selected),
        outline: tint(BRAND.outline),
    }
}

// Oklab, where equal lightness looks equally light in every hue.
// https://bottosson.github.io/posts/oklab/
fn oklab(color: [u8; 3]) -> [f32; 3] {
    let [r, g, b] = color.map(ecolor::linear_f32_from_gamma_u8);
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

fn rgb([light, a, b]: [f32; 3]) -> Color32 {
    let l = (light + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
    let m = (light - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
    let s = (light - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
    let [r, g, b] = [
        4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
        -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s,
        -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
    ]
    .map(ecolor::gamma_u8_from_linear_f32);
    Color32::from_rgb(r, g, b)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contrast(a: Color32, b: Color32) -> f32 {
        let light = |c: Color32| {
            let [r, g, b] = [c.r(), c.g(), c.b()].map(ecolor::linear_f32_from_gamma_u8);
            0.2126 * r + 0.7152 * g + 0.0722 * b + 0.05
        };
        let (a, b) = (light(a), light(b));
        a.max(b) / a.min(b)
    }

    #[test]
    fn text_is_readable_with_any_accent() {
        let steps = || (0..=255).step_by(15);
        for r in steps() {
            for g in steps() {
                for b in steps() {
                    let c = derive([r, g, b]);
                    let pairs = [
                        (WARNING, c.panel),
                        (WARNING, c.canvas),
                        (PEARL, c.hovered),
                        (PEARL, c.selected),
                        (PEARL, c.surface),
                        (c.muted, c.surface),
                        (c.muted, c.button),
                        (c.glow, c.surface),
                        (c.canvas, c.glow),
                    ];
                    for (text, behind) in pairs {
                        let found = contrast(text, behind);
                        assert!(found >= 4.5, "{found} {text:?} {behind:?} [{r},{g},{b}]");
                    }
                }
            }
        }
    }

    #[test]
    fn navy_is_the_brand_and_gray_gives_grays() {
        assert_eq!(derive(NAVY), BRAND);
        let gray = derive([128; 3]);
        for c in [gray.panel, gray.muted, gray.glow] {
            assert!(c.r().abs_diff(c.g()) <= 1 && c.g().abs_diff(c.b()) <= 1);
        }
    }
}
