use super::*;

// Fit the name in the space left by its count, including five-digit libraries.
// Returns where it is and whether it was cut off.
pub(super) fn title(
    p: &Painter,
    bounds: Rect,
    name: &str,
    color: Color32,
    size: f32,
) -> (Rect, bool) {
    let width = bounds.width().max(0.);
    let font = FontId::proportional(size);
    let mut text = p.layout_no_wrap(name.into(), font, color);
    if text.size().x > width {
        let smaller = (size * width / text.size().x).floor().max(size * 0.8);
        let mut job = egui::text::LayoutJob::simple_singleline(
            name.into(),
            FontId::proportional(smaller),
            color,
        );
        job.wrap.max_width = width;
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        text = p.layout_job(job);
    }
    let rect = Align2::LEFT_CENTER.anchor_size(bounds.left_center(), text.size());
    let cut = text.elided;
    p.galley(rect.min, text, color);
    (rect, cut)
}

impl App {
    pub(super) fn clear_search(&mut self, ctx: &Context) {
        self.query.clear();
        self.filter_games();
        self.cursor.area = Area::Mouse;
        ctx.memory_mut(|m| m.request_focus(Id::new(SEARCH)));
    }

    pub(super) fn library_header(&mut self, ui: &mut Ui) {
        let can_search = self.confirm.is_none() && !self.obstructed(ui.ctx());
        let compact = ui.available_width() < 680.;
        let toggle_width = 118.;
        let search_width = if compact { 156. } else { 236. };
        ui.horizontal(|ui| {
            let width = ui.available_width()
                - search_width
                - toggle_width
                - 2. * ui.spacing().item_spacing.x;
            let (bounds, _) = ui.allocate_exact_size(vec2(width, 38.), Sense::hover());
            let p = ui.painter();
            let count = p.layout_no_wrap(
                self.visible.len().to_string(),
                FontId::proportional(14.),
                MINT,
            );
            let badge = count.size() + vec2(16., 7.);
            let (name, _) = title(
                p,
                bounds.with_max_x(bounds.right() - badge.x - 10.),
                &self.filter,
                PEARL,
                if compact { 24. } else { 29. },
            );
            let rect = Align2::LEFT_CENTER.anchor_size(name.right_center() + vec2(10., 0.), badge);
            p.rect_filled(rect, 12., NAVY);
            p.galley(rect.min + vec2(8., 3.5), count, MINT);

            let focused = ui.memory(|m| m.has_focus(Id::new(SEARCH)));
            let tint = if focused { MINT } else { MUTED };
            Frame::new()
                .fill(SURFACE)
                .corner_radius(8)
                .stroke(Stroke::new(1_f32, if focused { MINT } else { SURFACE }))
                .inner_margin(Margin::symmetric(10, 8))
                .show(ui, |ui| {
                    ui.set_width(search_width - 22.);
                    ui.horizontal(|ui| {
                        ui.set_height(20.);
                        ui.spacing_mut().button_padding = Vec2::ZERO;
                        let (icon, hit) = ui.allocate_exact_size(Vec2::splat(16.), Sense::click());
                        let center = icon.center() - Vec2::splat(1.5);
                        let stroke = Stroke::new(1.6_f32, tint);
                        ui.painter().circle_stroke(center, 5., stroke);
                        ui.painter().line_segment(
                            [center + Vec2::splat(3.6), center + Vec2::splat(8.)],
                            stroke,
                        );
                        let input = ui.add(
                            TextEdit::singleline(&mut self.query)
                                .id(Id::new(SEARCH))
                                .frame(false)
                                .margin(0)
                                .hint_text(if compact {
                                    "Search games"
                                } else {
                                    "Search games    Ctrl+F"
                                })
                                .desired_width(ui.available_width() - 30.),
                        );
                        if can_search
                            && (hit.clicked()
                                || ui.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::F)))
                        {
                            self.cursor.area = Area::Mouse;
                            input.request_focus();
                        }
                        if input.changed() {
                            self.filter_games();
                        }
                        if !self.query.is_empty()
                            && ui
                                .add_sized([20., 20.], Button::new("×").frame(false))
                                .on_hover_text("Clear search")
                                .clicked()
                        {
                            self.clear_search(ui.ctx());
                        }
                    });
                });

            let current = self.layout();
            // A choice made now could not be saved, so it would quietly revert.
            let locked = self.lib.recovery_needed;
            Frame::new()
                .fill(NAVY)
                .corner_radius(8)
                .inner_margin(Margin::same(3))
                .show(ui, |ui| {
                    ui.set_width(toggle_width - 6.);
                    ui.horizontal(|ui| {
                        ui.set_height(30.);
                        ui.spacing_mut().item_spacing.x = 2.;
                        for (layout, id, label, chip_width, tip) in [
                            (
                                store::ViewLayout::Grid,
                                "layout grid",
                                "Grid",
                                44.,
                                "Grid view (V)",
                            ),
                            (
                                store::ViewLayout::Carousel,
                                "layout carousel",
                                "Carousel",
                                66.,
                                "Carousel view (V)",
                            ),
                        ] {
                            let active = current == layout;
                            let (rect, _) =
                                ui.allocate_exact_size(vec2(chip_width, 30.), Sense::hover());
                            let response = if locked {
                                ui.interact(rect, Id::new(id), Sense::hover())
                                    .on_hover_text(
                                        "Layouts can be changed once the library is recovered.",
                                    )
                            } else {
                                ui.interact(rect, Id::new(id), Sense::click())
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .on_hover_text(tip)
                            };
                            let p = ui.painter();
                            if active {
                                p.rect_filled(rect, 6, SURFACE);
                            } else if response.hovered() {
                                p.rect_filled(rect, 6, SURFACE.gamma_multiply(0.6));
                            }
                            p.text(
                                rect.center(),
                                Align2::CENTER_CENTER,
                                label,
                                FontId::proportional(13.5),
                                if active {
                                    MINT
                                } else if locked {
                                    MUTED.gamma_multiply(0.5)
                                } else if response.hovered() {
                                    PEARL
                                } else {
                                    MUTED
                                },
                            );
                            if can_search && response.clicked() {
                                self.set_layout(layout);
                            }
                        }
                    });
                });
        });
    }
}
