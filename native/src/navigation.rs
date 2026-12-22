mod pad;
pub use pad::{MICROSOFT, NINTENDO, SONY};

use eframe::egui::{Context, Event, Key, Modifiers, RawInput};
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Up,
    Down,
    Left,
    Right,
    First,
    Last,
    Next,
    Previous,
    Accept,
    Back,
    /// Previous or next page of games.
    PageUp,
    PageDown,
    Favorite,
    Details,
    Search,
    /// Opens the selected game's menu.
    Menu,
    ToggleLayout,
    /// Opens or closes the library's menu (LT).
    LibraryMenu,
    /// Opens or leaves Settings (RT).
    Settings,
    /// A press on the left stick: caps on the search keypad.
    LeftStick,
}

impl Action {
    fn key(key: Key) -> Option<Self> {
        Some(match key {
            Key::ArrowUp => Self::Up,
            Key::ArrowDown => Self::Down,
            Key::ArrowLeft => Self::Left,
            Key::ArrowRight => Self::Right,
            Key::Home => Self::First,
            Key::End => Self::Last,
            Key::PageUp => Self::PageUp,
            Key::PageDown => Self::PageDown,
            Key::Q => Self::Previous,
            Key::E => Self::Next,
            Key::M => Self::Menu,
            Key::Enter => Self::Accept,
            Key::Escape => Self::Back,
            Key::F => Self::Favorite,
            Key::I => Self::Details,
            Key::V => Self::ToggleLayout,
            _ => return None,
        })
    }

    fn repeats(self) -> bool {
        matches!(self, Self::Left | Self::Right | Self::Up | Self::Down)
    }
}

/// Covers a page moves in the carousel, about as many as are in sight.
const CAROUSEL_PAGE: usize = 5;

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Area {
    #[default]
    Mouse,
    /// The bottom bar: categories, platforms, Scan again and Settings.
    Bar,
    Grid,
    /// The notifications, entered with Right from Settings.
    Toast,
}

#[derive(Default)]
pub struct Cursor {
    pub area: Area,
    pub pos: usize,
    /// A controller, not the keyboard or mouse, was used last.
    pub gamepad: bool,
    pub reveal: bool,
    /// The bar stop with keyboard or controller focus.
    pub stop: usize,
    /// Scroll the platform carousel to the open platform.
    pub reveal_platform: bool,
    columns: usize,
    row_height: f32,
    viewport: f32,
    offset: f32,
}

impl Cursor {
    pub fn grid(&mut self) {
        self.area = Area::Grid;
        self.reveal = true;
    }

    pub fn bar(&mut self, stop: usize) {
        self.area = Area::Bar;
        self.stop = stop;
        self.reveal_platform = true;
    }

    /// Moves along the bar's `stops`. Returns false for a move that leaves it.
    pub fn step_bar(&mut self, action: Action, stops: usize) -> bool {
        use Action::*;
        let last = stops.saturating_sub(1);
        self.stop = match action {
            Left => self.stop.saturating_sub(1),
            Right => (self.stop + 1).min(last),
            First => 0,
            Last => last,
            Up => return false,
            _ => self.stop,
        }
        .min(last);
        self.reveal_platform = true;
        true
    }

    /// Moves a screenful of rows, or `CAROUSEL_PAGE` covers in the carousel.
    pub fn page(&mut self, action: Action, len: usize, carousel: bool) {
        if len == 0 {
            return;
        }
        let step = if carousel {
            CAROUSEL_PAGE
        } else {
            let rows = (self.viewport / self.row_height.max(1.)).floor().max(1.) as usize;
            rows * self.columns()
        };
        let last = len - 1;
        self.pos = match action {
            Action::PageUp => self.pos.min(last).saturating_sub(step),
            _ => (self.pos + step).min(last),
        };
        self.grid();
    }

    pub fn step(&mut self, action: Action, len: usize) {
        use Action::*;
        if len == 0 {
            self.area = Area::Bar;
            return;
        }
        if self.area == Area::Mouse && !matches!(action, First | Last) {
            self.grid();
            return;
        }
        let cols = self.columns.max(1);
        let last = len - 1;
        self.pos = self.pos.min(last);
        self.pos = match action {
            First => 0,
            Last => last,
            Left if !self.pos.is_multiple_of(cols) => self.pos - 1,
            Right if !(self.pos + 1).is_multiple_of(cols) => (self.pos + 1).min(last),
            Up if self.pos >= cols => self.pos - cols,
            Down if self.pos / cols < last / cols => (self.pos + cols).min(last),
            Down => {
                self.area = Area::Bar;
                return;
            }
            _ => self.pos,
        };
        self.grid();
    }

