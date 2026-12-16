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
        let available = ui.available_width();
        let compact = available < 680.;
        let narrow = available < 470.;
        let toggle_width = 118.;
        let search_width = if compact { 172. } else { 224. };
        // The chips and a long name need this much to share a row.
        let stacked = available < 900.;
        // By source is last and keeps its room, so no chip moves between tabs.
        let sort_width = 216.;
        let select_width = 62.;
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
                ui.allocate_exact_size(vec2(width.max(0.), 38.), Sense::hover());
            let p = ui.painter();
            let count = p.layout_no_wrap(
                self.visible.len().to_string(),
                FontId::proportional(14.),
                colors().glow,
            );
            let badge = count.size() + vec2(16., 7.);
            let (name, cut) = title(
                p,
                bounds.with_max_x(bounds.right() - badge.x - 10.),
                &self.filter,
                PEARL,
                if compact { 23. } else { 27. },
            );
            let rect = Align2::LEFT_CENTER.anchor_size(name.right_center() + vec2(10., 0.), badge);
            p.rect_filled(rect, 12., colors().panel);
            p.galley(rect.min + vec2(8., 3.5), count, colors().glow);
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
        let (rect, hit) = ui.allocate_exact_size(vec2(width, 38.), Sense::CLICK);
        let hit = hit.on_hover_cursor(CursorIcon::Text);
        let border = if focused {
            c.glow
        } else if hit.contains_pointer() {
            c.muted
        } else {
            c.outline
        };
        ui.painter().rect(
            rect,
            7,
            c.surface,
            Stroke::new(1_f32, border),
            StrokeKind::Inside,
        );

        let center = rect.left_center() + vec2(17., -1.5);
        let stroke = Stroke::new(1.6_f32, tint);
        ui.painter().circle_stroke(center, 5., stroke);
        ui.painter().line_segment(
            [center + Vec2::splat(3.6), center + Vec2::splat(8.)],
            stroke,
        );
        let shortcut = !compact && !focused && self.query.is_empty();
        let mut field = rect.shrink2(vec2(0., 4.));
        field.min.x += 34.;
        field.max.x -= if shortcut { 58. } else { 36. };
        let input = ui.place(
            field,
            TextEdit::singleline(&mut self.query)
                .id(id)
                .vertical_align(Align::Center)
                .frame(false)
                .margin(0)
                .hint_text(RichText::new("Search").color(c.muted))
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
            ui.painter().text(
                rect.right_center() - vec2(11., 0.),
                Align2::RIGHT_CENTER,
                "Ctrl+F",
                FontId::proportional(13.),
                c.muted,
            );
        } else if !self.query.is_empty() {
            let clear =
                Rect::from_center_size(rect.right_center() - vec2(19., 0.), Vec2::splat(28.));
            let response = ui
                .interact(clear, id.with("clear"), Sense::click())
                .on_hover_text("Clear search");
            response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, "Clear search"));
            if response.hovered() || response.has_focus() {
                ui.painter().rect_filled(clear, 5, c.hovered);
            }
            ui.painter().text(
                clear.center(),
                Align2::CENTER_CENTER,
                "×",
                FontId::proportional(19.),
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
                    44.,
                    "Grid view (V)",
                ),
                (
                    ViewLayout::Carousel,
                    "layout carousel",
                    "Carousel",
                    66.,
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
        let tip = "Select several games, or Ctrl+click and Shift+click them";
        let choices = [(true, "select", "Select", width - 6., tip)];
        let selecting = self.selection.is_some();
        let clicked = chips(ui, width, selecting, self.lib.recovery_needed, &choices);
        if clicked.is_some() && self.confirm.is_none() && !self.obstructed(ui.ctx()) {
            self.selection = (!selecting).then(select::Selection::default);
        }
    }

    fn sort_chips(&mut self, ui: &mut Ui, width: f32) {
        let mut choices = vec![
            (ViewSort::Name, "sort name", "A to Z", 52., "Sort A to Z"),
            (
                ViewSort::Own,
                "sort own",
                "Your order",
                80.,
                "Drag cards in Grid, or press Alt and an arrow key, to arrange them",
            ),
        ];
        if self.many_sources() {
            choices.push((
                ViewSort::Source,
                "sort source",
                "By source",
                74.,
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

/// A row of choices with one picked: value, ID, label, width and hover text.
/// Returns the one clicked.
fn chips<T: Copy + PartialEq>(
    ui: &mut Ui,
    width: f32,
    current: T,
    locked: bool,
    choices: &[(T, &str, &str, f32, &str)],
) -> Option<T> {
    let mut picked = None;
    // One fixed block: nested frames would nudge the row they are added to.
    let (bounds, _) = ui.allocate_exact_size(vec2(width, 36.), Sense::hover());
    let filled = choices.iter().map(|choice| choice.3 + 2.).sum::<f32>() + 4.;
    ui.painter()
        .rect_filled(bounds.with_max_x(bounds.left() + filled), 8, colors().panel);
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
            p.rect_filled(rect, 5, colors().selected);
        } else if lit {
            p.rect_filled(rect, 5, colors().button);
        }
        if response.has_focus() || response.is_pointer_button_down_on() {
            p.rect_stroke(
                rect,
                5,
                Stroke::new(1.5_f32, colors().glow),
                StrokeKind::Inside,
            );
        }
        p.text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(13.5),
            if locked {
                colors().muted.gamma_multiply(0.65)
            } else if active || lit {
                PEARL
            } else {
                colors().muted
            },
        );
        if response.clicked() {
            picked = Some(value);
        }
    }
    picked
}
