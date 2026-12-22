use super::Action;
use eframe::egui::Context;
use std::{
    sync::{
        Arc,
        atomic::{AtomicU8, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::UI::Input::XboxController::*;

// XInput leaves these button bits unused, so a pulled trigger can count as one.
const LEFT_TRIGGER: u16 = 0x0400;
const RIGHT_TRIGGER: u16 = 0x0800;
// A trigger counts as pulled past half its travel and as let go only near
// rest, so a finger resting at one point never opens and closes a screen.
const TRIGGER_PULLED: u8 = 128;
const TRIGGER_RELEASED: u8 = XINPUT_GAMEPAD_TRIGGER_THRESHOLD as u8;

// USB vendor IDs. XInput reports every controller as an Xbox one, so the
// vendor is the only sign of what is really in the user's hand.
pub const MICROSOFT: u16 = 0x045e;
pub const SONY: u16 = 0x054c;
pub const NINTENDO: u16 = 0x057e;

type Pressed = (Instant, Action, Option<u16>);

pub(super) struct Controller {
    focus: Sender<bool>,
    focused_since: Option<Instant>,
    actions: Receiver<Pressed>,
    /// The triggers held on any controller: 1 for LT, 2 for RT.
    triggers: Arc<AtomicU8>,
}

/// The USB vendor of the controller in `slot`, when Windows tells it.
fn vendor(slot: u32) -> Option<u16> {
    use windows_sys::{
        Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress},
        w,
    };
    // XINPUT_CAPABILITIES_EX: what XInputGetCapabilitiesEx fills in.
    #[repr(C)]
    #[derive(Default)]
    struct Capabilities {
        basic: XINPUT_CAPABILITIES,
        vendor: u16,
        product: u16,
        version: u16,
        _unknown: [u16; 3],
    }
    type GetCapabilitiesEx = unsafe extern "system" fn(u32, u32, u32, *mut Capabilities) -> u32;
    // SAFETY: the module is already loaded, as the app links XInputGetState
    // from it, so no search path is involved. Ordinal 108 is
    // XInputGetCapabilitiesEx in every xinput1_4 since Windows 8; a missing
    // export returns None.
    unsafe {
        let module = GetModuleHandleW(w!("xinput1_4.dll"));
        if module.is_null() {
            return None;
        }
        let export = GetProcAddress(module, 108 as _)?;
        let get: GetCapabilitiesEx = std::mem::transmute(export);
        let mut capabilities = Capabilities::default();
        (get(1, slot, 0, &mut capabilities) == 0).then_some(capabilities.vendor)
    }
}

impl Controller {
    pub fn new(ctx: Context) -> Self {
        let (focus, changes) = mpsc::channel();
        let (send, actions) = mpsc::sync_channel(1);
        let triggers = Arc::new(AtomicU8::new(0));
        let held = triggers.clone();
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
                let mut pulled = 0;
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
                            if !slot.connected {
                                slot.vendor = vendor(id as u32);
                            }
                            let action = slot.sample(state.Gamepad, now);
                            pulled |= slot.triggers;
                            next = next.or(action.map(|action| (action, slot.vendor)));
                        } else {
                            *slot = Slot::default();
                        }
                    }
                    if now >= probe {
                        probe = now + Duration::from_secs(1);
                    }
                    let bits = u8::from(pulled & LEFT_TRIGGER != 0)
                        | u8::from(pulled & RIGHT_TRIGGER != 0) << 1;
                    // A frame for a release too: the keypad shows a page only while held.
                    if held.swap(bits, Ordering::Relaxed) != bits {
                        ctx.request_repaint();
                    }
                    if let Some((action, vendor)) = next
                        && send.try_send((now, action, vendor)).is_ok()
                    {
                        ctx.request_repaint();
                    }
                }
                match changes.recv_timeout(delay) {
                    Ok(focused) => {
                        active = focused;
                        held.store(0, Ordering::Relaxed);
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
            triggers,
        }
    }

    /// Whether LT and RT are held.
    pub fn triggers(&self) -> (bool, bool) {
        let bits = self.triggers.load(Ordering::Relaxed);
        (bits & 1 != 0, bits & 2 != 0)
    }

    /// The newest press while the window has focus, and its controller's vendor.
    pub fn take(&mut self, focused: bool) -> Option<(Action, Option<u16>)> {
        if focused != self.focused_since.is_some() {
            self.focused_since = focused.then(Instant::now);
            let _ = self.focus.send(focused);
        }
        let (when, action, vendor) = self.actions.try_recv().ok()?;
        (when >= self.focused_since? && when.elapsed() < Duration::from_millis(250))
            .then_some((action, vendor))
    }
}

