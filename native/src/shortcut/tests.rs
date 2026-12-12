use super::*;
use crate::library;
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use windows::Win32::{
    System::Com::STGM_READ,
    UI::{
        Shell::{ExtractIconExW, ShellExecuteW},
        WindowsAndMessaging::SW_HIDE,
    },
};

fn fixture() -> (store::Location, library::Library, PathBuf) {
    let dir = Arc::new(tempfile::tempdir().unwrap());
    let desktop = dir.path().join("Desktop");
    let folder = dir.path().join("Emulators & games");
    let exe = folder.join("Dolphin.exe");
    fs::create_dir(&desktop).unwrap();
    fs::create_dir_all(folder.join("roms")).unwrap();
    fs::write(&exe, []).unwrap();
    fs::write(folder.join("portable.txt"), []).unwrap();
    let mut disc = [0; 32];
    disc[..6].copy_from_slice(b"TEST01");
    disc[28..].copy_from_slice(&0xc2339f3du32.to_be_bytes());
    fs::write(folder.join("roms").join("Demo & 星 (100%).iso"), disc).unwrap();
    let mut lib = library::collect(dir.path(), None, vec![exe], vec![]);
    lib.games[0].name = "Demo: 星".into();
    (store::Location::Temporary(dir), lib, desktop)
}

fn read_string(buffer: &[u16]) -> String {
    String::from_utf16(&buffer[..buffer.iter().position(|&c| c == 0).unwrap()]).unwrap()
}

#[test]
fn desktop_link_uses_checked_dolphin_command_and_save_icon() -> Result<()> {
    let (location, lib, desktop) = fixture();
    let plan = lib.plan(0)?;
    let folder = plan.executable.parent().unwrap();
    let card = folder.join("User/GC/USA/Card A/Test.gci");
    fs::create_dir_all(card.parent().unwrap())?;
    let mut save = vec![0; 64 + 8192];
    save[..6].copy_from_slice(b"TEST01");
    save[0x31] = 2;
    save[0x39] = 1;
    save[64..66].copy_from_slice(&0x83e0u16.to_be_bytes());
    fs::write(&card, &save)?;
    // A full cover is available, but the green save pixel must win.
    RgbaImage::from_pixel(24, 32, image::Rgba([255, 0, 0, 255]))
        .save(plan.game.with_extension("png"))?;
    let name = create(&plan, &lib.games[0], &lib.covers, &location)?;
    assert_eq!(name, "Demo_ 星.lnk");
    assert_eq!(fs::read(&card)?, save);
    let path = desktop.join(name);
    let _apartment = Apartment::open()?;
    let mut buffer = [0; 1024];
    let mut index = -1;
    // SAFETY: Read only our temporary file into bounded buffers on this thread.
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.cast::<IPersistFile>()?
            .Load(&HSTRING::from(path.as_path()), STGM_READ)?;
        link.GetPath(&mut buffer, std::ptr::null_mut(), 0)?;
        assert_eq!(
            fs::canonicalize(read_string(&buffer))?,
            plan.executable.canonicalize()?
        );
        link.GetWorkingDirectory(&mut buffer)?;
        assert_eq!(
            fs::canonicalize(read_string(&buffer))?,
            folder.canonicalize()?
        );
        link.GetArguments(&mut buffer)?;
        assert_eq!(
            read_string(&buffer),
            format!("\"-b\" \"-e\" \"{}\"", plan.game.display())
        );
        link.GetIconLocation(&mut buffer, &mut index)?;
    }
    let icon = PathBuf::from(read_string(&buffer));
    assert_eq!(index, 0);
    assert!(
        icon.canonicalize()?.starts_with(
            location
                .root()
                .unwrap()
                .join("shortcut-icons")
                .canonicalize()?
        )
    );
    let image = image::open(&icon)?.into_rgba8();
    assert_eq!(image.get_pixel(0, 0).0, [0, 255, 0, 255]);
    assert_eq!(image.get_pixel(255, 255).0[3], 0);
    // SAFETY: Query the number of icons, without allocating handles.
    assert_eq!(
        unsafe { ExtractIconExW(&HSTRING::from(icon.as_path()), -1, None, None, 0) },
        1
    );
    Ok(())
}

