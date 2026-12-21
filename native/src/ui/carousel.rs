use super::*;
use eframe::egui::epaint::{Mesh, Vertex};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
};

/// Distance from the center case to its neighbor, in case widths.
pub const FIRST_GAP: f32 = 0.8;
/// Distance between cases past the first neighbor, in case widths.
pub const GAP: f32 = 0.58;
/// Height of the reflection under the cases, in case widths.
pub const REFLECTION: f32 = 0.16;
/// Room above the center case, in case widths.
const HEADROOM: f32 = 0.06;
/// The widest a standard case gets, in px.
const MAX_CASE: f32 = 300.0;
/// The stage height at which cases reach full size; more is empty room.
pub const MAX_STAGE: f32 = MAX_CASE * (1.5 + REFLECTION + HEADROOM);
/// Wheel travel that moves one cover, for a touchpad's small deltas.
const WHEEL_STEP: f32 = 60.0;
/// Glide time constant in seconds: quick, never floaty.
const GLIDE_SECONDS: f32 = 0.065;
/// Beyond one cover the glide speeds up with the distance, up to this many
/// times, so held or fast input trails less; within one cover it is unchanged.
const GLIDE_CATCH_UP: f32 = 2.0;
/// Horizontal subdivisions per textured quad so perspective foreshortening stays smooth.
const STRIPS: usize = 8;
/// Corner radius of a cover, as in the grid: a game box's, barely rounded.
pub(super) const COVER_RADIUS: f32 = 4.;
/// Columns across each rounded corner, so its curve stays smooth.
const ARC: usize = 4;
/// Height reserved below the stage for the title and the scroll bar.
const CAPTION_HEIGHT: f32 = 86.0;
const COMPACT_CAPTION_HEIGHT: f32 = 66.0;
/// Room under the caption for the keyboard and controller hints, kept for the
/// mouse too so the carousel does not jump when the input changes.
const HINT_ROOM: f32 = 32.0;
/// Height of the position slider's row under the title.
const SLIDER_ROW: f32 = 22.0;
/// The narrowest thumb, in px, so a large library still has one to grab.
const MIN_THUMB: f32 = 20.0;
/// How far past the midpoint between two games the slider goes before the
/// selection changes, in games, so a pointer held on the boundary never flips it.
const HOLD: f32 = 0.1;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CoverLayout {
    pub case_width: f32,
    pub reach: usize,
    pub perspective: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WheelResult {
    pub steps: i32,
    pub left: f32,
}

#[derive(Default)]
pub struct State {
    position: Option<f32>,
    wheel: f32,
    drag: f32,
    /// Where the slider holds the row while its thumb is dragged, in games.
    scrub: Option<f32>,
}

impl State {
    pub fn snap(&mut self) {
        self.position = None;
        self.wheel = 0.0;
        self.drag = 0.0;
        self.scrub = None;
    }

    pub fn advance(&mut self, ctx: &Context, target: usize) -> f32 {
        // The slider moves the row itself; the glide resumes from there on release.
        if let Some(at) = self.scrub {
            self.position = Some(at);
            return at;
        }
        let target = target as f32;
        let current = match self.position {
            Some(pos) => pos,
            None => {
                self.position = Some(target);
                return target;
            }
        };
        if (current - target).abs() < f32::EPSILON {
            self.position = Some(target);
            return target;
        }
        // A frame drawn again: its time was spent on the first pass.
        let again = ctx.current_pass_index() > 0;
        // A glide starting from rest follows an idle gap, and a controller's
        // wake-up makes egui report that whole gap as the frame time.
        let dt = ctx.input(|i| {
            if again {
                0.0
            } else if current.fract() == 0.0 {
                i.predicted_dt
            } else {
                i.stable_dt
            }
        });
        let next = glide_step(current, target, dt, animations_enabled());
        self.position = Some(next);
        if (next - target).abs() > 0.0 {
            ctx.request_repaint();
        }
        next
    }
}

pub fn glide_step(current: f32, target: f32, dt: f32, animate: bool) -> f32 {
    if !animate {
        return target;
    }
    // Small fixed substeps, so the speed-up is the same at any frame rate.
    let steps = (dt.max(0.0) / 0.002).ceil().clamp(1.0, 100.0);
    let h = dt.max(0.0) / steps;
    let mut eased = current;
    for _ in 0..steps as usize {
        let rate = (eased - target).abs().clamp(1.0, GLIDE_CATCH_UP) / GLIDE_SECONDS;
        eased = target + (eased - target) * (-h * rate).exp();
    }
    if (eased - target).abs() < 0.002 {
        target
    } else {
        eased
    }
}

pub(super) fn animations_enabled() -> bool {
    let mut enabled: i32 = 1;
    // SAFETY: `enabled` is a writable 32-bit BOOL for SPI_GETCLIENTAREAANIMATION.
    let ok = unsafe {
        SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut enabled).cast(), 0)
    };
    ok == 0 || enabled != 0
}

pub fn cover_layout(stage_width: f32, stage_height: f32) -> CoverLayout {
    let case_width = (stage_height / (1.5 + REFLECTION + HEADROOM)).clamp(60.0, MAX_CASE);
    let room = stage_width / 2.0 - case_width * FIRST_GAP;
    let extra = (room / (case_width * GAP)).ceil().max(0.0) as usize;
    let reach = 1 + extra + 1;
    let perspective = (stage_width * 1.1).max(1500.0);
    CoverLayout {
        case_width,
        reach,
        perspective,
    }
}

