//! The bar along the bottom: the categories at the left, the platform carousel
//! in the middle, and Scan again and Settings at the right.
use super::*;

pub(super) const BAR_HEIGHT: f32 = 74.;
/// A category, Scan again or Settings.
const TILE: Vec2 = vec2(74., 60.);
/// From one platform to the next in the carousel.
const SLOT: f32 = 82.;
const PLATFORM_TILE: Vec2 = vec2(72., 56.);
/// The side of the square a platform's mark looks as large as.
const MARK: f32 = 28.;
const MARK_WIDTH: f32 = 66.;
/// Room for LB and RB at either end of the carousel.
const SHOULDER: Vec2 = vec2(40., 26.);
/// The most platforms in sight at once, as in a console's menu bar.
const MAX_SHOWN: usize = 7;

/// What stands for a platform: its logo, or a page's or kind's icon.
pub(super) enum Mark {
    Platform(logos::Platform),
    Icon(&'static str),
}

/// A place along the bar that keyboard and controller focus can rest on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stop {
    Category(Category),
    /// 0 is every platform, then `App::platforms` in order.
    Platform(usize),
    Scan,
    Settings,
}

impl App {
    pub(super) fn stops(&self) -> usize {
        Category::ALL.len() + self.platforms.len() + 3
    }

    pub(super) fn stop(&self, i: usize) -> Stop {
        let platforms = self.platforms.len() + 1;
        match i {
            0..3 => Stop::Category(Category::ALL[i]),
            _ if i < 3 + platforms => Stop::Platform(i - 3),
            _ if i == 3 + platforms => Stop::Scan,
            _ => Stop::Settings,
        }
    }

    /// The open platform's place in the carousel, where focus enters the bar.
    pub(super) fn platform_stop(&self) -> usize {
        let open = self.scope.platform.as_ref();
        3 + open
            .and_then(|open| self.platforms.iter().position(|p| p == open))
            .map_or(0, |i| i + 1)
    }

    pub(super) fn activate(&mut self, ctx: &Context, stop: Stop) {
        match stop {
            Stop::Category(category) => self.open_category(category),
            Stop::Platform(i) => {
                let platform = i.checked_sub(1).map(|i| self.platforms[i].clone());
                self.open_platform(platform);
            }
            Stop::Scan => self.run(ctx, Change::Refresh),
            Stop::Settings => {
                if self.settings.take().is_none() {
                    self.settings = Some(SettingsTab::General);
                }
            }
        }
    }

