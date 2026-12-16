use super::*;
use crate::store::{ViewLayout, ViewSort};

// Fit the name in the space left by its count, including five-digit libraries.
// Returns where it is and whether it was cut off.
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

    pub(super) fn library_header(&mut self, ui: &mut Ui) {
        let can_search = self.confirm.is_none() && !self.obstructed(ui.ctx());
        let available = ui.available_width();
        let compact = available < 680.;
        let narrow = available < 470.;
        let toggle_width = 126.;
        let search_width = if compact { 168. } else { 220. };
        // The chips and a long name need this much to share a row.
        let stacked = available < 900.;
        // By source is last and keeps its room, so no chip moves between tabs.
        let sort_width = 224.;
        let select_width = 64.;
        ui.horizontal(|ui| {
            let gap = ui.spacing().item_spacing.x;
            let mut width = available - search_width - gap;
            if !narrow {
                width -= toggle_width + gap;
            }
            if !stacked {
                width -= sort_width + select_width + 2. * gap;
            }
            let (bounds, heading) =
                ui.allocate_exact_size(vec2(width.max(0.), 36.), Sense::hover());
            let p = ui.painter();
            let c = colors();
            let count =
                p.layout_no_wrap(self.visible.len().to_string(), theme::semibold(13.), c.glow);
            let badge = count.size() + vec2(16., 6.);
            let (name, cut) = title_semibold(
                p,
                bounds.with_max_x(bounds.right() - badge.x - 10.),
                &self.filter,
                PEARL,
                if compact { 21. } else { 24.5 },
            );
            let rect = theme::snap_rect(
                p,
                Align2::LEFT_CENTER.anchor_size(name.right_center() + vec2(10., 0.), badge),
            );
            p.rect(
                rect,
                badge.y * 0.5,
                c.surface_deep,
                Stroke::new(1_f32, c.glass_edge.gamma_multiply(0.38)),
                StrokeKind::Inside,
            );
            p.galley(
                theme::snap_pos(p, rect.center() - count.size() * 0.5),
                count,
                c.glow,
            );
            if cut {
                heading.on_hover_text(&self.filter);
            }

            // Left of the search box, so nothing else moves between tabs.
            if !stacked {
                self.sort_chips(ui, sort_width);
                self.select_chip(ui, select_width);
            }

            self.search_field(ui, search_width, compact, can_search);
            if !narrow {
                self.layout_chips(ui, toggle_width, can_search);
            }
        });
        if stacked {
            ui.add_space(2.);
            ui.horizontal_wrapped(|ui| {
                self.sort_chips(ui, sort_width);
                self.select_chip(ui, select_width);
                if narrow {
                    self.layout_chips(ui, toggle_width, can_search);
                }
            });
        }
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
                PEARL,
            );
            if response.clicked() {
                self.clear_search(ui.ctx());
            }
        }
    }

    fn layout_chips(&mut self, ui: &mut Ui, toggle_width: f32, can_search: bool) {
        let layout = chips(
            ui,
            toggle_width,
            self.layout(),
            self.lib.recovery_needed,
            &[
                (
                    ViewLayout::Grid,
                    "layout grid",
                    "Grid",
                    48.,
                    "Grid view (V)",
                ),
                (
                    ViewLayout::Carousel,
                    "layout carousel",
                    "Carousel",
                    70.,
                    "Carousel view (V)",
                ),
            ],
        );
        if can_search && let Some(layout) = layout {
            self.set_layout(layout);
        }
    }

    /// Carousel shows one game at a time, so there it only keeps its room.
    fn select_chip(&mut self, ui: &mut Ui, width: f32) {
        if self.layout() == ViewLayout::Carousel {
            ui.allocate_exact_size(vec2(width, 36.), Sense::hover());
            return;
        }
        let locked = self.lib.recovery_needed;
        let selecting = self.selection.is_some();
        let (rect, _) = ui.allocate_exact_size(vec2(width, 36.), Sense::hover());
        let tip = "Select several games, or Ctrl+click and Shift+click them";
        let response = if locked {
            ui.interact(rect, Id::new("select"), Sense::hover())
                .on_hover_text("This can be changed once the library is recovered.")
        } else {
            ui.interact(rect, Id::new("select"), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(tip)
        };
        response.widget_info(|| {
            WidgetInfo::selected(WidgetType::SelectableLabel, !locked, selecting, "Select")
        });
        let c = colors();
        let lit = !locked && (response.hovered() || response.has_focus());
        let p = ui.painter();
        let fill = if selecting && !locked {
            c.selected
        } else if lit {
            c.button
        } else {
            c.surface_deep
        };
        let border = if response.has_focus() || response.is_pointer_button_down_on() {
            c.glow
        } else if selecting && !locked {
            c.glow.gamma_multiply(0.7)
        } else if lit {
            c.glass_edge.gamma_multiply(0.65)
        } else {
            c.outline.gamma_multiply(0.8)
        };
        p.rect(
            rect,
            9,
            fill,
            Stroke::new(1_f32, border),
            StrokeKind::Inside,
        );
        if selecting && !locked {
            theme::paint_aero_sheen(p, rect, 9., 22);
        }
        p.text(
            rect.center(),
            Align2::CENTER_CENTER,
            "Select",
            theme::semibold(13.),
            if locked {
                c.muted.gamma_multiply(0.6)
            } else if selecting || lit {
                PEARL
            } else {
                c.muted
            },
        );
        if !locked && response.clicked() && self.confirm.is_none() && !self.obstructed(ui.ctx()) {
            self.selection = (!selecting).then(select::Selection::default);
        }
    }

    fn sort_chips(&mut self, ui: &mut Ui, width: f32) {
        let mut choices = vec![
            (ViewSort::Name, "sort name", "A to Z", 54., "Sort A to Z"),
            (
                ViewSort::Own,
                "sort own",
                "Your order",
                82.,
                "Drag cards in Grid, or press Alt and an arrow key, to arrange them",
            ),
        ];
        if self.many_sources() {
            choices.push((
                ViewSort::Source,
                "sort source",
                "By source",
                78.,
                "Keep each console's and store's games together",
            ));
        }
        let sort = chips(ui, width, self.sort(), self.lib.recovery_needed, &choices);
        if self.confirm.is_none()
            && !self.obstructed(ui.ctx())
            && let Some(sort) = sort
        {
            self.set_sort(sort);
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
                PEARL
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