#[derive(Clone, Copy, Default)]
struct Slot {
    connected: bool,
    vendor: Option<u16>,
    previous: u16,
    blocked: u16,
    /// The triggers pulled at the last sample, before blocking.
    triggers: u16,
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
        for (bit, value) in [
            (LEFT_TRIGGER, pad.bLeftTrigger),
            (RIGHT_TRIGGER, pad.bRightTrigger),
        ] {
            let was = self.triggers & bit != 0;
            if value >= TRIGGER_PULLED || (was && value > TRIGGER_RELEASED) {
                self.triggers |= bit;
            } else {
                self.triggers &= !bit;
            }
        }
        held |= self.triggers;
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
            (XINPUT_GAMEPAD_LEFT_THUMB, LeftStick),
            (LEFT_TRIGGER, LibraryMenu),
            (RIGHT_TRIGGER, Settings),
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
            (XINPUT_GAMEPAD_LEFT_THUMB, LeftStick),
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
    fn a_trigger_fires_once_per_pull_however_it_wavers() {
        let mut slot = Slot::default();
        let start = Instant::now();
        slot.sample(Default::default(), start);
        let at = |ms| start + Duration::from_millis(ms);
        let left = |value| XINPUT_GAMEPAD {
            bLeftTrigger: value,
            ..Default::default()
        };
        // A light touch, then past half way: once.
        assert_eq!(slot.sample(left(100), at(1)), None);
        assert_eq!(slot.sample(left(200), at(2)), Some(LibraryMenu));
        // Held, wavering around the half way mark, for seconds: nothing more.
        for (i, value) in [120, 140, 90, 200, 60, 255].into_iter().enumerate() {
            assert_eq!(slot.sample(left(value), at(10 + 500 * i as u64)), None);
        }
        // Let go to rest, pulled again: once more.
        assert_eq!(slot.sample(left(20), at(4000)), None);
        assert_eq!(slot.sample(left(255), at(4001)), Some(LibraryMenu));
        let right = XINPUT_GAMEPAD {
            bRightTrigger: 200,
            ..Default::default()
        };
        assert_eq!(slot.sample(right, at(5000)), Some(Settings));
        assert_eq!(slot.sample(right, at(6000)), None);
    }

    #[test]
    fn focus_changes_discard_queued_input() {
        let (focus, changes) = mpsc::channel();
        let (send, actions) = mpsc::channel();
        let mut pad = Controller {
            focus,
            focused_since: None,
            actions,
            triggers: Arc::default(),
        };
        assert_eq!(pad.take(true), None);
        send.send((Instant::now(), Accept, None)).unwrap();
        assert_eq!(pad.take(false), None);
        send.send((Instant::now() - Duration::from_secs(1), Accept, None))
            .unwrap();
        assert_eq!(pad.take(true), None);
        send.send((Instant::now(), Next, Some(MICROSOFT))).unwrap();
        assert_eq!(pad.take(true), Some((Next, Some(MICROSOFT))));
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
        // Letting go stops at once; the other way answers at once.
        let rest = XINPUT_GAMEPAD::default();
        for ms in [540, 1000, 2000] {
            assert_eq!(slot.sample(rest, start + Duration::from_millis(ms)), None);
        }
        let up = XINPUT_GAMEPAD {
            wButtons: XINPUT_GAMEPAD_DPAD_UP,
            ..Default::default()
        };
        assert_eq!(
            slot.sample(up, start + Duration::from_millis(2001)),
            Some(Up)
        );
        assert_eq!(slot.sample(up, start + Duration::from_millis(2100)), None);
    }
}