pub fn case_scale(shape: f32) -> f32 {
    if shape <= 2.0 / 3.0 {
        shape * 1.5
    } else {
        (shape * 1.5).sqrt()
    }
}

pub fn wheel_steps(carried: f32, delta: f32) -> WheelResult {
    if delta == 0.0 {
        return WheelResult {
            steps: 0,
            left: carried,
        };
    }
    if delta.abs() >= WHEEL_STEP {
        return WheelResult {
            steps: delta.signum() as i32,
            left: 0.0,
        };
    }
    whole_steps(carried + delta, WHEEL_STEP)
}

/// Whole covers in `travel`, keeping the remainder for the next frame.
fn whole_steps(travel: f32, step: f32) -> WheelResult {
    let steps = (travel / step).trunc() as i32;
    WheelResult {
        steps,
        left: travel - steps as f32 * step,
    }
}

/// The cover a drag of `dx` px lands on, and the travel carried to the next
/// frame. Dragging left pulls the next cover in, as a finger pushes the row.
pub fn drag_step(pos: usize, last: usize, carried: f32, dx: f32, spacing: f32) -> (usize, f32) {
    let step = whole_steps(carried - dx, spacing);
    let moved = pos as isize + step.steps as isize;
    let landed = moved.clamp(0, last as isize);
    // Past either end the row stops, so turning back moves it at once.
    let past_end = landed != moved
        || (landed == 0 && step.left < 0.0)
        || (landed == last as isize && step.left > 0.0);
    (landed as usize, if past_end { 0.0 } else { step.left })
}

/// The slider thumb's width: one game's share of the track.
pub fn thumb_width(track: f32, len: usize) -> f32 {
    (track / len.max(1) as f32).clamp(MIN_THUMB.min(track), track)
}

/// The game a slider held at `at` selects: the nearest, except that the
/// current one stays until the pointer is clearly past the midpoint.
pub fn scrub_pick(current: usize, at: f32, last: usize) -> usize {
    if (at - current as f32).abs() <= 0.5 + HOLD {
        current
    } else {
        (at.round().max(0.0) as usize).min(last)
    }
}

/// Covers to move for one frame's wheel events. Each event counts on its own:
/// summed first, three mouse notches in one frame would move one cover.
pub fn wheel_frame(carried: f32, deltas: impl IntoIterator<Item = f32>) -> WheelResult {
    deltas.into_iter().fold(
        WheelResult {
            steps: 0,
            left: carried,
        },
        |total, delta| {
            let step = wheel_steps(total.left, delta);
            WheelResult {
                steps: total.steps + step.steps,
                left: step.left,
            }
        },
    )
}

/// This frame's wheel turns in points, either axis, positive toward the next.
pub(super) fn wheel_deltas(ui: &Ui) -> Vec<f32> {
    ui.input(|i| {
        i.events
            .iter()
            .filter_map(|event| match event {
                Event::MouseWheel { unit, delta, .. } => {
                    let scale = match unit {
                        MouseWheelUnit::Point => 1.0,
                        MouseWheelUnit::Line | MouseWheelUnit::Page => WHEEL_STEP,
                    };
                    let axis = if delta.x.abs() > delta.y.abs() {
                        delta.x
                    } else {
                        delta.y
                    };
                    Some(-axis * scale)
                }
                _ => None,
            })
            .collect()
    })
}

#[derive(Clone, Copy)]
struct CaseGeometry {
    stage_center_x: f32,
    floor_y: f32,
    origin_y: f32,
    perspective: f32,
    tx: f32,
    ty: f32,
    tz: f32,
    cos_a: f32,
    sin_a: f32,
    scale: f32,
    case_w: f32,
    case_h: f32,
    brightness: f32,
}

impl CaseGeometry {
    fn new(stage: Rect, layout: CoverLayout, offset: f32, shape: f32) -> Self {
        let a = offset.abs();
        let s = if offset == 0.0 { 0.0 } else { offset.signum() };
        let w = layout.case_width;
        let tx = s * (a.min(1.0) * FIRST_GAP + (a - 1.0).max(0.0) * GAP) * w;
        let ty = a.min(4.0).powi(2) * w * 0.008;
        let tz = a.min(3.0) * w * -0.2;
        let angle = offset.clamp(-1.4, 1.4) * 26.0_f32.to_radians();
        let scale = 1.0 - a.min(3.0) * 0.02;
        let brightness = (1.0 - a.min(3.0) * 0.06).clamp(0.75, 1.0);
        // Limit the footprint of banners without stretching them to case proportions.
        let case_w = w * case_scale(shape).min(1.5);
        let case_h = case_w / shape;
        let floor_y = stage.bottom() - w * REFLECTION;
        let origin_y = floor_y - w * 0.75;
        Self {
            stage_center_x: stage.center().x,
            floor_y,
            origin_y,
            perspective: layout.perspective,
            tx,
            ty,
            tz,
            cos_a: angle.cos(),
            sin_a: angle.sin(),
            scale,
            case_w,
            case_h,
            brightness,
        }
    }

