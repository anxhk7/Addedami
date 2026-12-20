use super::Action;
use eframe::egui::Context;
use std::{
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender},
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::UI::Input::XboxController::*;

// XInput leaves these button bits unused, so a pulled trigger can count as one.
const LEFT_TRIGGER: u16 = 0x0400;
const RIGHT_TRIGGER: u16 = 0x0800;

pub(super) struct Controller {
    focus: Sender<bool>,
    focused_since: Option<Instant>,
    actions: Receiver<(Instant, Action)>,
}

impl Controller {
    pub fn new(ctx: Context) -> Self {
        let (focus, changes) = mpsc::channel();
        let (send, actions) = mpsc::sync_channel(1);
        // Sleeping here keeps disconnected devices and repeated polls out of
        // the render loop. Only a new action requests a frame.
        thread::spawn(move || {
            // Headless UI tests supply their own inputs.
            if cfg!(test) {
                return;
            }
            let mut active = false;
            let mut slots = [Slot::default(); 4];
            let mut probe = Instant::now();
            loop {
                let now = Instant::now();
                let mut delay = Duration::from_secs(1);
                if active {
                    let mut next = None;
                    for (id, slot) in slots.iter_mut().enumerate() {
                        if !slot.connected && now < probe {
                            continue;
                        }
                        let mut state = XINPUT_STATE::default();
                        // SAFETY: id is a valid slot and state is writable for the call.
                        let ok = unsafe { XInputGetState(id as u32, &mut state) } == 0;
                        if ok {
                            delay = Duration::from_millis(16);
                            let action = slot.sample(state.Gamepad, now);
                            next = next.or(action);
                        } else {
                            *slot = Slot::default();
                        }
                    }
                    if now >= probe {
                        probe = now + Duration::from_secs(1);
                    }
                    if let Some(action) = next
                        && send.try_send((now, action)).is_ok()
                    {
                        ctx.request_repaint();
                    }
                }
                match changes.recv_timeout(delay) {
                    Ok(focused) => {
                        active = focused;
                        slots.fill(Slot::default());
                        probe = Instant::now();
                    }
                    Err(RecvTimeoutError::Disconnected) => return,
                    Err(RecvTimeoutError::Timeout) => {}
                }
            }
        });
        Self {
            focus,
            focused_since: None,
            actions,
        }
    }

    pub fn take(&mut self, focused: bool) -> Option<Action> {
        if focused != self.focused_since.is_some() {
            self.focused_since = focused.then(Instant::now);
            let _ = self.focus.send(focused);
        }
        let (when, action) = self.actions.try_recv().ok()?;
        (when >= self.focused_since? && when.elapsed() < Duration::from_millis(250))
            .then_some(action)
    }
}

#[derive(Clone, Copy, Default)]
struct Slot {
    connected: bool,
    previous: u16,
    blocked: u16,
    repeat: Option<(u16, Instant)>,
}

const DIRECTIONS: u16 = XINPUT_GAMEPAD_DPAD_LEFT
    | XINPUT_GAMEPAD_DPAD_RIGHT
    | XINPUT_GAMEPAD_DPAD_UP
    | XINPUT_GAMEPAD_DPAD_DOWN;

