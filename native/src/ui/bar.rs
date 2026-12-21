//! The bar along the bottom: the categories at the left, the platform carousel
//! in the middle, and Scan again and Settings at the right.
use super::*;

pub(super) const BAR_HEIGHT: f32 = 74.;
/// A category, Scan again or Settings.
const TILE: Vec2 = vec2(74., 60.);
/// From one platform to the next in the carousel.
const SLOT: f32 = 82.;
const PLATFORM_TILE: Vec2 = vec2(72., 56.);
/// The side of a bar icon.
const ICON: f32 = 24.;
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
    /// A place in `App::platforms`.
    Platform(usize),
    Scan,
    Settings,
}

impl App {
    pub(super) fn stops(&self) -> usize {
        Category::ALL.len() + self.platforms.len() + 2
    }

    pub(super) fn stop(&self, i: usize) -> Stop {
        let platforms = self.platforms.len();
        match i {
            0..3 => Stop::Category(Category::ALL[i]),
            _ if i < 3 + platforms => Stop::Platform(i - 3),
            _ if i == 3 + platforms => Stop::Scan,
            _ => Stop::Settings,
        }
    }

    /// The open destination's stop, where focus enters the bar.
    pub(super) fn platform_stop(&self) -> usize {
        match &self.scope {
            Scope::Category(open) => Category::ALL.iter().position(|c| c == open).unwrap_or(0),
            Scope::Platform(open) => 3 + self.platforms.iter().position(|p| p == open).unwrap_or(0),
        }
    }

    /// The open platform's place in `App::platforms`.
    fn open_platform(&self) -> Option<usize> {
        let open = self.scope.platform()?;
        self.platforms.iter().position(|p| p == open)
    }

    pub(super) fn activate(&mut self, ctx: &Context, stop: Stop) {
        match stop {
            Stop::Category(category) => self.open(Scope::Category(category)),
            Stop::Platform(i) => self.open(Scope::Platform(self.platforms[i].clone())),
            Stop::Scan => self.run(ctx, Change::Refresh),
            Stop::Settings => {
                if self.settings.take().is_none() {
                    self.settings = Some(SettingsTab::General);
                }
            }
        }
    }

    /// A Lucide icon as large as fits `rect`, in `color`.
    pub(super) fn icon(&mut self, p: &Painter, id: &str, rect: Rect, color: Color32) {
        let (key, png) = logos::icon_png(id);
        debug_assert!(!png.is_empty(), "no bundled icon {id:?}");
        let (align, tone) = (Align2::CENTER_CENTER, logos::Tone::Mono);
        self.marks.paint(p, key, png, rect, align, tone, color);
    }

