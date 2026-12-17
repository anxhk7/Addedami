//! Your order: cards dragged to a new place, or moved with Alt and the arrows.
use super::*;
use crate::store::{Change, ViewLayout, ViewSort};

/// How close to the top or bottom a dragged card scrolls the grid, in px.
const EDGE: f32 = 56.;
/// The fastest it scrolls there, in px a second.
const SPEED: f32 = 1100.;

pub(super) struct Carry {
    pub(super) index: usize,
    /// Where it was lifted, and where it would land now.
    from: usize,
    slot: usize,
    /// The pointer's place on the card.
    grab: Vec2,
    /// Where the pointer was pressed, and whether it has left there. egui also
    /// calls a long press a drag, and that alone shouldn't move a game.
    origin: Pos2,
    moved: bool,
}

impl App {
    /// Only the whole view in Your order: a place among search results or in a
    /// sorted view would mean nothing. Nor while selecting several.
    pub(super) fn own_order(&self) -> bool {
        self.sort() == ViewSort::Own
            && self.query.trim().is_empty()
            && !self.lib.recovery_needed
            && self.selection.is_none()
    }

    /// Saving the last move doesn't hold up the next one.
    pub(super) fn can_arrange(&self) -> bool {
        self.own_order()
            && self.visible.len() > 1
            && (self.scan.is_none() || !self.saved_orders.is_empty())
    }

    /// Starts a drag. A finger scrolls instead, as in any other view.
    pub(super) fn lift(&mut self, ui: &Ui, card: &Response, slot: usize, index: usize) {
        if !card.dragged_by(PointerButton::Primary) {
            return;
        }
        if ui.input(|i| i.any_touches()) {
            // `glide` follows it from here, since this card can scroll away.
            if self.swipe.is_none() {
                let last = |i: &InputState| Some(i.pointer.latest_pos()?.y - i.pointer.delta().y);
                self.swipe = ui.input(last);
                ui.ctx().request_repaint();
            }
        } else if card.drag_started()
            && let Some(origin) = ui.input(|i| i.pointer.press_origin())
        {
            self.carry = Some(Carry {
                index,
                from: slot,
                slot,
                grab: origin - card.rect.min,
                origin,
                moved: false,
            });
        }
    }

    /// The grid's offset while a card is held near its top or bottom.
    pub(super) fn carry_scroll(&self, ui: &Ui, columns: usize, row: f32) -> Option<f32> {
        self.carry.as_ref().filter(|carry| carry.moved)?;
        let view = ui.available_rect_before_wrap();
        let pointer = ui.input(|i| i.pointer.latest_pos())?;
        let up = (view.top() + EDGE - pointer.y).clamp(0., EDGE);
        let down = (pointer.y - view.bottom() + EDGE).clamp(0., EDGE);
        if up == down {
            return None;
        }
        let step = (down - up) / EDGE * SPEED * ui.input(|i| i.stable_dt.min(0.1));
        let offset = self.offset_after(ui, columns, row, step);
        if offset != self.cursor.offset() {
            ui.ctx().request_repaint();
        }
        Some(offset)
    }

    /// The grid's offset while a finger drags it, and while it glides on after a
    /// flick. In other views egui does this, with the same numbers, but here the
    /// card has the drag.
    pub(super) fn glide(&mut self, ui: &Ui, columns: usize, row: f32) -> Option<f32> {
        let (dt, held) = ui.input(|i| (i.stable_dt.min(0.1), i.pointer.any_down()));
        if let Some(last) = self.swipe {
            let y = ui.input(|i| i.pointer.latest_pos()).map_or(last, |p| p.y);
            self.swipe = held.then_some(y);
            if !held && carousel::animations_enabled() {
                self.fling = ui.input(|i| i.pointer.velocity().y);
                ui.ctx().request_repaint();
            }
            return Some(self.offset_after(ui, columns, row, last - y));
        }
        let friction = 1000. * dt;
        if held || self.fling.abs() < friction.max(20.) {
            self.fling = 0.;
            return None;
        }
        self.fling -= friction * self.fling.signum();
        ui.ctx().request_repaint();
        Some(self.offset_after(ui, columns, row, -self.fling * dt))
    }

    fn offset_after(&self, ui: &Ui, columns: usize, row: f32, step: f32) -> f32 {
        let rows = self.visible.len().div_ceil(columns) as f32;
        let end = rows * row - ui.spacing().item_spacing.y - ui.available_height();
        (self.cursor.offset() + step).clamp(0., end.max(0.))
    }