    fn project(&self, u: f32, ly: f32) -> Pos2 {
        let lx = (u - 0.5) * self.case_w;
        let rx = lx * self.scale * self.cos_a;
        let rz = -lx * self.scale * self.sin_a;
        let wx = self.tx + rx;
        let wy = (self.floor_y - self.origin_y) + self.ty + ly * self.scale;
        let wz = self.tz + rz;
        let denom = (self.perspective - wz).max(1.0);
        let k = self.perspective / denom;
        pos2(self.stage_center_x + wx * k, self.origin_y + wy * k)
    }

    fn corners(&self) -> [Pos2; 4] {
        [
            self.project(0.0, -self.case_h),
            self.project(1.0, -self.case_h),
            self.project(1.0, 0.0),
            self.project(0.0, 0.0),
        ]
    }

    fn bounds(&self) -> Rect {
        let [tl, tr, br, bl] = self.corners();
        Rect::from_min_max(
            pos2(tl.x.min(bl.x), tl.y.min(tr.y)),
            pos2(tr.x.max(br.x), bl.y.max(br.y)),
        )
    }

    fn inner_rect(&self) -> Rect {
        let [tl, tr, br, bl] = self.corners();
        let left = tl.x.max(bl.x);
        let right = tr.x.min(br.x);
        let top = tl.y.max(tr.y);
        let bottom = bl.y.min(br.y);
        Rect::from_min_max(pos2(left, top), pos2(right.max(left), bottom.max(top)))
    }
    /// Columns across the case, `u` from 0 to 1: closer together in the
    /// rounded corners, so the curve is smooth, and STRIPS apart between
    /// them, which keeps the art true to the perspective.
    fn columns(&self) -> Vec<f32> {
        let edge = (COVER_RADIUS / self.case_w).min(0.5);
        let ends = (0..=ARC).map(|i| edge * i as f32 / ARC as f32);
        let middle = (1..STRIPS)
            .map(|step| step as f32 / STRIPS as f32)
            .filter(|&u| u > edge && u < 1. - edge);
        let mut columns: Vec<f32> = ends.clone().chain(middle).collect();
        columns.extend(ends.rev().map(|u| 1. - u));
        columns
    }

    /// How far a rounded corner cuts into the case's top or bottom at `u`.
    fn inset(&self, u: f32) -> f32 {
        let r = COVER_RADIUS.min(self.case_w / 2.).min(self.case_h / 2.);
        let from_side = u.min(1. - u) * self.case_w;
        if from_side >= r {
            0.
        } else {
            r - (r * r - (r - from_side).powi(2)).max(0.).sqrt()
        }
    }

    /// The case's outline with its rounded corners, in perspective.
    fn outline(&self) -> Vec<Pos2> {
        let columns = self.columns();
        let top = columns
            .iter()
            .map(|&u| self.project(u, -self.case_h + self.inset(u)));
        let bottom = columns
            .iter()
            .rev()
            .map(|&u| self.project(u, -self.inset(u)));
        top.chain(bottom).collect()
    }

    /// The art or fill between heights `ly`, its top or bottom corners
    /// rounded as `round` says, so a reflection rounds where it meets the case.
    fn paint_quad(
        &self,
        painter: &Painter,
        texture: Option<TextureId>,
        ly: [f32; 2],
        v: [f32; 2],
        colors: [Color32; 2],
        round: [bool; 2],
    ) {
        let mut mesh = match texture {
            Some(id) => Mesh::with_texture(id),
            None => Mesh::default(),
        };
        let columns = self.columns();
        for &u in &columns {
            let inset = self.inset(u);
            let top = ly[0] + if round[0] { inset } else { 0. };
            let bottom = ly[1] - if round[1] { inset } else { 0. };
            for y in [top, bottom] {
                let t = (y - ly[0]) / (ly[1] - ly[0]);
                let uv = if texture.is_some() {
                    pos2(u, v[0] + (v[1] - v[0]) * t)
                } else {
                    Pos2::ZERO
                };
                mesh.vertices.push(Vertex {
                    pos: self.project(u, y),
                    uv,
                    color: colors[0].lerp_to_gamma(colors[1], t),
                });
            }
        }
        for step in 0..columns.len() - 1 {
            let base = (step * 2) as u32;
            mesh.indices
                .extend_from_slice(&[base, base + 1, base + 3, base, base + 3, base + 2]);
        }
        painter.add(Shape::mesh(mesh));
    }
}

fn shaded(color: Color32, brightness: f32, alpha: u8) -> Color32 {
    let scale = brightness * (alpha as f32 / 255.0);
    Color32::from_rgba_premultiplied(
        (color.r() as f32 * scale).round() as u8,
        (color.g() as f32 * scale).round() as u8,
        (color.b() as f32 * scale).round() as u8,
        alpha,
    )
}