    pub fn step_carousel(&mut self, action: Action, len: usize) {
        use Action::*;
        if len == 0 {
            self.area = Area::Bar;
            return;
        }
        let last = len - 1;
        self.pos = self.pos.min(last);
        self.pos = match action {
            First => 0,
            Last => last,
            Left => self.pos.saturating_sub(1),
            Right => (self.pos + 1).min(last),
            Down => {
                self.area = Area::Bar;
                return;
            }
            _ => self.pos,
        };
        self.grid();
    }

    // Off-screen rows have no widgets, so calculate the target before show_rows.
    pub fn scroll(
        &mut self,
        columns: usize,
        height: f32,
        spacing: f32,
        view: f32,
        reset: bool,
    ) -> Option<f32> {
        let resized = self.columns != columns || self.row_height != height || self.viewport != view;
        self.columns = columns;
        self.row_height = height;
        self.viewport = view;
        let reveal = std::mem::take(&mut self.reveal) || resized;
        if self.area == Area::Grid && reveal {
            let top = (self.pos / columns) as f32 * (height + spacing);
            let offset = if reset { 0. } else { self.offset };
            return Some(offset.clamp((top + height - view).min(top).max(0.), top));
        }
        reset.then_some(0.)
    }

    pub fn scrolled(&mut self, offset: f32) {
        self.offset = offset;
    }

    pub fn offset(&self) -> f32 {
        self.offset
    }

    pub fn columns(&self) -> usize {
        self.columns.max(1)
    }
}

pub struct Input {
    pad: Option<pad::Controller>,
    held: HashSet<Key>,
    pub pending: Option<Action>,
    /// Alt was held, so the pending arrow moves the game, not the selection.
    pub arrange: bool,
    /// The USB vendor of the controller last used, when Windows tells it.
    pub vendor: Option<u16>,
    /// The pointer last used was a finger, not a mouse or pen.
    pub touch: bool,
    /// A button press for the next frame, standing in for a real controller.
    #[cfg(test)]
    pub test_pad: Option<Action>,
    /// LT and RT held, standing in for a real controller.
    #[cfg(test)]
    pub test_triggers: (bool, bool),
}

impl Input {
    pub fn new(ctx: Option<Context>) -> Self {
        Self {
            pad: ctx.map(pad::Controller::new),
            held: HashSet::new(),
            pending: None,
            arrange: false,
            vendor: None,
            touch: false,
            #[cfg(test)]
            test_pad: None,
            #[cfg(test)]
            test_triggers: (false, false),
        }
    }

    /// Whether LT and RT are held right now.
    pub fn triggers(&self) -> (bool, bool) {
        #[cfg(test)]
        if self.test_triggers != (false, false) {
            return self.test_triggers;
        }
        self.pad
            .as_ref()
            .map_or((false, false), |pad| pad.triggers())
    }

