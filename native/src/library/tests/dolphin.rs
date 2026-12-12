use super::*;
use std::{os::windows::process::CommandExt, process::Command, thread};
use windows::Win32::{
    Foundation::RECT,
    UI::WindowsAndMessaging::{
        FindWindowExW, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, SW_HIDE,
    },
};

// The starting window has the configured windowed size even in fullscreen mode.
// Wait for the running game's title, which includes the CPU and video backends.
fn render_size(pid: u32) -> Option<(i32, i32)> {
    let mut after = None;
    // SAFETY: only query window handles, with local writable buffers. A window
    // disappearing while we enumerate it is handled by the next polling pass.
    unsafe {
        while let Ok(hwnd) = FindWindowExW(None, after, None, None) {
            after = Some(hwnd);
            let mut owner = 0;
            GetWindowThreadProcessId(hwnd, Some(&mut owner));
            if owner != pid {
                continue;
            }
            let mut title = [0; 256];
            let n = GetWindowTextW(hwnd, &mut title);
            let title = String::from_utf16_lossy(&title[..n as usize]);
            if title.starts_with("Dolphin ") && title.contains(" | ") {
                let mut rect = RECT::default();
                GetWindowRect(hwnd, &mut rect).ok()?;
                return Some((rect.right - rect.left, rect.bottom - rect.top));
            }
        }
    }
    None
}

#[test]
#[ignore = "starts the trusted Dolphin Qt executable twice with isolated user folders"]
fn dolphin_display_smoke() {
    let exe =
        PathBuf::from(std::env::var_os("ADDEDAMI_TEST_DOLPHIN").expect("Set Dolphin.exe path"));
    let emulator = catalog::identify(&exe).unwrap();
    assert!(exe.is_absolute() && emulator.id == "dolphin");
    let dir = tempdir().unwrap();
    // Minimal GameCube DOL with one text section containing a branch to itself.
    let mut dol = [0u8; 0x120];
    for (offset, value) in [
        (0, 0x100u32),
        (0x48, 0x80003100),
        (0x90, 0x20),
        (0xe0, 0x80003100),
        (0x100, 0x48000000),
    ] {
        dol[offset..offset + 4].copy_from_slice(&value.to_be_bytes());
    }
    let game = file(dir.path(), "Display test.dol", dol);
    let measure = |fullscreen: bool| {
        let user = dir.path().join(if fullscreen { "Full" } else { "Window" });
        // Deliberately set the opposite default. Ignored overrides reverse the result.
        let initial = if fullscreen { "False" } else { "True" };
        file(
            &user,
            "Config/Dolphin.ini",
            format!(
                "[Analytics]\nPermissionAsked = True\nEnabled = False\n\
                 [AutoUpdate]\nUpdateTrack =\n\
                 [Display]\nFullscreen = {initial}\nRenderToMain = False\n\
                 RenderWindowWidth = 640\nRenderWindowHeight = 480\n\
                 [Interface]\nConfirmStop = False\n[DSP]\nBackend = No Audio Output\n"
            ),
        );
        let settings = options::LaunchSettings {
            fullscreen: Some(fullscreen),
            ..Default::default()
        };
        let mut child = Command::new(&exe)
            .current_dir(exe.parent().unwrap())
            .arg("-u")
            .arg(&user)
            .args(settings.flags(emulator).unwrap())
            .arg(&game)
            .show_window(SW_HIDE.0 as u16)
            .spawn()
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(30);
        let mut previous = None;
        let mut stable = 0;
        while Instant::now() < deadline && child.try_wait().unwrap().is_none() {
            thread::sleep(Duration::from_millis(200));
            let size = render_size(child.id());
            if size.is_some() && size == previous {
                stable += 1;
                if stable == 4 {
                    break;
                }
            } else {
                stable = 0;
            }
            previous = size;
        }
        let _ = child.kill();
        child.wait().unwrap();
        assert_eq!(stable, 4, "Dolphin did not reach a stable render size");
        previous.unwrap()
    };
    let window = measure(false);
    let full = measure(true);
    println!("Windowed {window:?}, fullscreen {full:?}");
    assert!(full.0 > window.0 && full.1 > window.1);
}
