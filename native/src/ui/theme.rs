//! The app's colors, native Windows typography, and atmospheric Aero-glass
//! surface helpers, all derived from the accent the user picks.
use super::PEARL;
use crate::store::{Appearance, NAVY};
use eframe::egui::epaint::{Mesh, Vertex};
use eframe::egui::*;
use std::{cell::Cell, path::PathBuf, sync::OnceLock};

/// Each accent as its chip names it.
pub(super) const PRESETS: [(&str, [u8; 3]); 6] = [
    ("Navy", NAVY),
    ("Aqua", [0x16, 0x83, 0xc0]),
    ("Leaf", [0x3a, 0x8a, 0x2c]),
    ("Ember", [0xcf, 0x5a, 0x17]),
    ("Orchid", [0x9b, 0x3f, 0xa8]),
    ("Graphite", [0x4b, 0x55, 0x63]),
];

/// The check mark the menus show on a current choice, drawn to fit `rect`.
pub(super) fn paint_check(p: &Painter, rect: Rect, color: Color32) {
    // Lucide's check, on its 24-unit grid.
    let at = |x: f32, y: f32| rect.min + rect.size() * vec2(x, y) / 24.;
    let points = vec![at(20., 6.), at(9., 17.), at(4., 12.)];
    p.add(Shape::line(points, Stroke::new(rect.width() / 9., color)));
}

pub(super) fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}

pub(super) fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

/// Snap a rectangle to physical device pixels so crisp 1px rims and textures
/// stay sharp at 100%, 125%, 150%, and 200% Windows display scaling.
pub(super) fn snap_rect(p: &Painter, rect: Rect) -> Rect {
    let ppp = p.pixels_per_point();
    Rect::from_min_max(
        pos2(
            (rect.min.x * ppp).round() / ppp,
            (rect.min.y * ppp).round() / ppp,
        ),
        pos2(
            (rect.max.x * ppp).round() / ppp,
            (rect.max.y * ppp).round() / ppp,
        ),
    )
}

pub(super) fn snap_pos(p: &Painter, pos: Pos2) -> Pos2 {
    let ppp = p.pixels_per_point();
    pos2((pos.x * ppp).round() / ppp, (pos.y * ppp).round() / ppp)
}

/// Snap a vector size to physical device pixels independently of position so
/// translating elements (e.g. hover lift) never jitter by 1 physical pixel.
pub(super) fn snap_size(p: &Painter, size: Vec2) -> Vec2 {
    let ppp = p.pixels_per_point();
    vec2((size.x * ppp).round() / ppp, (size.y * ppp).round() / ppp)
}

pub(super) fn install_fonts(ctx: &Context) {
    ctx.set_fonts(load_system_fonts().clone());
}