    /// The icon for a page or a kind of program that has no logo.
    pub(super) fn platform_icon(&self, name: &str) -> Option<&'static str> {
        match self.lib.pages.iter().find(|page| page.name == name) {
            Some(page) => Some(page.icon),
            None if name == catalog::system_name("pc") => Some("games"),
            None if name == catalog::system_name("programs") => Some("apps"),
            None => None,
        }
    }

    pub(super) fn platform_mark(&self, platform: Option<&str>) -> Option<Mark> {
        match platform {
            None => Some(Mark::Icon("library")),
            Some(name) => logos::platform(name)
                .map(Mark::Platform)
                .or_else(|| self.platform_icon(name).map(Mark::Icon)),
        }
    }

    /// The size `mark` takes in a square of `side`, at most `max_width` wide.
    pub(super) fn mark_size(&mut self, mark: Option<&Mark>, side: f32, max_width: f32) -> Vec2 {
        let natural = match mark {
            Some(Mark::Platform(platform)) => self.marks.natural(platform.id, platform.png()),
            Some(Mark::Icon(id)) => match logos::page_icon_png(id) {
                Some(png) => self.marks.natural(id, png),
                None => return Vec2::ZERO,
            },
            None => return Vec2::ZERO,
        };
        let size = logos::optical(natural, side, max_width);
        // Icons are drawn with their padding, so they look as large as logos.
        if matches!(mark, Some(Mark::Icon(_))) {
            size * 0.92
        } else {
            size
        }
    }

    /// Draws `mark` centered in `rect`: in color when `active`, else muted.
    pub(super) fn paint_mark(
        &mut self,
        p: &Painter,
        mark: Option<&Mark>,
        rect: Rect,
        active: bool,
        opacity: f32,
    ) {
        let c = colors();
        let muted = c.muted.gamma_multiply(0.92);
        match mark {
            Some(Mark::Platform(platform)) => {
                self.marks
                    .platform(p, platform, rect, active, muted, opacity);
            }
            Some(Mark::Icon(id)) => {
                if let Some(png) = logos::page_icon_png(id) {
                    let tint = if active { c.text } else { muted }.gamma_multiply(opacity);
                    let tone = logos::Tone::Mono;
                    self.marks
                        .paint(p, id, png, rect, Align2::CENTER_CENTER, tone, tint);
                }
            }
            None => {}
        }
    }

    pub(super) fn bottom_bar(&mut self, ui: &mut Ui) {
        let rect = ui.max_rect();
        let ctx = ui.ctx().clone();
        let focus = (self.cursor.area == Area::Bar).then_some(self.cursor.stop);
        let ready = self.confirm.is_none() && !self.dialog_open(&ctx);
        let mut chosen = None;

        let mut x = rect.left();
        for (i, category) in Category::ALL.into_iter().enumerate() {
            let tile = Rect::from_min_size(pos2(x, rect.center().y - TILE.y / 2.), TILE);
            x = tile.right() + 2.;
            let active = self.settings.is_none() && self.scope.category == category;
            let response = tile_button(
                ui,
                tile,
                category.label(),
                active,
                focus == Some(i),
                |p, at, color| match category {
                    Category::All => paint_grid_icon(p, at, color),
                    Category::Favorites => paint_star_icon(p, at, color),
                    Category::Hidden => paint_hidden_icon(p, at, color),
                },
            );
            if response.clicked() {
                chosen = Some(Stop::Category(category));
            }
        }
        let left_end = x;

        let settings = self.stops() - 1;
        let mut x = rect.right();
        for stop in [Stop::Settings, Stop::Scan] {
            let width = if stop == Stop::Scan {
                TILE.x + 12.
            } else {
                TILE.x
            };
            let tile = Rect::from_min_size(
                pos2(x - width, rect.center().y - TILE.y / 2.),
                vec2(width, TILE.y),
            );
            x = tile.left() - 2.;
            let (label, at) = match stop {
                Stop::Scan => ("Scan again", settings - 1),
                _ => ("Settings", settings),
            };
            let scanning = stop == Stop::Scan && self.scan.is_some();
            let active = stop == Stop::Settings && self.settings.is_some();
            let issues = self.lib.issues.len();
            let response = tile_button(
                ui,
                tile,
                label,
                active,
                focus == Some(at),
                |p, at, color| {
                    if stop == Stop::Scan {
                        paint_scan_icon(
                            p,
                            at,
                            if scanning {
                                color.gamma_multiply(0.5)
                            } else {
                                color
                            },
                        );
                        if issues > 0 {
                            p.circle_filled(at + vec2(11., -10.), 3.5, colors().warning);
                        }
                    } else {
                        paint_gear_icon(p, at, color);
                    }
                },
            );
            let response = match stop {
                Stop::Scan => response.on_hover_text(self.scan_status()),
                _ => response,
            };
            if response.clicked() && !scanning {
                chosen = Some(stop);
            }
        }
        let right_start = x;

        // Centered on the window, as far as the groups at either side allow.
        let half = (rect.center().x - left_end).min(right_start - rect.center().x) - 12.;
        if half > SHOULDER.x + SLOT / 2. {
            let strip = Rect::from_center_size(rect.center(), vec2(half * 2., rect.height()));
            chosen = self.platform_strip(ui, strip, focus, ready).or(chosen);
        }
        if ready && let Some(stop) = chosen {
            self.cursor.area = Area::Mouse;
            self.activate(&ctx, stop);
        }
    }

    /// Hover text for Scan again: what the last scan found.
    fn scan_status(&self) -> String {
        if self.scan.is_some() && self.saved_orders.is_empty() {
            return "Scanning folders…".into();
        }
        let emulators = self.lib.installs.len();
        let mut status = format!(
            "{emulators} {} found. The last scan took {} ms.",
            if emulators == 1 {
                "emulator"
            } else {
                "emulators"
            },
            self.lib.elapsed.as_millis()
        );
        if !self.lib.issues.is_empty() {
            status += "\nScan notes are in View options.";
        }
        status
    }

    /// Every platform and page, the focused or open one in the middle.
    fn platform_strip(
        &mut self,
        ui: &mut Ui,
        strip: Rect,
        focus: Option<usize>,
        ready: bool,
    ) -> Option<Stop> {
        let c = colors();
        let gamepad = self.cursor.gamepad;
        let keys = self.cursor.area != Area::Mouse;
        let mut chosen = None;
        let count = self.platforms.len() + 1;
        // As many as fit, at most MAX_SHOWN, and an odd number when they scroll
        // so the open one has a middle to sit in.
        let fit = ((strip.width() - 2. * (SHOULDER.x + 8.)) / SLOT)
            .floor()
            .max(1.) as usize;
        let mut shown = count.min(fit).min(MAX_SHOWN);
        if shown < count && shown.is_multiple_of(2) {
            shown = (shown - 1).max(1);
        }
        let lane =
            Rect::from_center_size(strip.center(), vec2(shown as f32 * SLOT, strip.height()));
        for (side, step) in [(-1., -1), (1., 1)] {
            let center = if side < 0. {
                lane.left_center() - vec2(8. + SHOULDER.x / 2., 0.)
            } else {
                lane.right_center() + vec2(8. + SHOULDER.x / 2., 0.)
            };
            let badge = Rect::from_center_size(center, SHOULDER);
            let label = match (keys, gamepad, side < 0.) {
                (true, true, true) => "LB",
                (true, true, false) => "RB",
                (true, false, true) => "Q",
                (true, false, false) => "E",
                (false, _, true) => "‹",
                (false, _, false) => "›",
            };
            let tip = if side < 0. {
                "Previous platform"
            } else {
                "Next platform"
            };
            let response = ui
                .interact(badge, Id::new(("platform step", step)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(tip);
            response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, tip));
            let lit = response.hovered() || response.has_focus();
            let p = ui.painter();
            p.rect(
                badge,
                7,
                if lit {
                    c.hovered.gamma_multiply(0.6)
                } else {
                    Color32::TRANSPARENT
                },
                Stroke::new(
                    1.2_f32,
                    c.muted.gamma_multiply(if lit { 0.9 } else { 0.55 }),
                ),
                StrokeKind::Inside,
            );
            let font = if keys {
                theme::semibold(12.5)
            } else {
                FontId::proportional(20.)
            };
            let galley = p.layout_no_wrap(label.into(), font, c.muted);
            let at = badge.center() - galley.size() / 2. - vec2(0., if keys { 0. } else { 1.5 });
            p.galley(theme::snap_pos(p, at), galley, c.muted);
            if ready && response.clicked() {
                self.cursor.area = Area::Mouse;
                self.step_platform(step as isize);
            }
        }

        let open = self.platform_stop() - 3;
        let centered = match focus {
            Some(stop) if matches!(self.stop(stop), Stop::Platform(_)) => stop - 3,
            _ => open,
        };
        // Centered, except near either end, where the row stays full instead.
        let half = (shown - 1) as f32 / 2.;
        let centered = (centered as f32).clamp(half, (count - 1) as f32 - half);
        let animation = ui.style().animation_time * 1.8;
        let shift =
            ui.ctx()
                .animate_value_with_time(Id::new("platform strip"), centered, animation);
        let painter = ui.painter().with_clip_rect(lane);
        let names: Vec<Option<String>> = std::iter::once(None)
            .chain(self.platforms.iter().cloned().map(Some))
            .collect();
        for (i, name) in names.iter().enumerate() {
            let x = lane.center().x + (i as f32 - shift) * SLOT;
            // How far inside the lane the tile is, in tiles: it fades at the edges.
            let inside = (lane.width() / 2. - (x - lane.center().x).abs()) / SLOT + 0.5;
            if inside <= 0. {
                continue;
            }
            let fade = inside.min(1.);
            let tile = Rect::from_center_size(pos2(x, strip.center().y), PLATFORM_TILE);
            let response = ui
                .interact(
                    tile.intersect(lane),
                    Id::new(("platform", i)),
                    Sense::click(),
                )
                .on_hover_cursor(CursorIcon::PointingHand);
            let mark = self.platform_mark(name.as_deref());
            let title = match (&mark, name) {
                (Some(Mark::Platform(platform)), _) => platform.full_name.to_owned(),
                (_, Some(name)) => name.clone(),
                (_, None) => "All Platforms".into(),
            };
            response.widget_info(|| {
                WidgetInfo::selected(WidgetType::SelectableLabel, true, i == open, &title)
            });
            let active = i == open && self.settings.is_none();
            let lit = response.hovered() && self.cursor.area == Area::Mouse;
            let brand = match &mark {
                Some(Mark::Platform(platform)) => logos::brand_or(platform, c.glow),
                _ => c.glow,
            };
            if active {
                painter.rect_filled(tile, 12, brand.gamma_multiply(0.16 * fade));
            } else if lit {
                painter.rect_filled(tile, 12, c.hovered.gamma_multiply(0.45 * fade));
            }
            if focus == Some(i + 3) {
                painter.rect_stroke(tile, 12, Stroke::new(2_f32, c.glow), StrokeKind::Inside);
            }
            let size = self.mark_size(mark.as_ref(), MARK, MARK_WIDTH);
            if size == Vec2::ZERO {
                let font = theme::semibold(12.5);
                let color = if active { c.text } else { c.muted };
                let mut job = egui::text::LayoutJob::simple_singleline(title.clone(), font, color);
                job.wrap.max_width = tile.width() - 8.;
                job.wrap.max_rows = 2;
                job.halign = Align::Center;
                let galley = painter.layout_job(job);
                let at = tile.center() - vec2(0., galley.size().y / 2.);
                painter.galley(theme::snap_pos(&painter, at), galley, color);
            } else {
                let at = Rect::from_center_size(tile.center(), size);
                self.paint_mark(&painter, mark.as_ref(), at, active, fade);
            }
            let response = response.on_hover_text(&title);
            if response.clicked() && fade > 0.5 {
                chosen = Some(Stop::Platform(i));
            }
            if self.scan.is_none()
                && !self.lib.recovery_needed
                && let Some(page) = self
                    .lib
                    .pages
                    .iter()
                    .find(|p| Some(&p.name) == name.as_ref())
                    .cloned()
            {
                response.context_menu(|ui| {
                    theme::menu(ui);
                    if ui.button("Edit page…").clicked() {
                        self.page_dialog = Some(pages::PageDialog::Edit {
                            old: Some(page.clone()),
                            game: None,
                            page: page.clone(),
                        });
                        ui.close();
                    } else if ui.button("Remove page…").clicked() {
                        self.page_dialog = Some(pages::PageDialog::Remove(page.name.clone()));
                        ui.close();
                    }
                });
            }
        }

        let hovered = ui.input(|i| i.pointer.hover_pos().is_some_and(|p| lane.contains(p)));
        if ready && hovered {
            let step = carousel::wheel_frame(self.platform_wheel, carousel::wheel_deltas(ui));
            self.platform_wheel = step.left;
            if step.steps != 0 {
                self.cursor.area = Area::Mouse;
                self.step_platform(step.steps as isize);
            }
        }
        chosen
    }
}

