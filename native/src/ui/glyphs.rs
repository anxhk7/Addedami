//! Input prompts: the controller's own buttons, and keys as key caps.
use super::*;
use crate::{
    navigation::{MICROSOFT, NINTENDO, SONY},
    store::Buttons,
};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Family {
    Xbox,
    PlayStation,
    Nintendo,
    /// Face buttons by place, for controllers Windows can't tell apart.
    Neutral,
}

impl Family {
    /// XInput presents every controller as an Xbox one, and PlayStation and
    /// Nintendo controllers reach it only through tools that mimic one. So
    /// only the maker's vendor ID names a family; anything else gets neutral
    /// shapes until the user picks one in Settings.
    pub(super) fn of(buttons: Buttons, vendor: Option<u16>) -> Self {
        match buttons {
            Buttons::Xbox => Self::Xbox,
            Buttons::PlayStation => Self::PlayStation,
            Buttons::Nintendo => Self::Nintendo,
            Buttons::Automatic => match vendor {
                Some(MICROSOFT) => Self::Xbox,
                Some(SONY) => Self::PlayStation,
                Some(NINTENDO) => Self::Nintendo,
                _ => Self::Neutral,
            },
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
    /// Y, Triangle, X.
    North,
    /// A press on the left stick: LS, L3.
    LeftStick,
    /// Menu, Options, Plus.
    Start,
    /// View, Create, Minus.
    Select,
    LeftBumper,
    RightBumper,
    LeftTrigger,
    RightTrigger,
}

/// The side of the square a prompt is drawn in, and the height of a key cap.
pub(super) const SIZE: f32 = 22.;

/// The bundled drawing of `pad` as `family` shows it.
fn id(family: Family, pad: Pad) -> &'static str {
    use Family::*;
    match (pad, family) {
        (Pad::South, Xbox) => "xbox_button_a",
        (Pad::South, PlayStation) => "playstation_button_cross",
        (Pad::South, Nintendo) => "switch_button_b",
        (Pad::South, Neutral) => "switch_buttons_down",
        (Pad::East, Xbox) => "xbox_button_b",
        (Pad::East, PlayStation) => "playstation_button_circle",
        (Pad::East, Nintendo) => "switch_button_a",
        (Pad::East, Neutral) => "switch_buttons_right",
        (Pad::West, Xbox) => "xbox_button_x",
        (Pad::West, PlayStation) => "playstation_button_square",
        (Pad::West, Nintendo) => "switch_button_y",
        (Pad::West, Neutral) => "switch_buttons_left",
        (Pad::North, Xbox) => "xbox_button_y",
        (Pad::North, PlayStation) => "playstation_button_triangle",
        (Pad::North, Nintendo) => "switch_button_x",
        (Pad::North, Neutral) => "switch_buttons_up",
        // The pack draws no outline of the Switch stick press.
        (Pad::LeftStick, Xbox | Neutral | Nintendo) => "xbox_ls",
        (Pad::LeftStick, PlayStation) => "playstation_button_l3",
        // Controllers made for XInput carry the Xbox layout's other buttons.
        (Pad::Start, Xbox | Neutral) => "xbox_button_menu",
        (Pad::Start, PlayStation) => "playstation5_button_options",
        (Pad::Start, Nintendo) => "switch_button_plus",
        (Pad::Select, Xbox | Neutral) => "xbox_button_view",
        (Pad::Select, PlayStation) => "playstation5_button_create",
        (Pad::Select, Nintendo) => "switch_button_minus",
        (Pad::LeftBumper, Xbox | Neutral) => "xbox_lb",
        (Pad::LeftBumper, PlayStation) => "playstation_trigger_l1_alternative",
        (Pad::LeftBumper, Nintendo) => "switch_button_l",
        (Pad::RightBumper, Xbox | Neutral) => "xbox_rb",
        (Pad::RightBumper, PlayStation) => "playstation_trigger_r1_alternative",
        (Pad::RightBumper, Nintendo) => "switch_button_r",
        (Pad::LeftTrigger, Xbox | Neutral) => "xbox_lt",
        (Pad::LeftTrigger, PlayStation) => "playstation_trigger_l2_alternative",
        (Pad::LeftTrigger, Nintendo) => "switch_button_zl",
        (Pad::RightTrigger, Xbox | Neutral) => "xbox_rt",
        (Pad::RightTrigger, PlayStation) => "playstation_trigger_r2_alternative",
        (Pad::RightTrigger, Nintendo) => "switch_button_zr",
    }
}

/// Draws `pad` as `family` shows it, in a square of `size` around `center`.
pub(super) fn paint(
    marks: &mut logos::Marks,
    p: &Painter,
    center: Pos2,
    size: f32,
    (family, pad): (Family, Pad),
    color: Color32,
) {
    let (key, png) = logos::glyph_png(id(family, pad));
    let at = Rect::from_center_size(center, Vec2::splat(size));
    let (align, tone) = (Align2::CENTER_CENTER, logos::Tone::Mono);
    marks.paint(p, key, png, at, align, tone, color);
}

/// A key's name, laid out for `keycap`, and the width of its cap.
pub(super) fn key_name(p: &Painter, key: &str, color: Color32) -> (Arc<Galley>, f32) {
    let name = p.layout_no_wrap(key.into(), theme::semibold(12.), color);
    let width = (name.size().x + 13.).max(SIZE);
    (name, width)
}

/// A keyboard key around `center`, in the weight of the controller glyphs.
pub(super) fn keycap(p: &Painter, center: Pos2, (name, width): (Arc<Galley>, f32), color: Color32) {
    let cap = theme::snap_rect(p, Rect::from_center_size(center, vec2(width, SIZE)));
    p.rect(
        cap,
        6,
        color.gamma_multiply(0.06),
        Stroke::new(1.2_f32, color.gamma_multiply(0.55)),
        StrokeKind::Inside,
    );
    let at = theme::snap_pos(p, cap.center() - name.size() / 2.);
    p.galley(at, name, color);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_controller_gets_its_makers_prompts_unless_others_are_chosen() {
        assert_eq!(
            Family::of(Buttons::Automatic, Some(MICROSOFT)),
            Family::Xbox
        );
        assert_eq!(
            Family::of(Buttons::Automatic, Some(SONY)),
            Family::PlayStation
        );
        assert_eq!(
            Family::of(Buttons::Automatic, Some(NINTENDO)),
            Family::Nintendo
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

    #[test]
    fn every_button_has_a_drawing_and_select_is_each_makers_own() {
        for family in [
            Family::Xbox,
            Family::PlayStation,
            Family::Nintendo,
            Family::Neutral,
        ] {
            for pad in [
                Pad::South,
                Pad::East,
                Pad::West,
                Pad::North,
                Pad::LeftStick,
                Pad::Start,
                Pad::Select,
                Pad::LeftBumper,
                Pad::RightBumper,
                Pad::LeftTrigger,
                Pad::RightTrigger,
            ] {
                let (_, png) = logos::glyph_png(id(family, pad));
                assert!(!png.is_empty(), "{family:?} {pad:?}");
            }
        }
        assert_eq!(id(Family::Xbox, Pad::Select), "xbox_button_view");
        assert_eq!(
            id(Family::PlayStation, Pad::Select),
            "playstation5_button_create"
        );
        assert_eq!(id(Family::Nintendo, Pad::Select), "switch_button_minus");
    }
}
