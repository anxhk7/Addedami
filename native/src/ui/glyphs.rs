//! Controller prompts with the controller's own button names and symbols,
//! drawn as shapes so they stay sharp at any display scale.
use super::*;
use crate::{navigation::MICROSOFT, store::Buttons};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Family {
    Xbox,
    PlayStation,
    Nintendo,
    /// Shapes that name no brand, for controllers Windows can't tell apart.
    Neutral,
}

impl Family {
    /// XInput presents every controller as an Xbox one, and PlayStation and
    /// Nintendo controllers reach it only through tools that mimic one. So
    /// only a Microsoft vendor ID means Xbox; anything else gets neutral
    /// shapes until the user picks a family in Settings.
    pub(super) fn of(buttons: Buttons, vendor: Option<u16>) -> Self {
        match buttons {
            Buttons::Xbox => Self::Xbox,
            Buttons::PlayStation => Self::PlayStation,
            Buttons::Nintendo => Self::Nintendo,
            Buttons::Automatic if vendor == Some(MICROSOFT) => Self::Xbox,
            Buttons::Automatic => Self::Neutral,
        }
    }
}

/// A controller button, by where it sits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pad {
    /// A on Xbox, Cross on PlayStation, B on Nintendo.
    South,
    /// B, Circle, A.
    East,
    /// X, Square, Y.
    West,
    /// Menu, Options, Plus.
    Start,
    /// View, Create, Minus.
    Select,
    LeftBumper,
    RightBumper,
    LeftTrigger,
    RightTrigger,
}

/// How wide a glyph `height` tall is.
pub(super) fn width(pad: Pad, height: f32) -> f32 {
    match pad {
        Pad::LeftBumper | Pad::RightBumper | Pad::LeftTrigger | Pad::RightTrigger => height * 1.6,
        _ => height,
    }
}