/// A square button with an icon over a small label.
fn tile_button(
    ui: &mut Ui,
    rect: Rect,
    label: &str,
    active: bool,
    focused: bool,
    icon: impl FnOnce(&Painter, Pos2, Color32),
) -> Response {
    let response = ui
        .interact(rect, Id::new(("bar", label)), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    response.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, true, active, label));
    let c = colors();
    let p = ui.painter();
    let lit = response.hovered() || response.has_focus();
    if active {
        p.rect_filled(rect, 12, c.glow.gamma_multiply(0.18));
    } else if lit {
        p.rect_filled(rect, 12, c.hovered.gamma_multiply(0.45));
    }
    if focused || response.has_focus() {
        p.rect_stroke(rect, 12, Stroke::new(2_f32, c.glow), StrokeKind::Inside);
    }
    let color = if active || lit {
        c.text
    } else {
        c.text.gamma_multiply(0.8)
    };
    icon(p, theme::snap_pos(p, rect.center() - vec2(0., 9.)), color);
    let font = if active {
        theme::semibold(12.5)
    } else {
        FontId::proportional(12.5)
    };
    let galley = p.layout_no_wrap(label.into(), font, color);
    let at = pos2(
        rect.center().x - galley.size().x / 2.,
        rect.bottom() - 6. - galley.size().y,
    );
    p.galley(theme::snap_pos(p, at), galley, color);
    response
}