fn load_system_fonts() -> &'static FontDefinitions {
    static FONTS: OnceLock<FontDefinitions> = OnceLock::new();
    FONTS.get_or_init(|| {
        let mut defs = FontDefinitions::default();
        let windir = std::env::var_os("WINDIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        let fonts_dir = windir.join("Fonts");

        let mut add_font = |key: &str, file: &str| -> bool {
            let path = fonts_dir.join(file);
            if let Ok(bytes) = std::fs::read(path) {
                defs.font_data
                    .insert(key.to_owned(), FontData::from_owned(bytes).into());
                true
            } else {
                false
            }
        };

        let has_reg = add_font("segoe_ui", "segoeui.ttf");
        let has_semi = add_font("segoe_ui_semibold", "seguisb.ttf");
        let has_bold = add_font("segoe_ui_bold", "segoeuib.ttf");
        let has_sym = add_font("segoe_ui_symbol", "seguisym.ttf");

        let base_fallbacks = defs
            .families
            .get(&FontFamily::Proportional)
            .cloned()
            .unwrap_or_default();

        let mut regular_chain = Vec::new();
        if has_reg {
            regular_chain.push("segoe_ui".to_owned());
        }
        if has_sym {
            regular_chain.push("segoe_ui_symbol".to_owned());
        }
        regular_chain.extend(base_fallbacks.iter().cloned());
        defs.families
            .insert(FontFamily::Proportional, regular_chain.clone());

        let mut semi_chain = Vec::new();
        if has_semi {
            semi_chain.push("segoe_ui_semibold".to_owned());
        }
        semi_chain.extend(regular_chain.iter().cloned());
        defs.families
            .insert(FontFamily::Name("semibold".into()), semi_chain);

        let mut bold_chain = Vec::new();
        if has_bold {
            bold_chain.push("segoe_ui_bold".to_owned());
        } else if has_semi {
            bold_chain.push("segoe_ui_semibold".to_owned());
        }
        bold_chain.extend(regular_chain);
        defs.families
            .insert(FontFamily::Name("bold".into()), bold_chain);

        defs
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Colors {
    pub canvas: Color32,
    pub canvas_top: Color32,
    pub canvas_bottom: Color32,
    pub panel: Color32,
    pub panel_top: Color32,
    pub panel_bottom: Color32,
    pub surface: Color32,
    pub surface_deep: Color32,
    pub muted: Color32,
    /// The app accent: focus, selection and the current choice in a set.
    pub glow: Color32,
    /// Primary buttons: the accent, calmed so a vivid one is not neon.
    pub accent: Color32,
    /// Text on `accent`.
    pub on_accent: Color32,
    pub button: Color32,
    pub hovered: Color32,
    hovered_fill: Color32,
    pub selected: Color32,
    pub outline: Color32,
    pub glass_edge: Color32,
    pub ambient: Color32,
    pub text: Color32,
    /// Errors and actions that destroy something.
    pub warning: Color32,
    pub warning_fill: Color32,
    pub danger_fill: Color32,
    /// Something finished. Not tinted by the accent, like the warnings.
    pub success: Color32,
    /// Something needs a look but nothing failed.
    pub caution: Color32,
}

/// The brand's look ("Midnight Aero Shelf"): deep twilight sapphire surfaces
/// with restrained chroma so game artwork glows, paired with luminous Aero
/// Ice-Cyan accents and pearl highlights.
const BRAND: Colors = Colors {
    canvas: Color32::from_rgb(9, 18, 34),
    canvas_top: Color32::from_rgb(14, 28, 52),
    canvas_bottom: Color32::from_rgb(6, 13, 25),
    panel: Color32::from_rgb(13, 26, 47),
    panel_top: Color32::from_rgb(17, 34, 60),
    panel_bottom: Color32::from_rgb(9, 19, 36),
    surface: Color32::from_rgb(22, 40, 68),
    surface_deep: Color32::from_rgb(12, 24, 43),
    muted: Color32::from_rgb(156, 179, 208),
    glow: Color32::from_rgb(118, 218, 255),
    accent: Color32::from_rgb(98, 186, 222),
    on_accent: Color32::from_rgb(9, 18, 34),
    button: Color32::from_rgb(28, 50, 82),
    hovered: Color32::from_rgb(38, 69, 108),
    hovered_fill: Color32::from_rgb(35, 63, 98),
    selected: Color32::from_rgb(25, 86, 128),
    outline: Color32::from_rgb(44, 71, 106),
    glass_edge: Color32::from_rgb(92, 136, 186),
    ambient: Color32::from_rgb(32, 88, 148),
    text: PEARL,
    warning: Color32::from_rgb(255, 168, 157),
    warning_fill: Color32::from_rgb(54, 24, 34),
    danger_fill: Color32::from_rgb(76, 32, 44),
    success: Color32::from_rgb(122, 214, 160),
    caution: Color32::from_rgb(244, 196, 104),
};

const LIGHT: Colors = Colors {
    canvas: Color32::from_rgb(246, 245, 240),
    canvas_top: Color32::from_rgb(250, 249, 245),
    canvas_bottom: Color32::from_rgb(236, 234, 226),
    panel: Color32::from_rgb(238, 237, 231),
    panel_top: Color32::from_rgb(244, 243, 238),
    panel_bottom: Color32::from_rgb(230, 228, 220),
    surface: Color32::from_rgb(252, 251, 248),
    surface_deep: Color32::from_rgb(232, 230, 223),
    muted: Color32::from_rgb(78, 92, 112),
    glow: Color32::from_rgb(0, 95, 141),
    accent: Color32::from_rgb(0, 95, 141),
    on_accent: PEARL,
    button: Color32::from_rgb(229, 232, 236),
    hovered: Color32::from_rgb(214, 222, 232),
    hovered_fill: Color32::from_rgb(220, 227, 236),
    selected: Color32::from_rgb(196, 220, 240),
    outline: Color32::from_rgb(196, 201, 208),
    glass_edge: Color32::from_rgb(170, 182, 198),
    ambient: Color32::from_rgb(150, 190, 230),
    text: Color32::from_rgb(NAVY[0], NAVY[1], NAVY[2]),
    warning: Color32::from_rgb(176, 32, 40),
    warning_fill: Color32::from_rgb(252, 236, 236),
    danger_fill: Color32::from_rgb(250, 228, 228),
    success: Color32::from_rgb(22, 116, 60),
    caution: Color32::from_rgb(150, 88, 0),
};

thread_local! {
    // Painting happens on one thread, and each test has its own.
    static COLORS: Cell<Colors> = const { Cell::new(BRAND) };
    static PALETTES: Cell<(Colors, Colors)> = const { Cell::new((BRAND, LIGHT)) };
}

pub(super) fn colors() -> Colors {
    COLORS.get()
}

pub(super) fn sync(ctx: &Context) {
    let (dark, light) = PALETTES.get();
    COLORS.set(match ctx.theme() {
        Theme::Dark => dark,
        Theme::Light => light,
    });
}

pub(super) const FAVORITE_GOLD: Color32 = Color32::from_rgb(248, 204, 92);
/// Strip kept clear at the right of a list for the widest floating scroll bar
/// (10), always, so nothing moves when the bar appears.
pub(super) const SCROLL_GUTTER: f32 = 14.;

/// Hardware-interpolated vertical gradient quad.
pub(super) fn paint_vertical_gradient(p: &Painter, rect: Rect, top: Color32, bottom: Color32) {
    if rect.width() <= 0. || rect.height() <= 0. {
        return;
    }
    let mut mesh = Mesh::default();
    mesh.vertices.push(Vertex {
        pos: rect.left_top(),
        uv: Pos2::ZERO,
        color: top,
    });
    mesh.vertices.push(Vertex {
        pos: rect.right_top(),
        uv: Pos2::ZERO,
        color: top,
    });
    mesh.vertices.push(Vertex {
        pos: rect.right_bottom(),
        uv: Pos2::ZERO,
        color: bottom,
    });
    mesh.vertices.push(Vertex {
        pos: rect.left_bottom(),
        uv: Pos2::ZERO,
        color: bottom,
    });
    mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
    p.add(Shape::mesh(mesh));
}

/// Soft radial ambient spotlight using a hardware-interpolated triangle fan.
pub(super) fn paint_radial_glow(
    p: &Painter,
    center: Pos2,
    radius_x: f32,
    radius_y: f32,
    inner: Color32,
) {
    if radius_x <= 0. || radius_y <= 0. || inner.a() == 0 {
        return;
    }
    const SEGMENTS: usize = 32;
    let mut mesh = Mesh::default();
    mesh.vertices.push(Vertex {
        pos: center,
        uv: Pos2::ZERO,
        color: inner,
    });
    for i in 0..=SEGMENTS {
        let angle = (i as f32 / SEGMENTS as f32) * std::f32::consts::TAU;
        mesh.vertices.push(Vertex {
            pos: pos2(
                center.x + angle.cos() * radius_x,
                center.y + angle.sin() * radius_y,
            ),
            uv: Pos2::ZERO,
            color: Color32::TRANSPARENT,
        });
    }
    for i in 1..=SEGMENTS as u32 {
        mesh.indices.extend_from_slice(&[0, i, i + 1]);
    }
    p.add(Shape::mesh(mesh));
}

/// Subtle Frutiger Aero split-gloss sheen across the upper half of a surface.
pub(super) fn paint_aero_sheen(p: &Painter, rect: Rect, radius: f32, alpha: u8) {
    if rect.height() < 6. || alpha == 0 {
        return;
    }
    let half = Rect::from_min_max(
        rect.min,
        pos2(rect.right(), rect.top() + rect.height() * 0.48),
    );
    // The whole rounded shape cut to its top half: a half-height shape of its
    // own would have its corners clamped smaller and poke out of the outline.
    let r = radius.round().clamp(0., 255.) as u8;
    p.with_clip_rect(half)
        .rect_filled(rect, r, Color32::from_white_alpha(alpha));
    let inset = (radius * 0.65).min(rect.width() * 0.25);
    p.hline(
        (rect.left() + inset)..=(rect.right() - inset),
        rect.top() + 1.,
        Stroke::new(
            1_f32,
            Color32::from_white_alpha(alpha.saturating_mul(2).min(78)),
        ),
    );
}

/// Soft layered contact shadow beneath physical box art or floating chrome.
pub(super) fn paint_soft_shadow(p: &Painter, rect: Rect, radius: f32, lift: f32) {
    for (spread, dy, alpha) in [
        // Light enough that a cover sits on the page, not on a grey tray.
        (0.5 + lift * 0.4, 2.0 + lift * 1.1, 36u8),
        (3.0 + lift * 0.9, 5.0 + lift * 1.8, 16u8),
        (6.0 + lift * 1.4, 9.0 + lift * 2.4, 7u8),
    ] {
        let shadow = rect.expand(spread).translate(vec2(0., dy));
        p.rect_filled(
            shadow,
            radius + spread * 0.5,
            Color32::from_black_alpha(alpha),
        );
    }
}

/// Translucent recessed section card used inside Settings and detail dialogs.
pub(super) fn section_card<T>(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> T) -> T {
    let c = colors();
    Frame::new()
        .fill(c.surface_deep.gamma_multiply(0.92))
        .stroke(Stroke::new(1_f32, c.outline.gamma_multiply(0.65)))
        .corner_radius(10)
        .inner_margin(Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            add_contents(ui)
        })
        .inner
}

/// Subtle inset container for file paths, commands, and metadata readouts.
pub(super) fn inset_box<T>(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> T) -> T {
    let c = colors();
    Frame::new()
        .fill(c.surface_deep)
        .stroke(Stroke::new(1_f32, c.outline.gamma_multiply(0.75)))
        .corner_radius(8)
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            add_contents(ui)
        })
        .inner
}

