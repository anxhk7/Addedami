use super::*;

/// Height of the header over the library and Settings.
pub(super) const HEADER_HEIGHT: f32 = 56.;
/// The tallest a platform's logo stands in the header.
const LOGO_HEIGHT: f32 = 40.;

// Fit the name in `bounds`. Returns where it is and whether it was cut off.
pub(super) fn title(
    p: &Painter,
    bounds: Rect,
    name: &str,
    color: Color32,
    size: f32,
) -> (Rect, bool) {
    title_font(p, bounds, name, color, FontId::proportional(size))
}

pub(super) fn title_semibold(
    p: &Painter,
    bounds: Rect,
    name: &str,
    color: Color32,
    size: f32,
) -> (Rect, bool) {
    title_font(p, bounds, name, color, theme::semibold(size))
}

fn title_font(p: &Painter, bounds: Rect, name: &str, color: Color32, font: FontId) -> (Rect, bool) {
    let width = bounds.width().max(0.);
    let size = font.size;
    let family = font.family.clone();
    let mut text = p.layout_no_wrap(name.into(), font, color);
    if text.size().x > width {
        let smaller = (size * width / text.size().x).floor().max(size * 0.8);
        let mut job = egui::text::LayoutJob::simple_singleline(
            name.into(),
            FontId::new(smaller, family),
            color,
        );
        job.wrap.max_width = width;
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        text = p.layout_job(job);
    }
    let rect = Align2::LEFT_CENTER.anchor_size(bounds.left_center(), text.size());
    let cut = text.elided;
    p.galley(theme::snap_pos(p, rect.min), text, color);
    (rect, cut)
}

impl App {
    pub(super) fn clear_search(&mut self, ctx: &Context) {
        self.query.clear();
        self.filter_games();
        self.cursor.area = Area::Mouse;
        ctx.memory_mut(|m| m.request_focus(Id::new(SEARCH)));
    }

