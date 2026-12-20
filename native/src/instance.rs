use windows_sys::{
    Win32::{
        Foundation::{
            ERROR_ALREADY_EXISTS, GetLastError, HWND, LPARAM, WAIT_ABANDONED, WAIT_OBJECT_0,
        },
        System::Threading::{CreateMutexW, WaitForSingleObject},
        UI::WindowsAndMessaging::{
            EnumWindows, GetWindowTextW, IsIconic, IsWindowVisible, SW_RESTORE,
            SetForegroundWindow, ShowWindow,
        },
    },
    core::BOOL,
};

/// The window title before the version. The separator keeps an Explorer
/// window on the install folder, which has the same name, from matching.
pub const TITLE: &str = "Addedami Native Preview  /  ";

/// True if this is the only Addedami in the session. Otherwise the open one
/// is brought to the front, and this one should quit: both would write the
/// same library.
pub fn claim() -> bool {
    let name: Vec<u16> = "Local\\Addedami.Native\0".encode_utf16().collect();
    // SAFETY: `name` is NUL-terminated. The handle is never closed: Windows
    // releases the mutex when the process ends, even if it crashes.
    let mutex = unsafe { CreateMutexW(std::ptr::null(), 1, name.as_ptr()) };
    if mutex.is_null() {
        // Without the mutex there is nothing to check against; run anyway.
        return true;
    }
    // SAFETY: Read straight after the call that set it.
    if unsafe { GetLastError() } != ERROR_ALREADY_EXISTS {
        return true;
    }
    if focus_open_window() {
        return false;
    }
    // No window yet: the other copy is still starting or just closing. If it
    // closes, its mutex comes free and this copy carries on.
    // SAFETY: A valid mutex handle from above.
    matches!(
        unsafe { WaitForSingleObject(mutex, 5000) },
        WAIT_OBJECT_0 | WAIT_ABANDONED
    ) || !focus_open_window()
}

fn focus_open_window() -> bool {
    let mut found: HWND = std::ptr::null_mut();
    // SAFETY: The callback only writes `found`, which outlives the call.
    unsafe { EnumWindows(Some(find), &mut found as *mut HWND as LPARAM) };
    if found.is_null() {
        return false;
    }
    // SAFETY: `found` is a top-level window handle; a stale one makes these
    // calls fail harmlessly.
    unsafe {
        if IsIconic(found) != 0 {
            ShowWindow(found, SW_RESTORE);
        }
        SetForegroundWindow(found);
    }
    true
}

unsafe extern "system" fn find(window: HWND, found: LPARAM) -> BOOL {
    let mut text = [0u16; 64];
    // SAFETY: `text` holds the length passed; `found` is the pointer from
    // `focus_open_window`.
    unsafe {
        if IsWindowVisible(window) == 0 {
            return 1;
        }
        let len = GetWindowTextW(window, text.as_mut_ptr(), text.len() as i32);
        if is_addedami(&String::from_utf16_lossy(&text[..len.max(0) as usize])) {
            *(found as *mut HWND) = window;
            return 0;
        }
    }
    1
}

fn is_addedami(title: &str) -> bool {
    title.starts_with(TITLE)
}

#[test]
fn matches_any_version_of_the_title() {
    assert!(is_addedami("Addedami Native Preview  /  0.4.0-beta.2"));
    assert!(is_addedami("Addedami Native Preview  /  0.5.0"));
    assert!(!is_addedami("Addedami Native Preview"));
    assert!(!is_addedami(""));
}