pub(super) fn dialog<T>(
    ctx: &Context,
    name: &str,
    contents: impl FnOnce(&mut Ui) -> T,
) -> ModalResponse<T> {
    let c = colors();
    Modal::new(Id::new(name))
        .frame(
            Frame::window(&ctx.style())
                .fill(c.panel)
                .stroke(Stroke::new(1_f32, c.glass_edge.gamma_multiply(0.55)))
                .corner_radius(13)
                .inner_margin(20),
        )
        .backdrop_color(Color32::from_black_alpha(168))
        .show(ctx, |ui| {
            let rect = ui.max_rect().expand(20.);
            ui.painter().hline(
                (rect.left() + 14.)..=(rect.right() - 14.),
                rect.top() + 1.,
                Stroke::new(1_f32, Color32::from_white_alpha(40)),
            );
            // Keep the scrollbar off long file paths and the ends of arguments.
            ui.spacing_mut().scroll.floating_allocated_width = 14.;
            contents(ui)
        })
}

/// A dialog's buttons in Windows 11 order: at the right, the action first
/// and Cancel or Close last. `add` adds them from the right, so Cancel first.
pub(super) fn footer<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.add_space(8.);
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), add)
            .inner
    })
    .inner
}

pub(super) fn primary(label: &str) -> impl Widget {
    let label = RichText::new(label)
        .font(semibold(14.))
        .color(colors().on_accent);
    move |ui: &mut Ui| {
        let c = colors();
        // Hover and press shade the fill before it is painted, as on Windows.
        let id = ui.next_auto_id();
        let state = ui.ctx().read_response(id);
        let fill = match state {
            Some(r) if r.is_pointer_button_down_on() => c.accent.lerp_to_gamma(c.on_accent, 0.18),
            Some(r) if r.hovered() => c.accent.lerp_to_gamma(c.text, 0.12),
            _ => c.accent,
        };
        let response = ui.add(
            Button::new(label)
                .fill(fill)
                .stroke(Stroke::new(
                    1_f32,
                    c.accent.lerp_to_gamma(c.on_accent, 0.12),
                ))
                .corner_radius(8),
        );
        // Focus is the accent ring everywhere: menus, bar, cards, Settings.
        if response.has_focus() {
            ui.painter().rect_stroke(
                response.rect.expand(3.),
                10,
                Stroke::new(2_f32, c.glow),
                StrokeKind::Inside,
            );
        }
        response
    }
}

