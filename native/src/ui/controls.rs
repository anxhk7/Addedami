use super::*;

impl App {
    pub(super) fn obstructed(&self, ctx: &Context) -> bool {
        self.settings.is_some() || self.dialog_open(ctx)
    }

    pub(super) fn dialog_open(&self, ctx: &Context) -> bool {
        matches!(self.shortcut, Some(launch::Shortcut::Confirm(_)))
            || self.details.is_some()
            || self.launch_editor.is_some()
            || self.backups.is_some()
            || self.review
            || self.rename.is_some()
            || self.page_dialog.is_some()
            || self.matching.is_some()
            || self.adding.is_some()
            || self.selection.as_ref().is_some_and(|s| s.confirm)
            || Popup::is_any_open(ctx)
    }

    pub(super) fn read_controls(&mut self, ctx: &Context, raw: &mut RawInput) {
        let blocked = self.obstructed(ctx);
        let focused = ctx.memory(|m| m.focused());
        let search = focused == Some(Id::new(SEARCH));
        let trust = self.confirm.is_some();
        let keyboard = !blocked && (trust || focused.is_none());
        self.input.read(raw, &mut self.cursor, keyboard);
        if blocked {
            let settings_only = self.settings.is_some() && !self.dialog_open(ctx);
            let mut close = self.input.pending.take() == Some(Action::Back);
            if settings_only && raw.focused {
                raw.events.retain(|event| {
                    if matches!(
                        event,
                        Event::Key {
                            key: Key::Escape,
                            pressed: true,
                            repeat: false,
                            ..
                        }
                    ) {
                        close = true;
                        return false;
                    }
                    true
                });
            }
            if close {
                if Popup::is_any_open(ctx) {
                    Popup::close_all(ctx);
                } else if matches!(self.shortcut, Some(launch::Shortcut::Confirm(_))) {
                    self.shortcut = None;
                } else if self.details.is_some() {
                    self.details = None;
                } else if self.launch_editor.is_some() {
                    self.launch_editor = None;
                } else if self.backups.is_some() {
                    if self.scan.is_none() && self.restore.take().is_none() {
                        self.backups = None;
                    }
                } else if self.matching.is_some() {
                    self.matching = None;
                } else if self.rename.is_some() {
                    self.rename = None;
                } else if self.page_dialog.is_some() {
                    self.page_dialog = None;
                } else if self.adding.is_some() {
                    self.adding = None;
                } else if self.review {
                    self.review = false;
                } else if let Some(selection) = self.selection.as_mut().filter(|s| s.confirm) {
                    selection.confirm = false;
                } else {
                    self.settings = None;
                }
            }
            return;
        }
        if search && raw.focused && !trust {
            let mut leave = None;
            raw.events.retain(|event| {
                if let Event::Key {
                    key: key @ (Key::Enter | Key::ArrowDown | Key::Escape),
                    pressed: true,
                    modifiers,
                    ..
                } = event
                    && modifiers.is_none()
                {
                    leave = Some(*key == Key::Escape);
                    return false;
                }
                true
            });
            if leave.is_some() || self.input.pending.is_some() {
                let cancel = leave == Some(true) || self.input.pending == Some(Action::Back);
                self.input.pending = None;
                ctx.memory_mut(|m| m.surrender_focus(Id::new(SEARCH)));
                if cancel {
                    self.query.clear();
                    self.filter_games();
                }
                if leave.is_some() {
                    self.cursor.gamepad = false;
                }
                self.cursor.grid();
            }
        } else if self.input.pending.is_some()
            && let Some(id) = focused
        {
            ctx.memory_mut(|m| m.surrender_focus(id));
        }
    }

    fn switch_view(&mut self, action: Action) {
        use Action::*;
        let views: Vec<_> = VIEWS
            .into_iter()
            .chain(self.lib.pages.iter().map(|page| page.name.as_str()))
            .chain(self.sources().map(|(name, _)| name))
            .collect();
        let at = views
            .iter()
            .position(|&view| view == self.filter)
            .unwrap_or(0);
        let last = views.len() - 1;
        let target = match action {
            Up => at.saturating_sub(1),
            Down => (at + 1).min(last),
            First => 0,
            Last => last,
            // Shoulder buttons skip Favorites and Hidden. Both remain
            // available through the sidebar even when they are empty.
            Next if at == last || last < 3 => 0,
            Next => (at + 1).max(3),
            Previous if at == 0 && last >= 3 => last,
            Previous if at <= 3 => 0,
            Previous => at - 1,
            _ => return,
        };
        if at != target {
            self.filter = views[target].to_owned();
            self.filter_games();
        }
        self.cursor.reveal_filter = true;
    }