    /// Which controller's buttons the prompts show.
    pub(super) fn family(&self) -> glyphs::Family {
        glyphs::Family::of(self.buttons, self.input.vendor)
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
        let name = platform?;
        logos::platform(name)
            .map(|platform| Mark::Platform(self.marks.custom(platform)))
            .or_else(|| self.platform_icon(name).map(Mark::Icon))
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
        match mark {
            Some(Mark::Platform(platform)) => {
                let ink = self.marks.ink(platform.id, platform.png());
                logos::weighed(size, ink, side, max_width)
            }
            // Icons are drawn with their padding, so they look as large as logos.
            _ => size * 0.92,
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
        let muted = c.muted;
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
            let active = self.settings.is_none() && self.scope == Scope::Category(category);
            let icon = match category {
                Category::All => "layout-grid",
                Category::Favorites => "star",
                Category::Hidden => "eye-off",
            };
            let response = tile_button(
                ui,
                tile,
                category.label(),
                active,
                focus == Some(i),
                |p, at, color| self.icon(p, icon, at, color),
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
                        let color = if scanning {
                            color.gamma_multiply(0.5)
                        } else {
                            color
                        };
                        self.icon(p, "scan-line", at, color);
                        if issues > 0 {
                            // Caution, not error: something was skipped, nothing broke.
                            let dot = colors().caution;
                            p.circle_filled(at.right_top() + vec2(-1., 1.), 3.5, dot);
                        }
                    } else {
                        self.icon(p, "settings", at, color);
                    }
                },
            );
            // With a controller, RT in the tile's free corner, as LB and RB
            // flank the platforms.
            if stop == Stop::Settings && self.cursor.gamepad && self.cursor.area != Area::Mouse {
                // In the tile's top padding, clear of the gear below it.
                let h = 16.;
                let pad = glyphs::Pad::RightTrigger;
                let w = glyphs::width(pad, h);
                let at = Rect::from_min_size(tile.right_top() + vec2(-w - 2., 1.), vec2(w, h));
                glyphs::paint(ui.painter(), at, self.family(), pad, colors().muted);
            }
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
        if half > SHOULDER.x + SLOT / 2. && !self.platforms.is_empty() {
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
        let status = format!(
            "{emulators} {} found. The last scan took {} ms.",
            if emulators == 1 {
                "emulator"
            } else {
                "emulators"
            },
            self.lib.elapsed.as_millis()
        );
        status + &notes_summary(&self.lib.issues)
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
        let family = self.family();
        let mut chosen = None;
        let count = self.platforms.len();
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
                (true, true, _) => "",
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
            let target = Rect::from_center_size(center, vec2(SHOULDER.x, PLATFORM_TILE.y));
            let response = ui
                .interact(target, Id::new(("platform step", step)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(tip);
            response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, tip));
            let lit = response.hovered() || response.has_focus();
            let p = ui.painter();
            if keys && gamepad {
                let pad = if side < 0. {
                    glyphs::Pad::LeftBumper
                } else {
                    glyphs::Pad::RightBumper
                };
                let glyph = Rect::from_center_size(badge.center(), vec2(SHOULDER.x, 22.));
                glyphs::paint(p, glyph, family, pad, c.muted);
                if ready && response.clicked() {
                    self.cursor.area = Area::Mouse;
                    self.step_platform(step as isize);
                }
                continue;
            }
            if keys {
                // A key cap, as the hints draw keys.
                let stroke = Stroke::new(1.2_f32, c.muted.gamma_multiply(0.55));
                p.rect(badge, 7, Color32::TRANSPARENT, stroke, StrokeKind::Inside);
                let galley = p.layout_no_wrap(label.into(), theme::semibold(12.5), c.muted);
                p.galley(
                    theme::snap_pos(p, badge.center() - galley.size() / 2.),
                    galley,
                    c.muted,
                );
            } else {
                // A bare chevron on a tile-high target, lit like a platform tile.
                let target =
                    Rect::from_center_size(badge.center(), vec2(SHOULDER.x, PLATFORM_TILE.y));
                if lit {
                    p.rect_filled(target, 12, c.hovered.gamma_multiply(0.45));
                }
                if response.has_focus() {
                    p.rect_stroke(target, 12, Stroke::new(2_f32, c.glow), StrokeKind::Inside);
                }
                let icon = if side < 0. {
                    "chevron-left"
                } else {
                    "chevron-right"
                };
                let at = Rect::from_center_size(badge.center(), Vec2::splat(20.));
                self.icon(p, icon, at, if lit { c.text } else { c.muted });
            }
            if ready && response.clicked() {
                self.cursor.area = Area::Mouse;
                self.step_platform(step as isize);
            }
        }

