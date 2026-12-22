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
        self.menu_shortcut = None;
        let blocked = self.obstructed(ctx);
        let focused = ctx.memory(|m| m.focused());
        let search = focused == Some(Id::new(SEARCH));
        // A click elsewhere or a dialog took the field: the keypad goes with it.
        if !search {
            self.close_keypad();
        }
        let trust = self.confirm.is_some();
        let keyboard = !blocked && (trust || focused.is_none());
        self.input.read(raw, &mut self.cursor, keyboard);
        let held = self.input.triggers();
        if let Some(keys) = self.keypad.as_mut() {
            // The keypad follows the hand in use: a controller's buttons, or taps.
            if self.cursor.gamepad {
                keys.touch = false;
            } else if self.input.touch {
                keys.touch = true;
            }
            if !keys.touch {
                keys.page = keypad::page(held);
            }
        }
        if blocked && self.menu_shown && Popup::is_any_open(ctx) {
            return self.menu_controls(ctx, raw);
        }
        if blocked {
            let settings_only = self.settings.is_some() && !self.dialog_open(ctx);
            let pending = self.input.pending.take();
            // RT leaves Settings as it came, unless a dialog, menu or text
            // field there still needs an answer.
            let typing =
                focused.is_some_and(|id| egui::text_edit::TextEditState::load(ctx, id).is_some());
            let leave = pending == Some(Action::Settings) && settings_only && !typing;
            let mut close = pending == Some(Action::Back) || leave;
            // Settings and dialogs: a controller walks their controls as the
            // arrow keys and Enter do.
            if let Some(key) = pending.and_then(arrow_or_enter)
                && raw.focused
            {
                if settings_only && focused.is_none() && key != Key::Enter {
                    let tab = self.settings.unwrap_or(SettingsTab::General);
                    let target = settings::focus_target(ctx, tab);
                    ctx.memory_mut(|m| m.request_focus(target));
                } else {
                    press(raw, key);
                }
            }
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
            // Typing on a real keyboard hands the field back to it, caret
            // and all. Not tidied: the user is still writing.
            let typing = raw
                .events
                .iter()
                .any(|event| matches!(event, Event::Text(_) | Event::Key { pressed: true, .. }));
            if typing {
                self.keypad = None;
            }
            if let Some(mut keys) = self.keypad
                && let Some(action) = self.input.pending.take()
            {
                let key = if action == Action::Accept {
                    Some(keys.selected())
                } else {
                    keypad::button(action)
                };
                match key {
                    Some(key) => self.keypad_press(ctx, key),
                    None if action == Action::Back => self.leave_keypad(ctx),
                    None => {
                        keys.step(action);
                        self.keypad = Some(keys);
                        self.keypad_pressed = ctx.input(|i| i.time);
                    }
                }
            }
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
                self.close_keypad();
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

    /// Presses `key` on the open keypad, from a controller or a tap: types,
    /// moves the caret, or closes it.
    pub(super) fn keypad_press(&mut self, ctx: &Context, key: keypad::Key) {
        let Some(mut keys) = self.keypad else {
            return;
        };
        self.keypad_pressed = ctx.input(|i| i.time);
        let caret = caret(ctx, &self.query);
        let effect = keys.press(key, &mut self.query, caret);
        self.keypad = Some(keys);
        match effect {
            keypad::Effect::Typed(at) => {
                self.filter_games();
                set_caret(ctx, at);
            }
            keypad::Effect::Caret(at) => set_caret(ctx, at),
            keypad::Effect::Done => self.leave_keypad(ctx),
            keypad::Effect::Nothing => {}
        }
    }

    /// Done or Back: the results stay, and Back on the library clears them.
    fn leave_keypad(&mut self, ctx: &Context) {
        self.close_keypad();
        ctx.memory_mut(|m| m.surrender_focus(Id::new(SEARCH)));
        self.cursor.grid();
    }

    /// Closes the keypad. Spaces it left are tidied, so spaces alone are no
    /// search when it opens again.
    fn close_keypad(&mut self) {
        if self.keypad.take().is_some() && keypad::normalize(&mut self.query) {
            self.filter_games();
        }
    }

    /// Keys and buttons while Options is open. Only the menu moves: arrows
    /// are taken out before egui's own focus search, which spans every layer,
    /// could reach the library behind it.
    fn menu_controls(&mut self, ctx: &Context, raw: &mut RawInput) {
        use Action::*;
        let submenu = !self.submenu.is_empty();
        let mut step = None;
        let mut back = false;
        if raw.focused {
            raw.events.retain(|event| {
                let Event::Key {
                    key,
                    pressed,
                    repeat,
                    modifiers,
                    ..
                } = event
                else {
                    return true;
                };
                if !modifiers.is_none() {
                    return true;
                }
                let shortcut = match key {
                    Key::V => Some(ToggleLayout),
                    Key::F => Some(Favorite),
                    Key::I => Some(Details),
                    _ => None,
                };
                if shortcut.is_some() {
                    if *pressed && !repeat {
                        self.input.pending = shortcut;
                    }
                    return false;
                }
                let action = match key {
                    Key::ArrowUp => Up,
                    Key::ArrowDown => Down,
                    Key::Home => First,
                    Key::End => Last,
                    Key::ArrowLeft => Left,
                    Key::ArrowRight => Right,
                    // Escape closes every level at once in egui.
                    Key::Escape if submenu => Back,
                    _ => return true,
                };
                if *pressed {
                    match action {
                        Left | Back => back = submenu,
                        _ => step = Some(action),
                    }
                }
                false
            });
        }
        match self.input.pending.take() {
            Some(action @ (Up | Down | First | Last | Right)) => step = Some(action),
            Some(Accept) => press(raw, Key::Enter),
            Some(Left) => back = submenu,
            Some(Back) => back = true,
            // The button that opened it closes it.
            Some(Menu | LibraryMenu) => self.menu_close = true,
            Some(action @ (Favorite | Details)) => self.menu_shortcut = Some(action),
            // The menu names this button, so it works from there too: the
            // menu closes and the library switches its view.
            Some(ToggleLayout) => {
                self.menu_close = true;
                self.input.pending = Some(ToggleLayout);
            }
            _ => {}
        }
        self.menu_step = step;
        if step.is_some()
            || back
            || raw
                .events
                .iter()
                .any(|e| matches!(e, Event::Key { pressed: true, .. }))
        {
            self.menu_keys = true;
        }
        if back {
            self.menu_back();
        }
        if std::mem::take(&mut self.menu_close) {
            Popup::close_all(ctx);
            self.submenu.clear();
            self.menu_return.clear();
        }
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
            if self.confirm.is_none() && self.cursor.area != Area::Bar {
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
        match action {
            ToggleLayout => return self.toggle_layout(),
            Menu => {
                self.open_menu = true;
                return;
            }
            LibraryMenu => {
                self.open_library = true;
                return;
            }
            Settings => {
                // Back on the library, the selected game holds the focus.
                if self.cursor.area == Area::Mouse {
                    self.cursor.grid();
                }
                self.settings = Some(SettingsTab::General);
                return;
            }
            Search => {
                ctx.memory_mut(|m| m.request_focus(Id::new(SEARCH)));
                if self.cursor.gamepad {
                    self.keypad = Some(keypad::Keypad::default());
                    self.keypad_pressed = ctx.input(|i| i.time);
                    set_caret(ctx, self.query.chars().count());
                }
                return;
            }
            Next | Previous => {
                self.step_platform(if action == Next { 1 } else { -1 });
                if self.cursor.area == Area::Bar {
                    self.cursor.bar(self.platform_stop());
                } else {
                    self.cursor.grid();
                }
                return;
            }
            _ => {}
        }
        if self.cursor.area == Area::Toast {
            match action {
                Up | Down => self.toasts.step_focus(action == Down),
                Accept => {
                    if let Some(toast::Action::ShowInFolder(path)) = self.toasts.focused_action() {
                        self.toasts.dismiss_focused(ctx.input(|i| i.time));
                        self.reveal(ctx, path);
                    }
                }
                Back => self.toasts.dismiss_focused(ctx.input(|i| i.time)),
                Left => self.cursor.bar(self.stops() - 1),
                _ => {}
            }
            return;
        }
        if action == Back {
            if self.cursor.area != Area::Bar && self.selection.take().is_some() {
                return;
            }
            if !self.query.is_empty() {
                self.query.clear();
                self.filter_games();
                self.cursor.grid();
            } else if self.cursor.area == Area::Bar {
                self.cursor.grid();
            } else {
                self.cursor.bar(self.platform_stop());
            }
            return;
        }
        if self.cursor.area == Area::Bar {
            match action {
                Accept => {
                    let stop = self.stop(self.cursor.stop);
                    self.activate(ctx, stop);
                }
                Up if !self.visible.is_empty() => self.cursor.grid(),
                // Past Settings: the notifications, newest first. They never take focus themselves.
                Right if self.cursor.stop + 1 == self.stops() && self.toasts.focus_newest() => {
                    self.cursor.area = Area::Toast;
                }
                Left | Right | First | Last => {
                    self.cursor.step_bar(action, self.stops());
                }
                _ => {}
            }
            return;
        }
        let carousel = self.layout() == store::ViewLayout::Carousel;
        if matches!(action, PageUp | PageDown) {
            self.cursor.page(action, self.visible.len(), carousel);
            return;
        }
        let active_game =
            self.cursor.area == Area::Grid || (self.cursor.area == Area::Mouse && carousel);
        if active_game && matches!(action, Accept | Favorite | Details) {
            let Some(&index) = self.visible.get(self.cursor.pos) else {
                self.cursor.bar(self.platform_stop());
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
        if carousel {
            self.cursor.step_carousel(action, self.visible.len());
        } else {
            self.cursor.step(action, self.visible.len());
        }
        if self.cursor.area == Area::Bar {
            self.cursor.bar(self.platform_stop());
        }
    }

    /// What the keys and buttons do here, over the library's lower right
    /// corner while the keyboard or a controller is in use.
    pub(super) fn hints(&mut self, ui: &Ui) {
        use glyphs::Pad;
        let in_bar = self.cursor.area == Area::Bar;
        let gamepad = self.cursor.gamepad;
        let key = |keyboard, pad| {
            if gamepad {
                Prompt::Pad(pad)
            } else {
                Prompt::Key(keyboard)
            }
        };
        // Only what is worth knowing at a glance; the rest is in Options.
        let mut hints = vec![];
        // The keypad shows its own.
        if self.keypad.is_some() {
            return;
        }
        if self.cursor.area == Area::Toast {
            if let Some(label) = self.toasts.focused_label() {
                hints.push((key("Enter", Pad::South), label));
            }
            hints.push((key("Esc", Pad::East), "Dismiss"));
        } else if in_bar {
            hints.push((key("Enter", Pad::South), "Open"));
        } else if let Some(&index) = self.visible.get(self.cursor.pos) {
            hints.push((
                key("Enter", Pad::South),
                match &self.selection {
                    None => "Play",
                    Some(s) if s.ticked.contains(&index) => "Deselect",
                    Some(_) => "Select",
                },
            ));
            if self.selection.is_none() {
                let favorite = self.lib.games[index].favorite;
                hints.push((
                    key("F", Pad::West),
                    if favorite { "Unfavorite" } else { "Favorite" },
                ));
                hints.push((key("M", Pad::Start), "Options"));
            } else {
                hints.push((key("Esc", Pad::East), "Stop selecting"));
            }
            if !gamepad && self.own_order() && self.visible.len() > 1 {
                hints.push((Prompt::Key("Alt + arrows"), "Move"));
            }
        }
        if hints.is_empty() {
            return;
        }
        let family = self.family();
        let c = colors();
        let shown = egui::Area::new(Id::new("hints"))
            .order(Order::Foreground)
            .interactable(false)
            .anchor(Align2::RIGHT_BOTTOM, vec2(-24., -(bar::BAR_HEIGHT + 10.)))
            .show(ui.ctx(), |ui| {
                Frame::new()
                    .fill(c.panel.gamma_multiply(0.94))
                    .stroke(Stroke::new(1_f32, c.outline.gamma_multiply(0.6)))
                    .corner_radius(10)
                    .inner_margin(Margin::symmetric(12, 7))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = vec2(12., 0.);
                            for (prompt, description) in hints {
                                hint(ui, &mut self.marks, prompt, family, description);
                            }
                        });
                    });
            });
        self.hint_top = Some(shown.response.rect.top());
    }
}