/// Draws `pad` as `family` shows it, centered in `rect`.
pub(super) fn paint(p: &Painter, rect: Rect, family: Family, pad: Pad, color: Color32) {
    let h = rect.height().min(rect.width());
    let c = rect.center();
    let stroke = Stroke::new((h / 14.).max(1.2), color);
    let r = h / 2. - stroke.width / 2.;
    let letter = |text: &str| {
        p.text(
            c,
            Align2::CENTER_CENTER,
            text,
            theme::semibold(h * 0.5),
            color,
        );
    };
    match pad {
        Pad::LeftBumper | Pad::RightBumper => {
            let left = pad == Pad::LeftBumper;
            let body =
                Rect::from_center_size(c, vec2(width(pad, h), h * 0.78)).shrink(stroke.width / 2.);
            // A shoulder button is rounder on its outer top corner.
            let round = h * 0.36;
            let corners = CornerRadius {
                nw: if left { round } else { h * 0.14 } as u8,
                ne: if left { h * 0.14 } else { round } as u8,
                sw: (h * 0.14) as u8,
                se: (h * 0.14) as u8,
            };
            p.rect_stroke(body, corners, stroke, StrokeKind::Middle);
            let text = match (family, left) {
                (Family::Xbox, true) => "LB",
                (Family::Xbox, false) => "RB",
                (Family::PlayStation, true) => "L1",
                (Family::PlayStation, false) => "R1",
                (_, true) => "L",
                (_, false) => "R",
            };
            p.text(
                c,
                Align2::CENTER_CENTER,
                text,
                theme::semibold(h * 0.42),
                color,
            );
        }
        Pad::LeftTrigger | Pad::RightTrigger => {
            let left = pad == Pad::LeftTrigger;
            let body =
                Rect::from_center_size(c, vec2(width(pad, h), h * 0.86)).shrink(stroke.width / 2.);
            // A trigger is round across its whole top, unlike a shoulder button.
            let corners = CornerRadius {
                nw: (h * 0.4) as u8,
                ne: (h * 0.4) as u8,
                sw: (h * 0.14) as u8,
                se: (h * 0.14) as u8,
            };
            p.rect_stroke(body, corners, stroke, StrokeKind::Middle);
            let text = match (family, left) {
                (Family::PlayStation, true) => "L2",
                (Family::PlayStation, false) => "R2",
                (Family::Nintendo, true) => "ZL",
                (Family::Nintendo, false) => "ZR",
                (_, true) => "LT",
                (_, false) => "RT",
            };
            p.text(
                c + vec2(0., h * 0.03),
                Align2::CENTER_CENTER,
                text,
                theme::semibold(h * 0.46),
                color,
            );
        }
        Pad::Select => {
            // Two overlapping windows, as on the View button.
            let windows = |p: &Painter| {
                let size = vec2(h * 0.3, h * 0.24);
                let back = Rect::from_min_size(c + vec2(-h * 0.2, -h * 0.17), size);
                p.rect_stroke(back, 1, stroke, StrokeKind::Middle);
                p.rect_filled(back.translate(vec2(h * 0.1, h * 0.1)), 1, color);
            };
            match family {
                Family::Xbox => {
                    p.circle_stroke(c, r, stroke);
                    windows(p);
                }
                Family::PlayStation => {
                    // Create: a small pill with a burst of three strokes.
                    let pill = Rect::from_center_size(c, vec2(h * 0.62, h * 0.92));
                    p.rect_stroke(pill, (h * 0.3) as u8, stroke, StrokeKind::Middle);
                    let base = c + vec2(0., h * 0.16);
                    for dx in [-0.13, 0., 0.13] {
                        let tip = c + vec2(h * dx, -h * 0.16);
                        p.line_segment([base, tip], stroke);
                    }
                }
                Family::Nintendo => {
                    p.circle_stroke(c, r, stroke);
                    let arm = h * 0.22;
                    p.line_segment([c - vec2(arm, 0.), c + vec2(arm, 0.)], stroke);
                }
                Family::Neutral => {
                    let square = Rect::from_center_size(c, Vec2::splat(2. * r));
                    p.rect_stroke(square, (h * 0.22) as u8, stroke, StrokeKind::Middle);
                    windows(p);
                }
            }
        }
        Pad::Start => {
            let lines = |half: f32, gap: f32| {
                for dy in [-gap, 0., gap] {
                    p.line_segment([c + vec2(-half, dy), c + vec2(half, dy)], stroke);
                }
            };
            match family {
                Family::Xbox => {
                    p.circle_stroke(c, r, stroke);
                    lines(h * 0.2, h * 0.16);
                }
                Family::PlayStation => {
                    // Options: a small pill with three lines, as on the DualSense.
                    let pill = Rect::from_center_size(c, vec2(h * 0.62, h * 0.92));
                    p.rect_stroke(pill, (h * 0.3) as u8, stroke, StrokeKind::Middle);
                    lines(h * 0.13, h * 0.14);
                }
                Family::Nintendo => {
                    p.circle_stroke(c, r, stroke);
                    let arm = h * 0.22;
                    p.line_segment([c - vec2(arm, 0.), c + vec2(arm, 0.)], stroke);
                    p.line_segment([c - vec2(0., arm), c + vec2(0., arm)], stroke);
                }
                Family::Neutral => {
                    let square = Rect::from_center_size(c, Vec2::splat(2. * r));
                    p.rect_stroke(square, (h * 0.22) as u8, stroke, StrokeKind::Middle);
                    lines(h * 0.2, h * 0.16);
                }
            }
        }
        Pad::South | Pad::East | Pad::West => match family {
            Family::Neutral => {
                // Four buttons in a diamond with the one to press filled.
                let d = h * 0.29;
                let dot = h * 0.13;
                for (at, offset) in [
                    (Pad::South, vec2(0., d)),
                    (Pad::East, vec2(d, 0.)),
                    (Pad::West, vec2(-d, 0.)),
                    (Pad::Start, vec2(0., -d)),
                ] {
                    if at == pad {
                        p.circle_filled(c + offset, dot * 1.25, color);
                    } else {
                        p.circle_stroke(c + offset, dot, Stroke::new(stroke.width * 0.8, color));
                    }
                }
            }
            Family::Xbox => {
                p.circle_stroke(c, r, stroke);
                letter(match pad {
                    Pad::South => "A",
                    Pad::East => "B",
                    _ => "X",
                });
            }
            Family::Nintendo => {
                p.circle_stroke(c, r, stroke);
                letter(match pad {
                    Pad::South => "B",
                    Pad::East => "A",
                    _ => "Y",
                });
            }
            Family::PlayStation => {
                p.circle_stroke(c, r, stroke);
                let s = h * 0.19;
                match pad {
                    Pad::South => {
                        p.line_segment([c - vec2(s, s), c + vec2(s, s)], stroke);
                        p.line_segment([c + vec2(-s, s), c + vec2(s, -s)], stroke);
                    }
                    Pad::East => {
                        p.circle_stroke(c, s * 1.05, stroke);
                    }
                    _ => {
                        let square = Rect::from_center_size(c, Vec2::splat(s * 1.9));
                        p.rect_stroke(square, 1, stroke, StrokeKind::Middle);
                    }
                }
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_microsoft_controller_gets_xbox_prompts_unless_chosen() {
        assert_eq!(
            Family::of(Buttons::Automatic, Some(MICROSOFT)),
            Family::Xbox
        );
        // Steam Input's virtual controller, a third-party pad, or no answer.
        for vendor in [Some(0x28de), Some(0x20d6), None] {
            assert_eq!(Family::of(Buttons::Automatic, vendor), Family::Neutral);
        }
        assert_eq!(
            Family::of(Buttons::PlayStation, Some(MICROSOFT)),
            Family::PlayStation
        );
        assert_eq!(Family::of(Buttons::Nintendo, None), Family::Nintendo);
    }
}