    pub(super) fn navigate(&mut self, ctx: &Context) {
        use Action::*;
        let Some(action) = self.input.pending.take() else {
            return;
        };
        if self.carry.is_some() {
            if action == Back {
                self.put_back();
            }
            return;
        }
        if self.input.arrange {
            if self.confirm.is_none() && self.cursor.area != Area::Sidebar {
                self.arrange_step(ctx, action);
            }
            return;
        }
        if let Some(index) = self.confirm {
            match action {
                Back => self.confirm = None,
                Left | Up => self.trust_selected = false,
                Right | Down => self.trust_selected = true,
                Accept => {
                    self.confirm = None;
                    if self.trust_selected {
                        self.trust_launch(index);
                        self.launch(ctx, index);
                    }
                }
                _ => {}
            }
            return;
        }
        if action == ToggleLayout {
            self.toggle_layout();
            return;
        }
        if matches!(action, Next | Previous) {
            self.switch_view(action);
            self.cursor.grid();
            return;
        }
        if action == Back {
            if self.cursor.area != Area::Sidebar && self.selection.take().is_some() {
                return;
            }
            if !self.query.is_empty() {
                self.query.clear();
                self.filter_games();
                self.cursor.grid();
            } else if self.cursor.area == Area::Sidebar {
                self.filter = "All games".into();
                self.filter_games();
                self.cursor.grid();
            } else {
                self.cursor.sidebar();
            }
            return;
        }
        if self.cursor.area == Area::Sidebar {
            match action {
                Right | Accept => self.cursor.grid(),
                _ => self.switch_view(action),
            }
            return;
        }
        let active_game = self.cursor.area == Area::Grid
            || (self.cursor.area == Area::Mouse && self.layout() == store::ViewLayout::Carousel);
        if active_game && matches!(action, Accept | Favorite | Details) {
            let Some(&index) = self.visible.get(self.cursor.pos) else {
                self.cursor.sidebar();
                return;
            };
            if self.selection.is_some() {
                if action == Accept {
                    self.tick(index, false);
                    self.cursor.grid();
                }
                return;
            }
            if self.scan.is_some() {
                return;
            }
            self.cursor.grid();
            if action == Details {
                self.inspect(ctx, index);
            } else if action == Accept {
                self.launch(ctx, index);
            } else {
                let game = &self.lib.games[index];
                let mut edits = game.edits.clone();
                edits.favorite = Some(!game.favorite);
                // Saving a favorite uses the same worker and filter refresh as the card menu.
                self.run(ctx, Change::Edit(index, game.saved_as(), edits));
            }
            return;
        }
        if self.layout() == store::ViewLayout::Carousel {
            self.cursor.step_carousel(action, self.visible.len());
        } else {
            self.cursor.step(action, self.visible.len());
        }
    }

    pub(super) fn hints(&self, ui: &mut Ui) {
        let sidebar = self.cursor.area == Area::Sidebar;
        let gamepad = self.cursor.gamepad;
        let key = |keyboard, pad| if gamepad { pad } else { keyboard };
        let other_layout = if self.layout() == store::ViewLayout::Carousel {
            "Grid"
        } else {
            "Carousel"
        };
        ui.horizontal_wrapped(|ui| {
            // Keep a shortcut with its description when the hint bar wraps.
            ui.spacing_mut().item_spacing = vec2(12., 5.);
            let mut hint = |button: &str, description: &str| {
                let c = colors();
                let key = ui
                    .painter()
                    .layout_no_wrap(button.into(), theme::semibold(11.5), c.glow);
                let label = ui.painter().layout_no_wrap(
                    description.into(),
                    FontId::proportional(13.),
                    c.muted,
                );
                let key_width = key.size().x + 14.;
                let size = vec2(key_width + 6. + label.size().x, 23.);
                let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                let badge =
                    theme::snap_rect(ui.painter(), rect.with_max_x(rect.left() + key_width));
                let p = ui.painter();
                // Tactile keycap with subtle bottom depth lip and top specular edge.
                p.rect_filled(
                    badge.translate(vec2(0., 1.5)),
                    6,
                    Color32::from_black_alpha(110),
                );
                p.rect(
                    badge,
                    6,
                    c.surface,
                    Stroke::new(1_f32, c.glass_edge.gamma_multiply(0.42)),
                    StrokeKind::Inside,
                );
                p.hline(
                    (badge.left() + 4.)..=(badge.right() - 4.),
                    badge.top() + 1.,
                    Stroke::new(1_f32, Color32::from_white_alpha(36)),
                );
                p.galley(
                    theme::snap_pos(p, badge.center() - key.size() / 2.),
                    key,
                    c.glow,
                );
                p.galley(
                    theme::snap_pos(p, badge.right_center() + vec2(6., -label.size().y / 2.)),
                    label,
                    c.muted,
                );
            };
            if sidebar {
                hint(key("↑ ↓", "D-pad"), "Browse");
                hint(key("Enter", "A"), "Games");
                if !self.lib.recovery_needed {
                    hint(key("V", "View"), other_layout);
                }
                hint(
                    key("Esc", "B"),
                    if self.query.is_empty() {
                        "All games"
                    } else {
                        "Clear search"
                    },
                );
            } else {
                if let Some(&index) = self.visible.get(self.cursor.pos) {
                    hint(
                        key("Enter", "A"),
                        match &self.selection {
                            None => "Play",
                            Some(s) if s.ticked.contains(&index) => "Deselect",
                            Some(_) => "Select",
                        },
                    );
                    if self.selection.is_none() {
                        hint(key("I", "Y"), "Details");
                        let favorite = self.lib.games[index].favorite;
                        hint(
                            key("F", "X"),
                            if favorite { "Unfavorite" } else { "Favorite" },
                        );
                    }
                }
                if !self.lib.recovery_needed {
                    hint(key("V", "View"), other_layout);
                }
                if !gamepad && self.own_order() && self.visible.len() > 1 {
                    hint("Alt + arrows", "Move");
                }
                hint(key("PgUp/PgDn", "LB / RB"), "Tabs");
                hint(
                    key("Esc", "B"),
                    if self.selection.is_some() {
                        "Stop selecting"
                    } else if self.query.is_empty() {
                        "Sidebar"
                    } else {
                        "Clear search"
                    },
                );
            }
        });
    }
}
