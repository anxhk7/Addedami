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
/// Horizontal subdivisions per textured quad so perspective foreshortening stays smooth.
const STRIPS: usize = 8;
/// Height reserved below the stage for the title, metadata pill, and play controls.
const CAPTION_HEIGHT: f32 = 132.0;
const COMPACT_CAPTION_HEIGHT: f32 = 104.0;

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
}

impl State {
    pub fn snap(&mut self) {
        self.position = None;
        self.wheel = 0.0;
        self.drag = 0.0;
    }

    pub fn advance(&mut self, ctx: &Context, target: usize) -> f32 {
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
        // A glide starting from rest follows an idle gap, and a controller's
        // wake-up makes egui report that whole gap as the frame time.
        let dt = ctx.input(|i| {
            if current.fract() == 0.0 {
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
    let dt = dt.max(0.0);
    let eased = target + (current - target) * (-dt / GLIDE_SECONDS).exp();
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
    fn paint_quad(
        &self,
        painter: &Painter,
        texture: Option<TextureId>,
        ly: [f32; 2],
        v: [f32; 2],
        colors: [Color32; 2],
    ) {
        let mut mesh = match texture {
            Some(id) => Mesh::with_texture(id),
            None => Mesh::default(),
        };
        for step in 0..=STRIPS {
            let u = step as f32 / STRIPS as f32;
            let (uv_top, uv_bottom) = if texture.is_some() {
                (pos2(u, v[0]), pos2(u, v[1]))
            } else {
                (Pos2::ZERO, Pos2::ZERO)
            };
            mesh.vertices.push(Vertex {
                pos: self.project(u, ly[0]),
                uv: uv_top,
                color: colors[0],
            });
            mesh.vertices.push(Vertex {
                pos: self.project(u, ly[1]),
                uv: uv_bottom,
                color: colors[1],
            });
        }
        for step in 0..STRIPS {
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
        let caption_height = if compact_caption {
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
            let deltas: Vec<f32> = ui.input(|i| {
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
            });
            let step = wheel_frame(self.carousel.wheel, deltas);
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

        for slot in order {
            let index = self.visible[slot];
            let offset = slot as f32 - position;
            let (cover_tex, icon_tex, chosen) = {
                let game = &self.lib.games[index];
                let art = self.art.as_mut().and_then(|a| a.get(index, game));
                (
                    art.and_then(|a| a.cover.clone()),
                    art.and_then(|a| a.icon.clone()),
                    art.is_some_and(|a| a.chosen),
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
                );
                geom.paint_quad(
                    &stage_painter,
                    Some(tex.id()),
                    [-geom.case_h, 0.0],
                    [0.0, 1.0],
                    [tint, tint],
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
                );
                geom.paint_quad(
                    &stage_painter,
                    None,
                    [-geom.case_h, 0.0],
                    [0.0, 1.0],
                    [fill, fill],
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
            if is_center && offset.abs() < 0.35 {
                let b = geom.bounds();
                stage_painter.rect_stroke(
                    b.expand(1.5),
                    2,
                    Stroke::new(3_f32, colors().glow.gamma_multiply(0.16)),
                    StrokeKind::Outside,
                );
            }
            let active_border = (is_center && self.cursor.area == Area::Grid)
                || response.has_focus()
                || (self.cursor.area == Area::Mouse && response.hovered());
            let stroke = if active_border {
                Stroke::new(if is_center { 2.4_f32 } else { 1.8_f32 }, colors().glow)
            } else if is_center {
                Stroke::new(1.2_f32, colors().text.gamma_multiply(0.31))
            } else {
                Stroke::new(1.0_f32, colors().glass_edge.gamma_multiply(0.28))
            };
            stage_painter.add(Shape::closed_line(geom.corners().to_vec(), stroke));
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
            let has_problem = self
                .art
                .as_ref()
                .is_some_and(|a| a.problem(index).is_some());
            if self.scan.is_none() {
                response.context_menu(|ui| {
                    self.game_context_menu(ui, index, chosen, has_problem, &mut actions);
                });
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
        let gamepad = self.cursor.gamepad;
        ui.add_space(if compact_caption { 4.0 } else { 10.0 });
        ui.vertical_centered(|ui| {
            let mut job = egui::text::LayoutJob::simple_singleline(
                title,
                theme::semibold(if compact_caption { 18.5 } else { 21.5 }),
                colors().text,
            );
            job.wrap.max_width = (avail.x - 40.0).clamp(120.0, 680.0);
            job.wrap.max_rows = 1;
            ui.label(job)
                .on_hover_text(&self.lib.games[center_index].name);
            let source = catalog::system_name(self.lib.games[center_index].system);
            let count = format!("{} of {}", target + 1, len);
            let p = ui.painter();
            let c = colors();
            let meta_size = if compact_caption { 12. } else { 13. };
            let source = p.layout_no_wrap(
                source.into(),
                theme::semibold(meta_size),
                c.text.gamma_multiply(0.9),
            );
            let count = p.layout_no_wrap(count, FontId::proportional(meta_size), c.muted);
            let icon_width = if center_icon.is_some() { 24. } else { 0. };
            let width = icon_width + source.size().x + 22. + count.size().x + 24.;
            let pill_h = if compact_caption { 22. } else { 25. };
            let (row, _) = ui.allocate_exact_size(vec2(width, pill_h), Sense::hover());
            let pill = theme::snap_rect(ui.painter(), row);
            ui.painter().rect(
                pill,
                pill_h * 0.5,
                c.surface_deep.gamma_multiply(0.92),
                Stroke::new(1_f32, c.outline.gamma_multiply(0.65)),
                StrokeKind::Inside,
            );
            if let Some(texture) = &center_icon {
                let slot =
                    Rect::from_center_size(pill.left_center() + vec2(20., 0.), Vec2::splat(18.));
                paint_icon(ui, texture, slot);
            }
            let start = pill.left_center() + vec2(12. + icon_width, 0.);
            let separator = start + vec2(source.size().x + 11., 0.);
            let p = ui.painter();
            p.galley(
                theme::snap_pos(p, start - vec2(0., source.size().y / 2.)),
                source,
                c.text,
            );
            p.circle_filled(separator, 1.5, c.glow.gamma_multiply(0.65));
            p.galley(
                theme::snap_pos(p, separator + vec2(11., -count.size().y / 2.)),
                count,
                c.muted,
            );
            ui.add_space(if compact_caption { 2. } else { 6. });
            let ctrl_h = if compact_caption { 32. } else { 36. };
            let (controls, _) = ui.allocate_exact_size(vec2(236., ctrl_h), Sense::hover());
            let label = if gamepad {
                "▶  Play  (A)"
            } else {
                "▶  Play  (Enter)"
            };
            let play = Rect::from_center_size(controls.center(), vec2(142., ctrl_h));
            if ui.place(play, theme::primary(label)).clicked() {
                actions.clicked = Some(center_index);
            }
            for (side, name, next) in [
                (-1., "Previous game", target.saturating_sub(1)),
                (1., "Next game", (target + 1).min(len - 1)),
            ] {
                let center = controls.center() + vec2(side * 99., 0.);
                let rect = Rect::from_center_size(center, Vec2::splat(ctrl_h));
                let enabled = target != next;
                let response = ui.interact(
                    rect,
                    Id::new(name),
                    if enabled {
                        Sense::click()
                    } else {
                        Sense::hover()
                    },
                );
                let visuals = ui.style().interact(&response);
                response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, name));
                let stroke = if enabled {
                    if response.hovered() || response.has_focus() {
                        Stroke::new(1.25_f32, c.glow)
                    } else {
                        Stroke::new(1_f32, c.glass_edge.gamma_multiply(0.45))
                    }
                } else {
                    Stroke::new(1_f32, c.outline.gamma_multiply(0.35))
                };
                let fill = if enabled {
                    visuals.weak_bg_fill
                } else {
                    c.surface_deep.gamma_multiply(0.75)
                };
                ui.painter()
                    .rect(rect, 10, fill, stroke, StrokeKind::Inside);
                if enabled {
                    theme::paint_aero_sheen(ui.painter(), rect, 10., 18);
                }
                let ink = if enabled {
                    c.text
                } else {
                    c.muted.gamma_multiply(0.45)
                };
                let tip = center + vec2(side * 2.5, 0.);
                ui.painter().line(
                    vec![
                        center - vec2(side * 2.5, 5.),
                        tip,
                        center - vec2(side * 2.5, -5.),
                    ],
                    Stroke::new(1.9_f32, ink),
                );
                if enabled && response.on_hover_text(name).clicked() {
                    self.cursor.pos = next;
                }
            }
        });

        self.apply_game_actions(ui.ctx(), actions);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn glide_eases_toward_target_and_jumps_without_animations() {
        let mid = glide_step(0.0, 2.0, 0.065, true);
        assert!(mid > 1.2 && mid < 1.35);
        assert_eq!(glide_step(1.999, 2.0, 0.016, true), 2.0);
        assert_eq!(glide_step(0.0, 5.0, 0.016, false), 5.0);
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
