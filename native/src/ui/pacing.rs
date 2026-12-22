//! Keeps frames at most one per display refresh. With the Windows compositor
//! on, OpenGL's swap interval doesn't wait for the display, so moving the
//! pointer drew a frame for every mouse event: several per refresh, at uneven
//! intervals.
use std::time::{Duration, Instant};
use windows_sys::Win32::Graphics::Gdi::{
    DEVMODEW, ENUM_CURRENT_SETTINGS, EnumDisplaySettingsW, GetMonitorInfoW,
    MONITOR_DEFAULTTONEAREST, MONITORINFOEXW, MonitorFromWindow,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow;

#[derive(Default)]
pub(super) struct Pacer {
    /// When the next frame may start.
    next: Option<Instant>,
    period: Option<Duration>,
    checked: Option<Instant>,
}

impl Pacer {
    /// Waits for the next refresh slot. An idle app draws no frames, so this
    /// only ever delays a frame that follows another.
    pub(super) fn wait(&mut self) {
        let now = Instant::now();
        // The window can move to a display with another rate.
        if self
            .checked
            .is_none_or(|at| now - at > Duration::from_secs(1))
        {
            self.checked = Some(now);
            if let Some(hz) = refresh_rate() {
                self.period = Some(Duration::from_secs_f64(1. / f64::from(hz)));
            }
        }
        let Some(period) = self.period else { return };
        if let Some(wait) = self.next.and_then(|next| next.checked_duration_since(now)) {
            std::thread::sleep(wait);
        }
        // A frame on time takes the slot after its own, so sleeping a little
        // long doesn't slow the rate. A late one, after input or a pause,
        // starts the schedule again, so no frame follows another too soon.
        let start = Instant::now();
        self.next = Some(match self.next {
            Some(next) if start < next + period / 8 => next + period,
            _ => start + period,
        });
    }
}

/// The refresh rate of the display showing the app's window, while it is the
/// active window.
fn refresh_rate() -> Option<u32> {
    // SAFETY: plain Win32 queries; both structs are zeroed with their size set,
    // and the device name GetMonitorInfoW fills is null-terminated.
    unsafe {
        let window = GetActiveWindow();
        if window.is_null() {
            return None;
        }
        let monitor = MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST);
        let mut info: MONITORINFOEXW = std::mem::zeroed();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(monitor, (&raw mut info).cast()) == 0 {
            return None;
        }
        let mut mode: DEVMODEW = std::mem::zeroed();
        mode.dmSize = size_of::<DEVMODEW>() as u16;
        if EnumDisplaySettingsW(info.szDevice.as_ptr(), ENUM_CURRENT_SETTINGS, &raw mut mode) == 0 {
            return None;
        }
        // 0 and 1 mean the hardware's default rate.
        (mode.dmDisplayFrequency > 1).then_some(mode.dmDisplayFrequency)
    }
}

#[test]
fn frames_keep_the_refresh_rate() {
    let mut pacer = Pacer {
        period: Some(Duration::from_millis(10)),
        checked: Some(Instant::now()),
        ..Pacer::default()
    };
    pacer.wait();
    let first = Instant::now();
    pacer.wait();
    assert!(first.elapsed() >= Duration::from_millis(9));
    // Twenty more frames take twenty slots, not twenty slots plus oversleep.
    // A busy CI runner oversleeps now and then and restarts the schedule; the
    // upper bound allows for that and still fails if every frame oversleeps 5 ms.
    let start = Instant::now();
    for _ in 0..20 {
        pacer.wait();
    }
    let elapsed = start.elapsed();
    assert!(
        elapsed >= Duration::from_millis(190) && elapsed < Duration::from_millis(300),
        "20 frames took {elapsed:?}"
    );
    // After a pause the next frame doesn't wait.
    std::thread::sleep(Duration::from_millis(30));
    let resumed = Instant::now();
    pacer.wait();
    assert!(resumed.elapsed() < Duration::from_millis(5));
}
