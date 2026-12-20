use super::*;

/// Height of the header over the library and Settings.
pub(super) const HEADER_HEIGHT: f32 = 84.;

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

    /// The wordmark and the open platform, centered, with search at the left
    /// and View options at the right. Shared by both layouts and Settings.
    pub(super) fn header(&mut self, ui: &mut Ui) {
        let can_search = self.confirm.is_none() && !self.obstructed(ui.ctx());
        let (rect, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), HEADER_HEIGHT), Sense::hover());
        let c = colors();
        let compact = rect.width() < 760.;
        let p = ui.painter().clone();
        let wordmark =
            Rect::from_center_size(pos2(rect.center().x, rect.top() + 21.), vec2(190., 33.));
        self.marks
            .wordmark(&p, wordmark, Align2::CENTER_CENTER, c.text);

        // The platform's logo and full name, centered together under the wordmark.
        let row = Rect::from_center_size(
            pos2(rect.center().x, rect.top() + 61.),
            vec2(rect.width() * 0.5, 30.),
        );
        let (name, platform) = self.platform_title();
        let galley = p.layout_no_wrap(name.clone(), theme::semibold(19.), c.text);
        let logo = self.mark_size(platform.as_ref(), 28., 120.);
        let gap = if logo.x > 0. { 10. } else { 0. };
        let width = (logo.x + gap + galley.size().x).min(row.width());
        let left = row.center().x - width / 2.;
        let logo_rect = Rect::from_min_size(pos2(left, row.center().y - logo.y / 2.), logo);
        self.paint_mark(&p, platform.as_ref(), logo_rect, true, 1.);
        let text = Rect::from_min_max(
            pos2(logo_rect.right() + gap, row.top()),
            pos2(row.right(), row.bottom()),
        );
        if title_semibold(&p, text, &name, c.text, 19.).1 {
            ui.interact(text, Id::new("platform title"), Sense::hover())
                .on_hover_text(&name);
        }

        let search = Rect::from_min_size(
            rect.left_top() + vec2(0., 8.),
            vec2(if compact { 168. } else { 220. }, 36.),
        );
        ui.scope_builder(UiBuilder::new().max_rect(search), |ui| {
            self.search_field(ui, search.width(), compact, can_search);
        });
        let options = Rect::from_min_size(
            rect.right_top() + vec2(if compact { -44. } else { -150. }, 8.),
            vec2(if compact { 44. } else { 150. }, 36.),
        );
        ui.scope_builder(UiBuilder::new().max_rect(options), |ui| {
            self.view_options_button(ui, options.size(), compact);
        });
    }

    /// The header's name for the open platform, and its mark.
    pub(super) fn platform_title(&self) -> (String, Option<bar::Mark>) {
        let platform = self.scope.platform.as_deref();
        let mark = self.platform_mark(platform);
        let name = match (&mark, platform) {
            (Some(bar::Mark::Platform(platform)), _) => platform.full_name.into(),
            (_, Some(name)) => name.into(),
            (_, None) => "All Platforms".into(),
        };
        (name, mark)
    }

    fn search_field(&mut self, ui: &mut Ui, width: f32, compact: bool, can_search: bool) {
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

        let center = rect.left_center() + vec2(17., -1.5);
        let stroke = Stroke::new(1.6_f32, tint);
        p.circle_stroke(center, 4.8, stroke);
        p.line_segment(
            [center + Vec2::splat(3.4), center + Vec2::splat(7.6)],
            stroke,
        );
        let shortcut = !compact && !focused && self.query.is_empty();
        let mut field = rect.shrink2(vec2(0., 3.));
        field.min.x += 33.;
        field.max.x -= if shortcut { 60. } else { 34. };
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
        if shortcut && self.query.is_empty() {
            let cap = Rect::from_center_size(rect.right_center() - vec2(29., 0.), vec2(44., 21.));
            ui.painter().rect(
                cap,
                5,
                c.surface.gamma_multiply(0.85),
                Stroke::new(1_f32, c.outline.gamma_multiply(0.6)),
                StrokeKind::Inside,
            );
            ui.painter().text(
                cap.center(),
                Align2::CENTER_CENTER,
                "Ctrl+F",
                FontId::proportional(11.5),
                c.muted,
            );
        } else if !self.query.is_empty() {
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