fn stroke(color: Color32) -> Stroke {
    Stroke::new(1.7_f32, color)
}

pub(super) fn paint_grid_icon(p: &Painter, at: Pos2, color: Color32) {
    for (dx, dy) in [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)] {
        let square = Rect::from_center_size(at + vec2(dx, dy) * 5.5, Vec2::splat(8.));
        p.rect_stroke(square, 2, stroke(color), StrokeKind::Middle);
    }
}

pub(super) fn paint_star_icon(p: &Painter, at: Pos2, color: Color32) {
    let points = (0..10)
        .map(|i| {
            let angle = std::f32::consts::PI * (i as f32 / 5. - 0.5);
            let radius = if i % 2 == 0 { 11. } else { 4.8 };
            at + vec2(angle.cos(), angle.sin()) * radius + vec2(0., 1.)
        })
        .collect();
    p.add(Shape::closed_line(points, stroke(color)));
}

pub(super) fn paint_hidden_icon(p: &Painter, at: Pos2, color: Color32) {
    p.add(Shape::ellipse_stroke(at, vec2(10.5, 6.5), stroke(color)));
    p.circle_stroke(at, 2.8, stroke(color));
    p.line_segment([at + vec2(-9., -9.), at + vec2(9., 9.)], stroke(color));
}