impl App {
    pub(super) fn carousel_view(&mut self, ui: &mut Ui) {
        let len = self.visible.len();
        if len == 0 {
            return;
        }
        self.cursor.pos = self.cursor.pos.min(len - 1);

        let avail = ui.available_size();
        let compact_caption = avail.y < 250.0;
        let caption_height = HINT_ROOM
            + if compact_caption {
                COMPACT_CAPTION_HEIGHT
            } else {
                CAPTION_HEIGHT
            };
        let min_stage = (avail.y - caption_height).clamp(72.0, 160.0);
        let stage_height = (avail.y - caption_height).clamp(min_stage, MAX_STAGE);
        let total_height = stage_height + caption_height;
        if avail.y > total_height {
            ui.add_space((avail.y - total_height) * 0.45);
        }

        let (stage_rect, _) = ui.allocate_exact_size(vec2(avail.x, stage_height), Sense::hover());
        // Drag sits under the cases: egui gives a press to a case's click and
        // its drag to the stage, so moving the pointer never selects a case.
        // A fixed ID keeps a drag alive when a status row above comes or goes;
        // DRAG alone keeps the stage out of Tab focus, which would mute the
        // library's keys.
        let stage = ui.interact(stage_rect, Id::new("carousel stage"), Sense::DRAG);
        let layout = cover_layout(stage_rect.width(), stage_rect.height());
        let free = !self.obstructed(ui.ctx()) && self.confirm.is_none();

        // Touch arrives as a primary-button drag, so this covers fingers too.
        let dragging = free && stage.dragged_by(PointerButton::Primary);
        if dragging {
            let (pos, left) = drag_step(
                self.cursor.pos,
                len - 1,
                self.carousel.drag,
                stage.drag_delta().x,
                layout.case_width * GAP,
            );
            self.carousel.drag = left;
            if pos != self.cursor.pos {
                self.cursor.pos = pos;
                self.cursor.reveal = true;
            }
        } else {
            // A drag that starts mid-gesture begins from nothing.
            self.carousel.drag = 0.0;
        }

        if free
            && ui.input(|i| {
                i.pointer
                    .hover_pos()
                    .is_some_and(|p| stage_rect.contains(p))
            })
        {
            let step = wheel_frame(self.carousel.wheel, wheel_deltas(ui));
            self.carousel.wheel = step.left;
            if step.steps != 0 {
                self.cursor.pos = (self.cursor.pos as isize + step.steps as isize)
                    .clamp(0, (len - 1) as isize) as usize;
                self.cursor.reveal = true;
            }
        }

        // After input, so a step taken this frame starts its glide now.
        let target = self.cursor.pos;
        let position = self.carousel.advance(ui.ctx(), target);
        let center_slot = (position.round() as isize).clamp(0, (len - 1) as isize) as usize;
        let first = center_slot.saturating_sub(layout.reach);
        let last = (center_slot + layout.reach).min(len - 1);
        if let Some(art) = &mut self.art {
            art.set_view(&self.visible[first..=last]);
        }

        let mut order: Vec<usize> = (first..=last).collect();
        order.sort_by(|&a, &b| {
            let da = (a as f32 - position).abs();
            let db = (b as f32 - position).abs();
            db.total_cmp(&da)
        });

        let mut actions = GameActions::default();
        let stage_painter = ui.painter_at(stage_rect);
        let c = colors();
        let floor_y = stage_rect.bottom() - layout.case_width * REFLECTION;
        // Soft atmospheric stage spotlight and glass shelf horizon line.
        theme::paint_radial_glow(
            &stage_painter,
            pos2(stage_rect.center().x, floor_y - layout.case_width * 0.55),
            (stage_rect.width() * 0.42).max(220.),
            layout.case_width * 0.95,
            c.ambient.gamma_multiply(0.32),
        );
        theme::paint_radial_glow(
            &stage_painter,
            pos2(stage_rect.center().x, floor_y + 4.),
            (stage_rect.width() * 0.46).max(240.),
            layout.case_width * 0.24,
            c.glow.gamma_multiply(0.11),
        );
        stage_painter.hline(
            (stage_rect.left() + 24.)..=(stage_rect.right() - 24.),
            floor_y + 1.,
            Stroke::new(1_f32, c.glass_edge.gamma_multiply(0.24)),
        );
        // Taken from the drawn cases so the caption never asks for art
        // outside the view while a long jump glides.
        let mut center_icon = None;
        let target_drawn = (first..=last).contains(&target);

        for slot in order {
            let index = self.visible[slot];
            let offset = slot as f32 - position;
            let (cover_tex, icon_tex) = {
                let game = &self.lib.games[index];
                let art = self.art.as_mut().and_then(|a| a.get(index, game));
                (
                    art.and_then(|a| a.cover.clone()),
                    art.and_then(|a| a.icon.clone()),
                )
            };
            if slot == target {
                center_icon = icon_tex.clone();
            }
            let shape = cover_tex
                .as_ref()
                .map(|tex| {
                    let size = tex.size_vec2();
                    if size.y > 0.0 {
                        size.x / size.y
                    } else {
                        2.0 / 3.0
                    }
                })
                .unwrap_or(2.0 / 3.0);

            let geom = CaseGeometry::new(stage_rect, layout, offset, shape);
            let bounds = geom.bounds();
            let response = ui
                .interact(bounds, Id::new(("carousel", index)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            response.widget_info(|| {
                WidgetInfo::selected(
                    WidgetType::Button,
                    true,
                    slot == target,
                    &self.lib.games[index].name,
                )
            });

            let refl_h = (layout.case_width * REFLECTION).min(geom.case_h);
            let refl_top_alpha = (72.0 * geom.brightness).round() as u8;
            if let Some(tex) = &cover_tex {
                let tint = shaded(Color32::WHITE, geom.brightness, 255);
                let refl_top = shaded(Color32::WHITE, geom.brightness, refl_top_alpha);
                let v_bottom = 1.0 - refl_h / geom.case_h;
                geom.paint_quad(
                    &stage_painter,
                    Some(tex.id()),
                    [2.0, 2.0 + refl_h],
                    [1.0, v_bottom],
                    [refl_top, Color32::TRANSPARENT],
                    [true, false],
                );
                geom.paint_quad(
                    &stage_painter,
                    Some(tex.id()),
                    [-geom.case_h, 0.0],
                    [0.0, 1.0],
                    [tint, tint],
                    [true, true],
                );
            } else {
                let fill = shaded(colors().surface, geom.brightness, 255);
                let refl_top = shaded(colors().surface, geom.brightness, refl_top_alpha);
                geom.paint_quad(
                    &stage_painter,
                    None,
                    [2.0, 2.0 + refl_h],
                    [1.0, 0.0],
                    [refl_top, Color32::TRANSPARENT],
                    [true, false],
                );
                geom.paint_quad(
                    &stage_painter,
                    None,
                    [-geom.case_h, 0.0],
                    [0.0, 1.0],
                    [fill, fill],
                    [true, true],
                );
                let inner = geom.inner_rect().shrink(4.0);
                if inner.width() >= 36.0 && inner.height() >= 36.0 {
                    let game = &self.lib.games[index];
                    let mut inner_ui = ui.new_child(UiBuilder::new().max_rect(inner));
                    inner_ui.set_clip_rect(inner.intersect(stage_rect));
                    paint_placeholder(&inner_ui, inner, game, icon_tex.as_ref());
                }
            }

            let is_center = slot == target;
            // The selected game's platform color, as on its tile in the bar.
            let accent = logos::accent(self.lib.games[index].system);
            if is_center && offset.abs() < 0.35 {
                let b = geom.bounds();
                stage_painter.rect_stroke(
                    b.expand(1.5),
                    COVER_RADIUS + 1.5,
                    Stroke::new(4_f32, accent.gamma_multiply(0.22)),
                    StrokeKind::Outside,
                );
            }
            let active_border = (is_center && self.cursor.area != Area::Bar)
                || response.has_focus()
                || (self.cursor.area == Area::Mouse && response.hovered());
            let stroke = if active_border {
                Stroke::new(if is_center { 2.4_f32 } else { 1.8_f32 }, accent)
            } else if is_center {
                Stroke::new(1.2_f32, colors().text.gamma_multiply(0.31))
            } else {
                Stroke::new(1.0_f32, colors().glass_edge.gamma_multiply(0.28))
            };
            stage_painter.add(Shape::closed_line(geom.outline(), stroke));
            if is_center && offset.abs() < 0.25 {
                let corners = geom.corners();
                stage_painter.line_segment(
                    [corners[0] + vec2(4., 1.), corners[1] + vec2(-4., 1.)],
                    Stroke::new(1_f32, Color32::from_white_alpha(86)),
                );
            }

            if is_center && offset.abs() < 0.25 {
                let game = &self.lib.games[index];
                paint_badges(&stage_painter, geom.inner_rect(), game);
            }

            if response.clicked() {
                if slot == target {
                    actions.clicked = Some(index);
                } else {
                    self.cursor.pos = slot;
                }
            } else if response.secondary_clicked() {
                self.cursor.pos = slot;
            }
            if self.scan.is_none() {
                self.context_menu(&response, Some(index), &mut actions);
            }
            if self.cursor.area == Area::Mouse && response.hovered() {
                response.on_hover_ui(|ui| self.game_hover_ui(ui, index));
            }
        }
        if dragging {
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        }

        let center_index = self.visible[target];
        let title = self.lib.games[center_index].name.clone();
        let c = colors();
        ui.add_space(if compact_caption { 4.0 } else { 12.0 });
        ui.vertical_centered(|ui| {
            // Spacing is explicit so the caption matches the height reserved for it.
            ui.spacing_mut().item_spacing.y = 0.;
            let size = if compact_caption { 19. } else { 25. };
            // The game's icon leads its name, as in a list. Its room is kept
            // while a long jump glides toward art not loaded yet, so the
            // title does not shift sideways when the icon arrives.
            let icon = center_icon.as_ref();
            let lead = if icon.is_some() || !target_drawn {
                size + 10.
            } else {
                0.
            };
            let mut job = egui::text::LayoutJob::simple_singleline(
                title.clone(),
                theme::semibold(size),
                c.text,
            );
            job.wrap.max_width = ((avail.x - 40.0).clamp(120.0, 720.0) - lead).max(0.);
            job.wrap.max_rows = 1;
            let galley = ui.painter().layout_job(job);
            let (row, _) = ui.allocate_exact_size(vec2(avail.x, galley.size().y), Sense::hover());
            let left = row.center().x - (lead + galley.size().x) / 2.;
            if let Some(texture) = icon {
                let slot = Rect::from_center_size(
                    pos2(left + size / 2., row.center().y),
                    Vec2::splat(size),
                );
                paint_icon(ui, texture, slot);
            }
            let name = Rect::from_min_size(pos2(left + lead, row.top()), galley.size());
            self.keep_clear
                .push(Rect::from_x_y_ranges(left..=name.right(), row.y_range()));
            ui.painter()
                .galley(theme::snap_pos(ui.painter(), name.min), galley, c.text);
            ui.interact(name, Id::new("carousel title"), Sense::hover())
                .on_hover_text(&title);
            ui.add_space(if compact_caption { 4. } else { 10. });
            self.position_slider(ui, position, len, avail.x);
        });

        self.apply_game_actions(ui.ctx(), actions);
    }

    /// The selected game's place in the row: the thumb is one game's share
    /// of the track. Dragging it moves the row with the pointer and selects
    /// the nearest game; releasing glides to it. Clicking the track jumps.
    fn position_slider(&mut self, ui: &mut Ui, position: f32, len: usize, width: f32) {
        // The row stays for one game so the title does not move as games come and go.
        let (row, _) = ui.allocate_exact_size(vec2(width, SLIDER_ROW), Sense::hover());
        if len < 2 {
            self.carousel.scrub = None;
            return;
        }
        let c = colors();
        let track_width = (width * 0.36).clamp(120., 420.);
        let track = Rect::from_center_size(row.center(), vec2(track_width, 4.));
        let response = ui.interact(
            track.expand2(vec2(8., 9.)),
            Id::new("carousel position"),
            Sense::click_and_drag(),
        );
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Slider, true, "Game"));
        let last = (len - 1) as f32;
        let thumb_w = thumb_width(track_width, len);
        // Two or more games leave at least half the track to travel.
        let travel = track_width - thumb_w;
        let thumb_left = |position: f32| track.left() + travel * (position / last).clamp(0., 1.);
        let on_thumb = |x: f32| {
            let left = thumb_left(position);
            (left - 4.0..=left + thumb_w + 4.0).contains(&x)
        };
        let game_at = |x: f32, grab: f32| ((x - grab - track.left()) / travel).clamp(0., 1.) * last;

        if response.drag_started() {
            // Grabbing the thumb off center keeps that offset, so it never jumps.
            let origin = ui.input(|i| i.pointer.press_origin());
            let grab = origin
                .filter(|o| on_thumb(o.x))
                .map_or(thumb_w / 2., |o| o.x - thumb_left(position));
            ui.data_mut(|d| d.insert_temp(response.id, grab));
        }
        if response.dragged()
            && let Some(pointer) = response.interact_pointer_pos()
        {
            let grab = ui
                .data(|d| d.get_temp::<f32>(response.id))
                .unwrap_or(thumb_w / 2.);
            let at = game_at(pointer.x, grab);
            if self.carousel.scrub != Some(at) {
                self.carousel.scrub = Some(at);
                self.cursor.pos = scrub_pick(self.cursor.pos, at, len - 1);
                // The row moves next frame; without this the last pointer move would leave it behind.
                ui.ctx().request_repaint();
            }
        } else if self.carousel.scrub.take().is_some() {
            ui.ctx().request_repaint();
        }
        if response.clicked()
            && let Some(pointer) = response.interact_pointer_pos()
            && !on_thumb(pointer.x)
        {
            self.cursor.pos = game_at(pointer.x, thumb_w / 2.).round() as usize;
            ui.ctx().request_repaint();
        }

        let dragging = response.dragged();
        let over_thumb = response.hover_pos().is_some_and(|p| on_thumb(p.x));
        if dragging {
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        } else if over_thumb {
            ui.ctx().set_cursor_icon(CursorIcon::Grab);
        } else if response.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let raised = ui.ctx().animate_bool_with_time(
            response.id.with("raised"),
            dragging || response.hovered(),
            0.12,
        );
        let p = ui.painter();
        // Muted, not outline: the outline color nearly vanishes on the light canvas.
        let track_tone = c.muted.gamma_multiply(0.3 + 0.12 * raised);
        p.rect_filled(theme::snap_rect(p, track), 2, track_tone);
        let thumb_h = 8. + 2. * raised;
        let thumb = Rect::from_min_size(
            pos2(thumb_left(position), row.center().y - thumb_h / 2.),
            vec2(thumb_w, thumb_h),
        );
        // In the selected game's platform color, like its cover's outline.
        let accent = (self.visible.get(self.cursor.pos))
            .map_or(c.glow, |&i| logos::accent(self.lib.games[i].system));
        let tone = if dragging || over_thumb {
            accent
        } else {
            accent.gamma_multiply(0.85)
        };
        p.rect_filled(theme::snap_rect(p, thumb), thumb_h / 2., tone);

        // Left-aligned beside the track, so the track stays centered under
        // the title and a changing count never moves it. The current number
        // reads first; the total stays quiet.
        let mut job = egui::text::LayoutJob::default();
        let format = |font, color| egui::text::TextFormat::simple(font, color);
        job.append(
            &(self.cursor.pos + 1).to_string(),
            0.,
            format(theme::semibold(14.), c.text),
        );
        job.append(
            &format!(" / {len}"),
            0.,
            format(FontId::proportional(14.), c.muted),
        );
        let label = p.layout_job(job);
        let at = pos2(track.right() + 14., row.center().y - label.size().y / 2.);
        let count = Rect::from_min_size(at, label.size());
        self.keep_clear
            .push(track.union(count).expand2(vec2(0., thumb_h)));
        p.galley(theme::snap_pos(p, at), label, c.muted);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn covers_round_their_corners_by_the_radius_turned_or_not() {
        let stage = Rect::from_min_size(Pos2::ZERO, vec2(1000., 400.));
        let layout = cover_layout(1000., 400.);
        for offset in [0.0, 1.3, -2.0] {
            let geom = CaseGeometry::new(stage, layout, offset, 2. / 3.);
            let columns = geom.columns();
            assert_eq!((columns[0], *columns.last().unwrap()), (0., 1.));
            assert!(columns.windows(2).all(|w| w[0] < w[1]), "{columns:?}");
            assert_eq!(geom.inset(0.5), 0.);
            assert!((geom.inset(0.) - COVER_RADIUS).abs() < 1e-3);
        }
        // Facing front, the outline leaves the left side a radius below the
        // top corner and comes round to it a radius to the right.
        let front = CaseGeometry::new(stage, layout, 0.0, 2. / 3.);
        let [top_left, ..] = front.corners();
        let outline = front.outline();
        assert!((outline[0] - top_left - vec2(0., COVER_RADIUS)).length() < 0.5);
        assert!((outline[ARC] - top_left - vec2(COVER_RADIUS, 0.)).length() < 0.5);
    }

    #[test]
    fn unusually_wide_and_tall_covers_keep_their_proportions() {
        let stage = Rect::from_min_size(Pos2::ZERO, vec2(533., 360.));
        let layout = cover_layout(stage.width(), stage.height());
        for shape in [0.35, 0.75, 1., 1.8, 3.] {
            let rect = CaseGeometry::new(stage, layout, 0., shape).bounds();
            assert!((rect.aspect_ratio() - shape).abs() < 0.001);
            assert!(stage.contains_rect(rect));
        }
    }

    #[test]
    fn cases_are_sized_by_height_within_limits() {
        let layout = cover_layout(1000.0, 400.0);
        assert!(layout.case_width * (1.5 + REFLECTION) < 400.0);
        assert!(layout.case_width * (1.5 + REFLECTION) > 380.0);
        assert_eq!(cover_layout(1000.0, 50.0).case_width, 60.0);
        assert_eq!(cover_layout(1000.0, 2000.0).case_width, 300.0);
        assert_eq!(cover_layout(1000.0, MAX_STAGE).case_width, 300.0);
        assert!(cover_layout(1000.0, MAX_STAGE - 10.0).case_width < 300.0);
        assert_eq!(
            cover_layout(800.0, 500.0).case_width,
            cover_layout(3000.0, 500.0).case_width
        );
    }

    #[test]
    fn a_wider_stage_draws_more_cases_reaching_past_both_edges() {
        for width in [600.0, 1300.0, 2500.0, 3800.0] {
            let layout = cover_layout(width, 600.0);
            let outermost = layout.case_width * (FIRST_GAP + (layout.reach - 1) as f32 * GAP);
            assert!(outermost > width / 2.0, "{width}px: last case inside edge");
        }
        assert!(cover_layout(2500.0, 600.0).reach > cover_layout(1300.0, 600.0).reach);
    }

    #[test]
    fn a_narrow_stage_still_draws_the_neighbors() {
        assert!(cover_layout(100.0, 600.0).reach >= 2);
    }

    #[test]
    fn a_case_keeps_the_standard_height_when_tall_and_area_when_wide() {
        let area = |shape: f32| case_scale(shape).powi(2) / shape;
        assert_eq!(case_scale(2.0 / 3.0), 1.0);
        assert!((case_scale(0.55) - 0.55 * 1.5).abs() < 1e-6);
        for shape in [0.8_f32, 1.0, 1.13, 1.5] {
            assert!((area(shape) - 1.5).abs() < 1e-5, "{shape}");
        }
        assert!((case_scale(1.5) - 1.5).abs() < 1e-6);
    }

    #[test]
    fn a_mouse_notch_moves_one_cover_and_a_touchpad_adds_up() {
        let mut left = 0.0;
        for _ in 0..5 {
            let step = wheel_steps(left, 100.0);
            assert_eq!(step.steps, 1);
            left = step.left;
        }
        assert_eq!(
            wheel_steps(0.0, -100.0),
            WheelResult {
                steps: -1,
                left: 0.0
            }
        );
        assert_eq!(
            wheel_steps(0.0, 20.0),
            WheelResult {
                steps: 0,
                left: 20.0
            }
        );
        assert_eq!(
            wheel_steps(50.0, 20.0),
            WheelResult {
                steps: 1,
                left: 10.0
            }
        );
        assert_eq!(
            wheel_steps(-50.0, -20.0),
            WheelResult {
                steps: -1,
                left: -10.0
            }
        );
    }

    #[test]
    fn notches_arriving_in_one_frame_each_move_a_cover() {
        assert_eq!(wheel_frame(0.0, [100.0, 100.0, 100.0]).steps, 3);
        assert_eq!(wheel_frame(0.0, [-60.0, -60.0]).steps, -2);
        assert_eq!(
            wheel_frame(30.0, [20.0, 20.0]),
            WheelResult {
                steps: 1,
                left: 10.0
            }
        );
        assert_eq!(
            wheel_frame(15.0, []),
            WheelResult {
                steps: 0,
                left: 15.0
            }
        );
    }

    #[test]
    fn a_drag_moves_one_cover_per_spacing_and_stops_at_the_ends() {
        assert_eq!(drag_step(3, 9, 0.0, -50.0, 100.0), (3, 50.0));
        assert_eq!(drag_step(3, 9, 50.0, -60.0, 100.0), (4, 10.0));
        assert_eq!(drag_step(3, 9, 0.0, 250.0, 100.0), (1, -50.0));
        // Pushing past either end keeps nothing to unwind on the way back.
        assert_eq!(drag_step(0, 9, 0.0, 40.0, 100.0), (0, 0.0));
        assert_eq!(drag_step(1, 9, 0.0, 400.0, 100.0), (0, 0.0));
        assert_eq!(drag_step(9, 9, 0.0, -40.0, 100.0), (9, 0.0));
        assert_eq!(drag_step(0, 9, 0.0, -40.0, 100.0), (0, 40.0));
    }

    #[test]
    fn the_thumb_is_one_games_share_of_the_track_with_a_floor() {
        assert_eq!(thumb_width(400., 2), 200.);
        assert!((thumb_width(300., 3) - 100.).abs() < 1e-4);
        assert_eq!(thumb_width(400., 4), 100.);
        assert_eq!(thumb_width(400., 1000), MIN_THUMB);
        assert_eq!(thumb_width(400., 1), 400.);
    }

    #[test]
    fn a_slider_held_on_a_boundary_keeps_its_game() {
        // Held anywhere around the midpoint between 2 and 3, the pick never flips.
        for at in [2.45, 2.5, 2.55, 2.6] {
            assert_eq!(scrub_pick(2, at, 9), 2, "{at}");
            assert_eq!(scrub_pick(3, at, 9), 3, "{at}");
        }
        assert_eq!(scrub_pick(2, 2.65, 9), 3);
        assert_eq!(scrub_pick(3, 2.35, 9), 2);
        // A far jump lands on the nearest game, within the row.
        assert_eq!(scrub_pick(0, 7.2, 9), 7);
        assert_eq!(scrub_pick(0, 12.0, 9), 9);
    }

    #[test]
    fn glide_eases_toward_target_and_jumps_without_animations() {
        // One step glides exactly as it always has.
        let one = glide_step(0.0, 1.0, 0.065, true);
        assert!((one - (1.0 - (-1.0f32).exp())).abs() < 1e-3, "{one}");
        assert_eq!(glide_step(1.999, 2.0, 0.016, true), 2.0);
        assert_eq!(glide_step(0.0, 5.0, 0.016, false), 5.0);
    }

    #[test]
    fn a_far_glide_catches_up_smoothly_at_any_frame_rate() {
        // Faster than a plain ease when far, never past the target.
        let plain = 10.0 - 10.0 * (-0.016f32 / GLIDE_SECONDS).exp();
        let fast = glide_step(0.0, 10.0, 0.016, true);
        assert!(fast > plain && fast < 10.0, "{fast} vs {plain}");
        // The same travel in one 48 ms frame as in three 16 ms ones.
        let three = (0..3).fold(0.0, |at, _| glide_step(at, 10.0, 0.016, true));
        assert!((glide_step(0.0, 10.0, 0.048, true) - three).abs() < 0.02);
        // A reversal turns at once: the next frame moves toward the new target.
        let at = glide_step(0.0, 6.0, 0.016, true);
        assert!(glide_step(at, 0.0, 0.016, true) < at);
        // A long jump keeps moving forward every frame and lands exactly.
        let mut at = 0.0;
        for _ in 0..200 {
            let next = glide_step(at, 30.0, 1.0 / 60.0, true);
            assert!(next >= at && next <= 30.0);
            at = next;
        }
        assert_eq!(at, 30.0);
    }

    #[test]
    fn a_step_after_a_controller_wakes_the_app_still_glides() {
        if !animations_enabled() {
            return;
        }
        let ctx = Context::default();
        let mut state = State::default();
        let frame = |time: f64, state: &mut State, target: usize| {
            let raw = RawInput {
                time: Some(time),
                ..Default::default()
            };
            let mut position = 0.0;
            let _ = ctx.run(raw, |ctx| position = state.advance(ctx, target));
            position
        };
        assert_eq!(frame(0.0, &mut state, 0), 0.0);
        // The controller thread wakes the idle app the way pad.rs does.
        ctx.request_repaint();
        let first = frame(2.0, &mut state, 1);
        assert!(first > 0.0 && first < 0.5, "{first}");
        let second = frame(2.004, &mut state, 1);
        assert!(second > first && second < 1.0, "{second}");
    }

    #[test]
    fn perspective_projection_turns_neighbors_inward_and_lowers_them() {
        let stage = Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 500.0));
        let layout = cover_layout(stage.width(), stage.height());
        let center = CaseGeometry::new(stage, layout, 0.0, 2.0 / 3.0).corners();
        let right = CaseGeometry::new(stage, layout, 1.0, 2.0 / 3.0).corners();
        let left = CaseGeometry::new(stage, layout, -1.0, 2.0 / 3.0).corners();

        assert!((center[3].y - center[2].y).abs() < 1e-3);
        assert!((center[0].y - center[1].y).abs() < 1e-3);

        // Right neighbor's near (left) edge is taller than its far (right) edge.
        let right_near_h = right[3].y - right[0].y;
        let right_far_h = right[2].y - right[1].y;
        assert!(right_near_h > right_far_h);

        // Left neighbor's near (right) edge is taller than its far (left) edge.
        let left_near_h = left[2].y - left[1].y;
        let left_far_h = left[3].y - left[0].y;
        assert!(left_near_h > left_far_h);

        // Neighbors sit slightly lower on screen than the center case.
        assert!(right[3].y > center[3].y);
        assert!(left[2].y > center[2].y);
    }
}