pub(super) fn menu(ui: &mut Ui) {
    ui.spacing_mut().button_padding = vec2(10., 6.);
    ui.spacing_mut().item_spacing.y = 2.;
    ui.spacing_mut().interact_size.y = 30.;
}

pub(super) fn destructive(label: &str) -> Button<'static> {
    let c = colors();
    Button::new(RichText::new(label).font(semibold(14.)).color(c.warning))
        .fill(c.danger_fill)
        .stroke(Stroke::new(1_f32, c.warning.gamma_multiply(0.38)))
        .corner_radius(8)
}

pub(super) fn apply(ctx: &Context, accent: [u8; 3], appearance: Appearance) {
    let dark = derive(accent, false);
    let light = derive(accent, true);
    PALETTES.set((dark, light));
    ctx.style_mut_of(Theme::Dark, |style| {
        apply_style(style, dark, Visuals::dark());
    });
    ctx.style_mut_of(Theme::Light, |style| {
        apply_style(style, light, Visuals::light());
    });
    ctx.set_theme(match appearance {
        Appearance::Dark => ThemePreference::Dark,
        Appearance::Light => ThemePreference::Light,
        Appearance::System => ThemePreference::System,
    });
    ctx.send_viewport_cmd(ViewportCommand::SetTheme(match appearance {
        Appearance::Dark => SystemTheme::Dark,
        Appearance::Light => SystemTheme::Light,
        Appearance::System => SystemTheme::SystemDefault,
    }));
    sync(ctx);
}