    // Handle library shortcuts before egui assigns directional focus to a
    // currently visible widget. Leave text edits, popups and Tab focus alone.
    pub fn read(&mut self, raw: &mut RawInput, cursor: &mut Cursor, keyboard: bool) {
        self.pending = None;
        self.arrange = false;
        let pad = self.pad.as_mut().and_then(|pad| pad.take(raw.focused));
        #[cfg(test)]
        let pad = pad.or(self.test_pad.take().map(|action| (action, None)));
        if !raw.focused {
            self.held.clear();
            return;
        }
        // A finger comes as Touch events with the pointer events egui-winit
        // emulates from it; a mouse as pointer events alone.
        if raw.events.iter().any(|e| matches!(e, Event::Touch { .. })) {
            self.touch = true;
        } else if raw
            .events
            .iter()
            .any(|e| matches!(e, Event::PointerMoved(_) | Event::PointerButton { .. }))
        {
            self.touch = false;
        }
        // winit leaves repeat detection to egui, which runs after this hook.
        // Track releases even when a text field or dialog owns the key.
        for event in &mut raw.events {
            if let Event::Key {
                key,
                pressed,
                repeat,
                ..
            } = event
            {
                if *pressed {
                    *repeat |= !self.held.insert(*key);
                } else {
                    self.held.remove(key);
                }
            }
        }
        for event in &raw.events {
            if matches!(event, Event::PointerMoved(_)) {
                cursor.area = Area::Mouse;
                cursor.gamepad = false;
            }
            if matches!(
                event,
                Event::PointerButton { pressed: true, .. }
                    | Event::MouseWheel { .. }
                    | Event::Key {
                        key: Key::Tab,
                        pressed: true,
                        ..
                    }
            ) {
                cursor.area = Area::Mouse;
                cursor.gamepad = false;
                return;
            }
        }
        if keyboard {
            raw.events.retain(|event| {
                let Event::Key {
                    key,
                    pressed: true,
                    repeat,
                    modifiers,
                    ..
                } = event
                else {
                    return true;
                };
                if *key == Key::F && modifiers.matches_exact(Modifiers::COMMAND) {
                    if self.pending.is_none() {
                        self.pending = Some(Action::Search);
                    }
                    cursor.gamepad = false;
                    return false;
                }
                let Some(action) = Action::key(*key) else {
                    return true;
                };
                let arrange = modifiers.matches_exact(Modifiers::ALT) && action.repeats();
                if !modifiers.is_none() && !arrange {
                    return true;
                }
                if !repeat || action.repeats() {
                    if self.pending.is_none() {
                        self.pending = Some(action);
                        self.arrange = arrange;
                    }
                    cursor.gamepad = false;
                }
                false
            });
        }
        if self.pending.is_none()
            && let Some((action, vendor)) = pad
        {
            cursor.gamepad = true;
            self.vendor = vendor;
            self.pending = Some(action);
            // A resting mouse pointer would keep lighting the row under it
            // beside the one the controller is on. Until the mouse moves,
            // it is as if it had left the window.
            raw.events.push(Event::PointerGone);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Action::*;

    #[test]
    fn grid_stays_in_bounds_and_reaches_a_short_final_row() {
        let mut cursor = Cursor {
            columns: 4,
            ..Default::default()
        };
        for (action, expected) in [
            (Right, 0),
            (Right, 1),
            (Down, 5),
            (Right, 6),
            (Right, 7),
            (Right, 7),
            (Down, 9),
            (Down, 9),
            (Up, 5),
            (First, 0),
            (Last, 9),
        ] {
            cursor.step(action, 10);
            assert_eq!(cursor.pos, expected);
        }
        cursor.step(Left, 10);
        cursor.step(Left, 10);
        assert_eq!((cursor.area, cursor.pos), (Area::Grid, 8));
        cursor.step(Down, 10);
        assert_eq!(cursor.area, Area::Bar);
        cursor.step(Last, 0);
        assert_eq!(cursor.area, Area::Bar);
    }

    #[test]
    fn paging_moves_a_screenful_and_stops_at_the_ends() {
        let mut cursor = Cursor::default();
        cursor.scroll(5, 300., 8., 650., false);
        cursor.page(PageDown, 100, false);
        // Two whole rows of five fit in 650 points.
        assert_eq!((cursor.area, cursor.pos), (Area::Grid, 10));
        cursor.page(PageUp, 100, false);
        cursor.page(PageUp, 100, false);
        assert_eq!(cursor.pos, 0);
        cursor.page(PageDown, 12, true);
        cursor.page(PageDown, 12, true);
        cursor.page(PageDown, 12, true);
        assert_eq!(cursor.pos, 11);
    }

    #[test]
    fn the_bar_keeps_its_stop_in_range_and_up_leaves_it() {
        let mut cursor = Cursor::default();
        cursor.bar(2);
        assert!(cursor.step_bar(Right, 4));
        assert!(cursor.step_bar(Right, 4));
        assert_eq!(cursor.stop, 3);
        assert!(cursor.step_bar(First, 4));
        assert!(cursor.step_bar(Left, 4));
        assert_eq!(cursor.stop, 0);
        assert!(!cursor.step_bar(Up, 4));
    }

    #[test]
    fn scroll_tracks_virtual_rows_and_reflow() {
        let mut cursor = Cursor::default();
        cursor.step(Last, 10000);
        assert_eq!(
            cursor.scroll(5, 300., 8., 650., false),
            Some(1999. * 308. + 300. - 650.)
        );
        cursor.scrolled(1999. * 308. + 300. - 650.);
        assert_eq!(cursor.scroll(5, 300., 8., 650., false), None);
        assert_eq!(cursor.scroll(10, 300., 8., 650., false), Some(999. * 308.));
        cursor.step(First, 10000);
        assert_eq!(cursor.scroll(10, 300., 8., 650., false), Some(0.));
    }

    #[test]
    fn carousel_steps_from_mouse_and_goes_down_to_the_bar() {
        let mut cursor = Cursor::default();
        assert_eq!(cursor.area, Area::Mouse);
        cursor.step_carousel(Right, 5);
        assert_eq!(cursor.area, Area::Grid);
        assert_eq!(cursor.pos, 1);
        cursor.step_carousel(Right, 5);
        assert_eq!(cursor.pos, 2);
        cursor.step_carousel(Last, 5);
        assert_eq!(cursor.pos, 4);
        cursor.step_carousel(Right, 5);
        assert_eq!(cursor.pos, 4);
        cursor.step_carousel(First, 5);
        assert_eq!(cursor.pos, 0);
        cursor.step_carousel(Left, 5);
        assert_eq!((cursor.area, cursor.pos), (Area::Grid, 0));
        cursor.step_carousel(Down, 5);
        assert_eq!(cursor.area, Area::Bar);
        cursor.step_carousel(Right, 0);
        assert_eq!(cursor.area, Area::Bar);
    }
}