    /// One row: the wordmark and search at the left, the open platform's
    /// logo centered, Options at the right. Settings keeps only the wordmark.
    pub(super) fn header(&mut self, ui: &mut Ui) {
        let can_search = self.confirm.is_none() && !self.obstructed(ui.ctx());
        let (rect, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), HEADER_HEIGHT), Sense::hover());
        let c = colors();
        let compact = rect.width() < 1000.;
        let p = ui.painter().clone();
        let middle = rect.center().y;
        let wordmark = Rect::from_min_size(
            pos2(rect.left(), middle - 14.),
            vec2(if compact { 136. } else { 170. }, 28.),
        );
        let wordmark = self
            .marks
            .wordmark(&p, wordmark, Align2::LEFT_CENTER, c.text);
        if self.settings.is_some() {
            return;
        }

        let search = Rect::from_min_size(
            pos2(wordmark.right() + 16., middle - 18.),
            vec2(if compact { 168. } else { 220. }, 36.),
        );
        // The platform's whole logo, or a page's or category's name when it
        // has none: centered on the window, or in a narrow one between
        // search and Options.
        let options = Rect::from_center_size(pos2(rect.right() - 20., middle), Vec2::splat(40.));
        let half = (rect.center().x - search.right() - 16.).min(180.);
        let row = if half >= 60. {
            Rect::from_center_size(pos2(rect.center().x, middle), vec2(2. * half, LOGO_HEIGHT))
        } else {
            Rect::from_x_y_ranges(
                search.right() + 16.0..=(options.left() - 16.).max(search.right() + 16.),
                middle - LOGO_HEIGHT / 2.0..=middle + LOGO_HEIGHT / 2.,
            )
        };
        let (name, mark) = self.platform_title();
        let logo = match &mark {
            Some(bar::Mark::Platform(platform)) => Some(platform),
            _ => None,
        };
        // Too narrow a window leaves the name to the platform bar.
        let fits = row.width() >= 40.;
        if fits && let Some(platform) = logo {
            let natural = self.marks.natural(platform.full.0, platform.full.1);
            // As heavy as a square LOGO_HEIGHT * 1.5 across, never taller than the row.
            let size = logos::optical(natural, LOGO_HEIGHT * 1.5, row.width());
            let size = size * (LOGO_HEIGHT / size.y).min(1.);
            let at = Rect::from_center_size(row.center(), size);
            self.marks.full_logo(&p, platform, at, c.text);
            ui.interact(at, Id::new("platform title"), Sense::hover())
                .on_hover_text(platform.full_name);
        } else if fits {
            let icon = self.mark_size(mark.as_ref(), 24., 24.);
            let galley = p.layout_no_wrap(name.clone(), theme::semibold(20.), c.text);
            let gap = if icon.x > 0. { 10. } else { 0. };
            let width = (icon.x + gap + galley.size().x).min(row.width());
            let left = row.center().x - width / 2.;
            let icon_rect = Rect::from_min_size(pos2(left, row.center().y - icon.y / 2.), icon);
            self.paint_mark(&p, mark.as_ref(), icon_rect, true, 1.);
            let text = Rect::from_min_max(
                pos2(icon_rect.right() + gap, row.top()),
                pos2(row.right(), row.bottom()),
            );
            if title_semibold(&p, text, &name, c.text, 20.).1 {
                ui.interact(text, Id::new("platform title"), Sense::hover())
                    .on_hover_text(&name);
            }
        }

        ui.scope_builder(UiBuilder::new().max_rect(search), |ui| {
            self.search_field(ui, search.width(), can_search);
        });
        self.keypad_panel(ui.ctx());
        ui.scope_builder(UiBuilder::new().max_rect(options), |ui| {
            self.view_options_button(ui, options.size());
        });
    }

    /// The header's name for the open destination, and its mark. All games in
    /// the carousel shows the selected game's platform, as that platform's own
    /// page would. The grid doesn't: there the selection follows the mouse.
    pub(super) fn platform_title(&self) -> (String, Option<bar::Mark>) {
        let selected = match self.scope {
            Scope::Category(Category::All) if self.layout() == store::ViewLayout::Carousel => self
                .visible
                .get(self.cursor.pos)
                .map(|&index| catalog::system_name(self.lib.games[index].system)),
            _ => None,
        };
        let platform = self.scope.platform().or(selected);
        let mark = self.platform_mark(platform);
        let name = match (&mark, platform, &self.scope) {
            (Some(bar::Mark::Platform(platform)), ..) => platform.full_name.into(),
            (_, Some(name), _) => name.into(),
            (.., Scope::Category(Category::All)) => "All games".into(),
            (.., Scope::Category(category)) => category.label().into(),
            (.., Scope::Platform(name)) => name.clone(),
        };
        (name, mark)
    }

    fn search_field(&mut self, ui: &mut Ui, width: f32, can_search: bool) {
        let id = Id::new(SEARCH);
        let focused = ui.memory(|m| m.has_focus(id));
        let c = colors();
        let tint = if focused { c.glow } else { c.muted };
        // Allocate the full field once. Showing the shortcut or clearing a query
        // must not change the height or move the view switch.
        let (rect, hit) = ui.allocate_exact_size(vec2(width, 36.), Sense::CLICK);
        let hit = hit.on_hover_cursor(CursorIcon::Text);
        let border = if focused {
            c.glow
        } else if hit.contains_pointer() {
            c.glass_edge.gamma_multiply(0.75)
        } else {
            c.outline.gamma_multiply(0.9)
        };
        let p = ui.painter();
        p.rect(
            rect,
            10,
            c.surface_deep,
            Stroke::new(if focused { 1.4_f32 } else { 1.0_f32 }, border),
            StrokeKind::Inside,
        );
        if focused {
            p.rect_stroke(
                rect.expand(1.5),
                11,
                Stroke::new(1.5_f32, c.glow.gamma_multiply(0.28)),
                StrokeKind::Outside,
            );
        }

        let p = p.clone();
        let glass = Rect::from_center_size(rect.left_center() + vec2(18., 0.), Vec2::splat(18.));
        self.icon(&p, "search", glass, tint);
        let mut field = rect.shrink2(vec2(0., 3.));
        field.min.x += 34.;
        field.max.x -= 34.;
        // The keypad draws its own caret; one blinking caret at a time.
        if self.keypad.is_some() {
            ui.visuals_mut().text_cursor.stroke = Stroke::NONE;
        }
        let input = ui.place(
            field,
            TextEdit::singleline(&mut self.query)
                .id(id)
                .vertical_align(Align::Center)
                .frame(false)
                .margin(0)
                .hint_text(RichText::new("Search").color(c.muted.gamma_multiply(0.85)))
                .desired_width(field.width()),
        );
        if can_search && (hit.clicked() || ui.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::F)))
        {
            self.cursor.area = Area::Mouse;
            input.request_focus();
        }
        if input.changed() {
            self.filter_games();
        }
        if !self.query.is_empty() {
            let clear =
                Rect::from_center_size(rect.right_center() - vec2(18., 0.), Vec2::splat(26.));
            let response = ui
                .interact(clear, id.with("clear"), Sense::click())
                .on_hover_text("Clear search");
            response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, "Clear search"));
            if response.hovered() || response.has_focus() {
                ui.painter().rect_filled(clear, 6, c.hovered);
            }
            ui.painter().text(
                clear.center(),
                Align2::CENTER_CENTER,
                "×",
                FontId::proportional(18.),
                c.text,
            );
            if response.clicked() {
                self.clear_search(ui.ctx());
            }
        }
    }

    /// The on-screen keyboard, in the middle of the window: the text above,
    /// the keys, then what A and B do. Only a controller opens it, so its
    /// keys take no clicks; the panel keeps clicks from reaching the covers
    /// beneath.
    fn keypad_panel(&mut self, ctx: &Context) {
        use keypad::Key;
        // One character key. Wider than tall, as on a console keyboard.
        const UNIT: Vec2 = vec2(40., 38.);
        const GAP: f32 = 4.;
        const PAD: f32 = 16.;
        const FIELD: f32 = 40.;
        const HINTS: f32 = 24.;
        let Some(keys) = self.keypad else {
            return;
        };
        let selected = keys.selected();
        let caret = controls::caret(ctx, &self.query);
        let c = colors();
        // The selected key's edge stands out from the accent in either theme.
        let edge = if ctx.theme() == Theme::Dark {
            Color32::WHITE
        } else {
            Color32::BLACK
        };
        let grid = vec2(
            keypad::COLUMNS as f32 * (UNIT.x + GAP) - GAP,
            keypad::ROWS as f32 * (UNIT.y + GAP) - GAP,
        );
        let size = vec2(grid.x, FIELD + 12. + grid.y + 10. + HINTS) + Vec2::splat(2. * PAD);
        egui::Area::new(Id::new("search keypad"))
            .order(Order::Foreground)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                let p = ui.painter().clone();
                p.rect(
                    rect,
                    12,
                    c.panel,
                    Stroke::new(1_f32, c.outline.gamma_multiply(0.8)),
                    StrokeKind::Inside,
                );
                let inner = rect.shrink(PAD);
                let field = Rect::from_min_size(inner.min, vec2(grid.x, FIELD));
                self.keypad_field(ui, &p, field, caret);

                let origin = pos2(inner.left(), field.bottom() + 12.);
                for (key, cell) in keypad::keys(keys.page) {
                    let at = origin
                        + vec2(cell.column as f32, cell.row as f32) * (UNIT + Vec2::splat(GAP));
                    let span = vec2(cell.width as f32, cell.height as f32);
                    let rect = Rect::from_min_size(
                        at,
                        span * (UNIT + Vec2::splat(GAP)) - Vec2::splat(GAP),
                    );
                    let on = key == selected;
                    let toggled = match key {
                        Key::Symbols => keys.page == keypad::Page::Symbols,
                        Key::Accents => keys.page == keypad::Page::Accents,
                        Key::Caps => keys.caps,
                        _ => false,
                    };
                    if on {
                        p.rect(
                            rect,
                            0,
                            c.accent,
                            Stroke::new(2_f32, edge),
                            StrokeKind::Inside,
                        );
                    } else {
                        p.rect_filled(rect, 0, if toggled { c.selected } else { c.button });
                    }
                    let ink = if on {
                        c.on_accent
                    } else {
                        c.text.gamma_multiply(0.9)
                    };
                    let side = |pad, label| (pad, label);
                    let (pad, label) = match key {
                        Key::Char(ch) => {
                            let text = keypad::text(ch, keys.caps);
                            p.text(
                                rect.center(),
                                Align2::CENTER_CENTER,
                                text,
                                theme::semibold(16.),
                                ink,
                            );
                            continue;
                        }
                        Key::Backspace | Key::Space => {
                            let (pad, label) = if key == Key::Space {
                                (glyphs::Pad::North, "Space")
                            } else {
                                (glyphs::Pad::West, "Backspace")
                            };
                            let center =
                                pos2(rect.left() + 12. + glyphs::SIZE / 2., rect.center().y);
                            self.keypad_glyph(&p, center, pad, ink);
                            p.text(
                                center + vec2(glyphs::SIZE / 2. + 8., 0.),
                                Align2::LEFT_CENTER,
                                label,
                                theme::semibold(14.),
                                ink,
                            );
                            continue;
                        }
                        Key::Left => side(glyphs::Pad::LeftBumper, "Left"),
                        Key::Right => side(glyphs::Pad::RightBumper, "Right"),
                        Key::Symbols => side(glyphs::Pad::LeftTrigger, "Symbols"),
                        Key::Accents => side(glyphs::Pad::RightTrigger, "Accents"),
                        Key::Caps => side(glyphs::Pad::LeftStick, "Caps"),
                        Key::Done => side(glyphs::Pad::Start, "Done"),
                    };
                    // The button centered above its name.
                    self.keypad_glyph(&p, rect.center() - vec2(0., 11.), pad, ink);
                    p.text(
                        rect.center() + vec2(0., 15.),
                        Align2::CENTER_CENTER,
                        label,
                        theme::semibold(13.),
                        ink,
                    );
                }

                let mut left = inner.left();
                let middle = inner.bottom() - HINTS / 2.;
                for (pad, label) in [(glyphs::Pad::South, "Select"), (glyphs::Pad::East, "Back")] {
                    self.keypad_glyph(&p, pos2(left + glyphs::SIZE / 2., middle), pad, c.text);
                    let text = p.layout_no_wrap(label.into(), FontId::proportional(13.), c.text);
                    let width = text.size().x;
                    let at = pos2(left + glyphs::SIZE + 6., middle - text.size().y / 2.);
                    p.galley(theme::snap_pos(&p, at), text, c.text.gamma_multiply(0.85));
                    left += glyphs::SIZE + 6. + width + 18.;
                }
            });
    }

    /// The search text in the keypad, with its caret. Long text scrolls so
    /// the caret stays in sight.
    fn keypad_field(&mut self, ui: &Ui, p: &Painter, field: Rect, caret: usize) {
        let c = colors();
        p.rect(
            field,
            0,
            c.surface_deep,
            Stroke::new(1_f32, c.glow),
            StrokeKind::Inside,
        );
        let font = FontId::proportional(18.);
        let inside = field.shrink2(vec2(12., 0.));
        if self.query.is_empty() {
            p.text(
                inside.left_center(),
                Align2::LEFT_CENTER,
                "Search",
                font.clone(),
                c.muted.gamma_multiply(0.85),
            );
        }
        let before = &self.query[..keypad::byte(&self.query, caret)];
        let caret_x = p
            .layout_no_wrap(before.into(), font.clone(), c.text)
            .size()
            .x;
        let shift = (caret_x - inside.width() + 2.).max(0.);
        let text = p.layout_no_wrap(self.query.clone(), font, c.text);
        let clipped = p.with_clip_rect(inside.expand2(vec2(2., 0.)));
        let half = text.size().y.max(18.) / 2.;
        let top = field.center().y - text.size().y / 2.;
        clipped.galley(pos2(inside.left() - shift, top), text, c.text);
        // Blinks like the search field's caret, solid for a moment after
        // each press, and only while the window has focus.
        let ctx = ui.ctx();
        let cursor = &ui.visuals().text_cursor;
        if !ctx.input(|i| i.focused) {
            return;
        }
        let mut shown = true;
        if cursor.blink {
            let cycle = cursor.on_duration + cursor.off_duration;
            let since = ctx.input(|i| i.time) - self.keypad_pressed;
            let at = (since % cycle as f64) as f32;
            shown = at < cursor.on_duration;
            ctx.request_repaint_after_secs(if shown {
                cursor.on_duration - at
            } else {
                cycle - at
            });
        }
        if shown {
            let x = inside.left() + caret_x - shift;
            let middle = field.center().y;
            clipped.vline(x, middle - half..=middle + half, cursor.stroke);
        }
    }

    fn keypad_glyph(&mut self, p: &Painter, center: Pos2, pad: glyphs::Pad, ink: Color32) {
        let glyph = (self.family(), pad);
        glyphs::paint(&mut self.marks, p, center, glyphs::SIZE, glyph, ink);
    }
}