impl Slot {
    fn sample(&mut self, pad: XINPUT_GAMEPAD, now: Instant) -> Option<Action> {
        use Action::*;
        let mut held = pad.wButtons;
        let pulled = |trigger: u8| trigger > XINPUT_GAMEPAD_TRIGGER_THRESHOLD as u8;
        if pulled(pad.bLeftTrigger) {
            held |= LEFT_TRIGGER;
        }
        if pulled(pad.bRightTrigger) {
            held |= RIGHT_TRIGGER;
        }
        let (x, y) = (pad.sThumbLX as i32, pad.sThumbLY as i32);
        if held & DIRECTIONS == 0 && x.abs().max(y.abs()) >= 16384 {
            held |= if x.abs() > y.abs() {
                if x > 0 {
                    XINPUT_GAMEPAD_DPAD_RIGHT
                } else {
                    XINPUT_GAMEPAD_DPAD_LEFT
                }
            } else if y > 0 {
                XINPUT_GAMEPAD_DPAD_UP
            } else {
                XINPUT_GAMEPAD_DPAD_DOWN
            };
        }
        // A button held while connecting or returning from an emulator must
        // be released before it can control the library.
        if !self.connected {
            self.connected = true;
            self.blocked = held;
        }
        self.blocked &= held;
        let held = held & !self.blocked;
        let pressed = held & !self.previous;
        self.previous = held;
        let direction = held & DIRECTIONS;
        let step = if direction == 0 {
            self.repeat = None;
            0
        } else if let Some((last, at)) = self.repeat
            && last == direction
        {
            if now >= at {
                self.repeat = Some((direction, now + Duration::from_millis(120)));
                direction
            } else {
                0
            }
        } else {
            self.repeat = Some((direction, now + Duration::from_millis(400)));
            direction
        };
        let buttons = [
            (XINPUT_GAMEPAD_B, Back),
            (XINPUT_GAMEPAD_LEFT_SHOULDER, Previous),
            (XINPUT_GAMEPAD_RIGHT_SHOULDER, Next),
            (XINPUT_GAMEPAD_DPAD_UP, Up),
            (XINPUT_GAMEPAD_DPAD_DOWN, Down),
            (XINPUT_GAMEPAD_DPAD_LEFT, Left),
            (XINPUT_GAMEPAD_DPAD_RIGHT, Right),
            (XINPUT_GAMEPAD_A, Accept),
            (XINPUT_GAMEPAD_X, Favorite),
            (XINPUT_GAMEPAD_Y, Search),
            (XINPUT_GAMEPAD_START, Menu),
            (XINPUT_GAMEPAD_BACK, ToggleLayout),
            (LEFT_TRIGGER, PageUp),
            (RIGHT_TRIGGER, PageDown),
        ];
        buttons
            .into_iter()
            .find_map(|(button, action)| ((pressed | step) & button != 0).then_some(action))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Action::*;

    #[test]
    fn buttons_fire_once_and_back_wins_over_accept() {
        for (buttons, action) in [
            (XINPUT_GAMEPAD_A, Accept),
            (XINPUT_GAMEPAD_A | XINPUT_GAMEPAD_B, Back),
            (XINPUT_GAMEPAD_LEFT_SHOULDER, Previous),
            (XINPUT_GAMEPAD_RIGHT_SHOULDER, Next),
            (XINPUT_GAMEPAD_X, Favorite),
            (XINPUT_GAMEPAD_Y, Search),
            (XINPUT_GAMEPAD_START, Menu),
            (XINPUT_GAMEPAD_BACK, ToggleLayout),
        ] {
            let mut slot = Slot::default();
            let start = Instant::now();
            slot.sample(Default::default(), start);
            let pad = XINPUT_GAMEPAD {
                wButtons: buttons,
                ..Default::default()
            };
            assert_eq!(slot.sample(pad, start), Some(action));
            assert_eq!(slot.sample(pad, start + Duration::from_secs(1)), None);
        }
    }

    #[test]
    fn a_pulled_trigger_pages_once_past_its_dead_zone() {
        let mut slot = Slot::default();
        let start = Instant::now();
        slot.sample(Default::default(), start);
        let mut pad = XINPUT_GAMEPAD {
            bLeftTrigger: 20,
            ..Default::default()
        };
        assert_eq!(slot.sample(pad, start), None);
        pad.bLeftTrigger = 255;
        assert_eq!(slot.sample(pad, start), Some(PageUp));
        assert_eq!(slot.sample(pad, start + Duration::from_secs(1)), None);
        pad.bLeftTrigger = 0;
        pad.bRightTrigger = 200;
        assert_eq!(slot.sample(pad, start), Some(PageDown));
    }

    #[test]
    fn focus_changes_discard_queued_input() {
        let (focus, changes) = mpsc::channel();
        let (send, actions) = mpsc::channel();
        let mut pad = Controller {
            focus,
            focused_since: None,
            actions,
        };
        assert_eq!(pad.take(true), None);
        send.send((Instant::now(), Accept)).unwrap();
        assert_eq!(pad.take(false), None);
        send.send((Instant::now() - Duration::from_secs(1), Accept))
            .unwrap();
        assert_eq!(pad.take(true), None);
        send.send((Instant::now(), Next)).unwrap();
        assert_eq!(pad.take(true), Some(Next));
        assert_eq!(changes.try_iter().collect::<Vec<_>>(), [true, false, true]);
    }

    #[test]
    fn held_buttons_require_release_after_connect_and_do_not_repeat() {
        let mut slot = Slot::default();
        let now = Instant::now();
        let button = XINPUT_GAMEPAD {
            wButtons: XINPUT_GAMEPAD_A,
            ..Default::default()
        };
        assert_eq!(slot.sample(button, now), None);
        assert_eq!(slot.sample(button, now + Duration::from_secs(1)), None);
        assert_eq!(
            slot.sample(Default::default(), now + Duration::from_secs(2)),
            None
        );
        assert_eq!(
            slot.sample(button, now + Duration::from_secs(3)),
            Some(Accept)
        );
        assert_eq!(slot.sample(button, now + Duration::from_secs(4)), None);
    }

    #[test]
    fn analog_dead_zone_dominant_axis_and_repeat() {
        let mut slot = Slot::default();
        let start = Instant::now();
        let mut pad = XINPUT_GAMEPAD {
            sThumbLX: 9000,
            ..Default::default()
        };
        assert_eq!(slot.sample(pad, start), None);
        pad.sThumbLX = i16::MIN;
        pad.sThumbLY = 21000;
        for (ms, expected) in [
            (1, Some(Left)),
            (400, None),
            (401, Some(Left)),
            (520, None),
            (521, Some(Left)),
        ] {
            assert_eq!(
                slot.sample(pad, start + Duration::from_millis(ms)),
                expected
            );
        }
        pad.wButtons = XINPUT_GAMEPAD_DPAD_DOWN;
        assert_eq!(
            slot.sample(pad, start + Duration::from_millis(530)),
            Some(Down)
        );
    }
}