pub(super) fn paint_scan_icon(p: &Painter, at: Pos2, color: Color32) {
    let (w, h, arm) = (11., 9., 5.);
    for (sx, sy) in [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)] {
        let corner = at + vec2(sx * w, sy * h);
        let line = vec![
            corner + vec2(0., -sy * arm),
            corner,
            corner + vec2(-sx * arm, 0.),
        ];
        p.add(Shape::line(line, stroke(color)));
    }
    p.line_segment([at - vec2(6., 0.), at + vec2(6., 0.)], stroke(color));
}

pub(super) fn paint_gear_icon(p: &Painter, at: Pos2, color: Color32) {
    let teeth = 8;
    let points = (0..teeth * 4)
        .map(|i| {
            // Each tooth: up its side, across its top, down, then along the rim.
            let angle = std::f32::consts::TAU * (i as f32 - 1.5) / (teeth * 4) as f32;
            let radius = if (i % 4) < 2 { 11. } else { 8.5 };
            at + vec2(angle.cos(), angle.sin()) * radius
        })
        .collect();
    p.add(Shape::closed_line(points, stroke(color)));
    p.circle_stroke(at, 3.6, stroke(color));
}

pub(super) fn paint_menu_icon(p: &Painter, at: Pos2, color: Color32) {
    for dy in [-5., 0., 5.] {
        p.line_segment([at + vec2(-7., dy), at + vec2(7., dy)], stroke(color));
    }
}