/// A segmented Aero glass pill bar with one active segment.
pub(super) fn chips<T: Copy + PartialEq>(
    ui: &mut Ui,
    width: f32,
    current: T,
    locked: bool,
    choices: &[(T, &str, &str, f32, &str)],
) -> Option<T> {
    let mut picked = None;
    let c = colors();
    // One fixed block: nested frames would nudge the row they are added to.
    let (bounds, _) = ui.allocate_exact_size(vec2(width, 36.), Sense::hover());
    let filled = choices.iter().map(|choice| choice.3 + 2.).sum::<f32>() + 4.;
    let trough = bounds.with_max_x(bounds.left() + filled);
    ui.painter().rect(
        trough,
        10,
        c.surface_deep,
        Stroke::new(1_f32, c.outline.gamma_multiply(0.8)),
        StrokeKind::Inside,
    );
    let mut left = bounds.left() + 3.;
    for &(value, id, label, chip_width, tip) in choices {
        let rect = Rect::from_min_size(pos2(left, bounds.top() + 3.), vec2(chip_width, 30.));
        left = rect.right() + 2.;
        let response = if locked {
            ui.interact(rect, Id::new(id), Sense::hover())
                .on_hover_text("This can be changed once the library is recovered.")
        } else {
            ui.interact(rect, Id::new(id), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(tip)
        };
        let active = current == value;
        response.widget_info(|| {
            WidgetInfo::selected(WidgetType::SelectableLabel, !locked, active, label)
        });
        let lit = !locked && (response.hovered() || response.has_focus());
        let p = ui.painter();
        if active && !locked {
            p.rect(
                rect,
                7,
                c.selected,
                Stroke::new(1_f32, c.glow.gamma_multiply(0.55)),
                StrokeKind::Inside,
            );
            theme::paint_aero_sheen(p, rect, 7., 22);
        } else if lit {
            p.rect_filled(rect, 7, c.button);
        }
        if response.has_focus() || response.is_pointer_button_down_on() {
            p.rect_stroke(rect, 7, Stroke::new(1.5_f32, c.glow), StrokeKind::Inside);
        }
        p.text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            theme::semibold(13.),
            if locked {
                c.muted.gamma_multiply(0.6)
            } else if active || lit {
                c.text
            } else {
                c.muted
            },
        );
        if response.clicked() {
            picked = Some(value);
        }
    }
    picked
}
