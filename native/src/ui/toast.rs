//! Notifications at the bottom right, above the platform bar. They float over
//! the page, so nothing on it moves when one comes or goes.
use super::*;

const WIDTH: f32 = 360.;
/// Narrower than this, a toast's title and button would crowd.
const NARROWEST: f32 = 280.;
/// Toasts on screen at once. A new one pushes out the oldest success or
/// info, then warning; never an error, so one that finds three errors waits.
const MOST: usize = 3;
const GAP: f32 = 8.;
/// Seconds to slide in or fade out.
const FADE: f64 = 0.18;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Kind {
    Success,
    Info,
    Warning,
    Error,
}

impl Kind {
    fn icon(self) -> &'static str {
        match self {
            Kind::Success => "circle-check",
            Kind::Info => "info",
            Kind::Warning => "triangle-alert",
            Kind::Error => "circle-x",
        }
    }

    fn color(self, c: &theme::Colors) -> Color32 {
        match self {
            Kind::Success => c.success,
            Kind::Info => c.glow,
            Kind::Warning => c.caution,
            Kind::Error => c.warning,
        }
    }

    /// Seconds on screen while nothing holds it. Errors stay until dismissed,
    /// so there is time to read what went wrong.
    fn lifetime(self) -> Option<f32> {
        match self {
            Kind::Success | Kind::Info => Some(4.),
            Kind::Warning => Some(8.),
            Kind::Error => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Action {
    ShowInFolder(PathBuf),
}

pub(super) struct Toast {
    kind: Kind,
    title: String,
    body: Option<String>,
    action: Option<(&'static str, Action)>,
    id: Id,
    /// Seconds shown while not hovered or focused.
    age: f32,
    /// When it first showed, and when it began to leave.
    shown: Option<f64>,
    leaving: Option<f64>,
}

impl Toast {
    pub(super) fn body(&mut self, body: impl Into<String>) -> &mut Self {
        self.body = Some(body.into());
        self
    }

    pub(super) fn action(&mut self, label: &'static str, action: Action) -> &mut Self {
        self.action = Some((label, action));
        self
    }

    fn text(&self) -> String {
        match &self.body {
            Some(body) => format!("{} {body}", self.title),
            None => self.title.clone(),
        }
    }
}

#[derive(Default)]
pub(super) struct Toasts {
    list: Vec<Toast>,
    /// Waiting for room, errors first when it comes.
    waiting: Vec<Toast>,
    next: u64,
    /// The toast the keyboard or a controller is on.
    focus: Option<Id>,
}

impl Toasts {
    pub(super) fn push(&mut self, kind: Kind, title: impl Into<String>) -> &mut Toast {
        let title = title.into();
        let same = |t: &Toast| t.kind == kind && t.title == title && t.leaving.is_none();
        // The same news again restarts its toast instead of stacking a copy.
        if let Some(i) = self.list.iter().position(same) {
            let mut toast = self.list.remove(i);
            (toast.age, toast.body, toast.action) = (0., None, None);
            self.list.push(toast);
            return self.list.last_mut().expect("just pushed");
        }
        if let Some(i) = self.waiting.iter().position(same) {
            let toast = &mut self.waiting[i];
            (toast.body, toast.action) = (None, None);
            return toast;
        }
        self.next += 1;
        let toast = Toast {
            kind,
            title,
            body: None,
            action: None,
            id: Id::new(("toast", self.next)),
            age: 0.,
            shown: None,
            leaving: None,
        };
        if self.list.len() >= MOST {
            self.list.retain(|t| t.leaving.is_none());
        }
        if self.list.len() >= MOST {
            let rank = |t: &Toast| match t.kind {
                Kind::Success | Kind::Info => 0,
                Kind::Warning => 1,
                Kind::Error => 2,
            };
            let out = (self.list.iter().enumerate())
                .filter(|(_, t)| t.kind != Kind::Error && Some(t.id) != self.focus)
                .min_by_key(|&(i, t)| (rank(t), i))
                .map(|(i, _)| i);
            if let Some(i) = out {
                self.list.remove(i);
            }
        }
        if self.list.len() < MOST {
            self.list.push(toast);
            self.list.last_mut().expect("just pushed")
        } else {
            self.waiting.push(toast);
            self.waiting.last_mut().expect("just pushed")
        }
    }

    /// Fills free room from the waiting toasts, errors first.
    fn promote(&mut self) {
        while self.list.len() < MOST && !self.waiting.is_empty() {
            let next = (self.waiting.iter())
                .position(|t| t.kind == Kind::Error)
                .unwrap_or(0);
            self.list.push(self.waiting.remove(next));
        }
    }

    /// Problems from before are stale once something new starts.
    pub(super) fn clear_problems(&mut self) {
        let news = |t: &Toast| matches!(t.kind, Kind::Success | Kind::Info);
        self.list.retain(news);
        self.waiting.retain(news);
    }

    /// Ids of the toasts that can take focus, oldest first.
    fn staying(&self) -> Vec<Id> {
        (self.list.iter())
            .filter(|t| t.leaving.is_none())
            .map(|t| t.id)
            .collect()
    }

    /// Focus the newest toast; false if there is none.
    pub(super) fn focus_newest(&mut self) -> bool {
        self.focus = self.staying().last().copied();
        self.focus.is_some()
    }

    /// Up to the older toast above, or down to the newer one below.
    pub(super) fn step_focus(&mut self, newer: bool) {
        let staying = self.staying();
        if let Some(at) = staying.iter().position(|&id| Some(id) == self.focus) {
            let to = if newer {
                (at + 1).min(staying.len() - 1)
            } else {
                at.saturating_sub(1)
            };
            self.focus = Some(staying[to]);
        }
    }

    fn focused(&self) -> Option<&Toast> {
        (self.list.iter()).find(|t| Some(t.id) == self.focus && t.leaving.is_none())
    }

    pub(super) fn focused_action(&self) -> Option<Action> {
        Some(self.focused()?.action.as_ref()?.1.clone())
    }

    pub(super) fn focused_label(&self) -> Option<&'static str> {
        Some(self.focused()?.action.as_ref()?.0)
    }

    /// Dismisses the focused toast and focuses its newer neighbor, or the older.
    pub(super) fn dismiss_focused(&mut self, now: f64) {
        let staying = self.staying();
        let Some(at) = staying.iter().position(|&id| Some(id) == self.focus) else {
            return;
        };
        if let Some(toast) = self.list.iter_mut().find(|t| t.id == staying[at]) {
            toast.leaving = Some(now);
        }
        self.focus = staying
            .get(at + 1)
            .or(at.checked_sub(1).map(|i| &staying[i]))
            .copied();
    }

    fn latest(&self, kinds: &[Kind]) -> Option<usize> {
        self.list.iter().rposition(|t| kinds.contains(&t.kind))
    }

    /// The newest success or info, as one line.
    #[cfg(test)]
    pub(super) fn notice(&self) -> Option<String> {
        let i = self.latest(&[Kind::Success, Kind::Info])?;
        Some(self.list[i].text())
    }

    /// The newest warning or error, as one line.
    pub(super) fn problem(&self) -> Option<String> {
        let i = self.latest(&[Kind::Warning, Kind::Error])?;
        Some(self.list[i].text())
    }

    #[cfg(test)]
    pub(super) fn take_problem(&mut self) -> Option<String> {
        let i = self.latest(&[Kind::Warning, Kind::Error])?;
        Some(self.list.remove(i).text())
    }

    #[cfg(test)]
    pub(super) fn action(&self) -> Option<&Action> {
        self.list.last()?.action.as_ref().map(|(_, a)| a)
    }

    /// Titles on screen, oldest first, then those waiting.
    #[cfg(test)]
    pub(super) fn titles(&self) -> (Vec<&str>, Vec<&str>) {
        fn titles(list: &[Toast]) -> Vec<&str> {
            (list.iter())
                .filter(|t| t.leaving.is_none())
                .map(|t| t.title.as_str())
                .collect()
        }
        (titles(&self.list), titles(&self.waiting))
    }

    /// The ids of the toasts on screen.
    #[cfg(test)]
    pub(super) fn ids(&self) -> Vec<Id> {
        self.list.iter().map(|t| t.id).collect()
    }
}

/// One card's contents.
struct Card<'a> {
    id: Id,
    icon: Option<(&'static str, Color32)>,
    title: &'a str,
    body: Option<&'a str>,
    action: Option<&'static str>,
    dismiss: bool,
    /// The keyboard or a controller is on it.
    focused: bool,
}

#[derive(Default)]
struct Clicks {
    action: bool,
    dismiss: bool,
    held: bool,
}

impl App {
    pub(super) fn toasts(&mut self, ctx: &Context) {
        let now = ctx.input(|i| i.time);
        // A frame drawn again: its time was counted on the first pass. Toasts
        // wake the app only when one runs out, so they age by the real time
        // since the last frame, not egui's steady frame estimate.
        let again = ctx.current_pass_index() > 0;
        let dt = if again {
            0.
        } else {
            ctx.input(|i| i.unstable_dt)
        };
        let animate = carousel::animations_enabled();
        let mut progress = Vec::new();
        if let Some(startup) = &self.starting {
            progress.push(format!("Starting {}…", startup.title));
        }
        if matches!(self.shortcut, Some(launch::Shortcut::Writing(_))) {
            progress.push("Creating desktop shortcut…".to_owned());
        }
        self.toasts
            .list
            .retain(|t| t.leaving.is_none_or(|at| animate && now - at < FADE));
        self.toasts.promote();
        if self.cursor.area != Area::Toast {
            self.toasts.focus = None;
        } else if self.toasts.focused().is_none() && !self.toasts.focus_newest() {
            // The last one went: back to where focus came from.
            self.cursor.bar(self.stops() - 1);
        }
        if progress.is_empty() && self.toasts.list.is_empty() {
            return;
        }
        let screen = ctx.content_rect();
        let bar = if self.settings.is_none() {
            bar::BAR_HEIGHT
        } else {
            0.
        };
        let right = screen.right() - 16.;
        let mut width = WIDTH.min(screen.width() - 32.).max(160.);
        // Newest at the bottom, next to the corner, like Windows; above the
        // key and button hints while they show.
        let mut bottom = (self.hint_top.map(|top| top + 12. - GAP))
            .unwrap_or(screen.bottom() - bar)
            .min(screen.bottom() - bar)
            - 12.;
        // Never over the carousel's title, slider or count, or the
        // selection bar: narrower beside them while the text still reads,
        // else above them. The library itself never moves.
        let ids = (progress
            .iter()
            .map(|text| Id::new(("progress", text.as_str()))))
        .chain(self.toasts.list.iter().map(|t| t.id));
        let tall: f32 = ids.map(|id| height(ctx, id) + GAP).sum();
        for keep in &self.keep_clear {
            let column = Rect::from_x_y_ranges(right - width..=right, bottom - tall..=bottom);
            if !column.intersects(keep.expand(8.)) {
                continue;
            }
            let beside = right - keep.right() - 16.;
            if beside >= NARROWEST {
                width = width.min(beside);
            } else {
                bottom = bottom.min(keep.top() - 12.);
            }
        }
        let mut place = |ctx: &Context, id: Id, height: f32| {
            let target = bottom;
            bottom -= height + GAP;
            if animate {
                ctx.animate_value_with_time(id.with("y"), target, 0.2)
            } else {
                target
            }
        };
        for text in &progress {
            let id = Id::new(("progress", text.as_str()));
            let card = Card {
                id,
                icon: None,
                title: text,
                body: None,
                action: None,
                dismiss: false,
                focused: false,
            };
            let y = place(ctx, id, height(ctx, id));
            self.card(ctx, &card, pos2(right, y), width, 1.);
        }
        let mut act = None;
        let mut clicks = Vec::new();
        let list = std::mem::take(&mut self.toasts.list);
        for toast in list.iter().rev() {
            let shown = toast.shown.unwrap_or(now);
            let opacity = match (animate, toast.leaving) {
                (false, _) => 1.,
                (true, Some(at)) => 1. - ((now - at) / FADE).clamp(0., 1.) as f32,
                (true, None) => ((now - shown) / FADE).clamp(0., 1.) as f32,
            };
            let y = place(ctx, toast.id, height(ctx, toast.id));
            let card = Card {
                id: toast.id,
                icon: Some((toast.kind.icon(), toast.kind.color(&colors()))),
                title: &toast.title,
                body: toast.body.as_deref(),
                action: toast.action.as_ref().map(|(label, _)| *label),
                dismiss: true,
                focused: Some(toast.id) == self.toasts.focus && toast.leaving.is_none(),
            };
            // Slides in from the right as it appears.
            let x = right + (1. - opacity) * 24. * f32::from(toast.leaving.is_none());
            let mut clicked = self.card(ctx, &card, pos2(x, y), width, opacity);
            clicked.held |= card.focused;
            clicks.push(clicked);
        }
        self.toasts.list = list;
        for (toast, clicks) in self.toasts.list.iter_mut().rev().zip(clicks) {
            toast.shown.get_or_insert(now);
            if toast.leaving.is_some() {
                continue;
            }
            if clicks.action {
                act = toast.action.as_ref().map(|(_, a)| a.clone());
            }
            if clicks.dismiss || clicks.action {
                toast.leaving = Some(now);
                continue;
            }
            if !clicks.held {
                toast.age += dt;
            }
            if toast.kind.lifetime().is_some_and(|life| toast.age >= life) {
                toast.leaving = Some(now);
            }
        }
        if let Some(Action::ShowInFolder(path)) = act {
            self.reveal(ctx, path);
        }
        // Frames only while a toast fades or a spinner turns; otherwise one
        // when the next toast runs out. An error waiting for the user costs
        // nothing.
        let list = &self.toasts.list;
        let fading = |t: &Toast| t.leaving.is_some() || t.shown.is_none_or(|at| now - at < FADE);
        if !progress.is_empty() || (animate && list.iter().any(fading)) {
            ctx.request_repaint();
        } else if let Some(due) = (list.iter().filter(|t| t.leaving.is_none()))
            .filter_map(|t| Some(t.kind.lifetime()? - t.age))
            .reduce(f32::min)
        {
            ctx.request_repaint_after(std::time::Duration::from_secs_f32(due.max(0.)));
        }
    }

    /// One toast, its bottom right corner at `corner`.
    fn card(
        &mut self,
        ctx: &Context,
        card: &Card,
        corner: Pos2,
        width: f32,
        opacity: f32,
    ) -> Clicks {
        let c = colors();
        let mut clicks = Clicks::default();
        let shown = egui::Area::new(card.id)
            .order(Order::Foreground)
            .pivot(Align2::RIGHT_BOTTOM)
            .fixed_pos(corner)
            .constrain(false)
            .show(ctx, |ui| {
                ui.set_opacity(opacity);
                let edge = if card.focused {
                    Stroke::new(2_f32, c.glow)
                } else {
                    Stroke::new(1_f32, c.glass_edge.gamma_multiply(0.45))
                };
                Frame::new()
                    .fill(c.panel)
                    .stroke(edge)
                    .corner_radius(8)
                    .shadow(ui.visuals().popup_shadow)
                    .inner_margin(Margin {
                        left: 14,
                        right: 8,
                        top: 12,
                        bottom: 12,
                    })
                    .show(ui, |ui| {
                        ui.set_width(width - 22.);
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = 10.;
                            let (rect, _) = ui.allocate_exact_size(vec2(18., 20.), Sense::hover());
                            let icon = Rect::from_center_size(rect.center(), vec2(18., 18.));
                            match card.icon {
                                Some((id, color)) => self.icon(ui.painter(), id, icon, color),
                                None => {
                                    Spinner::new().size(16.).color(c.glow).paint_at(ui, icon);
                                }
                            }
                            let side = if card.dismiss { 34. } else { 0. };
                            let text = ui.available_width() - side;
                            ui.allocate_ui_with_layout(
                                vec2(text, 0.),
                                Layout::top_down(Align::Min),
                                |ui| {
                                    // Full width, so the close button stays in the corner.
                                    ui.set_min_width(text);
                                    ui.spacing_mut().item_spacing.y = 2.;
                                    ui.add(
                                        Label::new(
                                            RichText::new(card.title)
                                                .font(theme::semibold(14.))
                                                .color(c.text),
                                        )
                                        .wrap(),
                                    );
                                    if let Some(body) = card.body {
                                        ui.add(
                                            Label::new(
                                                RichText::new(body).size(13.5).color(c.muted),
                                            )
                                            .wrap(),
                                        );
                                    }
                                    if let Some(label) = card.action {
                                        ui.add_space(6.);
                                        let button =
                                            ui.add(Button::new(label).min_size(vec2(0., 28.)));
                                        clicks.action = button.clicked();
                                        clicks.held |= button.has_focus();
                                    }
                                },
                            );
                            if card.dismiss {
                                let (rect, response) =
                                    ui.allocate_exact_size(vec2(24., 24.), Sense::click());
                                let response = response.on_hover_text("Dismiss");
                                if response.hovered() || response.has_focus() {
                                    ui.painter().rect_filled(rect, 4, c.hovered);
                                }
                                if response.has_focus() {
                                    let ring = Stroke::new(1.5_f32, c.glow);
                                    ui.painter().rect_stroke(rect, 4, ring, StrokeKind::Inside);
                                }
                                let ink = if response.hovered() { c.text } else { c.muted };
                                let x = Rect::from_center_size(rect.center(), vec2(14., 14.));
                                self.icon(ui.painter(), "x", x, ink);
                                clicks.dismiss = response.clicked();
                                clicks.held |= response.has_focus();
                            }
                        });
                    });
            });
        clicks.held |= shown.response.contains_pointer();
        ctx.data_mut(|d| d.insert_temp(card.id.with("height"), shown.response.rect.height()));
        clicks
    }

    /// Opens Explorer on `path` without holding up the frame.
    pub(super) fn reveal(&mut self, ctx: &Context, path: PathBuf) {
        let tx = self.bg_notices_tx.clone();
        let ctx = ctx.clone();
        thread::spawn(move || {
            if let Err(err) = crate::shell::show_in_folder(&path) {
                let _ = tx.send((Kind::Warning, format!("Couldn't show the shortcut: {err}")));
                ctx.request_repaint();
            }
        });
    }
}

/// The card's height last frame, for stacking; a guess before its first.
fn height(ctx: &Context, id: Id) -> f32 {
    ctx.data(|d| d.get_temp(id.with("height"))).unwrap_or(48.)
}