#[test]
fn no_save_still_creates_a_link_without_overwriting_or_launching() -> Result<()> {
    let (location, lib, desktop) = fixture();
    let plan = lib.plan(0)?;
    let existing = desktop.join("Demo_ 星.lnk");
    fs::write(&existing, b"keep this")?;
    let name = create(&plan, &lib.games[0], &lib.covers, &location)?;
    assert_eq!(name, "Demo_ 星 (2).lnk");
    assert!(desktop.join(name).is_file());
    assert_eq!(fs::read(existing)?, b"keep this");
    assert!(!location.root().unwrap().join("shortcut-icons").exists());
    fs::remove_file(&plan.game)?;
    assert!(create(&plan, &lib.games[0], &lib.covers, &location).is_err());
    assert_eq!(fs::read_dir(desktop)?.count(), 2);
    Ok(())
}

#[test]
fn windows_names_stay_in_the_desktop_folder() {
    assert_eq!(filename(" .. "), "Addedami game");
    assert_eq!(filename(" ../test:*? "), "_test___");
    assert_eq!(filename("CoM1.game"), "_CoM1.game");
    assert_eq!(filename("LPT²"), "_LPT²");
    assert_eq!(filename("CON"), "_CON");
    assert_eq!(filename(&"🎮".repeat(200)).encode_utf16().count(), 100);
}

#[test]
#[ignore = "opens a temporary .lnk with the Windows shell and a test recorder"]
fn windows_launch_profiles_desktop_shortcut() -> Result<()> {
    let (location, mut lib, desktop) = fixture();
    lib.games[0].launch.fullscreen = Some(false);
    lib.games[0].launch.arguments = "--user\n%APPDATA%\\Test & 星\\".into();
    let plan = lib.plan(0)?;
    let folder = plan.executable.parent().unwrap();
    assert!(
        Command::new("rustc")
            .args(["src/library/tests/recorder.rs", "-o"])
            .arg(&plan.executable)
            .status()?
            .success()
    );
    let link = desktop.join(create(&plan, &lib.games[0], &lib.covers, &location)?);
    check_link(
        &link,
        folder,
        [
            "-C",
            "Dolphin.Display.Fullscreen=False",
            "--user",
            r"%APPDATA%\Test & 星\",
            "-b",
            "-e",
            plan.game.to_str().unwrap(),
        ],
    )?;

    let ra = folder.join("RetroArch & cores");
    fs::create_dir_all(ra.join("cores"))?;
    fs::create_dir_all(ra.join("roms"))?;
    let exe = ra.join("retroarch.exe");
    fs::write(ra.join("retroarch.cfg"), [])?;
    fs::copy(&plan.executable, &exe)?;
    let core = ra.join("cores").join("mgba_libretro.dll");
    let game = ra.join("roms").join("%APPDATA% & 星 %TEMP%.gba");
    fs::write(&core, [])?;
    fs::write(&game, [])?;
    let lib = library::collect(&ra, None, vec![exe], vec![]);
    let link = desktop.join(create(
        &lib.plan(0)?,
        &lib.games[0],
        &lib.covers,
        &location,
    )?);
    check_link(
        &link,
        &ra,
        ["-L", core.to_str().unwrap(), game.to_str().unwrap()],
    )
}

fn check_link<const N: usize>(link: &Path, folder: &Path, expected: [&str; N]) -> Result<()> {
    let log = folder.join("received.txt");
    assert!(!log.exists());
    let _apartment = Apartment::open()?;
    // SAFETY: The only target is the locally compiled recorder in this fixture.
    let result = unsafe { ShellExecuteW(None, None, &HSTRING::from(link), None, None, SW_HIDE) };
    assert!(result.0 as usize > 32);
    let deadline = Instant::now() + Duration::from_secs(5);
    let record = loop {
        if let Ok(text) = fs::read_to_string(&log)
            && text.lines().count() > N
        {
            break text;
        }
        assert!(
            Instant::now() < deadline,
            "Received {:?}",
            fs::read_to_string(&log)
        );
        std::thread::sleep(Duration::from_millis(25));
    };
    let mut lines = record.lines();
    assert_eq!(
        fs::canonicalize(lines.next().unwrap())?,
        folder.canonicalize()?
    );
    assert_eq!(lines.collect::<Vec<_>>(), expected);
    Ok(())
}