fn apply_style(style: &mut Style, colors: Colors, base: Visuals) {
    style.spacing.window_margin = Margin::same(16);
    style.spacing.button_padding = vec2(13., 8.);
    style.spacing.item_spacing = vec2(10., 8.);
    style
        .text_styles
        .insert(TextStyle::Body, FontId::proportional(14.5));
    style.text_styles.insert(TextStyle::Button, semibold(14.));
    style.text_styles.insert(TextStyle::Heading, semibold(20.));
    style
        .text_styles
        .insert(TextStyle::Small, FontId::proportional(12.5));
    // Windows 11 menus: a 4 px inset and 8 px corners.
    style.spacing.menu_margin = Margin::same(4);
    style.spacing.scroll.dormant_handle_opacity = 0.45;
    style.spacing.scroll.floating_width = 5.;
    style.spacing.scroll.handle_min_length = 28.;
    let visuals = &mut style.visuals;
    *visuals = base;
    visuals.override_text_color = Some(colors.text);
    visuals.weak_text_color = Some(colors.muted);
    visuals.window_corner_radius = 12.into();
    visuals.menu_corner_radius = 8.into();
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1_f32, colors.outline);
    for widget in [
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widget.corner_radius = 8.into();
        widget.expansion = 0.;
    }
    // Hover is a fill change, as on Windows; the accent ring means focus.
    visuals.widgets.hovered.bg_stroke =
        Stroke::new(1_f32, colors.outline.lerp_to_gamma(colors.text, 0.3));
    visuals.widgets.active.bg_stroke = Stroke::new(1.5_f32, colors.text);
    visuals.widgets.active.bg_fill = colors.selected;
    visuals.widgets.active.weak_bg_fill = colors.selected;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.5_f32, colors.muted);
    visuals.widgets.inactive.bg_fill = colors.surface;
    visuals.widgets.inactive.weak_bg_fill = colors.surface;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1_f32, colors.outline);
    visuals.hyperlink_color = colors.glow;
    visuals.widgets.hovered.weak_bg_fill = colors.hovered;
    visuals.widgets.hovered.bg_fill = colors.hovered_fill;
    visuals.extreme_bg_color = colors.surface_deep;
    visuals.selection.bg_fill = colors.selected;
    visuals.selection.stroke = Stroke::new(1.25_f32, colors.glow);
    visuals.text_cursor.stroke = Stroke::new(1.5_f32, colors.glow);
    visuals.window_fill = colors.panel;
    visuals.widgets.open.bg_fill = colors.surface;
    visuals.widgets.open.weak_bg_fill = colors.surface;
    visuals.window_stroke = Stroke::new(1_f32, colors.glass_edge.gamma_multiply(0.5));
    // Soft, as Windows 11's: lifted, not cut out.
    visuals.popup_shadow = epaint::Shadow {
        offset: [0, 6],
        blur: 24,
        spread: 0,
        color: Color32::from_black_alpha(if visuals.dark_mode { 104 } else { 44 }),
    };
}