enum Prompt {
    Key(&'static str),
    Pad(glyphs::Pad),
}

/// A key or button and what it does.
fn hint(
    ui: &mut Ui,
    marks: &mut logos::Marks,
    prompt: Prompt,
    family: glyphs::Family,
    description: &str,
) {
    let c = colors();
    let p = ui.painter().clone();
    let label = p.layout_no_wrap(description.into(), FontId::proportional(13.), c.text);
    let key = match prompt {
        Prompt::Key(key) => Some(glyphs::key_name(&p, key, c.text)),
        Prompt::Pad(_) => None,
    };
    let width = key.as_ref().map_or(glyphs::SIZE, |(_, width)| *width);
    let size = vec2(width + 6. + label.size().x, 23.);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let center = rect.left_center() + vec2(width / 2., 0.);
    match (prompt, key) {
        (Prompt::Pad(pad), _) => {
            glyphs::paint(marks, &p, center, glyphs::SIZE, (family, pad), c.text);
        }
        (_, Some(key)) => glyphs::keycap(&p, center, key, c.text),
        _ => {}
    }
    let at = rect.left_center() + vec2(width + 6., -label.size().y / 2.);
    p.galley(theme::snap_pos(&p, at), label, c.text.gamma_multiply(0.85));
}

/// The key a controller's move or A stands for in Settings and dialogs.
fn arrow_or_enter(action: Action) -> Option<Key> {
    Some(match action {
        Action::Up => Key::ArrowUp,
        Action::Down => Key::ArrowDown,
        Action::Left => Key::ArrowLeft,
        Action::Right => Key::ArrowRight,
        Action::Accept => Key::Enter,
        _ => return None,
    })
}

/// Where the keypad types in the search field: a character index.
pub(super) fn caret(ctx: &Context, query: &str) -> usize {
    let len = query.chars().count();
    egui::text_edit::TextEditState::load(ctx, Id::new(SEARCH))
        .and_then(|state| state.cursor.char_range())
        .map_or(len, |range| range.primary.index.min(len))
}

fn set_caret(ctx: &Context, index: usize) {
    let id = Id::new(SEARCH);
    let mut state = egui::text_edit::TextEditState::load(ctx, id).unwrap_or_default();
    let at = egui::text::CCursor::new(index);
    state
        .cursor
        .set_char_range(Some(egui::text::CCursorRange::one(at)));
    state.store(ctx, id);
}

/// Presses and releases `key` as if typed, for egui to handle this frame.
fn press(raw: &mut RawInput, key: Key) {
    for pressed in [true, false] {
        raw.events.push(Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        });
    }
}
