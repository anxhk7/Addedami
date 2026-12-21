//! Notifications at the bottom right, above the platform bar. They float over
//! the page, so nothing on it moves when one comes or goes.
use super::*;

const WIDTH: f32 = 360.;
/// Toasts kept at once; a new one pushes out the oldest.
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
    next: u64,
}

impl Toasts {
    pub(super) fn push(&mut self, kind: Kind, title: impl Into<String>) -> &mut Toast {
        let title = title.into();
        // The same news again restarts its toast instead of stacking a copy.
        if let Some(i) = (self.list.iter())
            .position(|t| t.kind == kind && t.title == title && t.leaving.is_none())
        {
            let mut toast = self.list.remove(i);
            (toast.age, toast.body, toast.action) = (0., None, None);
            self.list.push(toast);
        } else {
            self.next += 1;
            self.list.push(Toast {
                kind,
                title,
                body: None,
                action: None,
                id: Id::new(("toast", self.next)),
                age: 0.,
                shown: None,
                leaving: None,
            });
            let staying = self.list.iter().filter(|t| t.leaving.is_none()).count();
            if staying > MOST
                && let Some(i) = self.list.iter().position(|t| t.leaving.is_none())
            {
                self.list.remove(i);
            }
        }
        self.list.last_mut().expect("just pushed")
    }

    /// Problems from before are stale once something new starts.
    pub(super) fn clear_problems(&mut self) {
        self.list
            .retain(|t| matches!(t.kind, Kind::Success | Kind::Info));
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
}

/// One card's contents.
struct Card<'a> {
    id: Id,
    icon: Option<(&'static str, Color32)>,
    title: &'a str,
    body: Option<&'a str>,
    action: Option<&'static str>,
    dismiss: bool,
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
        let dt = ctx.input(|i| i.stable_dt).min(0.1);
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
        let width = WIDTH.min(screen.width() - 32.).max(160.);
        // Newest at the bottom, next to the corner, like Windows.
        let mut bottom = screen.bottom() - bar - 12.;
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
            };
            // Slides in from the right as it appears.
            let x = right + (1. - opacity) * 24. * f32::from(toast.leaving.is_none());
            clicks.push(self.card(ctx, &card, pos2(x, y), width, opacity));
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
        // Keeps ages counting and animations moving without input.
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
        if animate {
            ctx.request_repaint();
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
                Frame::new()
                    .fill(c.panel)
                    .stroke(Stroke::new(1_f32, c.glass_edge.gamma_multiply(0.45)))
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