        let open = self.open_platform();
        // While All, Favorites or Hidden is open the row stays where it was.
        let centered = match focus.map(|stop| self.stop(stop)) {
            Some(Stop::Platform(i)) => i,
            _ => open.unwrap_or(self.strip_anchor),
        }
        .min(count - 1);
        self.strip_anchor = centered;
        // Centered, except near either end, where the row stays full instead.
        let half = (shown - 1) as f32 / 2.;
        let centered = (centered as f32).clamp(half, (count - 1) as f32 - half);
        let animation = ui.style().animation_time * 1.8;
        let shift =
            ui.ctx()
                .animate_value_with_time(Id::new("platform strip"), centered, animation);
        let painter = ui.painter().with_clip_rect(lane);
        let names = self.platforms.clone();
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
            let mark = self.platform_mark(Some(name));
            let title = match &mark {
                Some(Mark::Platform(platform)) => platform.full_name.to_owned(),
                _ => name.clone(),
            };
            let active = Some(i) == open && self.settings.is_none();
            response.widget_info(|| {
                WidgetInfo::selected(WidgetType::SelectableLabel, true, active, &title)
            });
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
                && let Some(page) = self.lib.pages.iter().find(|p| p.name == *name).cloned()
            {
                response.context_menu(|ui| {
                    theme::menu(ui);
                    ui.set_min_width(200.);
                    if self.menu_row(ui, "pencil", "Edit page…").clicked() {
                        self.page_dialog = Some(pages::PageDialog::Edit {
                            old: Some(page.clone()),
                            game: None,
                            page: page.clone(),
                        });
                        ui.close();
                    } else if self.menu_row(ui, "trash-2", "Remove page…").clicked() {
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
    icon: impl FnOnce(&Painter, Rect, Color32),
) -> Response {
    let response = ui
        .interact(rect, Id::new(("bar", label)), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    response.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, true, active, label));
    let c = colors();
    let p = ui.painter();
    let lit = response.hovered() || response.has_focus();
    if active {
        p.rect_filled(rect, 12, c.glow.gamma_multiply(0.14));
    } else if lit {
        p.rect_filled(rect, 12, c.hovered.gamma_multiply(0.45));
    }
    if focused || response.has_focus() {
        p.rect_stroke(rect, 12, Stroke::new(2_f32, c.glow), StrokeKind::Inside);
    }
    // Opaque muted ink, not faded text: it keeps its contrast on any backdrop.
    let color = if active || lit { c.text } else { c.muted };
    icon(
        p,
        Rect::from_center_size(rect.center() - vec2(0., 9.), Vec2::splat(ICON)),
        color,
    );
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

/// The scan notes, for the Scan again tooltip: how many, the first two as
/// they read, and where to see them all. Empty when there are none.
fn notes_summary(notes: &[String]) -> String {
    const SHOWN: usize = 2;
    if notes.is_empty() {
        return String::new();
    }
    let mut summary = match notes.len() {
        1 => "\n\n1 scan note:".to_owned(),
        n => format!("\n\n{n} scan notes:"),
    };
    // The first line says it plainly; the path and Windows' words stay in Settings.
    for note in notes
        .iter()
        .take(SHOWN)
        .map(|n| n.lines().next().unwrap_or_default())
    {
        let short: String = note.chars().take(90).collect();
        let cut = if short.len() < note.len() { "…" } else { "" };
        summary += &format!("\n• {short}{cut}");
    }
    if notes.len() > SHOWN {
        summary += &format!("\n…and {} more.", notes.len() - SHOWN);
    }
    let them = if notes.len() == 1 { "It is" } else { "All are" };
    summary + &format!("\n{them} under Scan notes in the menu at the top right.")
}

#[cfg(test)]
mod notes_tests {
    use super::notes_summary;

    #[test]
    fn the_scan_tooltip_counts_and_quotes_the_notes() {
        assert_eq!(notes_summary(&[]), "");
        let one = notes_summary(&["Skipped playlist a.m3u. Not a playlist.".into()]);
        assert!(one.contains("1 scan note:\n• Skipped playlist a.m3u. Not a playlist."));
        assert!(one.ends_with("It is under Scan notes in the menu at the top right."));
        let long = "Program unavailable. ".repeat(10);
        let three = notes_summary(&[long, "Second".into(), "Third".into()]);
        assert!(three.contains("3 scan notes:"));
        assert!(three.contains("…\n• Second") && !three.contains("Third"));
        assert!(three.contains("…and 1 more.") && three.contains("All are under"));
        // Only a note's plain first line; its path and Windows' words stay in Settings.
        let note = "Addedami couldn't access the folder Games.\nD:\\Games — Access is denied. (os error 5)";
        let tip = notes_summary(&[note.into()]);
        assert!(
            tip.contains("• Addedami couldn't access the folder Games.\n")
                && !tip.contains("os error")
        );
    }
}