    /// Draws the held card, makes room where it would land, and drops it there.
    pub(super) fn carry_card(
        &mut self,
        ui: &mut Ui,
        view: Rect,
        columns: usize,
        size: Vec2,
        pitch: Vec2,
    ) {
        let Some(carry) = &mut self.carry else {
            return;
        };
        let (pointer, held) = ui.input(|i| (i.pointer.latest_pos(), i.pointer.primary_down()));
        if let Some(pointer) = pointer {
            let click = ui.ctx().options(|o| o.input_options.max_click_dist);
            carry.moved |= carry.origin.distance(pointer) > click;
            let at = view.clamp(pointer) - view.min + vec2(0., self.cursor.offset());
            let column = ((at.x / pitch.x) as usize).min(columns - 1);
            let slot = (at.y / pitch.y) as usize * columns + column;
            let slot = slot.min(self.visible.len() - 1);
            if carry.moved && slot != carry.slot {
                move_item(&mut self.visible, carry.slot, slot);
                carry.slot = slot;
                ui.ctx().request_repaint();
            }
            if held {
                let game = &self.lib.games[carry.index];
                let art = self.art.as_mut().and_then(|a| a.get(carry.index, game));
                let rect = Rect::from_min_size(pointer - carry.grab, size);
                let layer = LayerId::new(Order::Foreground, Id::new("carried card"));
                let animations = self.animations_enabled;
                ui.scope_builder(UiBuilder::new().layer_id(layer).max_rect(rect), |ui| {
                    ui.set_clip_rect(ui.ctx().content_rect());
                    paint_card(
                        ui,
                        rect,
                        carry.index,
                        game,
                        art,
                        false,
                        false,
                        None,
                        animations,
                    );
                    let poster = rect.with_max_y(rect.bottom() - CARD_TEXT);
                    let art_rect = theme::snap_rect(ui.painter(), card_art_rect(poster, game, art));
                    ui.painter().rect_stroke(
                        art_rect,
                        7.5,
                        Stroke::new(2_f32, colors().glow),
                        StrokeKind::Inside,
                    );
                });
                ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
            }
        }
        if !held {
            let Carry { from, slot, .. } = *carry;
            self.carry = None;
            self.cursor.pos = slot;
            if slot != from {
                self.save_order(ui.ctx());
            }
        }
    }

    /// Cancels a drag.
    pub(super) fn put_back(&mut self) {
        if let Some(carry) = self.carry.take() {
            move_item(&mut self.visible, carry.slot, carry.from);
        }
    }

    /// Moves the selected game one place, or one row in the grid.
    pub(super) fn arrange_step(&mut self, ctx: &Context, action: Action) {
        let grid = self.layout() == ViewLayout::Grid;
        if !self.can_arrange() {
            return;
        }
        if grid && self.cursor.area == Area::Mouse {
            // Nothing looks selected yet, so show what the next press moves.
            self.cursor.grid();
            return;
        }
        let from = self.cursor.pos;
        let columns = self.cursor.columns();
        let last = self.visible.len().saturating_sub(1);
        let to = match action {
            Action::Left => from.checked_sub(1),
            Action::Right => Some(from + 1),
            Action::Up if grid => from.checked_sub(columns),
            // Like the selection, it goes to the end of a short last row.
            Action::Down if grid && from / columns < last / columns => {
                Some((from + columns).min(last))
            }
            _ => None,
        };
        if let Some(to) = to.filter(|&to| to <= last) {
            move_item(&mut self.visible, from, to);
            self.cursor.pos = to;
            self.cursor.grid();
            self.carousel.snap();
            self.save_order(ctx);
        }
    }

    fn save_order(&mut self, ctx: &Context) {
        let games = self.visible.iter().map(|&i| &self.lib.games[i]);
        let shown = games.map(|game| library::key(&game.saved_as())).collect();
        let old = self.lib.view_orders.get(&self.filter);
        let order = library::rearranged(old.map_or(&[], Vec::as_slice), shown);
        self.set_order(ctx, self.filter.clone(), order);
    }

    pub(super) fn set_order(&mut self, ctx: &Context, view: String, order: Vec<String>) {
        let old = self.lib.view_orders.insert(view.clone(), order);
        self.saved_orders.entry(view).or_insert(old);
        self.save_orders(ctx);
    }

    /// Saves one view at a time. Moves made meanwhile are saved together after.
    fn save_orders(&mut self, ctx: &Context) {
        if self.scan.is_none()
            && let Some(view) = self.saved_orders.keys().next()
        {
            let order = self.lib.view_orders[view].clone();
            self.run(ctx, Change::Arrange(view.clone(), order));
        }
    }

    pub(super) fn order_saved(&mut self, ctx: &Context, view: String, order: Vec<String>) {
        if self.lib.view_orders.get(&view) == Some(&order) {
            self.saved_orders.remove(&view);
        } else {
            self.saved_orders.insert(view, Some(order));
        }
        self.save_orders(ctx);
    }

    /// Takes back the moves that couldn't be saved.
    pub(super) fn undo_orders(&mut self) {
        if self.saved_orders.is_empty() {
            return;
        }
        for (view, saved) in self.saved_orders.drain() {
            match saved {
                Some(order) => self.lib.view_orders.insert(view, order),
                None => self.lib.view_orders.remove(&view),
            };
        }
        self.filter_in_place();
        self.reset_scroll = false;
    }

    /// Closing the window keeps the moves that were still waiting.
    pub(super) fn finish_orders(&mut self) {
        for (view, _) in self.saved_orders.drain() {
            if let Some(order) = self.lib.view_orders.remove(&view) {
                let _ = self.location.run(Change::Arrange(view, order), None);
            }
        }
    }
}

fn move_item(items: &mut Vec<usize>, from: usize, to: usize) {
    let item = items.remove(from);
    items.insert(to, item);
}