fn derive(accent: [u8; 3], light: bool) -> Colors {
    let base = if light { LIGHT } else { BRAND };
    if accent == NAVY {
        return base;
    }
    let [_, a, b] = oklab(accent);
    let [_, navy_a, navy_b] = oklab(NAVY);
    let (chroma, hue) = (a.hypot(b), b.atan2(a));
    // A gray accent gives grays.
    let strength = (chroma / navy_a.hypot(navy_b)).min(1.);
    // Keep the main backdrop slightly lower chroma on vivid warm/cool accents
    // so colorful game artwork remains the centerpiece without muddying.
    let tint_scaled = |brand_c: Color32, chroma_factor: f32| {
        let [light, a, b] = oklab([brand_c.r(), brand_c.g(), brand_c.b()]);
        let c = a.hypot(b) * strength * chroma_factor;
        rgb([light, c * hue.cos(), c * hue.sin()])
    };
    let tint = |brand_c: Color32| tint_scaled(brand_c, 1.0);
    // Surfaces and inactive controls stay near neutral, so an accent colors
    // what is chosen or focused rather than the whole window. Dark surfaces
    // take less: a little hue on a dark color reads as brown or olive.
    let (surfaces, ambient) = if light { (0.25, 0.5) } else { (0.12, 0.35) };
    let neutral = |brand_c: Color32| tint_scaled(brand_c, surfaces);
    let glow = tint(base.glow);
    Colors {
        canvas: neutral(base.canvas),
        canvas_top: neutral(base.canvas_top),
        canvas_bottom: neutral(base.canvas_bottom),
        panel: neutral(base.panel),
        panel_top: neutral(base.panel_top),
        panel_bottom: neutral(base.panel_bottom),
        surface: neutral(base.surface),
        surface_deep: neutral(base.surface_deep),
        muted: neutral(base.muted),
        glow,
        accent: calm(glow, light),
        on_accent: base.on_accent,
        button: neutral(base.button),
        hovered: neutral(base.hovered),
        hovered_fill: neutral(base.hovered_fill),
        selected: tint_scaled(base.selected, 0.7),
        outline: neutral(base.outline),
        glass_edge: neutral(base.glass_edge),
        ambient: tint_scaled(base.ambient, ambient),
        text: base.text,
        warning: base.warning,
        warning_fill: base.warning_fill,
        danger_fill: base.danger_fill,
        success: base.success,
        caution: base.caution,
    }
}

/// A primary button's fill: the accent at most moderately vivid, and on a
/// dark theme a step darker than `glow`, so it reads as a button, not a light.
fn calm(glow: Color32, light: bool) -> Color32 {
    let [l, a, b] = oklab([glow.r(), glow.g(), glow.b()]);
    let chroma = a.hypot(b);
    let scale = if chroma > 0.1 { 0.1 / chroma } else { 1. };
    let l = if light { l } else { l.min(0.76) };
    rgb([l, a * scale, b * scale])
}

/// WCAG contrast ratio, 1 to 21.
pub(super) fn contrast(a: Color32, b: Color32) -> f32 {
    let light = |c: Color32| {
        let [r, g, b] = [c.r(), c.g(), c.b()].map(ecolor::linear_f32_from_gamma_u8);
        0.2126 * r + 0.7152 * g + 0.0722 * b + 0.05
    };
    let (a, b) = (light(a), light(b));
    a.max(b) / a.min(b)
}

/// `color`, moved toward black or white until it stands out from `behind`
/// by `ratio`. Platform colors vary, so some need it on one theme or the other.
pub(super) fn legible(color: Color32, behind: Color32, ratio: f32) -> Color32 {
    let away = if contrast(behind, Color32::BLACK) > contrast(behind, Color32::WHITE) {
        Color32::BLACK
    } else {
        Color32::WHITE
    };
    (0..=20)
        .map(|step| color.lerp_to_gamma(away, step as f32 / 20.))
        .find(|&c| contrast(c, behind) >= ratio)
        .unwrap_or(away)
}

// Oklab, where equal lightness looks equally light in every hue.
// https://bottosson.github.io/posts/oklab/
pub(super) fn oklab(color: [u8; 3]) -> [f32; 3] {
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

    #[test]
    fn a_platform_color_is_moved_until_it_stands_out() {
        let pale = Color32::from_rgb(230, 230, 220);
        let light = derive(NAVY, true).canvas;
        let dark = derive(NAVY, false).canvas;
        assert!(contrast(legible(pale, light, 3.), light) >= 3.);
        // Already clear: unchanged.
        assert_eq!(legible(pale, dark, 3.), pale);
    }

    #[test]
    fn text_is_readable_with_any_accent() {
        let steps = || (0..=255).step_by(15);
        for light in [false, true] {
            for r in steps() {
                for g in steps() {
                    for b in steps() {
                        let c = derive([r, g, b], light);
                        let pairs = [
                            ("warning/panel", c.warning, c.panel),
                            ("warning/canvas", c.warning, c.canvas),
                            ("warning/danger_fill", c.warning, c.danger_fill),
                            ("warning/warning_fill", c.warning, c.warning_fill),
                            ("text/hovered", c.text, c.hovered),
                            ("text/selected", c.text, c.selected),
                            ("text/surface", c.text, c.surface),
                            ("muted/surface", c.muted, c.surface),
                            ("muted/button", c.muted, c.button),
                            // Disabled menu rows.
                            ("muted/panel", c.muted, c.panel),
                            ("glow/surface", c.glow, c.surface),
                            ("glow/selected", c.glow, c.selected),
                            ("canvas/glow", c.canvas, c.glow),
                            ("on_accent/accent", c.on_accent, c.accent),
                            ("success/panel", c.success, c.panel),
                            ("caution/panel", c.caution, c.panel),
                        ];
                        for (name, text, behind) in pairs {
                            let found = contrast(text, behind);
                            assert!(
                                found >= 4.5,
                                "light={light} {name} {found:.3} {text:?} {behind:?} [{r},{g},{b}]"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn navy_is_the_brand_and_gray_gives_grays() {
        assert_eq!(derive(NAVY, false), BRAND);
        assert_eq!(derive(NAVY, true), LIGHT);
        for light in [false, true] {
            let gray = derive([128; 3], light);
            for c in [gray.panel, gray.muted, gray.glow] {
                assert!(c.r().abs_diff(c.g()) <= 1 && c.g().abs_diff(c.b()) <= 1);
            }
        }
    }

    #[test]
    fn fixed_size_pixel_snapping_avoids_fractional_dpi_height_jitter() {
        for ppp in [1.0_f32, 1.25, 1.5, 1.75, 2.0] {
            let ctx = Context::default();
            ctx.set_pixels_per_point(ppp);
            let mut heights = Vec::new();
            let _ = ctx.run(RawInput::default(), |ctx| {
                let p = ctx.layer_painter(LayerId::background());
                let base_min = pos2(41.3, 102.7);
                let base_size = vec2(158.4, 211.3);
                let snapped_size = snap_size(&p, base_size);
                for step in 0..=40 {
                    let lift_t = step as f32 / 40.0;
                    let r = Rect::from_min_size(
                        snap_pos(&p, base_min + vec2(0., -4. * lift_t)),
                        snapped_size,
                    );
                    heights.push((r.height() * ppp).round() as i32);
                }
            });
            assert!(heights.windows(2).all(|w| w[0] == w[1]), "ppp={ppp}");
        }
    }
}
